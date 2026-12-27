//! Lightweight offline wake-word listener for «هی بنده» using native Rust `tinyasr` + `Silero VAD`.
//! Zero Python, zero LLM/CLI calls. When silence is detected, CPU usage stays near zero.

use super::{
    join_words, load_models, load_vad_only, normalize_persian_zwnj, StreamingResampler,
    TAIL_ZERO_PAD_SAMPLES, TARGET_SAMPLE_RATE,
};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tinyasr::{Event, Options, Session, VadState};

struct SendWakeStream(#[allow(dead_code)] cpal::Stream);
unsafe impl Send for SendWakeStream {}
unsafe impl Sync for SendWakeStream {}

struct WakeHandle {
    stop_flag: Arc<AtomicBool>,
    _stream_guard: Arc<Mutex<Option<SendWakeStream>>>,
}

static WAKE_SLOT: OnceLock<Mutex<Option<WakeHandle>>> = OnceLock::new();
static WAKE_DETECTED: AtomicBool = AtomicBool::new(false);

fn wake_slot() -> &'static Mutex<Option<WakeHandle>> {
    WAKE_SLOT.get_or_init(|| Mutex::new(None))
}

pub fn is_wake_listener_running() -> bool {
    wake_slot().lock().map(|g| g.is_some()).unwrap_or(false)
}

/// Consumes the wake-word detected flag if set (used by UI polling or event bridge).
pub fn take_wake_detected() -> bool {
    WAKE_DETECTED.swap(false, Ordering::SeqCst)
}

/// Returns true if the transcribed short burst contains the wake phrase «هی بنده».
pub fn matches_hey_bandeh(text: &str) -> bool {
    let norm = normalize_persian_zwnj(text).to_lowercase();
    let compact = norm
        .replace('\u{200c}', " ")
        .replace(['.', '،', ',', '!', '؟', '?', ':', ';'], " ");
    let collapsed = compact.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.contains("هی بنده")
        || collapsed.contains("ای بنده")
        || collapsed.contains("هی بند")
        || collapsed.contains("های بنده")
        || collapsed.contains("hey bandeh")
        || collapsed.contains("hey bande")
        || collapsed.contains("hi bandeh")
}

pub fn stop_wake_listener() {
    if let Ok(mut guard) = wake_slot().lock() {
        if let Some(h) = guard.take() {
            h.stop_flag.store(true, Ordering::Relaxed);
            if let Ok(mut sg) = h._stream_guard.lock() {
                sg.take();
            }
        }
    }
}

pub fn start_wake_listener(app_data_dir: &Path) -> Result<(), String> {
    if is_wake_listener_running() {
        return Ok(());
    }
    let (_, models) = load_models(app_data_dir, None)?;
    let vad = load_vad_only(app_data_dir)?;

    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| "میکروفون فعالی شناسایی نشد.".to_string())?;
    let supported = device
        .default_input_config()
        .map_err(|e| format!("خطا در دریافت تنظیمات میکروفون: {}", e))?;

    let in_rate = supported.sample_rate().0;
    let channels = supported.channels() as usize;
    let sample_format = supported.sample_format();
    let cfg: cpal::StreamConfig = supported.into();

    let stop_flag = Arc::new(AtomicBool::new(false));
    let pcm_queue = Arc::new(Mutex::new(Vec::<f32>::new()));
    let resampler = Arc::new(Mutex::new(StreamingResampler::new(in_rate, TARGET_SAMPLE_RATE)));

    // Dedicated VAD + wake-word worker thread
    let stop_worker = stop_flag.clone();
    let queue_worker = pcm_queue.clone();
    std::thread::spawn(move || {
        let mut vad_state = VadState::new();
        let mut in_speech = false;
        let mut silence_chunks = 0usize;
        let mut burst: Vec<f32> = Vec::new();
        let mut pending: Vec<f32> = Vec::new();
        let mut pre_roll: Vec<f32> = Vec::new();
        let max_burst_samples = TARGET_SAMPLE_RATE as usize * 3; // 3s max wake burst

        while !stop_worker.load(Ordering::Relaxed) {
            // Do not compete with active live recording
            if super::live::is_recording() {
                burst.clear();
                in_speech = false;
                silence_chunks = 0;
                if let Ok(mut q) = queue_worker.lock() {
                    q.clear();
                }
                std::thread::sleep(std::time::Duration::from_millis(120));
                continue;
            }

            {
                if let Ok(mut q) = queue_worker.lock() {
                    if !q.is_empty() {
                        pending.append(&mut *q);
                    }
                }
            }

            while pending.len() >= 512 {
                let frame: Vec<f32> = pending.drain(..512).collect();
                let mut arr = [0.0f32; 512];
                arr.copy_from_slice(&frame);
                let prob = vad.chunk(&mut vad_state, &arr);

                if !in_speech {
                    pre_roll.extend_from_slice(&frame);
                    if pre_roll.len() > 4800 {
                        let excess = pre_roll.len() - 4800;
                        pre_roll.drain(..excess);
                    }
                    if prob > 0.55 {
                        in_speech = true;
                        silence_chunks = 0;
                        burst.clear();
                        burst.extend_from_slice(&pre_roll);
                        burst.extend_from_slice(&frame);
                    }
                } else {
                    burst.extend_from_slice(&frame);
                    if prob < 0.35 {
                        silence_chunks += 1;
                    } else {
                        silence_chunks = 0;
                    }

                    let end_burst = silence_chunks >= 14 || burst.len() >= max_burst_samples;
                    if end_burst {
                        if burst.len() >= 6400 {
                            let mut padded = burst.clone();
                            padded.resize(padded.len() + TAIL_ZERO_PAD_SAMPLES, 0.0);
                            let mut session = Session::new(
                                &models,
                                &["fa", "en"],
                                Options {
                                    start_lang: "fa".into(),
                                    ..Default::default()
                                },
                            );
                            let mut text = String::new();
                            let mut partial = String::new();
                            for ev in session.push(&padded).into_iter().chain(session.finish()) {
                                match ev {
                                    Event::Commit(w) => {
                                        let s = join_words(&w);
                                        if !s.trim().is_empty() {
                                            text.push(' ');
                                            text.push_str(s.trim());
                                        }
                                        partial.clear();
                                    }
                                    Event::Replace(w) => {
                                        text = join_words(&w);
                                        partial.clear();
                                    }
                                    Event::Partial { open, tail } => {
                                        partial = format!("{} {}", join_words(&open), join_words(&tail));
                                    }
                                    _ => {}
                                }
                            }
                            let combined = format!("{} {}", text, partial);
                            if matches_hey_bandeh(&combined) {
                                WAKE_DETECTED.store(true, Ordering::SeqCst);
                            }
                        }
                        burst.clear();
                        in_speech = false;
                        silence_chunks = 0;
                        vad_state = VadState::new();
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
    });

    let err_fn = |err| {
        eprintln!("[mab_asr::wake] stream error: {}", err);
    };

    let q_cb = pcm_queue.clone();
    let rs_cb = resampler.clone();
    let mut push_mono = move |mono: &[f32]| {
        if super::live::is_recording() {
            return;
        }
        if let Ok(mut rs) = rs_cb.lock() {
            let out = rs.push(mono);
            if !out.is_empty() {
                if let Ok(mut q) = q_cb.lock() {
                    q.extend_from_slice(&out);
                }
            }
        }
    };

    let stream = match sample_format {
        cpal::SampleFormat::F32 => device.build_input_stream(
            &cfg,
            move |data: &[f32], _| {
                let mut mono = Vec::with_capacity(data.len() / channels.max(1));
                for frame in data.chunks(channels.max(1)) {
                    let sum: f32 = frame.iter().copied().sum();
                    mono.push(sum / frame.len() as f32);
                }
                push_mono(&mono);
            },
            err_fn,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_input_stream(
            &cfg,
            move |data: &[i16], _| {
                let mut mono = Vec::with_capacity(data.len() / channels.max(1));
                for frame in data.chunks(channels.max(1)) {
                    let sum: f32 = frame.iter().map(|&s| s as f32 / 32768.0).sum();
                    mono.push(sum / frame.len() as f32);
                }
                push_mono(&mono);
            },
            err_fn,
            None,
        ),
        other => return Err(format!("فرمت میکروفون برای گوش‌به‌زنگ پشتیبانی نمی‌شود: {:?}", other)),
    }
    .map_err(|e| format!("خطا در باز کردن میکروفون برای «هی بنده»: {}", e))?;

    stream.play().map_err(|e| format!("خطا در شروع شنود «هی بنده»: {}", e))?;

    let mut guard = wake_slot().lock().map_err(|e| e.to_string())?;
    *guard = Some(WakeHandle {
        stop_flag,
        _stream_guard: Arc::new(Mutex::new(Some(SendWakeStream(stream)))),
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_matches_hey_bandeh() {
        assert!(matches_hey_bandeh("هی بنده یک یادداشت ثبت کن"));
        assert!(matches_hey_bandeh("هی‌بنده!"));
        assert!(matches_hey_bandeh("ای بنده"));
        assert!(matches_hey_bandeh("hey bandeh save this"));
        assert!(!matches_hey_bandeh("امروز جلسه داریم"));
    }
}
