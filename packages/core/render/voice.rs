//! Turns any audio file Discord users are likely to have (MP3, M4A/AAC, ALAC,
//! WAV, AIFF, CAF, FLAC, Ogg Vorbis or Opus, WebM/MKV audio) into a Discord
//! voice message: mono Ogg Opus at 48 kHz, with its length and the waveform
//! Discord draws, sized to fit one upload.

use std::io::Cursor;

use opus_pure::{Application, MAX_PACKET_BYTES, OggOpusWriter, OpusEncoder, OpusHead};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::common::Tier;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia_opus::OpusDecoder;

/// Opus's own rate, and the one Discord's voice messages use.
pub const RATE: u32 = 48_000;
/// Largest input file read.
pub const MAX_INPUT_BYTES: usize = 64 << 20;
/// Longest voice message made, in seconds.
pub const MAX_SECONDS: f64 = 20.0 * 60.0;
/// The finished file has to fit one plugin upload (1 MiB), with room to spare.
pub const MAX_OUTPUT_BYTES: usize = 1_000_000;
/// Discord draws at most 256 waveform bars.
pub const MAX_WAVEFORM: usize = 256;

const FRAME: usize = (RATE / 50) as usize; // 20 ms
const BEST_BITRATE: i32 = 48_000;
const LOWEST_BITRATE: i32 = 8_000;
/// Ogg pages and headers cost a few percent on top of the Opus packets.
const CONTAINER_SHARE: f64 = 0.9;
const WAVEFORM_BARS_PER_SECOND: f64 = 10.0;

pub struct VoiceMessage {
    pub ogg: Vec<u8>,
    pub duration: f64,
    /// One byte per bar, 0 (silent) to 255 (loudest), as Discord expects.
    pub waveform: Vec<u8>,
}

fn codecs() -> CodecRegistry {
    let mut registry = CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut registry);
    registry.register_audio_decoder_at_tier::<OpusDecoder>(Tier::Fallback);
    registry
}

/// Decodes the first audio track to mono samples at the file's own rate.
fn decode_mono(input: &[u8], extension: Option<&str>) -> Result<(Vec<f32>, u32), String> {
    let source = MediaSourceStream::new(Box::new(Cursor::new(input.to_vec())), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = extension {
        hint.with_extension(extension);
    }
    let mut format = symphonia::default::get_probe()
        .probe(&hint, source, FormatOptions::default(), MetadataOptions::default())
        .map_err(|_| "this isn't an audio file astral can read".to_owned())?;
    let track = format.default_track(TrackType::Audio).ok_or("the file has no audio")?;
    let track_id = track.id;
    let parameters = track
        .codec_params
        .as_ref()
        .and_then(|parameters| parameters.audio())
        .ok_or("the file has no audio")?
        .clone();
    let mut decoder = codecs()
        .make_audio_decoder(&parameters, &AudioDecoderOptions::default())
        .map_err(|_| "the file's audio codec isn't supported".to_owned())?;

    let mut mono = Vec::new();
    let mut interleaved: Vec<f32> = Vec::new();
    let mut rate = 0u32;
    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) | Err(Error::IoError(_)) => break,
            Err(_) => return Err("the file is damaged".into()),
        };
        if packet.track_id != track_id {
            continue;
        }
        let buffer = match decoder.decode(&packet) {
            Ok(buffer) => buffer,
            Err(Error::DecodeError(_)) => continue,
            Err(_) => return Err("the file's audio couldn't be decoded".into()),
        };
        let spec = buffer.spec();
        let channels = spec.channels().count().max(1);
        rate = spec.rate();
        interleaved.resize(buffer.samples_interleaved(), 0.0);
        buffer.copy_to_slice_interleaved(&mut interleaved);
        let scale = 1.0 / channels as f32;
        mono.extend(interleaved.chunks_exact(channels).map(|frame| frame.iter().sum::<f32>() * scale));
        if rate > 0 && mono.len() as f64 / f64::from(rate) > MAX_SECONDS {
            return Err(format!("the audio is longer than {} minutes", MAX_SECONDS / 60.0));
        }
    }
    if mono.is_empty() || rate == 0 {
        return Err("the file has no audio".into());
    }
    Ok((mono, rate))
}

/// Resamples to 48 kHz. Linear interpolation, after an averaging filter when
/// the source rate is higher, which is plenty for a voice message.
fn resample(samples: Vec<f32>, from: u32) -> Vec<f32> {
    if from == RATE {
        return samples;
    }
    let step = f64::from(from) / f64::from(RATE);
    let filtered = if step > 1.0 {
        let width = step.ceil() as usize;
        let mut sum = 0.0f32;
        let mut out = Vec::with_capacity(samples.len());
        for (index, sample) in samples.iter().enumerate() {
            sum += sample;
            if index >= width {
                sum -= samples[index - width];
            }
            out.push(sum / (index + 1).min(width) as f32);
        }
        out
    } else {
        samples
    };
    let length = (filtered.len() as f64 / step).floor() as usize;
    (0..length)
        .map(|index| {
            let position = index as f64 * step;
            let base = position.floor() as usize;
            let fraction = (position - base as f64) as f32;
            let left = filtered[base.min(filtered.len() - 1)];
            let right = filtered[(base + 1).min(filtered.len() - 1)];
            left + (right - left) * fraction
        })
        .collect()
}

/// Discord's waveform: up to 256 bars, ten a second, each the RMS of its
/// slice scaled so the loudest bar is 255.
fn waveform(samples: &[f32]) -> Vec<u8> {
    let seconds = samples.len() as f64 / f64::from(RATE);
    let bars = ((seconds * WAVEFORM_BARS_PER_SECOND).ceil() as usize).clamp(1, MAX_WAVEFORM);
    let slice = samples.len().div_ceil(bars).max(1);
    let levels: Vec<f32> = samples
        .chunks(slice)
        .map(|chunk| (chunk.iter().map(|sample| sample * sample).sum::<f32>() / chunk.len() as f32).sqrt())
        .collect();
    let loudest = levels.iter().copied().fold(0.0f32, f32::max);
    levels
        .iter()
        .map(|level| {
            if loudest > 0.0 {
                (level / loudest * 255.0).round() as u8
            } else {
                0
            }
        })
        .collect()
}

fn encode(samples: &[f32], bitrate: i32) -> Result<Vec<u8>, String> {
    let failed = |_| "encoding the voice message failed".to_owned();
    let mut encoder = OpusEncoder::new(RATE as i32, 1, Application::Audio).map_err(failed)?;
    encoder.bitrate_bps = bitrate;
    let head = OpusHead::for_encoder(&encoder, RATE);
    // Encode whole 20 ms frames, padding with silence to flush the encoder's
    // delay, and end the stream exactly where the audio ends (RFC 7845 §4.4).
    let frames = (samples.len() + usize::from(head.pre_skip)).div_ceil(FRAME);
    let final_granule = u64::from(head.pre_skip) + samples.len() as u64;
    let mut writer = OggOpusWriter::new(Vec::new(), head).map_err(failed)?;
    let mut packet = vec![0u8; MAX_PACKET_BYTES];
    let mut block = vec![0.0f32; FRAME];
    for index in 0..frames {
        let start = (index * FRAME).min(samples.len());
        let end = (start + FRAME).min(samples.len());
        block[..end - start].copy_from_slice(&samples[start..end]);
        block[end - start..].fill(0.0);
        let length = encoder.encode(&block, FRAME, &mut packet).map_err(failed)?;
        if index + 1 == frames {
            let remaining = final_granule.saturating_sub(writer.granule().max(0) as u64);
            writer
                .write_packet_with_duration(&packet[..length], u32::try_from(remaining).unwrap_or(0))
                .map_err(failed)?;
        } else {
            writer.write_packet(&packet[..length]).map_err(failed)?;
        }
    }
    writer.finish().map_err(failed)
}

/// Converts `input` (any supported audio file) into a voice message.
pub fn to_voice_message(input: &[u8], extension: Option<&str>) -> Result<VoiceMessage, String> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(format!("the file is larger than {} MB", MAX_INPUT_BYTES >> 20));
    }
    let (samples, rate) = decode_mono(input, extension)?;
    let samples = resample(samples, rate);
    let duration = samples.len() as f64 / f64::from(RATE);
    // The best quality that still fits one upload.
    let affordable = (MAX_OUTPUT_BYTES as f64 * 8.0 * CONTAINER_SHARE / duration.max(0.1)) as i32;
    let mut bitrate = affordable.min(BEST_BITRATE);
    if bitrate < LOWEST_BITRATE {
        return Err("the audio is too long for one voice message".into());
    }
    loop {
        let ogg = encode(&samples, bitrate)?;
        if ogg.len() <= MAX_OUTPUT_BYTES {
            return Ok(VoiceMessage {
                ogg,
                duration,
                waveform: waveform(&samples),
            });
        }
        bitrate = bitrate * 3 / 4;
        if bitrate < LOWEST_BITRATE {
            return Err("the audio is too long for one voice message".into());
        }
    }
}
