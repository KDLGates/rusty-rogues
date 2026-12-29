//! Prepares downloaded sound files for playback, so files work exactly as an AI
//! audio tool downloads them. Decodes MP3, WAV (any sample rate or bit depth) and
//! Ogg Vorbis, then:
//!
//! - mixes anything beyond stereo down to mono;
//! - resamples to 44.1 kHz with cubic interpolation (the engine's own
//!   resampler is a crude nearest-neighbour one);
//! - effects: trims silence from both ends, so they play the instant they're
//!   triggered;
//! - loops: trims encoder padding and crossfades the end into the start, so the
//!   seam doesn't click;
//! - levels average loudness (RMS) to a common target without letting peaks
//!   clip, so `sounds.rs` mix levels mean the same for every file. Leveling
//!   peaks instead would leave dense sounds far louder than sparse ones.
//!
//! The result is a 16-bit PCM WAV in memory, the only thing macroquad's audio
//! backend is ever given. Decoding errors come back as `Err`; the backend's own
//! decoder would panic on unsupported files.

use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;

/// The sample rate the audio backend mixes at.
pub const RATE: u32 = 44_100;
/// Loudest a peak may get when leveling (about -1 dBFS).
const PEAK: f32 = 0.9;
/// Target average loudness (RMS, in dBFS) for effects and for ambience loops. Set
/// low enough that most files reach it before the peak cap; spiky sounds such
/// as clicks and footsteps still stop short at the cap.
const EFFECT_LOUDNESS: f32 = -22.0;
const LOOP_LOUDNESS: f32 = -25.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Usage {
    /// A one-shot effect.
    Effect,
    /// A seamlessly looping background track.
    Loop,
}

/// Interleaved samples in -1..=1.
#[derive(Debug)]
struct Pcm {
    rate: u32,
    channels: usize,
    samples: Vec<f32>,
}

impl Pcm {
    fn frames(&self) -> usize {
        self.samples.len() / self.channels
    }

    fn frame(&self, i: usize) -> &[f32] {
        &self.samples[i * self.channels..(i + 1) * self.channels]
    }
}

/// Decodes `bytes` (a file with extension `ext`) and returns playback-ready WAV data.
pub fn prepare(bytes: &[u8], ext: &str, usage: Usage) -> Result<Vec<u8>, String> {
    let pcm = resample(downmix(decode(bytes, ext)?), RATE);
    let mut pcm = match usage {
        Usage::Effect => trim(pcm, 0.003, 0.0005),
        Usage::Loop => crossfade_seam(trim(pcm, 1e-4, 1e-4)),
    };
    if pcm.frames() == 0 {
        return Err("the file is silent".into());
    }
    level(&mut pcm, if usage == Usage::Loop { LOOP_LOUDNESS } else { EFFECT_LOUDNESS });
    Ok(encode_wav(&pcm))
}

/// Decodes a piece of music as it is, at the backend's rate: its silences and loudness are part of it.
pub fn music(bytes: &[u8], ext: &str) -> Result<Vec<u8>, String> {
    Ok(encode_wav(&resample(downmix(decode(bytes, ext)?), RATE)))
}

fn decode(bytes: &[u8], ext: &str) -> Result<Pcm, String> {
    let err = |e: Error| e.to_string();
    let source = MediaSourceStream::new(Box::new(std::io::Cursor::new(bytes)), MediaSourceStreamOptions::default());
    let mut hint = Hint::new();
    hint.with_extension(ext);
    let mut format = symphonia::default::get_probe()
        .probe(&hint, source, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| format!("not a WAV, MP3 or Ogg Vorbis file ({e})"))?;
    let track = format.default_track(TrackType::Audio).ok_or("no audio track")?;
    let track_id = track.id;
    let Some(CodecParameters::Audio(params)) = track.codec_params.clone() else {
        return Err("no audio track".into());
    };
    // Gapless decoding (the default) drops MP3 encoder delay and padding where
    // the file records them.
    let mut decoder =
        symphonia::default::get_codecs().make_audio_decoder(&params, &AudioDecoderOptions::default()).map_err(err)?;

    let mut pcm = Pcm { rate: 0, channels: 0, samples: Vec::new() };
    let mut chunk: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(err(e)),
        };
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buffer) => {
                let spec = buffer.spec();
                pcm.rate = spec.rate();
                pcm.channels = spec.channels().count();
                chunk.clear();
                buffer.copy_to_vec_interleaved(&mut chunk);
                pcm.samples.extend_from_slice(&chunk);
            }
            Err(Error::DecodeError(_)) => continue, // Skip a damaged frame.
            Err(e) => return Err(err(e)),
        }
    }
    if pcm.channels == 0 || pcm.rate == 0 || pcm.samples.is_empty() {
        return Err("no audio could be decoded".into());
    }
    Ok(pcm)
}

/// Mono and stereo pass through; anything wider is averaged down to mono.
fn downmix(pcm: Pcm) -> Pcm {
    if pcm.channels <= 2 {
        return pcm;
    }
    let samples = (0..pcm.frames()).map(|i| pcm.frame(i).iter().sum::<f32>() / pcm.channels as f32).collect();
    Pcm { rate: pcm.rate, channels: 1, samples }
}

/// Catmull-Rom cubic interpolation to `rate`.
fn resample(pcm: Pcm, rate: u32) -> Pcm {
    if pcm.rate == rate {
        return pcm;
    }
    let (frames, channels) = (pcm.frames() as isize, pcm.channels);
    let step = pcm.rate as f64 / rate as f64;
    let out_frames = (frames as f64 / step).floor() as usize;
    let at = |f: isize, c: usize| pcm.samples[f.clamp(0, frames - 1) as usize * channels + c];
    let mut samples = Vec::with_capacity(out_frames * channels);
    for i in 0..out_frames {
        let pos = i as f64 * step;
        let f = pos.floor() as isize;
        let t = (pos - f as f64) as f32;
        for c in 0..channels {
            let (p0, p1, p2, p3) = (at(f - 1, c), at(f, c), at(f + 1, c), at(f + 2, c));
            samples.push(
                p1 + 0.5 * t * (p2 - p0 + t * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + t * (3.0 * (p1 - p2) + p3 - p0))),
            );
        }
    }
    Pcm { rate, channels, samples }
}

/// Drops frames quieter than `start_level` at the start and `end_level` at
/// the end, keeping a few milliseconds either side so attacks and tails stay natural.
fn trim(pcm: Pcm, start_level: f32, end_level: f32) -> Pcm {
    let loud = |i: usize, level: f32| pcm.frame(i).iter().any(|s| s.abs() > level);
    let frames = pcm.frames();
    let Some(first) = (0..frames).find(|&i| loud(i, start_level)) else {
        return Pcm { samples: Vec::new(), ..pcm };
    };
    let last = (0..frames).rev().find(|&i| loud(i, end_level)).unwrap_or(first);
    let margin = pcm.rate as usize / 500; // 2 ms
    let (start, end) = (first.saturating_sub(margin), (last + 1 + margin).min(frames));
    let samples = pcm.samples[start * pcm.channels..end * pcm.channels].to_vec();
    Pcm { samples, ..pcm }
}

/// Blends the last 50 ms into the first 50 ms with an equal-power crossfade and
/// drops the tail. The loop then wraps from the sample before the old tail to
/// the old tail's first sample, so the seam is continuous whether or not the
/// file was already seamless.
fn crossfade_seam(mut pcm: Pcm) -> Pcm {
    let frames = pcm.frames();
    let n = (pcm.rate as usize / 20).min(frames / 4);
    if n == 0 {
        return pcm;
    }
    let ch = pcm.channels;
    let tail_start = frames - n;
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32 * std::f32::consts::FRAC_PI_2;
        let (fade_in, fade_out) = (t.sin(), t.cos());
        for c in 0..ch {
            let tail = pcm.samples[(tail_start + i) * ch + c];
            let head = &mut pcm.samples[i * ch + c];
            *head = *head * fade_in + tail * fade_out;
        }
    }
    pcm.samples.truncate(tail_start * ch);
    pcm
}

/// Scales to `target_db` average loudness, or less if a peak would pass `PEAK`.
fn level(pcm: &mut Pcm, target_db: f32) {
    let peak = pcm.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let rms = (pcm.samples.iter().map(|s| s * s).sum::<f32>() / pcm.samples.len() as f32).sqrt();
    if peak > 1e-6 && rms > 1e-6 {
        let gain = (10f32.powf(target_db / 20.0) / rms).min(PEAK / peak);
        pcm.samples.iter_mut().for_each(|s| *s *= gain);
    }
}

fn encode_wav(pcm: &Pcm) -> Vec<u8> {
    let channels = pcm.channels as u16;
    let data_len = pcm.samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend(b"RIFF");
    out.extend((36 + data_len).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes()); // Integer PCM.
    out.extend(channels.to_le_bytes());
    out.extend(pcm.rate.to_le_bytes());
    out.extend((pcm.rate * channels as u32 * 2).to_le_bytes());
    out.extend((channels * 2).to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data_len.to_le_bytes());
    for s in &pcm.samples {
        out.extend(((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PCM WAV file: integer samples of `bits` (16 or 24), or 32-bit float.
    fn wav(rate: u32, channels: u16, bits: u16, float: bool, samples: &[f32]) -> Vec<u8> {
        let bytes_per = bits as u32 / 8;
        let data_len = samples.len() as u32 * bytes_per;
        let mut b = b"RIFF".to_vec();
        b.extend((36 + data_len).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend((if float { 3u16 } else { 1u16 }).to_le_bytes());
        b.extend(channels.to_le_bytes());
        b.extend(rate.to_le_bytes());
        b.extend((rate * channels as u32 * bytes_per).to_le_bytes());
        b.extend((channels * bits / 8).to_le_bytes());
        b.extend(bits.to_le_bytes());
        b.extend(b"data");
        b.extend(data_len.to_le_bytes());
        for &s in samples {
            match (float, bits) {
                (true, _) => b.extend(s.to_le_bytes()),
                (false, 24) => b.extend(&((s * 8_388_607.0) as i32).to_le_bytes()[..3]),
                _ => b.extend(((s * 32_767.0) as i16).to_le_bytes()),
            }
        }
        b
    }

    fn sine(rate: u32, freq: f32, seconds: f32) -> Vec<f32> {
        let n = (rate as f32 * seconds) as usize;
        (0..n).map(|i| 0.5 * (std::f32::consts::TAU * freq * i as f32 / rate as f32).sin()).collect()
    }

    /// (rate, channels, samples) from a prepared WAV.
    fn read(prepared: &[u8]) -> (u32, u16, Vec<f32>) {
        let channels = u16::from_le_bytes([prepared[22], prepared[23]]);
        let rate = u32::from_le_bytes(prepared[24..28].try_into().unwrap());
        let samples =
            prepared[44..].as_chunks::<2>().0.iter().map(|&b| i16::from_le_bytes(b) as f32 / 32767.0).collect();
        (rate, channels, samples)
    }

    fn zero_crossings(samples: &[f32]) -> usize {
        samples.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count()
    }

    #[test]
    fn a_48khz_effect_is_resampled_trimmed_and_leveled() {
        let mut samples = vec![0.0; 9_600]; // 0.2 s of leading silence.
        samples.extend(sine(48_000, 1_000.0, 0.5));
        let (rate, channels, out) = read(&prepare(&wav(48_000, 1, 16, false, &samples), "wav", Usage::Effect).unwrap());
        assert_eq!((rate, channels), (RATE, 1));
        // The silence is gone and the tone kept its pitch: ~2000 crossings a second.
        let seconds = out.len() as f32 / RATE as f32;
        assert!((0.49..0.52).contains(&seconds), "{seconds} s");
        let per_second = zero_crossings(&out) as f32 / seconds;
        assert!((1_960.0..2_040.0).contains(&per_second), "{per_second} crossings/s");
        // Leveled to the effect loudness target.
        let rms = (out.iter().map(|s| s * s).sum::<f32>() / out.len() as f32).sqrt();
        let db = 20.0 * rms.log10();
        assert!((EFFECT_LOUDNESS - 0.5..EFFECT_LOUDNESS + 0.5).contains(&db), "{db} dBFS");
    }

    #[test]
    fn leveling_never_lets_peaks_clip() {
        // A lone click: reaching the loudness target would need a huge gain.
        let mut samples = vec![0.0; 4_410];
        samples[100] = 0.5;
        samples[101] = -0.5;
        let (_, _, out) = read(&prepare(&wav(44_100, 1, 16, false, &samples), "wav", Usage::Effect).unwrap());
        let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak <= PEAK + 0.001, "peak {peak}");
    }

    #[test]
    fn other_bit_depths_and_layouts_decode() {
        let tone = sine(22_050, 440.0, 0.25);
        let stereo: Vec<f32> = tone.iter().flat_map(|&s| [s, -s]).collect();
        let (rate, channels, out) = read(&prepare(&wav(22_050, 2, 24, false, &stereo), "wav", Usage::Effect).unwrap());
        assert_eq!((rate, channels), (RATE, 2));
        assert!(out.len() / 2 > 10_000, "upsampled to about twice the frames");

        let surround: Vec<f32> = tone.iter().flat_map(|&s| [s; 6]).collect();
        let (_, channels, _) = read(&prepare(&wav(44_100, 6, 32, true, &surround), "wav", Usage::Effect).unwrap());
        assert_eq!(channels, 1, "5.1 is mixed down");
    }

    #[test]
    fn loops_are_crossfaded_so_the_seam_is_smooth() {
        // 2.37 s of a tone: the end doesn't line up with the start.
        let (_, _, out) =
            read(&prepare(&wav(48_000, 1, 16, false, &sine(48_000, 220.0, 2.37)), "wav", Usage::Loop).unwrap());
        let biggest_step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        let seam = (out[0] - out[out.len() - 1]).abs();
        assert!(seam <= biggest_step * 1.5, "seam jump {seam} vs largest step {biggest_step}");
    }

    #[test]
    fn bad_files_are_errors_not_panics() {
        assert!(prepare(b"", "wav", Usage::Effect).is_err());
        assert!(prepare(b"ID3\x04\0 not really an mp3", "mp3", Usage::Effect).is_err());
        assert!(prepare(&wav(44_100, 1, 16, false, &[0.0; 1000]), "wav", Usage::Effect).is_err(), "silence");
    }
}
