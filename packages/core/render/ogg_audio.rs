//! Converts Ogg audio that iOS can't play (Vorbis, FLAC and, as a fallback,
//! Opus) into a 16-bit PCM WAV file that AVAudioPlayer plays natively.

use std::io::Cursor;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::common::Tier;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia_opus::OpusDecoder;

/// What an Ogg file carries, read from its first page's codec header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OggCodec {
    Opus,
    Vorbis,
    Flac,
    Speex,
    Other,
}

/// Refuses inputs above this, so a huge file can't stall or exhaust memory.
pub const MAX_INPUT_BYTES: usize = 64 << 20;
/// About an hour of 48 kHz stereo; longer output would not fit comfortably.
const MAX_OUTPUT_SAMPLES: usize = 48_000 * 2 * 60 * 60;

const OGG_MAGIC: &[u8] = b"OggS";
const HEADER_SCAN: usize = 1024;

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle)
}

/// The codec of an Ogg file, or `None` when `head` isn't Ogg at all.
pub fn ogg_codec(head: &[u8]) -> Option<OggCodec> {
    if !head.starts_with(OGG_MAGIC) {
        return None;
    }
    let scan = &head[..head.len().min(HEADER_SCAN)];
    Some(if contains(scan, b"OpusHead") {
        OggCodec::Opus
    } else if contains(scan, b"\x01vorbis") {
        OggCodec::Vorbis
    } else if contains(scan, b"\x7fFLAC") {
        OggCodec::Flac
    } else if contains(scan, b"Speex   ") {
        OggCodec::Speex
    } else {
        OggCodec::Other
    })
}

fn codecs() -> CodecRegistry {
    let mut registry = CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut registry);
    registry.register_audio_decoder_at_tier::<OpusDecoder>(Tier::Fallback);
    registry
}

fn wav(samples: &[i16], channels: u16, rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * u32::from(channels) * 2).to_le_bytes());
    out.extend_from_slice(&(channels * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

/// Decodes an Ogg Vorbis, FLAC or Opus file into a WAV file.
pub fn ogg_to_wav(input: &[u8]) -> Result<Vec<u8>, String> {
    if input.len() > MAX_INPUT_BYTES {
        return Err("the file is too large to convert".into());
    }
    if ogg_codec(input).is_none() {
        return Err("not an Ogg file".into());
    }
    let source = MediaSourceStream::new(Box::new(Cursor::new(input.to_vec())), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("ogg");
    let mut format = symphonia::default::get_probe()
        .probe(&hint, source, FormatOptions::default(), MetadataOptions::default())
        .map_err(|error| format!("unreadable Ogg file: {error}"))?;
    let track = format.default_track(TrackType::Audio).ok_or("the file has no audio track")?;
    let track_id = track.id;
    let parameters = track
        .codec_params
        .as_ref()
        .and_then(|parameters| parameters.audio())
        .ok_or("the file has no audio parameters")?
        .clone();
    let mut decoder = codecs()
        .make_audio_decoder(&parameters, &AudioDecoderOptions::default())
        .map_err(|error| format!("unsupported codec: {error}"))?;

    let mut samples: Vec<i16> = Vec::new();
    let mut scratch: Vec<i16> = Vec::new();
    let mut channels = 0u16;
    let mut rate = 0u32;
    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) | Err(Error::IoError(_)) => break,
            Err(error) => return Err(format!("couldn't read the file: {error}")),
        };
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buffer) => {
                let spec = buffer.spec();
                if channels == 0 {
                    channels = spec.channels().count() as u16;
                    rate = spec.rate();
                }
                scratch.resize(buffer.samples_interleaved(), 0);
                buffer.copy_to_slice_interleaved(&mut scratch);
                samples.extend_from_slice(&scratch);
                if samples.len() > MAX_OUTPUT_SAMPLES {
                    return Err("the file is too long to convert".into());
                }
            }
            Err(Error::DecodeError(_)) => continue,
            Err(error) => return Err(format!("couldn't decode the file: {error}")),
        }
    }
    if channels == 0 || rate == 0 || samples.is_empty() {
        return Err("the file has no audio".into());
    }
    Ok(wav(&samples, channels, rate))
}
