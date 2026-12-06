use astral_core::render::voice::{MAX_OUTPUT_BYTES, MAX_WAVEFORM, RATE, to_voice_message};
use symphonia::core::codecs::audio::well_known::CODEC_ID_OPUS;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

const MP3: &[u8] = include_bytes!("fixtures/voice/tone.mp3");
const M4A: &[u8] = include_bytes!("fixtures/voice/tone.m4a");
const WAV: &[u8] = include_bytes!("fixtures/voice/tone.wav");
const VORBIS: &[u8] = include_bytes!("fixtures/ogg/vorbis.ogg");
const FLAC: &[u8] = include_bytes!("fixtures/ogg/flac.oga");
const OPUS: &[u8] = include_bytes!("fixtures/ogg/opus.opus");

/// What an Ogg file says about its first audio track: codec, rate, channels.
fn ogg_track(ogg: &[u8]) -> (bool, u32, usize) {
    let source = MediaSourceStream::new(Box::new(std::io::Cursor::new(ogg.to_vec())), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("ogg");
    let format = symphonia::default::get_probe()
        .probe(&hint, source, FormatOptions::default(), MetadataOptions::default())
        .expect("an Ogg file");
    let track = format.default_track(TrackType::Audio).expect("an audio track");
    let audio = track
        .codec_params
        .as_ref()
        .and_then(|parameters| parameters.audio())
        .expect("audio");
    (
        audio.codec == CODEC_ID_OPUS,
        audio.sample_rate.unwrap_or(0),
        audio.channels.as_ref().map_or(0, |channels| channels.count()),
    )
}

#[test]
fn turns_common_formats_into_mono_opus() {
    for (input, extension, seconds) in [
        (MP3, "mp3", 1.0),
        (M4A, "m4a", 1.0),
        (WAV, "wav", 0.5),
        (VORBIS, "ogg", 1.0),
        (FLAC, "oga", 1.0),
        (OPUS, "opus", 1.0),
    ] {
        let voice = to_voice_message(input, Some(extension)).unwrap_or_else(|error| panic!("{extension}: {error}"));
        assert!(voice.ogg.starts_with(b"OggS"), "{extension}: not Ogg");
        assert!(voice.ogg.windows(8).any(|window| window == b"OpusHead"), "{extension}: not Opus");
        let (opus, rate, channels) = ogg_track(&voice.ogg);
        assert!(opus, "{extension}: not Opus");
        assert_eq!((rate, channels), (RATE, 1), "{extension}");
        assert!((voice.duration - seconds).abs() < 0.08, "{extension}: {} seconds", voice.duration);
        assert!(!voice.waveform.is_empty() && voice.waveform.len() <= MAX_WAVEFORM);
        assert_eq!(voice.waveform.iter().copied().max(), Some(255), "{extension}: waveform peak");
        assert!(voice.ogg.len() <= MAX_OUTPUT_BYTES);
    }
}

#[test]
fn works_without_a_file_extension() {
    assert!(to_voice_message(MP3, None).is_ok());
}

#[test]
fn refuses_what_is_not_audio() {
    assert!(to_voice_message(b"definitely not audio", Some("mp3")).is_err());
    assert!(to_voice_message(&[], None).is_err());
}
