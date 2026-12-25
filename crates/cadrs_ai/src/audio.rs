//! Speech as transcription services want it: mono, 16 kHz, 16-bit WAV. Microphones give 44.1 or
//! 48 kHz, often stereo, as floats; [`to_speech_wav`] downmixes, resamples with a windowed-sinc
//! low-pass (so what lies above the new Nyquist rate doesn't fold back as noise) and encodes.

use std::f32::consts::PI;

/// The rate transcription models are trained at.
pub const SPEECH_RATE: u32 = 16_000;

/// Zero crossings of the sinc kernel on each side: the low-pass's sharpness. Sixteen gives a
/// transition band of a few percent of the rate, ample for speech.
const SINC_ZERO_CROSSINGS: f32 = 16.0;

/// Interleaved frames to mono: the mean of the channels.
pub fn downmix(samples: &[f32], channels: u16) -> Vec<f32> {
    let c = channels.max(1) as usize;
    samples
        .chunks_exact(c)
        .map(|f| f.iter().sum::<f32>() / c as f32)
        .collect()
}

/// A Blackman window over `-1..=1`.
fn blackman(x: f32) -> f32 {
    if x.abs() >= 1.0 {
        return 0.0;
    }
    // The window's three-term cosine form, centred: w(x) = 0.42 + 0.5 cos(πx) + 0.08 cos(2πx).
    0.42 + 0.5 * (PI * x).cos() + 0.08 * (2.0 * PI * x).cos()
}

fn sinc(x: f32) -> f32 {
    if x.abs() < f32::EPSILON {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

/// Resamples mono `input` from `from` Hz to `to` Hz. Going down, the kernel's cutoff is the new
/// Nyquist rate; going up, the old one.
pub fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() {
        return input.to_vec();
    }
    let ratio = to as f64 / from as f64;
    // The cutoff as a fraction of the input's Nyquist rate.
    let fc = ratio.min(1.0) as f32;
    let half = SINC_ZERO_CROSSINGS / fc;
    let out_len = (input.len() as f64 * ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_len);
    for n in 0..out_len {
        let t = (n as f64 / ratio) as f32;
        let lo = (t - half).ceil().max(0.0) as usize;
        let hi = ((t + half).floor() as usize).min(input.len() - 1);
        let mut acc = 0.0;
        for (k, x) in input.iter().enumerate().take(hi + 1).skip(lo) {
            let d = t - k as f32;
            acc += x * fc * sinc(fc * d) * blackman(d / half);
        }
        out.push(acc);
    }
    out
}

/// Mono floats as a 16-bit PCM WAV file.
pub fn wav(samples: &[f32], rate: u32) -> Vec<u8> {
    const BITS: u16 = 16;
    const CHANNELS: u16 = 1;
    let block = CHANNELS * BITS / 8;
    let data_len = (samples.len() * block as usize) as u32;
    let mut w = Vec::with_capacity(44 + data_len as usize);
    w.extend_from_slice(b"RIFF");
    // The RIFF chunk's size: what follows these eight bytes (the 36-byte header rest + data).
    w.extend_from_slice(&(36 + data_len).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size (PCM)
    w.extend_from_slice(&1u16.to_le_bytes()); // PCM
    w.extend_from_slice(&CHANNELS.to_le_bytes());
    w.extend_from_slice(&rate.to_le_bytes());
    w.extend_from_slice(&(rate * block as u32).to_le_bytes());
    w.extend_from_slice(&block.to_le_bytes());
    w.extend_from_slice(&BITS.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
        w.extend_from_slice(&v.to_le_bytes());
    }
    w
}

/// A recording, as captured, made ready to send.
pub fn to_speech_wav(samples: &[f32], channels: u16, rate: u32) -> Vec<u8> {
    wav(
        &resample(&downmix(samples, channels), rate, SPEECH_RATE),
        SPEECH_RATE,
    )
}

/// The recording's loudness: the root mean square of its samples, 0 to 1 (for the mic button's
/// meter).
pub fn level(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(freq: f32, rate: u32, secs: f32) -> Vec<f32> {
        (0..(rate as f32 * secs) as usize)
            .map(|i| (2.0 * PI * freq * i as f32 / rate as f32).sin())
            .collect()
    }

    /// The amplitude of `freq` in `x`: the magnitude of its Fourier coefficient, doubled.
    fn amplitude(x: &[f32], freq: f32, rate: u32) -> f32 {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, v) in x.iter().enumerate() {
            let a = 2.0 * std::f64::consts::PI * freq as f64 * i as f64 / rate as f64;
            re += *v as f64 * a.cos();
            im += *v as f64 * a.sin();
        }
        (2.0 * (re * re + im * im).sqrt() / x.len() as f64) as f32
    }

    #[test]
    fn a_tone_below_the_new_nyquist_rate_keeps_its_frequency_and_amplitude() {
        let x = tone(440.0, 48_000, 1.0);
        let y = resample(&x, 48_000, SPEECH_RATE);
        assert_eq!(y.len(), 16_000);
        // Away from the ends, where the kernel runs off the signal.
        let mid = &y[1000..15_000];
        assert!((amplitude(mid, 440.0, SPEECH_RATE) - 1.0).abs() < 0.01);
    }

    #[test]
    fn a_tone_above_the_new_nyquist_rate_is_filtered_not_folded() {
        // 12 kHz at 48 kHz would fold to 4 kHz at 16 kHz.
        let x = tone(12_000.0, 48_000, 1.0);
        let y = resample(&x, 48_000, SPEECH_RATE);
        let mid = &y[1000..15_000];
        assert!(amplitude(mid, 4_000.0, SPEECH_RATE) < 0.01);
    }

    #[test]
    fn stereo_downmixes_to_the_mean() {
        assert_eq!(downmix(&[1.0, 0.0, 0.5, 0.5], 2), vec![0.5, 0.5]);
    }

    #[test]
    fn wav_has_a_valid_header() {
        let w = wav(&[0.0, 1.0, -1.0], 16_000);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(
            u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize,
            w.len() - 8
        );
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()), 6);
        assert_eq!(i16::from_le_bytes(w[46..48].try_into().unwrap()), i16::MAX);
        assert_eq!(i16::from_le_bytes(w[48..50].try_into().unwrap()), -i16::MAX);
    }

    #[test]
    fn the_level_of_a_full_sine_is_one_over_root_two() {
        let x = tone(100.0, 8_000, 1.0);
        assert!((level(&x) - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3);
    }
}
