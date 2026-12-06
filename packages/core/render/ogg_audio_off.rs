//! Built without the `audio` feature: nothing converts, and AVAudioPlayer
//! keeps its own behaviour.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OggCodec {
    Opus,
    Vorbis,
    Flac,
    Speex,
    Other,
}

pub const MAX_INPUT_BYTES: usize = 0;

pub fn ogg_codec(_head: &[u8]) -> Option<OggCodec> {
    None
}

pub fn ogg_to_wav(_input: &[u8]) -> Result<Vec<u8>, String> {
    Err("built without audio conversion".into())
}
