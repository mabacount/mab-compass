use super::{
    audio_archive_dir, join_words, load_models, normalize_persian_zwnj, write_wav_16k_mono,
    StreamingResampler, TAIL_ZERO_PAD_SAMPLES, TARGET_SAMPLE_RATE,
};
use chrono::Local;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tinyasr::{Event, Options, Session};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveRecordingResult {
    pub audio_path: String,
    pub transcript: String,
    pub duration_ms: u64,
    pub model_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveTranscriptTick {
    pub committed: String,
    pub partial: String,
    pub full_text: String,
    pub duration_ms: u64,
}

struct LiveHandle {
    stop_flag: Arc<AtomicBool>,
    samples_16k: Arc<Mutex<Vec<f32>>>,
    committed_text: Arc<Mutex<String>>,
    last_partial_text: Arc<Mutex<String>>,
    model_name: String,
    // Keep stream alive until stop() is called.
    _stream_guard: Arc<Mutex<Option<SendStream>>>,
}

struct SendStream(cpal::Stream);
// SAFETY: On Windows WASAPI we only store the stream handle to drop it on stop() and never access internals concurrently.
unsafe impl Send for SendStream {}
unsafe impl Sync for SendStream {}

static ACTIVE_LIVE: OnceLock<Mutex<Option<LiveHandle>>> = OnceLock::new();

fn live_slot() -> &'static Mutex<Option<LiveHandle>> {
    ACTIVE_LIVE.get_or_init(|| Mutex::new(None))
}

pub fn is_recording() -> bool {
    live_slot()
        .lock()
        .map(|g| g.is_some())
        .unwrap_or(false)
}

pub fn poll_live_text() -> LiveTranscriptTick {
    if let Ok(guard) = live_slot().lock() {
        if let Some(ref h) = *guard {
            let committed = h.committed_text.lock().map(|s| s.clone()).unwrap_or_default();
            let partial = h.last_partial_text.lock().map(|s| s.clone()).unwrap_or_default();
            let dur = h
                .samples_16k
                .lock()
                .map(|v| (v.len() as u64 * 1000) / TARGET_SAMPLE_RATE as u64)
                .unwrap_or(0);
            let full_raw = if partial.trim().is_empty() {
                committed.clone()
            } else if committed.trim().is_empty() {
                partial.clone()
            } else {
                format!("{} {}", committed.trim(), partial.trim())
            };
            return LiveTranscriptTick {
                committed: normalize_persian_zwnj(&committed),
                partial: normalize_persian_zwnj(&partial),
                full_text: normalize_persian_zwnj(&full_raw),
                duration_ms: dur,
            };
        }
    }
    LiveTranscriptTick {
        committed: String::new(),
        partial: String::new(),
        full_text: String::new(),
        duration_ms: 0,
    }
}

pub fn start_live_recording(
    app_data_dir: &Path,
    preferred_model: Option<&str>,
) -> Result<String, String> {
    if is_recording() {
        return Err("ضبط زنده هم‌اکنون در حال اجرا است.".to_string());
    }

    let (model_name, models) = load_models(app_data_dir, preferred_model)?;
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| "میکروفون فعالی روی سیستم شناسایی نشد.".to_string())?;
    let supported = device
        .default_input_config()
        .map_err(|e| format!("خطا در دریافت تنظیمات میکروفون: {}", e))?;

    let in_rate = supported.sample_rate().0;
    let channels = supported.channels() as usize;
    let sample_format = supported.sample_format();
    let cfg: cpal::StreamConfig = supported.into();

    let stop_flag = Arc::new(AtomicBool::new(false));
    let samples_16k = Arc::new(Mutex::new(Vec::<f32>::new()));
    let committed_text = Arc::new(Mutex::new(String::new()));
    let last_partial_text = Arc::new(Mutex::new(String::new()));
    let pending_asr_pcm = Arc::new(Mutex::new(Vec::<f32>::new()));
    let resampler = Arc::new(Mutex::new(StreamingResampler::new(in_rate, TARGET_SAMPLE_RATE)));

    // Dedicated ASR worker thread so the CPAL audio callback stays lock-free and never drops frames.
    let stop_worker = Arc::clone(&stop_flag);
    let pending_worker = Arc::clone(&pending_asr_pcm);
    let committed_worker = Arc::clone(&committed_text);
    let partial_worker = Arc::clone(&last_partial_text);
    let models_worker = Arc::clone(&models);

    std::thread::spawn(move || {
        let mut session = Session::new(
            &models_worker,
            &["fa", "en"],
            Options {
                start_lang: "fa".to_string(),
                low_cpu: false,
                ..Default::default()
            },
        );
        let mut committed_acc = String::new();
        let mut last_partial = String::new();

        let apply_events = |events: Vec<Event>, c_acc: &mut String, lp: &mut String| {
            for e in events {
                match e {
                    Event::Commit(words) => {
                        let chunk = join_words(&words);
                        if !chunk.trim().is_empty() {
                            if !c_acc.is_empty() {
                                c_acc.push(' ');
                            }
                            c_acc.push_str(chunk.trim());
                        }
                        lp.clear();
                    }
                    Event::Replace(words) => {
                        *c_acc = join_words(&words);
                        lp.clear();
                    }
                    Event::Partial { open, tail } => {
                        let o = join_words(&open);
                        let t = join_words(&tail);
                        *lp = format!("{} {}", o, t).trim().to_string();
                    }
                    _ => {}
                }
            }
            if let Ok(mut g) = committed_worker.lock() {
                *g = c_acc.clone();
            }
            if let Ok(mut g) = partial_worker.lock() {
                *g = lp.clone();
            }
        };

        while !stop_worker.load(Ordering::Relaxed) {
            let chunk = {
                if let Ok(mut buf) = pending_worker.lock() {
                    if buf.len() >= 1600 {
                        std::mem::take(&mut *buf)
                    } else {
                        Vec::new()
                    }
                } else {
                    Vec::new()
                }
            };
            if chunk.is_empty() {
                std::thread::sleep(std::time::Duration::from_millis(60));
                continue;
            }
            let events = session.push(&chunk);
            apply_events(events, &mut committed_acc, &mut last_partial);
        }

        // Drain any remaining audio + inject 1.2s zero-padding before finish()
        let mut tail = {
            pending_worker
                .lock()
                .map(|mut b| std::mem::take(&mut *b))
                .unwrap_or_default()
        };
        tail.extend(std::iter::repeat(0.0f32).take(TAIL_ZERO_PAD_SAMPLES));
        let push_events = session.push(&tail);
        apply_events(push_events, &mut committed_acc, &mut last_partial);
        let prev_committed = committed_acc.clone();
        let prev_partial = last_partial.clone();
        let fin_events = session.finish();
        apply_events(fin_events, &mut committed_acc, &mut last_partial);

        // Fallback to last partial if finish() produced no new commit text
        if committed_acc.trim() == prev_committed.trim() && !prev_partial.trim().is_empty() {
            if !committed_acc.is_empty() {
                committed_acc.push(' ');
            }
            committed_acc.push_str(prev_partial.trim());
            if let Ok(mut g) = committed_worker.lock() {
                *g = committed_acc;
            }
            if let Ok(mut g) = partial_worker.lock() {
                g.clear();
            }
        }
    });

    let push_mono = {
        let samples_ref = Arc::clone(&samples_16k);
        let pending_ref = Arc::clone(&pending_asr_pcm);
        let resampler_ref = Arc::clone(&resampler);
        move |mono: &[f32]| {
            let resampled = if let Ok(mut r) = resampler_ref.lock() {
                r.push(mono)
            } else {
                Vec::new()
            };
            if resampled.is_empty() {
                return;
            }
            if let Ok(mut s) = samples_ref.lock() {
                s.extend_from_slice(&resampled);
            }
            if let Ok(mut p) = pending_ref.lock() {
                p.extend_from_slice(&resampled);
            }
        }
    };

    let err_fn = |err| {
        eprintln!("[mab_asr] CPAL stream error: {}", err);
    };

    let stream = match sample_format {
        cpal::SampleFormat::F32 => {
            let cb = push_mono.clone();
            device.build_input_stream(
                &cfg,
                move |data: &[f32], _| {
                    let mut mono = Vec::with_capacity(data.len() / channels.max(1));
                    for frame in data.chunks(channels.max(1)) {
                        let sum: f32 = frame.iter().copied().sum();
                        mono.push(sum / frame.len() as f32);
                    }
                    cb(&mono);
                },
                err_fn,
                None,
            )
        }
        cpal::SampleFormat::I16 => {
            let cb = push_mono.clone();
            device.build_input_stream(
                &cfg,
                move |data: &[i16], _| {
                    let mut mono = Vec::with_capacity(data.len() / channels.max(1));
                    for frame in data.chunks(channels.max(1)) {
                        let sum: f32 = frame.iter().map(|&v| v as f32 / 32768.0).sum();
                        mono.push(sum / frame.len() as f32);
                    }
                    cb(&mono);
                },
                err_fn,
                None,
            )
        }
        cpal::SampleFormat::U16 => {
            let cb = push_mono.clone();
            device.build_input_stream(
                &cfg,
                move |data: &[u16], _| {
                    let mut mono = Vec::with_capacity(data.len() / channels.max(1));
                    for frame in data.chunks(channels.max(1)) {
                        let sum: f32 = frame.iter().map(|&v| (v as f32 - 32768.0) / 32768.0).sum();
                        mono.push(sum / frame.len() as f32);
                    }
                    cb(&mono);
                },
                err_fn,
                None,
            )
        }
        other => return Err(format!("فرمت نمونه میکروفون پشتیبانی نمی‌شود: {:?}", other)),
    }
    .map_err(|e| format!("خطا در باز کردن میکروفون: {}", e))?;

    stream
        .play()
        .map_err(|e| format!("خطا در شروع ضبط میکروفون: {}", e))?;

    let mut guard = live_slot().lock().map_err(|e| e.to_string())?;
    *guard = Some(LiveHandle {
        stop_flag,
        samples_16k,
        committed_text,
        last_partial_text,
        model_name: model_name.clone(),
        _stream_guard: Arc::new(Mutex::new(Some(SendStream(stream)))),
    });

    Ok(model_name)
}

pub fn stop_live_recording(app_data_dir: &Path) -> Result<LiveRecordingResult, String> {
    let handle = {
        let mut guard = live_slot().lock().map_err(|e| e.to_string())?;
        guard
            .take()
            .ok_or_else(|| "ضبط زنده‌ای در حال اجرا نیست.".to_string())?
    };

    // Stop microphone stream first
    if let Ok(mut sg) = handle._stream_guard.lock() {
        sg.take();
    }
    handle.stop_flag.store(true, Ordering::Relaxed);

    // Give ASR worker brief grace window to drain zero-padding + finish()
    std::thread::sleep(std::time::Duration::from_millis(650));

    let samples = handle
        .samples_16k
        .lock()
        .map(|v| v.clone())
        .unwrap_or_default();
    let duration_ms = (samples.len() as u64 * 1000) / TARGET_SAMPLE_RATE as u64;

    let committed = handle
        .committed_text
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();
    let partial = handle
        .last_partial_text
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();

    let combined = if partial.trim().is_empty() {
        committed
    } else if committed.trim().is_empty() {
        partial
    } else {
        format!("{} {}", committed.trim(), partial.trim())
    };
    let normalized = normalize_persian_zwnj(&combined);

    let file_name = format!(
        "voice_{}_{}.wav",
        Local::now().format("%Y%m%d_%H%M%S"),
        &Uuid::new_v4().to_string()[..6]
    );
    let audio_path = audio_archive_dir(app_data_dir).join(file_name);
    write_wav_16k_mono(&audio_path, &samples)?;

    Ok(LiveRecordingResult {
        audio_path: audio_path.to_string_lossy().to_string(),
        transcript: normalized,
        duration_ms,
        model_name: handle.model_name,
    })
}
