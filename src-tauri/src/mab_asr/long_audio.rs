use super::{
    dedup_overlap_words, join_words, load_models, load_vad_only, normalize_persian_zwnj,
    MAX_SEGMENT_MS, OVERLAP_MS, PRE_ROLL_MS, TAIL_ZERO_PAD_SAMPLES, TARGET_SAMPLE_RATE,
    VAD_RESET_SILENCE_MS,
};
use crate::models::{AsrJob, AsrSegment};
use chrono::Local;
use rusqlite::{params, Connection};
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use tinyasr::{Event, Options, Session, Vad, VadState};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeechSegmentWindow {
    pub index: i64,
    pub start_sample: usize,
    pub end_sample: usize,
}

impl SpeechSegmentWindow {
    pub fn start_ms(&self) -> i64 {
        ((self.start_sample as u64 * 1000) / TARGET_SAMPLE_RATE as u64) as i64
    }
    pub fn end_ms(&self) -> i64 {
        ((self.end_sample as u64 * 1000) / TARGET_SAMPLE_RATE as u64) as i64
    }
}

/// Splits a raw speech span into bounded 30–45s windows with 1.5s overlap for continuous speech.
pub fn split_long_span_with_overlap(
    start_sample: usize,
    end_sample: usize,
    max_segment_samples: usize,
    overlap_samples: usize,
) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    if end_sample <= start_sample {
        return out;
    }
    let mut cursor = start_sample;
    while cursor < end_sample {
        let win_end = (cursor + max_segment_samples).min(end_sample);
        out.push((cursor, win_end));
        if win_end >= end_sample {
            break;
        }
        cursor = win_end.saturating_sub(overlap_samples).max(cursor + 1);
    }
    out
}

/// Pass 1: Silero VAD streaming scan over a raw 16kHz f32le PCM temp file.
/// - Extracts speech windows with `PRE_ROLL_MS` (300ms) lead-in after silences.
/// - Resets `VadState::new()` after `VAD_RESET_SILENCE_MS` (3s) of silence to prevent drift.
/// - Splits continuous speech longer than `MAX_SEGMENT_MS` (40s) with `OVERLAP_MS` (1.5s) overlap.
pub fn detect_speech_segments_streaming(
    vad: &Vad,
    pcm_file_path: &Path,
    total_samples: usize,
) -> Result<Vec<SpeechSegmentWindow>, String> {
    let mut f = std::fs::File::open(pcm_file_path)
        .map_err(|e| format!("خطا در باز کردن بافر صوتی استریمی: {}", e))?;

    let chunk_samples = 512usize;
    let mut byte_buf = vec![0u8; chunk_samples * 4];
    let mut f32_buf = vec![0.0f32; chunk_samples];

    let pre_roll_samples = (TARGET_SAMPLE_RATE as usize * PRE_ROLL_MS as usize) / 1000;
    let max_seg_samples = (TARGET_SAMPLE_RATE as usize * MAX_SEGMENT_MS as usize) / 1000;
    let overlap_samples = (TARGET_SAMPLE_RATE as usize * OVERLAP_MS as usize) / 1000;
    let reset_silence_chunks =
        ((TARGET_SAMPLE_RATE as usize * VAD_RESET_SILENCE_MS as usize) / 1000) / chunk_samples;
    let end_silence_chunks = ((TARGET_SAMPLE_RATE as usize * 700) / 1000) / chunk_samples;

    let mut vad_state = VadState::new();
    let mut in_speech = false;
    let mut seg_start = 0usize;
    let mut silence_chunks = 0usize;
    let mut sample_cursor = 0usize;
    let mut raw_spans: Vec<(usize, usize)> = Vec::new();

    loop {
        let mut read_total = 0usize;
        while read_total < byte_buf.len() {
            let n = f
                .read(&mut byte_buf[read_total..])
                .map_err(|e| format!("خطا در خواندن بافر PCM: {}", e))?;
            if n == 0 {
                break;
            }
            read_total += n;
        }
        if read_total < 4 {
            break;
        }
        let samples_got = read_total / 4;
        for i in 0..chunk_samples {
            f32_buf[i] = if i < samples_got {
                f32::from_le_bytes([
                    byte_buf[i * 4],
                    byte_buf[i * 4 + 1],
                    byte_buf[i * 4 + 2],
                    byte_buf[i * 4 + 3],
                ])
            } else {
                0.0
            };
        }

        let prob = vad.chunk(&mut vad_state, &f32_buf);
        if prob >= 0.45 {
            if !in_speech {
                in_speech = true;
                seg_start = sample_cursor.saturating_sub(pre_roll_samples);
            }
            silence_chunks = 0;
        } else {
            silence_chunks += 1;
            if in_speech && silence_chunks >= end_silence_chunks {
                let seg_end = (sample_cursor + pre_roll_samples).min(total_samples);
                raw_spans.push((seg_start, seg_end));
                in_speech = false;
            }
            // Reset VadState in long silences to prevent LSTM drift & missed speech after pauses
            if !in_speech && silence_chunks >= reset_silence_chunks {
                vad_state = VadState::new();
                silence_chunks = 0;
            }
        }

        sample_cursor += samples_got;
        if samples_got < chunk_samples {
            break;
        }
    }

    if in_speech && total_samples > seg_start {
        raw_spans.push((seg_start, total_samples));
    }

    // Fallback: if VAD detected zero speech on a short/quiet file, decode entire file in chunks
    if raw_spans.is_empty() && total_samples > 0 {
        raw_spans.push((0, total_samples));
    }

    let mut windows = Vec::new();
    let mut idx = 0i64;
    for (s, e) in raw_spans {
        for (ws, we) in split_long_span_with_overlap(s, e, max_seg_samples, overlap_samples) {
            windows.push(SpeechSegmentWindow {
                index: idx,
                start_sample: ws,
                end_sample: we,
            });
            idx += 1;
        }
    }
    Ok(windows)
}

/// Decodes any audio file into a temporary mono 16kHz f32le PCM file using streaming `ffmpeg`.
/// Never loads the whole audio file into RAM.
pub fn stream_decode_to_pcm16k(source_path: &Path, dst_pcm: &Path) -> Result<usize, String> {
    if !source_path.is_file() {
        return Err(format!("فایل صوتی یافت نشد: {}", source_path.display()));
    }
    let mut child = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-i",
            &source_path.to_string_lossy(),
            "-f",
            "f32le",
            "-ac",
            "1",
            "-ar",
            "16000",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("خطا در اجرای ffmpeg برای دیکد استریمی: {}", e))?;

    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| "عدم دسترسی به خروجی ffmpeg".to_string())?;
    let mut out_file = std::fs::File::create(dst_pcm)
        .map_err(|e| format!("خطا در ساخت فایل موقت PCM: {}", e))?;

    let mut buf = vec![0u8; 64 * 1024];
    let mut total_bytes = 0usize;
    loop {
        let n = stdout
            .read(&mut buf)
            .map_err(|e| format!("خطا در خواندن خروجی ffmpeg: {}", e))?;
        if n == 0 {
            break;
        }
        out_file
            .write_all(&buf[..n])
            .map_err(|e| format!("خطا در نوشتن PCM موقت: {}", e))?;
        total_bytes += n;
    }

    let status = child
        .wait()
        .map_err(|e| format!("خطا در انتظار پایان ffmpeg: {}", e))?;
    if !status.success() {
        return Err("دیکد فایل صوتی توسط ffmpeg ناموفق بود.".to_string());
    }
    Ok(total_bytes / 4)
}

fn read_pcm_slice(pcm_path: &Path, start_sample: usize, end_sample: usize) -> Result<Vec<f32>, String> {
    let mut f = std::fs::File::open(pcm_path).map_err(|e| e.to_string())?;
    f.seek(SeekFrom::Start((start_sample * 4) as u64))
        .map_err(|e| e.to_string())?;
    let count = end_sample.saturating_sub(start_sample);
    let mut bytes = vec![0u8; count * 4];
    f.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(count);
    for chunk in bytes.chunks_exact(4) {
        out.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Ok(out)
}

/// Transcribes a single audio chunk with 1.2s zero-padding before `finish()` + partial fallback.
pub fn transcribe_chunk_with_tail_guard(
    models: &tinyasr::Models,
    pcm_16k: &[f32],
) -> String {
    let mut session = Session::new(
        models,
        &["fa", "en"],
        Options {
            start_lang: "fa".to_string(),
            ..Default::default()
        },
    );
    let mut committed = String::new();
    let mut last_partial = String::new();

    fn apply_events(events: Vec<Event>, committed: &mut String, last_partial: &mut String) {
        for ev in events {
            match ev {
                Event::Commit(words) => {
                    let s = join_words(&words);
                    if !s.trim().is_empty() {
                        if !committed.is_empty() {
                            committed.push(' ');
                        }
                        committed.push_str(s.trim());
                    }
                    last_partial.clear();
                }
                Event::Replace(words) => {
                    *committed = join_words(&words);
                    last_partial.clear();
                }
                Event::Partial { open, tail } => {
                    *last_partial = format!("{} {}", join_words(&open), join_words(&tail))
                        .trim()
                        .to_string();
                }
                _ => {}
            }
        }
    }

    let mut padded = Vec::with_capacity(pcm_16k.len() + TAIL_ZERO_PAD_SAMPLES);
    padded.extend_from_slice(pcm_16k);
    padded.resize(pcm_16k.len() + TAIL_ZERO_PAD_SAMPLES, 0.0);

    apply_events(session.push(&padded), &mut committed, &mut last_partial);
    let before_fin = committed.clone();
    let before_partial = last_partial.clone();
    apply_events(session.finish(), &mut committed, &mut last_partial);

    if committed.trim() == before_fin.trim() && !before_partial.trim().is_empty() {
        if !committed.is_empty() {
            committed.push(' ');
        }
        committed.push_str(before_partial.trim());
    }
    normalize_persian_zwnj(&committed)
}

/// Runs or resumes a long-audio (>1 hour) transcription job with incremental SQLite checkpoints.
pub fn run_long_audio_job(
    conn: &Connection,
    app_data_dir: &Path,
    job_id_opt: Option<&str>,
    source_audio_path: &Path,
    preferred_model: Option<&str>,
) -> Result<(AsrJob, Vec<AsrSegment>, String), String> {
    let (model_name, models) = load_models(app_data_dir, preferred_model)?;
    let vad = load_vad_only(app_data_dir)?;
    let now = Local::now().to_rfc3339();

    let job_id = job_id_opt
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("ASR-{}", &Uuid::new_v4().to_string()[..8].to_uppercase()));

    let tmp_pcm = app_data_dir
        .join("models")
        .join(format!("tmp_{}.pcm", job_id));
    if let Some(parent) = tmp_pcm.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let total_samples = stream_decode_to_pcm16k(source_audio_path, &tmp_pcm)?;
    let duration_ms = ((total_samples as u64 * 1000) / TARGET_SAMPLE_RATE as u64) as i64;
    let windows = detect_speech_segments_streaming(&vad, &tmp_pcm, total_samples)?;
    let total_segments = windows.len() as i64;

    conn.execute(
        "INSERT INTO asr_jobs (id, source_audio_path, duration_ms, processed_ms, total_segments, completed_segments, status, model_name, created_at, updated_at)
         VALUES (?1, ?2, ?3, 0, ?4, 0, 'RUNNING', ?5, ?6, ?6)
         ON CONFLICT(id) DO UPDATE SET status='RUNNING', total_segments=?4, duration_ms=?3, model_name=?5, last_error=NULL, updated_at=?6",
        params![
            job_id,
            source_audio_path.to_string_lossy().to_string(),
            duration_ms,
            total_segments,
            model_name,
            now
        ],
    )
    .map_err(|e| e.to_string())?;

    let already_done: HashSet<i64> = conn
        .prepare("SELECT segment_index FROM asr_transcript_segments WHERE job_id = ?1")
        .map_err(|e| e.to_string())?
        .query_map(params![&job_id], |r| r.get::<_, i64>(0))
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    let mut completed_count = already_done.len() as i64;
    for win in &windows {
        if already_done.contains(&win.index) {
            continue;
        }
        let pcm = match read_pcm_slice(&tmp_pcm, win.start_sample, win.end_sample) {
            Ok(p) => p,
            Err(e) => {
                let _ = conn.execute(
                    "UPDATE asr_jobs SET status='FAILED', last_error=?1, updated_at=?2 WHERE id=?3",
                    params![e, Local::now().to_rfc3339(), job_id],
                );
                let _ = std::fs::remove_file(&tmp_pcm);
                return Err(e);
            }
        };
        let text = transcribe_chunk_with_tail_guard(&models, &pcm);
        let seg_now = Local::now().to_rfc3339();
        conn.execute(
            "INSERT OR REPLACE INTO asr_transcript_segments (job_id, segment_index, start_ms, end_ms, text, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![job_id, win.index, win.start_ms(), win.end_ms(), text, seg_now],
        )
        .map_err(|e| e.to_string())?;
        completed_count += 1;
        conn.execute(
            "UPDATE asr_jobs SET processed_ms=?1, completed_segments=?2, updated_at=?3 WHERE id=?4",
            params![win.end_ms(), completed_count, seg_now, job_id],
        )
        .map_err(|e| e.to_string())?;
    }

    let _ = std::fs::remove_file(&tmp_pcm);
    let done_now = Local::now().to_rfc3339();
    conn.execute(
        "UPDATE asr_jobs SET status='COMPLETED', processed_ms=?1, completed_segments=?2, updated_at=?3 WHERE id=?4",
        params![duration_ms, completed_count, done_now, job_id],
    )
    .map_err(|e| e.to_string())?;

    let mut stmt = conn
        .prepare("SELECT segment_index, start_ms, end_ms, text FROM asr_transcript_segments WHERE job_id=?1 ORDER BY segment_index ASC")
        .map_err(|e| e.to_string())?;
    let segments: Vec<AsrSegment> = stmt
        .query_map(params![&job_id], |r| {
            Ok(AsrSegment {
                segment_index: r.get(0)?,
                start_ms: r.get(1)?,
                end_ms: r.get(2)?,
                text: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    let mut merged = String::new();
    for seg in &segments {
        if seg.text.trim().is_empty() {
            continue;
        }
        merged = if merged.is_empty() {
            seg.text.trim().to_string()
        } else {
            dedup_overlap_words(&merged, &seg.text)
        };
    }

    let job = AsrJob {
        id: job_id,
        source_audio_path: source_audio_path.to_string_lossy().to_string(),
        duration_ms,
        processed_ms: duration_ms,
        total_segments,
        completed_segments: completed_count,
        status: "COMPLETED".to_string(),
        model_name,
        last_error: None,
        created_at: now,
        updated_at: done_now,
    };

    Ok((job, segments, normalize_persian_zwnj(&merged)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_long_span_with_overlap() {
        let sr = TARGET_SAMPLE_RATE as usize;
        // 100s continuous speech split into <=40s windows with 1.5s overlap
        let spans = split_long_span_with_overlap(0, 100 * sr, 40 * sr, (15 * sr) / 10);
        assert_eq!(spans.len(), 3);
        assert_eq!(spans[0], (0, 40 * sr));
        assert_eq!(spans[1].0, 40 * sr - (15 * sr) / 10);
        assert_eq!(spans[2].1, 100 * sr);
    }
}
