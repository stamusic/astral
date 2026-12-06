use astral_core::render::ogg_audio::{OggCodec, ogg_codec, ogg_to_wav};

const VORBIS: &[u8] = include_bytes!("fixtures/ogg/vorbis.ogg");
const FLAC: &[u8] = include_bytes!("fixtures/ogg/flac.oga");
const OPUS: &[u8] = include_bytes!("fixtures/ogg/opus.opus");

fn wav_header(wav: &[u8]) -> (u16, u32, usize) {
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(&wav[8..16], b"WAVEfmt ");
    let channels = u16::from_le_bytes([wav[22], wav[23]]);
    let rate = u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]);
    let data = u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]) as usize;
    assert_eq!(wav.len(), 44 + data);
    (channels, rate, data / 2 / usize::from(channels))
}

fn seconds(frames: usize, rate: u32) -> f64 {
    frames as f64 / f64::from(rate)
}

#[test]
fn detects_ogg_codecs() {
    assert_eq!(ogg_codec(VORBIS), Some(OggCodec::Vorbis));
    assert_eq!(ogg_codec(FLAC), Some(OggCodec::Flac));
    assert_eq!(ogg_codec(OPUS), Some(OggCodec::Opus));
    assert_eq!(ogg_codec(b"ID3\x04 not ogg"), None);
    assert_eq!(ogg_codec(b"OggS\0\x02 something else"), Some(OggCodec::Other));
}

#[test]
fn converts_vorbis_to_wav() {
    let (channels, rate, frames) = wav_header(&ogg_to_wav(VORBIS).unwrap());
    assert_eq!((channels, rate), (2, 44_100));
    assert!((seconds(frames, rate) - 1.0).abs() < 0.05);
}

#[test]
fn converts_flac_to_wav() {
    let (channels, rate, frames) = wav_header(&ogg_to_wav(FLAC).unwrap());
    assert_eq!((channels, rate), (1, 44_100));
    assert!((seconds(frames, rate) - 1.0).abs() < 0.05);
}

#[test]
fn converts_opus_to_wav() {
    let (channels, rate, frames) = wav_header(&ogg_to_wav(OPUS).unwrap());
    assert_eq!((channels, rate), (1, 48_000));
    assert!((seconds(frames, rate) - 1.0).abs() < 0.05);
}

#[test]
fn refuses_what_is_not_ogg() {
    assert!(ogg_to_wav(b"definitely not audio").is_err());
    assert!(ogg_to_wav(&VORBIS[..200]).is_err());
}
