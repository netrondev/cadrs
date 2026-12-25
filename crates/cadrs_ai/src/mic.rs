//! The microphone (the `mic` feature). On Linux through the PulseAudio protocol in pure Rust
//! (PipeWire serves it too), which also resamples to 16 kHz mono for us and needs no ALSA headers;
//! on Windows and macOS through cpal (WASAPI, Core Audio).
//!
//! A [`Recorder`] opens the default input device on a thread of its own (a cpal stream may not
//! leave the thread that made it), collects samples until [`Recorder::finish`], and keeps the
//! last block's loudness for the mic button's meter. A recording stops growing at
//! [`MAX_RECORDING_SECS`].

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};

#[cfg(not(target_os = "linux"))]
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// How long opening the microphone may take before it counts as unavailable (a hung sound
/// server would otherwise block the caller).
const OPEN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// The longest recording kept: what a spoken request needs with room to spare; longer
/// recordings are cut there, so a mic left on can't fill memory.
pub const MAX_RECORDING_SECS: u32 = 120;

/// What the device gives.
struct Shared {
    samples: Mutex<Vec<f32>>,
    /// The last block's loudness, as `f32` bits.
    level: AtomicU32,
    full: AtomicBool,
}

/// A recording in progress.
pub struct Recorder {
    shared: Arc<Shared>,
    stop: mpsc::Sender<()>,
    thread: Option<std::thread::JoinHandle<()>>,
    channels: u16,
    rate: u32,
}

/// A finished recording.
pub struct Recording {
    pub samples: Vec<f32>,
    pub channels: u16,
    pub rate: u32,
}

impl Recording {
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / (self.channels.max(1) as f32 * self.rate.max(1) as f32)
    }

    /// As a 16 kHz mono WAV for a transcription service.
    pub fn speech_wav(&self) -> Vec<u8> {
        crate::audio::to_speech_wav(&self.samples, self.channels, self.rate)
    }
}

fn push<T: Copy>(shared: &Shared, data: &[T], cap: usize, to_f32: impl Fn(T) -> f32) {
    let block: Vec<f32> = data.iter().map(|s| to_f32(*s)).collect();
    shared
        .level
        .store(crate::audio::level(&block).to_bits(), Ordering::Relaxed);
    let Ok(mut s) = shared.samples.lock() else {
        return;
    };
    let room = cap.saturating_sub(s.len());
    if room < block.len() {
        shared.full.store(true, Ordering::Relaxed);
    }
    s.extend_from_slice(&block[..room.min(block.len())]);
}

impl Recorder {
    /// Starts recording from the default input device.
    pub fn start() -> Result<Recorder, String> {
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(u16, u32), String>>();
        let (stop, stop_rx) = mpsc::channel::<()>();
        let shared = Arc::new(Shared {
            samples: Mutex::new(Vec::new()),
            level: AtomicU32::new(0),
            full: AtomicBool::new(false),
        });
        let s = shared.clone();
        let thread = std::thread::Builder::new()
            .name("cadrs-mic".into())
            .spawn(move || backend::record(s, ready_tx, stop_rx))
            .map_err(|e| e.to_string())?;
        let (channels, rate) = ready_rx
            .recv_timeout(OPEN_TIMEOUT)
            .map_err(|_| "the microphone did not open".to_string())??;
        Ok(Recorder {
            shared,
            stop,
            thread: Some(thread),
            channels,
            rate,
        })
    }

    /// The loudness of the last block, 0 to 1.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.shared.level.load(Ordering::Relaxed))
    }

    /// Whether it reached [`MAX_RECORDING_SECS`].
    pub fn is_full(&self) -> bool {
        self.shared.full.load(Ordering::Relaxed)
    }

    /// Stops and gives what was recorded.
    pub fn finish(mut self) -> Recording {
        let _ = self.stop.send(());
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        let samples = self
            .shared
            .samples
            .lock()
            .map(|mut s| std::mem::take(&mut *s))
            .unwrap_or_default();
        Recording {
            samples,
            channels: self.channels,
            rate: self.rate,
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.stop.send(());
    }
}

#[cfg(target_os = "linux")]
mod backend {
    use super::*;
    use pulseaudio::protocol::stream::BufferAttr;
    use pulseaudio::protocol::{
        ChannelMap, ChannelPosition, RecordStreamParams, SampleFormat, SampleSpec,
    };

    /// How often the server hands over what it recorded: often enough for the meter to move
    /// smoothly (its default is about two seconds).
    const FRAGMENT_SECS: f32 = 0.02;

    /// Records from the default source as 16 kHz mono floats (the server converts), until
    /// `stop` says so.
    pub(super) fn record(
        shared: Arc<Shared>,
        ready: mpsc::Sender<Result<(u16, u32), String>>,
        stop: mpsc::Receiver<()>,
    ) {
        let rate = crate::audio::SPEECH_RATE;
        let cap = (MAX_RECORDING_SECS * rate) as usize;
        let opened = (|| -> Result<_, String> {
            let client = pulseaudio::Client::from_env(c"cadrs").map_err(|e| e.to_string())?;
            let params = RecordStreamParams {
                sample_spec: SampleSpec {
                    format: SampleFormat::Float32Le,
                    channels: 1,
                    sample_rate: rate,
                },
                channel_map: ChannelMap::new([ChannelPosition::Mono]),
                buffer_attr: BufferAttr {
                    fragment_size: (rate as f32 * FRAGMENT_SECS) as u32
                        * std::mem::size_of::<f32>() as u32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let s = shared.clone();
            let stream = futures::executor::block_on(client.create_record_stream(
                params,
                move |buf: &[u8]| {
                    let floats: Vec<f32> = buf
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|b| f32::from_le_bytes(*b))
                        .collect();
                    push(&s, &floats, cap, |x| x);
                },
            ))
            .map_err(|e| e.to_string())?;
            Ok((client, stream))
        })();
        match opened {
            Ok((_client, stream)) => {
                let _ = ready.send(Ok((1, rate)));
                let _ = stop.recv();
                let _ = futures::executor::block_on(stream.delete());
            }
            Err(e) => {
                let _ = ready.send(Err(e));
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod backend {
    use super::*;

    /// Records from the default input device in its own format until `stop` says so.
    pub(super) fn record(
        s: Arc<Shared>,
        ready_tx: mpsc::Sender<Result<(u16, u32), String>>,
        stop_rx: mpsc::Receiver<()>,
    ) {
        let built = (|| -> Result<(cpal::Stream, u16, u32), String> {
            let host = cpal::default_host();
            let device = host
                .default_input_device()
                .ok_or("no microphone was found")?;
            let supported = device.default_input_config().map_err(|e| e.to_string())?;
            let channels = supported.channels();
            let rate = supported.sample_rate();
            let cap = (MAX_RECORDING_SECS * rate) as usize * channels as usize;
            let config = supported.config();
            let err = |e| eprintln!("cadrs mic: {e}");
            let s2 = s.clone();
            let stream = match supported.sample_format() {
                cpal::SampleFormat::F32 => device.build_input_stream(
                    config,
                    move |d: &[f32], _: &_| push(&s2, d, cap, |x| x),
                    err,
                    None,
                ),
                cpal::SampleFormat::I16 => device.build_input_stream(
                    config,
                    move |d: &[i16], _: &_| push(&s2, d, cap, |x| x as f32 / i16::MAX as f32),
                    err,
                    None,
                ),
                cpal::SampleFormat::I32 => device.build_input_stream(
                    config,
                    move |d: &[i32], _: &_| push(&s2, d, cap, |x| x as f32 / i32::MAX as f32),
                    err,
                    None,
                ),
                cpal::SampleFormat::U16 => device.build_input_stream(
                    config,
                    move |d: &[u16], _: &_| {
                        // Unsigned samples centre on half their range.
                        let mid = (u16::MAX / 2) as f32;
                        push(&s2, d, cap, move |x| (x as f32 - mid) / mid)
                    },
                    err,
                    None,
                ),
                f => return Err(format!("the microphone's sample format {f:?} isn't read")),
            }
            .map_err(|e| e.to_string())?;
            stream.play().map_err(|e| e.to_string())?;
            Ok((stream, channels, rate))
        })();
        match built {
            Ok((stream, channels, rate)) => {
                let _ = ready_tx.send(Ok((channels, rate)));
                let _ = stop_rx.recv();
                drop(stream);
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a microphone and a sound server: `cargo test -p cadrs_ai -F mic -- --ignored`.
    #[test]
    #[ignore]
    fn records_from_the_default_microphone() {
        let r = Recorder::start().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(500));
        let rec = r.finish();
        assert!(rec.seconds() > 0.2, "{} s", rec.seconds());
        assert!(rec.speech_wav().len() > 44);
    }
}
