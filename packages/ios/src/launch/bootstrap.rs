use core::ffi::c_void;
use core::time::Duration;
use std::sync::{Mutex, OnceLock};

use block2::{DynBlock, RcBlock};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::{NSArray, NSDictionary, NSString};
use serde_json::{Value, json};

use astral_core::app::{self, Launch, state::Platform};
use astral_core::lua::enums::Event;

use crate::runtime::bridging::json_value;

const VERSION: &str = env!("ASTRAL_VERSION");
const COMMIT: &str = env!("ASTRAL_COMMIT");
const PACKAGE_VERSION: &str = env!("ASTRAL_PACKAGE_VERSION");
const READINESS_START: i32 = 0;
const READINESS_RETRY: i32 = 1;
const READINESS_RETRY_DELAY: Duration = Duration::from_secs(5);
const LAUNCH_SUCCESS_DELAY: Duration = Duration::from_secs(30);
const DOCUMENT_DIRECTORY: usize = 9;
const APPLICATION_SUPPORT_DIRECTORY: usize = 14;
const USER_DOMAIN: usize = 1;
const ACTIVE_STATE: isize = 0;
const PATH_SATISFIED: i32 = 1;
const PATH_UNSATISFIED: i32 = 2;
const SIDELOAD_BUNDLE: &str = "astral.bundle";

unsafe extern "C" {
    static UIApplicationDidReceiveMemoryWarningNotification: &'static NSString;
    static UIApplicationUserDidTakeScreenshotNotification: &'static NSString;
    static UIApplicationDidBecomeActiveNotification: &'static NSString;
    static UIApplicationDidEnterBackgroundNotification: &'static NSString;
    fn NSLog(format: &NSString, ...);
    fn nw_path_monitor_create() -> *mut c_void;
    fn nw_path_monitor_set_queue(monitor: *mut c_void, queue: &DispatchQueue);
    fn nw_path_monitor_set_update_handler(
        monitor: *mut c_void,
        handler: &DynBlock<dyn Fn(*mut c_void)>,
    );
    fn nw_path_monitor_start(monitor: *mut c_void);
    fn nw_path_get_status(path: *mut c_void) -> i32;
}

#[derive(Default)]
struct Settings {
    integration: Option<String>,
    refusal: Option<String>,
}

static STATE_DIRECTORY: OnceLock<String> = OnceLock::new();
static ENGINE: OnceLock<Value> = OnceLock::new();
static MISSING_EXTENSIONS: OnceLock<Vec<String>> = OnceLock::new();
static SETTINGS: Mutex<Settings> = Mutex::new(Settings {
    integration: None,
    refusal: None,
});

fn taken<T: objc2::Message>(pointer: *mut T) -> Option<Retained<T>> {
    unsafe { Retained::retain_autoreleased(pointer) }
}

fn text_of(pointer: *mut NSString) -> String {
    taken(pointer)
        .map(|text| text.to_string())
        .unwrap_or_default()
}

fn dictionary_json(pointer: *mut NSDictionary) -> Value {
    taken(pointer).map_or_else(|| json!({}), |dictionary| json_value(&dictionary))
}

fn status(stage: &str) {
    let settings = SETTINGS
        .lock()
        .map(|settings| (settings.integration.clone(), settings.refusal.clone()))
        .unwrap_or_default();
    let facts = json!({
        "engine": ENGINE.get().cloned().unwrap_or_else(|| json!({})),
        "phoenixAccess": crate::launch::access_gate::status(),
        "settings": settings.0.unwrap_or_default(),
        "settingsRefusal": settings.1.unwrap_or_default(),
        "missingExtensions": MISSING_EXTENSIONS.get().cloned().unwrap_or_default(),
        "browserLogin": dictionary_json(crate::host::browser_login::AstralBrowserLoginStatus().cast()),
        "route": crate::phoenix::settings::route(),
        "device": text_of(crate::launch::virtual_camera::AstralDeviceModel()),
        "timings": crate::phoenix::settings::timings(),
    });
    app::launch::write_status(stage, &facts.to_string());
    unsafe {
        NSLog(
            &NSString::from_str("astral %@"),
            &*NSString::from_str(stage),
        )
    };
}

pub fn state_directory() -> &'static str {
    STATE_DIRECTORY.get().map_or("", String::as_str)
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralStateDirectory() -> *mut NSString {
    Retained::autorelease_return(NSString::from_str(
        STATE_DIRECTORY.get().map_or("", String::as_str),
    ))
}

fn own_image() -> Option<libc::Dl_info> {
    let mut info: libc::Dl_info = unsafe { core::mem::zeroed() };
    let address = AstralResourceDirectory as *const c_void;
    let found = unsafe { libc::dladdr(address, &mut info) } != 0 && !info.dli_fname.is_null();
    found.then_some(info)
}

fn standardized(path: &str) -> String {
    let path = NSString::from_str(path);
    let standard: Retained<NSString> = unsafe { msg_send![&*path, stringByStandardizingPath] };
    standard.to_string()
}

fn tweak_resource_directory() -> Option<String> {
    let image = own_image()?;
    let loaded = unsafe { core::ffi::CStr::from_ptr(image.dli_fname) }
        .to_string_lossy()
        .into_owned();
    let parent = std::path::Path::new(&loaded)
        .parent()?
        .to_string_lossy()
        .into_owned();
    Some(standardized(&format!("{parent}/../../../usr/lib/astral")))
}

fn bundle_path() -> String {
    let bundle: Retained<AnyObject> = unsafe { msg_send![class!(NSBundle), mainBundle] };
    let path: Retained<NSString> = unsafe { msg_send![&*bundle, bundlePath] };
    path.to_string()
}

pub fn resource_directory() -> &'static str {
    static DIRECTORY: OnceLock<String> = OnceLock::new();
    DIRECTORY.get_or_init(|| {
        tweak_resource_directory()
            .filter(|tweak| std::path::Path::new(tweak).exists())
            .unwrap_or_else(|| format!("{}/{SIDELOAD_BUNDLE}", bundle_path()))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralResourceDirectory() -> *mut NSString {
    Retained::autorelease_return(NSString::from_str(resource_directory()))
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralVersion() -> *mut NSString {
    Retained::autorelease_return(NSString::from_str(VERSION))
}

fn info_string(key: &str) -> Option<String> {
    let bundle: Retained<AnyObject> = unsafe { msg_send![class!(NSBundle), mainBundle] };
    let value: Option<Retained<AnyObject>> =
        unsafe { msg_send![&*bundle, objectForInfoDictionaryKey: &*NSString::from_str(key)] };
    value.map(|value| {
        let description: Retained<NSString> = unsafe { msg_send![&*value, description] };
        description.to_string()
    })
}

fn discord_version() -> String {
    let short = info_string("CFBundleShortVersionString").unwrap_or_else(|| "?".into());
    let build = info_string("CFBundleVersion").unwrap_or_else(|| "?".into());
    format!("{short} ({build})")
}

fn preferred_languages() -> Vec<String> {
    let languages: Retained<NSArray<NSString>> =
        unsafe { msg_send![class!(NSLocale), preferredLanguages] };
    languages
        .iter()
        .map(|language| language.to_string())
        .collect()
}

fn system() -> String {
    let device: Retained<AnyObject> = unsafe { msg_send![class!(UIDevice), currentDevice] };
    let name: Retained<NSString> = unsafe { msg_send![&*device, systemName] };
    let version: Retained<NSString> = unsafe { msg_send![&*device, systemVersion] };
    format!("{name} {version}")
}

fn launch_environment() -> Value {
    let binary_uuid = own_image()
        .map(|image| crate::phoenix::image::image_uuid(image.dli_fbase.cast_const()))
        .unwrap_or_default();
    let sideloaded = resource_directory().ends_with(SIDELOAD_BUNDLE);
    json!({
        "package_version": PACKAGE_VERSION,
        "binary_uuid": binary_uuid,
        "phoenix_uuid": text_of(crate::phoenix::image::AstralPhoenixUUID()),
        "install_mode": if sideloaded { "sideload" } else { "package" },
        "device": text_of(crate::launch::virtual_camera::AstralDeviceModel()),
        "architecture": if cfg!(target_arch = "aarch64") { "arm64" } else { "unknown" },
        "system": system(),
        "locale": preferred_languages().first().cloned().unwrap_or_default(),
    })
}

fn user_directory(directory: usize) -> Option<String> {
    let manager: Retained<AnyObject> = unsafe { msg_send![class!(NSFileManager), defaultManager] };
    let urls: Retained<NSArray<AnyObject>> =
        unsafe { msg_send![&*manager, URLsForDirectory: directory, inDomains: USER_DOMAIN] };
    let url = urls.firstObject()?;
    let path: Option<Retained<NSString>> = unsafe { msg_send![&*url, path] };
    path.map(|path| path.to_string())
}

fn prepare(state_directory: &str) {
    app::prepare(Launch {
        platform: Platform::Ios,
        version: VERSION.to_owned(),
        commit: COMMIT.to_owned(),
        property_names: Vec::new(),
        state_directory: state_directory.to_owned(),
        discord_directory: user_directory(APPLICATION_SUPPORT_DIRECTORY).unwrap_or_default(),
        resource_directory: resource_directory().to_owned(),
        languages: preferred_languages()
            .into_iter()
            .filter(|language| !language.is_empty())
            .collect(),
        discord_version: discord_version(),
        environment: launch_environment(),
    });
}

fn route_changed() {
    let stage = app::launch::last_stage();
    status(if stage.is_empty() {
        "route-changed"
    } else {
        &stage
    });
}

fn install_settings() -> bool {
    if SETTINGS
        .lock()
        .is_ok_and(|settings| settings.integration.is_some())
    {
        return true;
    }
    let refusal = crate::phoenix::settings::install();
    let Ok(mut settings) = SETTINGS.lock() else {
        return false;
    };
    match refusal {
        None => {
            settings.integration = Some("phoenix".into());
            true
        }
        Some(refusal) => {
            settings.refusal = Some(refusal);
            false
        }
    }
}

fn after(delay: Duration, action: impl FnOnce() + Send + 'static) {
    let later = DispatchTime::try_from(delay).unwrap_or(DispatchTime::NOW);
    let _ = DispatchQueue::main().after(later, action);
}

fn is_recovering() -> bool {
    app::state::app().is_some_and(|current| current.recovering())
}

fn start_plugins() {
    if !app::launch::claim_start() {
        return;
    }
    crate::phoenix::dynamic_cutout::AstralInitializeDynamicCutout();
    // Before plugins start, so ones with full app access get astral.objc.
    crate::interface::objc_bridge::AstralInstallObjcBridge();
    app::start();
    crate::phoenix::message_menu::AstralInstallMessageMenu();
    crate::interface::audio_rate::AstralInstallAudioRate();
    crate::interface::ogg_audio::AstralInstallOggAudio();
    crate::phoenix::tooltips::AstralInstallTooltips();
    crate::interface::emoji_composer::AstralInstallEmojiComposer();
    crate::interface::lua_composer::AstralInstallLuaComposer();
    crate::launch::crash_reports::AstralStartCrashReports();
    after(LAUNCH_SUCCESS_DELAY, app::mark_ready);
    crate::phoenix::settings::record_moment("pluginsMs");
    crate::phoenix::settings::plugins_ready();
    crate::phoenix::settings::AstralPhoenixRefreshDecorations();
    status(if is_recovering() {
        "plugins-recovery"
    } else {
        "ready"
    });
}

fn emit(event: Event) {
    app::emit_event(event.value());
}

fn check_readiness() {
    let compatibility = text_of(crate::phoenix::image::AstralPhoenixCompatibility());
    let readiness = app::launch::check_readiness(&compatibility);
    if readiness.action == READINESS_START {
        let installed = install_settings();
        start_plugins();
        if !installed {
            status("settings-hook-refused");
        }
        emit(Event::AppForeground);
        return;
    }
    if readiness.report {
        status(&compatibility);
    }
    if readiness.action == READINESS_RETRY {
        after(READINESS_RETRY_DELAY, check_readiness);
    }
}

fn foregrounded() {
    app::mark_visible();
    if app::launch::foregrounded() {
        check_readiness();
    }
}

fn backgrounded() {
    if app::launch::started() {
        emit(Event::AppBackground);
    }
    app::mark_hidden();
}

pub fn emit_host_event(event: Event) {
    if app::launch::started() {
        emit(event);
    }
}

fn observe_network() {
    static LAST_STATUS: Mutex<Option<i32>> = Mutex::new(None);
    let monitor = unsafe { nw_path_monitor_create() };
    if monitor.is_null() {
        return;
    }
    unsafe { nw_path_monitor_set_queue(monitor, DispatchQueue::main()) };
    let handler = RcBlock::new(|path: *mut c_void| {
        let status = if unsafe { nw_path_get_status(path) } == PATH_SATISFIED {
            PATH_SATISFIED
        } else {
            PATH_UNSATISFIED
        };
        let Ok(mut last) = LAST_STATUS.lock() else {
            return;
        };
        let changed = last.is_some_and(|previous| previous != status);
        *last = Some(status);
        drop(last);
        if changed {
            emit_host_event(if status == PATH_SATISFIED {
                Event::NetworkOnline
            } else {
                Event::NetworkOffline
            });
        }
    });
    unsafe { nw_path_monitor_set_update_handler(monitor, &handler) };
    unsafe { nw_path_monitor_start(monitor) };
}

fn observe(center: &AnyObject, name: &NSString, action: fn()) {
    let main: Retained<AnyObject> = unsafe { msg_send![class!(NSOperationQueue), mainQueue] };
    let handler = RcBlock::new(move |_: core::ptr::NonNull<AnyObject>| action());
    let nothing: *const AnyObject = core::ptr::null();
    let _: Retained<AnyObject> = unsafe {
        msg_send![center, addObserverForName: name, object: nothing, queue: &*main, usingBlock: &*handler]
    };
}

fn observe_lifecycle() {
    let center: Retained<AnyObject> =
        unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] };
    observe(
        &center,
        unsafe { UIApplicationDidReceiveMemoryWarningNotification },
        || emit_host_event(Event::AppMemoryWarning),
    );
    observe(
        &center,
        unsafe { UIApplicationUserDidTakeScreenshotNotification },
        || emit_host_event(Event::AppScreenshot),
    );
    observe_network();
    observe(
        &center,
        unsafe { UIApplicationDidBecomeActiveNotification },
        foregrounded,
    );
    observe(
        &center,
        unsafe { UIApplicationDidEnterBackgroundNotification },
        backgrounded,
    );
}

fn is_active() -> bool {
    let application: Retained<AnyObject> =
        unsafe { msg_send![class!(UIApplication), sharedApplication] };
    let state: isize = unsafe { msg_send![&*application, applicationState] };
    state == ACTIVE_STATE
}

fn create_state_directory() -> Option<String> {
    let documents = user_directory(DOCUMENT_DIRECTORY)?;
    let directory = format!("{documents}/astral");
    std::fs::create_dir_all(&directory).ok()?;
    Some(directory)
}

extern "C" fn bootstrap() {
    if !crate::phoenix::image::AstralIsDiscordApp().as_bool() {
        return;
    }
    crate::launch::build_number::AstralRestoreDiscordBuild();
    crate::host::browser_login::AstralInstallBrowserLogin();
    crate::host::incoming_links::AstralRouteIncomingLinks();
    crate::host::network_filter::install();
    crate::launch::virtual_camera::AstralFixVirtualCamera();
    let _ = ENGINE.set(dictionary_json(
        crate::launch::engine_selection::AstralForcePhoenix().cast(),
    ));
    crate::launch::access_gate::arm();
    crate::assets::image_assets::AstralInstallImageAssets();
    crate::assets::font_packs::AstralInstallFontPacks();
    crate::assets::web_scripts::AstralInstallWebScripts();
    let Some(state_directory) = create_state_directory() else {
        return;
    };
    let _ = STATE_DIRECTORY.set(state_directory.clone());
    crate::launch::virtual_session::AstralSyncVirtualSession(&NSString::from_str(&state_directory));
    crate::host::requests::attach();
    prepare(&state_directory);
    let _ = MISSING_EXTENSIONS.set(crate::launch::app_extensions::missing_extensions());
    crate::phoenix::settings::on_route_change(route_changed);
    crate::phoenix::settings::start_route_when_loaded(start_plugins);
    DispatchQueue::main().exec_async(|| {
        status("injected");
        crate::launch::environment_report::AstralStartHttpsCheck();
        crate::launch::app_extensions::AstralReportMissingAppExtensions();
        observe_lifecycle();
        if is_active() {
            check_readiness();
        }
    });
}

#[used]
#[unsafe(link_section = "__DATA,__mod_init_func")]
static BOOTSTRAP: extern "C" fn() = bootstrap;
