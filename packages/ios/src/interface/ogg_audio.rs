//! Lets Discord's own audio player play any Ogg file.
//!
//! Discord plays voice messages and downloaded audio clips with AVAudioPlayer,
//! which can't read Ogg Vorbis or Ogg FLAC (and, on some iOS versions, Ogg
//! Opus). Every AVAudioPlayer initialiser is wrapped: when it is handed an Ogg
//! file that iOS can't play, the file is converted to WAV first (cached in the
//! temporary folder) and the original initialiser gets the WAV instead. Files
//! iOS already plays are left alone.

use std::cell::Cell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::PathBuf;
use std::sync::OnceLock;

use astral_core::render::ogg_audio::{MAX_INPUT_BYTES, OggCodec, ogg_codec, ogg_to_wav};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, Imp, Sel};
use objc2::{msg_send, sel};
use objc2_foundation::{NSData, NSString, NSURL};

use crate::runtime::swizzle::{Kind, class, replace};

type InitUrl = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut NSURL, *mut *mut AnyObject) -> *mut AnyObject;
type InitUrlHint = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut NSURL, *mut NSString, *mut *mut AnyObject) -> *mut AnyObject;
type InitData = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut NSData, *mut *mut AnyObject) -> *mut AnyObject;
type InitDataHint = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut NSData, *mut NSString, *mut *mut AnyObject) -> *mut AnyObject;

static ORIGINAL_URL: OnceLock<InitUrl> = OnceLock::new();
static ORIGINAL_URL_HINT: OnceLock<InitUrlHint> = OnceLock::new();
static ORIGINAL_DATA: OnceLock<InitData> = OnceLock::new();
static ORIGINAL_DATA_HINT: OnceLock<InitDataHint> = OnceLock::new();

thread_local! {
    /// Set while probing whether iOS can open a file, so the initialisers
    /// Apple calls inside the probe pass straight through.
    static PROBING: Cell<bool> = const { Cell::new(false) };
}

const HEAD_BYTES: usize = 1024;
const CACHE_FOLDER: &str = "astral-ogg";
/// AVFileTypeWAVE, for the initialisers that take a file type hint.
const WAVE_TYPE: &str = "com.microsoft.waveform-audio";

/// Whether this codec needs converting. Vorbis and FLAC always do; Opus and
/// unknown Ogg streams only when iOS itself can't open them.
fn must_convert(codec: OggCodec) -> bool {
    matches!(codec, OggCodec::Vorbis | OggCodec::Flac)
}

fn may_convert(codec: OggCodec) -> bool {
    matches!(codec, OggCodec::Opus | OggCodec::Other)
}

fn read_head(path: &str) -> Option<Vec<u8>> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut head = vec![0; HEAD_BYTES];
    let read = file.read(&mut head).ok()?;
    head.truncate(read);
    Some(head)
}

/// Asks iOS whether it can open the file as it is, using AudioToolbox through
/// a throwaway player built with the original initialiser.
fn ios_plays_url(url: &NSURL) -> bool {
    let (Some(original), Some(player_class)) = (ORIGINAL_URL.get(), class(c"AVAudioPlayer")) else {
        return true;
    };
    let mut allocated: Allocated<AnyObject> = unsafe { msg_send![player_class, alloc] };
    let fresh = Allocated::as_mut_ptr(&mut allocated);
    if fresh.is_null() {
        return true;
    }
    // The initialiser takes ownership: it returns the object, or releases it.
    core::mem::forget(allocated);
    PROBING.with(|probing| probing.set(true));
    let mut failure: *mut AnyObject = core::ptr::null_mut();
    let player = unsafe {
        original(
            fresh,
            sel!(initWithContentsOfURL:error:),
            core::ptr::from_ref(url).cast_mut(),
            &mut failure,
        )
    };
    PROBING.with(|probing| probing.set(false));
    if player.is_null() {
        return false;
    }
    // The initialiser returned +1; balance it.
    drop(unsafe { Retained::from_raw(player) });
    true
}

fn ios_plays_data(data: &NSData) -> bool {
    let (Some(original), Some(player_class)) = (ORIGINAL_DATA.get(), class(c"AVAudioPlayer")) else {
        return true;
    };
    let mut allocated: Allocated<AnyObject> = unsafe { msg_send![player_class, alloc] };
    let fresh = Allocated::as_mut_ptr(&mut allocated);
    if fresh.is_null() {
        return true;
    }
    // The initialiser takes ownership: it returns the object, or releases it.
    core::mem::forget(allocated);
    PROBING.with(|probing| probing.set(true));
    let mut failure: *mut AnyObject = core::ptr::null_mut();
    let player = unsafe { original(fresh, sel!(initWithData:error:), core::ptr::from_ref(data).cast_mut(), &mut failure) };
    PROBING.with(|probing| probing.set(false));
    if player.is_null() {
        return false;
    }
    drop(unsafe { Retained::from_raw(player) });
    true
}

fn cache_path(path: &str) -> Option<PathBuf> {
    let metadata = std::fs::metadata(path).ok()?;
    let mut hasher = DefaultHasher::new();
    path.hash(&mut hasher);
    metadata.len().hash(&mut hasher);
    if let Ok(modified) = metadata.modified() {
        modified.hash(&mut hasher);
    }
    let folder = std::env::temp_dir().join(CACHE_FOLDER);
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder.join(format!("{:016x}.wav", hasher.finish())))
}

/// The WAV to play instead of the file at `url`, or `None` to leave it be.
fn converted_url(url: *mut NSURL) -> Option<Retained<NSURL>> {
    if PROBING.with(Cell::get) {
        return None;
    }
    let url = unsafe { url.as_ref() }?;
    if !url.isFileURL() {
        return None;
    }
    let path = url.path()?.to_string();
    let codec = ogg_codec(&read_head(&path)?)?;
    if !must_convert(codec) && !(may_convert(codec) && !ios_plays_url(url)) {
        return None;
    }
    let target = cache_path(&path)?;
    if !target.exists() {
        if std::fs::metadata(&path).ok()?.len() as usize > MAX_INPUT_BYTES {
            return None;
        }
        let wav = ogg_to_wav(&std::fs::read(&path).ok()?).ok()?;
        std::fs::write(&target, wav).ok()?;
    }
    Some(NSURL::fileURLWithPath(&NSString::from_str(target.to_str()?)))
}

/// The WAV bytes to play instead of `data`, or `None` to leave it be.
fn converted_data(data: *mut NSData) -> Option<Retained<NSData>> {
    if PROBING.with(Cell::get) {
        return None;
    }
    let data = unsafe { data.as_ref() }?;
    if data.length() > MAX_INPUT_BYTES {
        return None;
    }
    let bytes = data.to_vec();
    let codec = ogg_codec(&bytes)?;
    if !must_convert(codec) && !(may_convert(codec) && !ios_plays_data(data)) {
        return None;
    }
    Some(NSData::with_bytes(&ogg_to_wav(&bytes).ok()?))
}

fn wave_hint() -> Retained<NSString> {
    NSString::from_str(WAVE_TYPE)
}

unsafe extern "C-unwind" fn init_url(this: *mut AnyObject, selector: Sel, url: *mut NSURL, failure: *mut *mut AnyObject) -> *mut AnyObject {
    let Some(original) = ORIGINAL_URL.get() else {
        return core::ptr::null_mut();
    };
    match converted_url(url) {
        Some(wav) => unsafe { original(this, selector, Retained::as_ptr(&wav).cast_mut(), failure) },
        None => unsafe { original(this, selector, url, failure) },
    }
}

unsafe extern "C-unwind" fn init_url_hint(
    this: *mut AnyObject,
    selector: Sel,
    url: *mut NSURL,
    hint: *mut NSString,
    failure: *mut *mut AnyObject,
) -> *mut AnyObject {
    let Some(original) = ORIGINAL_URL_HINT.get() else {
        return core::ptr::null_mut();
    };
    match converted_url(url) {
        Some(wav) => {
            let hint = wave_hint();
            unsafe {
                original(
                    this,
                    selector,
                    Retained::as_ptr(&wav).cast_mut(),
                    Retained::as_ptr(&hint).cast_mut(),
                    failure,
                )
            }
        }
        None => unsafe { original(this, selector, url, hint, failure) },
    }
}

unsafe extern "C-unwind" fn init_data(
    this: *mut AnyObject,
    selector: Sel,
    data: *mut NSData,
    failure: *mut *mut AnyObject,
) -> *mut AnyObject {
    let Some(original) = ORIGINAL_DATA.get() else {
        return core::ptr::null_mut();
    };
    match converted_data(data) {
        Some(wav) => unsafe { original(this, selector, Retained::as_ptr(&wav).cast_mut(), failure) },
        None => unsafe { original(this, selector, data, failure) },
    }
}

unsafe extern "C-unwind" fn init_data_hint(
    this: *mut AnyObject,
    selector: Sel,
    data: *mut NSData,
    hint: *mut NSString,
    failure: *mut *mut AnyObject,
) -> *mut AnyObject {
    let Some(original) = ORIGINAL_DATA_HINT.get() else {
        return core::ptr::null_mut();
    };
    match converted_data(data) {
        Some(wav) => {
            let hint = wave_hint();
            unsafe {
                original(
                    this,
                    selector,
                    Retained::as_ptr(&wav).cast_mut(),
                    Retained::as_ptr(&hint).cast_mut(),
                    failure,
                )
            }
        }
        None => unsafe { original(this, selector, data, hint, failure) },
    }
}

fn hook<F: Copy>(selector: Sel, replacement: F, slot: &OnceLock<F>) {
    let Some(player) = class(c"AVAudioPlayer") else {
        return;
    };
    debug_assert_eq!(core::mem::size_of::<F>(), core::mem::size_of::<Imp>());
    let replacement = unsafe { core::mem::transmute_copy::<F, Imp>(&replacement) };
    if let Some(original) = unsafe { replace(player, &Kind::Instance, selector, replacement) } {
        let _ = slot.set(unsafe { core::mem::transmute_copy::<Imp, F>(&original) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralInstallOggAudio() {
    if ORIGINAL_URL.get().is_some() {
        return;
    }
    hook(sel!(initWithContentsOfURL:error:), init_url as InitUrl, &ORIGINAL_URL);
    hook(
        sel!(initWithContentsOfURL:fileTypeHint:error:),
        init_url_hint as InitUrlHint,
        &ORIGINAL_URL_HINT,
    );
    hook(sel!(initWithData:error:), init_data as InitData, &ORIGINAL_DATA);
    hook(
        sel!(initWithData:fileTypeHint:error:),
        init_data_hint as InitDataHint,
        &ORIGINAL_DATA_HINT,
    );
}
