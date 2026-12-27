pub mod live;
pub mod long_audio;
pub mod paste;
pub mod wake;

use crate::models::AsrStatus;
use flate2::read::GzDecoder;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use tinyasr::{Files, Models, Word};

pub const TARGET_SAMPLE_RATE: u32 = 16_000;
/// 1.2s zero-padding injected before `session.finish()` to flush encoder tail.
pub const TAIL_ZERO_PAD_SAMPLES: usize = (TARGET_SAMPLE_RATE as usize * 12) / 10;
/// 300ms pre-roll margin after silences.
pub const PRE_ROLL_MS: u64 = 300;
/// 1.5s overlap for continuous speech segments exceeding max chunk size.
pub const OVERLAP_MS: u64 = 1_500;
/// Default max segment duration (40s, inside requested 30–45s window).
pub const MAX_SEGMENT_MS: u64 = 40_000;
/// Silence duration after which Silero `VadState` is reset to prevent LSTM drift.
pub const VAD_RESET_SILENCE_MS: u64 = 3_000;

static CACHED_MODELS: OnceLock<std::sync::Mutex<Option<(String, String, Arc<Models>)>>> =
    OnceLock::new();

pub fn models_dir(app_data_dir: &Path) -> PathBuf {
    let dir = app_data_dir.join("models").join("asr");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn audio_archive_dir(app_data_dir: &Path) -> PathBuf {
    let dir = app_data_dir.join("media").join("audio");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn images_archive_dir(app_data_dir: &Path) -> PathBuf {
    let dir = app_data_dir.join("media").join("images");
    let _ = fs::create_dir_all(&dir);
    dir
}

/// Optional read-only path where VoxaLocal stores `.tzf.gz` and `silero_vad.onnx.gz`.
/// We NEVER execute `voxlocal.exe`; we only check/copy model files if present.
fn voxa_models_dir() -> Option<PathBuf> {
    let local = dirs::data_local_dir()?;
    let p = local.join("VoxaLocal").join("models");
    if p.is_dir() {
        Some(p)
    } else {
        None
    }
}

fn read_maybe_gz(path: &Path) -> Result<Vec<u8>, String> {
    let raw = fs::read(path).map_err(|e| format!("خطا در خواندن فایل مدل {}: {}", path.display(), e))?;
    let is_gz = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("gz"))
        .unwrap_or(false)
        || (raw.len() >= 2 && raw[0] == 0x1f && raw[1] == 0x8b);
    if is_gz {
        let mut decoder = GzDecoder::new(&raw[..]);
        let mut out = Vec::with_capacity(raw.len() * 2);
        decoder
            .read_to_end(&mut out)
            .map_err(|e| format!("خطا در باز کردن فایل فشرده مدل {}: {}", path.display(), e))?;
        Ok(out)
    } else {
        Ok(raw)
    }
}

/// Copy & decompress a model file from read-only VoxaLocal dir into Mab-Compass's models dir if needed.
fn ensure_local_copy_if_missing(src: &Path, dst_dir: &Path) -> Option<PathBuf> {
    let fname = src.file_name()?.to_str()?;
    let target_name = fname.strip_suffix(".gz").unwrap_or(fname);
    let dst = dst_dir.join(target_name);
    if dst.exists() && fs::metadata(&dst).map(|m| m.len() > 1024).unwrap_or(false) {
        return Some(dst);
    }
    let bytes = read_maybe_gz(src).ok()?;
    let _ = fs::create_dir_all(dst_dir);
    fs::write(&dst, bytes).ok()?;
    Some(dst)
}

pub fn discover_models(app_data_dir: &Path) -> (Vec<PathBuf>, Option<PathBuf>, Option<PathBuf>, bool) {
    let mdir = models_dir(app_data_dir);
    let mut asr_candidates: Vec<PathBuf> = Vec::new();
    let mut vad_path: Option<PathBuf> = None;

    if let Ok(entries) = fs::read_dir(&mdir) {
        for e in entries.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let name = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            if name.ends_with(".tzf") || name.ends_with(".tzf.gz") {
                asr_candidates.push(p);
            } else if name.contains("silero") && (name.ends_with(".onnx") || name.ends_with(".onnx.gz")) {
                vad_path = Some(p);
            }
        }
    }

    let mut voxa_found = false;
    if let Some(vdir) = voxa_models_dir() {
        for name in ["shenava-rizeh-v1.6.tzf", "shenava-rizeh-v1.6.tzf.gz", "en-fa.tzf", "en-fa.tzf.gz"] {
            let candidate = vdir.join(name);
            if candidate.is_file() {
                voxa_found = true;
                if let Some(copied) = ensure_local_copy_if_missing(&candidate, &mdir) {
                    if !asr_candidates.contains(&copied) {
                        asr_candidates.push(copied);
                    }
                }
            }
        }
        for name in ["silero_vad.onnx", "silero_vad.onnx.gz"] {
            let candidate = vdir.join(name);
            if candidate.is_file() {
                voxa_found = true;
                if vad_path.is_none() {
                    vad_path = ensure_local_copy_if_missing(&candidate, &mdir);
                }
            }
        }
    }

    // Prefer shenava-rizeh (Persian specialist) over en-fa when both are present
    asr_candidates.sort_by_key(|p| {
        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        if name.contains("shenava") {
            0
        } else if name.contains("en-fa") {
            1
        } else {
            2
        }
    });

    let active_asr = asr_candidates.first().cloned();
    (asr_candidates, active_asr, vad_path, voxa_found)
}

pub fn get_asr_status(app_data_dir: &Path, preferred_model: Option<&str>) -> AsrStatus {
    let mdir = models_dir(app_data_dir);
    let (candidates, default_asr, vad_opt, voxa_found) = discover_models(app_data_dir);

    let chosen_asr = preferred_model
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|pref| {
            candidates
                .iter()
                .find(|p| {
                    p.file_name()
                        .and_then(|s| s.to_str())
                        .map(|n| n.eq_ignore_ascii_case(pref))
                        .unwrap_or(false)
                })
                .cloned()
        })
        .or(default_asr);

    let available: Vec<String> = candidates
        .iter()
        .filter_map(|p| p.file_name().and_then(|s| s.to_str()).map(str::to_string))
        .collect();
    let active_asr_name = chosen_asr
        .as_ref()
        .and_then(|p| p.file_name().and_then(|s| s.to_str()).map(str::to_string));
    let active_vad_name = vad_opt
        .as_ref()
        .and_then(|p| p.file_name().and_then(|s| s.to_str()).map(str::to_string));

    let ready = chosen_asr.is_some() && vad_opt.is_some();
    let message = if ready {
        format!(
            "موتور بومی TinyASR آماده است (مدل: {} | VAD: {}).",
            active_asr_name.as_deref().unwrap_or("?"),
            active_vad_name.as_deref().unwrap_or("?")
        )
    } else if chosen_asr.is_none() && vad_opt.is_none() {
        "مدل‌های آفلاین ASR (.tzf) و Silero VAD (.onnx) یافت نشدند. فایل مدل را از تنظیمات ایمپورت کنید.".to_string()
    } else if chosen_asr.is_none() {
        "فایل مدل ASR (.tzf) در پوشه مدل‌ها یافت نشد.".to_string()
    } else {
        "فایل silero_vad.onnx در پوشه مدل‌ها یافت نشد.".to_string()
    };

    AsrStatus {
        models_dir: mdir.to_string_lossy().to_string(),
        active_asr_model: active_asr_name,
        active_vad_model: active_vad_name,
        available_models: available,
        voxa_models_detected: voxa_found,
        is_live_recording: live::is_recording(),
        ready,
        message,
    }
}

pub fn load_models(
    app_data_dir: &Path,
    preferred_model: Option<&str>,
) -> Result<(String, Arc<Models>), String> {
    let (candidates, default_asr, vad_opt, _) = discover_models(app_data_dir);
    let asr_path = preferred_model
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|pref| {
            candidates
                .iter()
                .find(|p| {
                    p.file_name()
                        .and_then(|s| s.to_str())
                        .map(|n| n.eq_ignore_ascii_case(pref))
                        .unwrap_or(false)
                })
                .cloned()
        })
        .or(default_asr)
        .ok_or_else(|| "مدل آفلاین ASR (.tzf) یافت نشد.".to_string())?;
    let vad_path = vad_opt.ok_or_else(|| "فایل silero_vad.onnx یافت نشد.".to_string())?;

    let asr_key = asr_path.to_string_lossy().to_string();
    let vad_key = vad_path.to_string_lossy().to_string();
    let asr_name = asr_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("model.tzf")
        .to_string();

    let slot = CACHED_MODELS.get_or_init(|| std::sync::Mutex::new(None));
    {
        let guard = slot.lock().map_err(|e| e.to_string())?;
        if let Some((ref ca, ref cv, ref cached)) = *guard {
            if ca == &asr_key && cv == &vad_key {
                return Ok((asr_name, Arc::clone(cached)));
            }
        }
    }

    let asr_bytes = read_maybe_gz(&asr_path)?;
    let vad_bytes = read_maybe_gz(&vad_path)?;
    let mut models = Models::load(Files {
        asr: &asr_bytes,
        vad: &vad_bytes,
    })
    .map_err(|e| format!("خطا در بارگذاری مدل TinyASR/Silero: {}", e))?;

    let threads = std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, 4))
        .unwrap_or(2);
    models.set_threads(threads);

    let arc = Arc::new(models);
    if let Ok(mut guard) = slot.lock() {
        *guard = Some((asr_key, vad_key, Arc::clone(&arc)));
    }
    Ok((asr_name, arc))
}

pub fn load_vad_only(app_data_dir: &Path) -> Result<tinyasr::Vad, String> {
    let (_, _, vad_opt, _) = discover_models(app_data_dir);
    let vad_path = vad_opt.ok_or_else(|| "فایل silero_vad.onnx یافت نشد.".to_string())?;
    let bytes = read_maybe_gz(&vad_path)?;
    tinyasr::Vad::from_onnx(&bytes).map_err(|e| format!("خطا در بارگذاری Silero VAD: {}", e))
}

/// Joins TinyASR words honoring `Word::join`.
pub fn join_words(words: &[Word]) -> String {
    let mut out = String::new();
    for (idx, w) in words.iter().enumerate() {
        let t = w.text.trim();
        if t.is_empty() {
            continue;
        }
        if idx > 0 && !w.join && !out.is_empty() {
            out.push(' ');
        }
        out.push_str(t);
    }
    out
}

/// Persian ZWNJ (نیم‌فاصله) & character normalizer for clean, readable transcripts.
pub fn normalize_persian_zwnj(input: &str) -> String {
    if input.trim().is_empty() {
        return String::new();
    }
    let replaced = input
        .replace('ي', "ی")
        .replace('ى', "ی")
        .replace('ك', "ک")
        .replace('\u{200b}', "");

    let tokens: Vec<&str> = replaced.split_whitespace().collect();
    if tokens.is_empty() {
        return String::new();
    }

    let zwnj = '\u{200c}';
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    let mut i = 0usize;

    while i < tokens.len() {
        let cur = tokens[i];
        // Prefix rules: می + verb, نمی + verb
        if (cur == "می" || cur == "نمی") && i + 1 < tokens.len() {
            let next = tokens[i + 1];
            out.push(format!("{}{}{}", cur, zwnj, next));
            i += 2;
            continue;
        }
        // Suffix rules attached to previous token
        if !out.is_empty() && matches!(cur, "ها" | "های" | "هایی" | "هایم" | "هایت" | "هایش" | "هایمان" | "هایتان" | "هایشان" | "تر" | "ترین") {
            let prev = out.last_mut().unwrap();
            if !prev.ends_with(zwnj) && !prev.ends_with('.') && !prev.ends_with('،') && !prev.ends_with('؟') {
                prev.push(zwnj);
                prev.push_str(cur);
                i += 1;
                continue;
            }
        }
        out.push(cur.to_string());
        i += 1;
    }

    out.join(" ")
        .replace(" ،", "،")
        .replace(" .", ".")
        .replace(" ؟", "؟")
        .replace(" !", "!")
        .replace(" :", ":")
        .trim()
        .to_string()
}

/// Removes duplicated boundary tokens when stitching overlapping speech segments (1.5s overlap).
pub fn dedup_overlap_words(prev_text: &str, next_text: &str) -> String {
    let prev_tokens: Vec<&str> = prev_text.split_whitespace().collect();
    let next_tokens: Vec<&str> = next_text.split_whitespace().collect();
    if prev_tokens.is_empty() {
        return next_text.trim().to_string();
    }
    if next_tokens.is_empty() {
        return prev_text.trim().to_string();
    }

    let max_check = prev_tokens.len().min(next_tokens.len()).min(18);
    let mut best_overlap = 0usize;
    for k in (1..=max_check).rev() {
        let p_tail = &prev_tokens[prev_tokens.len() - k..];
        let n_head = &next_tokens[..k];
        if p_tail
            .iter()
            .zip(n_head.iter())
            .all(|(a, b)| a.trim_matches(|c: char| ".,،؟!:;\"'()".contains(c))
                == b.trim_matches(|c: char| ".,،؟!:;\"'()".contains(c)))
        {
            best_overlap = k;
            break;
        }
    }

    if best_overlap > 0 {
        let mut merged = prev_tokens.join(" ");
        if best_overlap < next_tokens.len() {
            merged.push(' ');
            merged.push_str(&next_tokens[best_overlap..].join(" "));
        }
        merged
    } else {
        format!("{} {}", prev_tokens.join(" "), next_tokens.join(" "))
    }
}

/// Lightweight streaming linear resampler with explicit `flush()` to avoid losing tail samples.
pub struct StreamingResampler {
    in_rate: f64,
    out_rate: f64,
    pos: f64,
    pending: Vec<f32>,
}

impl StreamingResampler {
    pub fn new(in_rate: u32, out_rate: u32) -> Self {
        Self {
            in_rate: in_rate.max(1) as f64,
            out_rate: out_rate.max(1) as f64,
            pos: 0.0,
            pending: Vec::new(),
        }
    }

    pub fn push(&mut self, input_mono: &[f32]) -> Vec<f32> {
        if input_mono.is_empty() {
            return Vec::new();
        }
        if (self.in_rate - self.out_rate).abs() < 1e-6 {
            return input_mono.to_vec();
        }
        self.pending.extend_from_slice(input_mono);
        let step = self.in_rate / self.out_rate;
        let mut out = Vec::with_capacity(((input_mono.len() as f64) / step) as usize + 4);

        while self.pos + 1.0 < self.pending.len() as f64 {
            let idx = self.pos.floor() as usize;
            let frac = (self.pos - idx as f64) as f32;
            let a = self.pending[idx];
            let b = self.pending[idx + 1];
            out.push(a + (b - a) * frac);
            self.pos += step;
        }

        let consumed = self.pos.floor() as usize;
        if consumed > 0 && consumed <= self.pending.len() {
            self.pending.drain(0..consumed);
            self.pos -= consumed as f64;
        }
        out
    }

    /// Flushes any remaining tail sample(s) so end-of-audio words are never clipped.
    pub fn flush(&mut self) -> Vec<f32> {
        let mut out = Vec::new();
        if !self.pending.is_empty() {
            if (self.in_rate - self.out_rate).abs() < 1e-6 {
                out.append(&mut self.pending);
            } else {
                let last = *self.pending.last().unwrap();
                self.pending.push(last);
                let step = self.in_rate / self.out_rate;
                while self.pos + 1.0 < self.pending.len() as f64 {
                    let idx = self.pos.floor() as usize;
                    let frac = (self.pos - idx as f64) as f32;
                    let a = self.pending[idx];
                    let b = self.pending[idx + 1];
                    out.push(a + (b - a) * frac);
                    self.pos += step;
                }
                self.pending.clear();
            }
        }
        self.pos = 0.0;
        out
    }
}

/// Write mono 16kHz f32 samples into a standard 16-bit PCM WAV file.
pub fn write_wav_16k_mono(path: &Path, samples: &[f32]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: TARGET_SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)
        .map_err(|e| format!("خطا در ساخت فایل WAV: {}", e))?;
    for &s in samples {
        let clamped = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        writer
            .write_sample(clamped)
            .map_err(|e| format!("خطا در نوشتن نمونه WAV: {}", e))?;
    }
    writer
        .finalize()
        .map_err(|e| format!("خطا در بستن فایل WAV: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_persian_zwnj_normalizer() {
        let raw = "من مي روم كتاب ها را مي آورم كه بزرگ ترين است";
        let norm = normalize_persian_zwnj(raw);
        assert!(norm.contains("می\u{200c}روم"), "got: {norm}");
        assert!(norm.contains("کتاب\u{200c}ها"), "got: {norm}");
        assert!(norm.contains("می\u{200c}آورم"), "got: {norm}");
        assert!(norm.contains("بزرگ\u{200c}ترین"), "got: {norm}");
        assert!(!norm.contains('ي') && !norm.contains('ك'), "got: {norm}");
    }

    #[test]
    fn test_dedup_overlap_words() {
        let p = "امروز جلسه یکشنبه را بررسی کردیم و نکات";
        let n = "بررسی کردیم و نکات اصلی پروژه گردالو را نوشتیم";
        let merged = dedup_overlap_words(p, n);
        assert_eq!(merged, "امروز جلسه یکشنبه را بررسی کردیم و نکات اصلی پروژه گردالو را نوشتیم");
    }

    #[test]
    fn test_streaming_resampler_flushes_tail() {
        let mut r = StreamingResampler::new(48_000, 16_000);
        let input = vec![0.5f32; 48_000];
        let mut out = r.push(&input);
        out.extend(r.flush());
        assert!((out.len() as i32 - 16_000).abs() <= 2, "got len {}", out.len());
    }
}
