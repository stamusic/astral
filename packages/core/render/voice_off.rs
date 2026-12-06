//! Built without the `audio` feature: files can't become voice messages.

pub const MAX_INPUT_BYTES: usize = 0;

pub struct VoiceMessage {
    pub ogg: Vec<u8>,
    pub duration: f64,
    pub waveform: Vec<u8>,
}

pub fn to_voice_message(_input: &[u8], _extension: Option<&str>) -> Result<VoiceMessage, String> {
    Err("this build can't make voice messages".into())
}
