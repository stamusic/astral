use crate::plugins::capability::Capability;
use core::ffi::{c_char, c_int};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use serde_json::{Value, json};

use crate::render::swatch::{color_text, parse_color, swatch_uri};
use crate::settings::layout;
use crate::settings::store::{AstralSettingsHandle, store};
use crate::support::bridge::{AstralRustString, optional, text};
use crate::support::host_callback::{AstralCallback, Changed, Reply, adopt_changed};
use crate::support::translations::{tr, tr_with};

/// Longest theme text the import prompt accepts, for pasted JSON.
const IMPORT_THEME_LIMIT: usize = 512 * 1024;

const PLUGIN_ROUTE: &str = "plugin:";
const PLUGIN_SETTINGS_ROUTE: &str = "plugin-settings:";
const PLUGIN_COLOR_ROUTE: &str = "plugin-color:";
const PLUGIN_CHOICE_ROUTE: &str = "plugin-choice:";
const CATALOG_REFRESH_SECONDS: i64 = 6 * 60 * 60;

const ROW_LINK: i64 = 0;
const ROW_SWITCH: i64 = 1;
const ROW_INFO: i64 = 2;
const ROW_SELECTED: i64 = 4;
const ROW_CHOICE: i64 = 5;
const ROW_NUMBER: i64 = 6;
const ROW_ACTION: i64 = 7;

pub type HostCall = unsafe extern "C" fn(
    method: *const c_char,
    method_length: usize,
    arguments: *const c_char,
    arguments_length: usize,
    callback: AstralCallback,
) -> AstralRustString;

struct Platform {
    host: Option<HostCall>,
    settings: usize,
    version: String,
}

static PLATFORM: RwLock<Platform> = RwLock::new(Platform {
    host: None,
    settings: 0,
    version: String::new(),
});
static FILTER: Mutex<String> = Mutex::new(String::new());
static MARKET_KIND: Mutex<String> = Mutex::new(String::new());
const MARKET_KINDS: [(&str, &str); 5] = [
    ("plugin", "ASTRAL_MARKET_PLUGINS"),
    ("theme", "ASTRAL_MARKET_THEMES"),
    ("icon-pack", "ASTRAL_MARKET_ICON_PACKS"),
    ("emoji-pack", "ASTRAL_MARKET_EMOJI_PACKS"),
    ("font-pack", "ASTRAL_MARKET_FONT_PACKS"),
];

fn platform<T>(read: impl FnOnce(&Platform) -> T) -> T {
    read(&PLATFORM.read().unwrap_or_else(|poisoned| poisoned.into_inner()))
}

fn version() -> String {
    platform(|platform| platform.version.clone())
}

fn version_with_commit() -> String {
    let commit = crate::app::state::app().map(|app| app.commit.clone()).unwrap_or_default();
    match commit.as_str() {
        "" | "unknown" => version(),
        commit => format!("{} · {commit}", version()),
    }
}

fn call_host(method: &str, arguments: &Value, callback: AstralCallback) -> Value {
    let Some(host) = platform(|platform| platform.host) else {
        drop(crate::support::host_callback::adopt_reply(callback));
        return Value::Null;
    };
    let arguments = arguments.to_string();
    let result = unsafe {
        host(
            method.as_ptr().cast(),
            method.len(),
            arguments.as_ptr().cast(),
            arguments.len(),
            callback,
        )
    };
    if result.bytes.is_null() {
        return Value::Null;
    }
    let text = crate::support::bridge::take(result);
    serde_json::from_slice(&text).unwrap_or(Value::Null)
}

fn host(method: &str, arguments: &Value) -> Value {
    call_host(method, arguments, AstralCallback::none())
}

fn host_with(method: &str, arguments: &Value, changed: Changed) -> Value {
    call_host(method, arguments, AstralCallback::from_changed(changed))
}

fn host_reply(method: &str, arguments: &Value, reply: Reply) -> Value {
    call_host(method, arguments, AstralCallback::from_reply(reply))
}

fn capable(name: &str) -> bool {
    host("capabilities", &json!([]))[name].as_bool().unwrap_or(false)
}

fn host_text(method: &str) -> String {
    host(method, &json!([])).as_str().unwrap_or_default().to_owned()
}

fn host_list(method: &str) -> Vec<Value> {
    match host(method, &json!([])) {
        Value::Array(list) => list,
        _ => Vec::new(),
    }
}

fn settings_handle() -> *const AstralSettingsHandle {
    match platform(|platform| platform.settings) {
        0 => crate::app::state::app().map_or(core::ptr::null(), |app| app.settings_handle()),
        handle => handle as *const AstralSettingsHandle,
    }
}

fn with_settings<T>(fallback: T, work: impl FnOnce(&mut crate::settings::store::Store) -> T) -> T {
    match unsafe { store(settings_handle()) } {
        Some(mut guard) => work(&mut guard),
        None => fallback,
    }
}

fn has_settings() -> bool {
    platform(|platform| platform.settings != 0)
}

fn setting(key: &str) -> bool {
    with_settings(false, |settings| settings.get_boolean("astral", key, false))
}

pub fn stored_value(key: &str) -> Option<Value> {
    with_settings(None, |settings| settings.get("astral", key))
}

pub fn store_value(key: &str, value: Value) {
    store_setting(key, value);
}

fn store_setting(key: &str, value: Value) {
    with_settings((), |settings| {
        if settings.set("astral", key, value) {
            settings.save();
        }
    });
}

fn toggle(key: &str) {
    if has_settings() {
        store_setting(key, json!(!setting(key)));
    }
}

fn plugins() -> Vec<Value> {
    match host("plugins", &json!([])) {
        Value::Array(list) => by_name(list),
        _ => Vec::new(),
    }
}

fn by_name(mut list: Vec<Value>) -> Vec<Value> {
    list.sort_by_cached_key(|entry| string(entry, "name").to_lowercase());
    list
}

fn objects(value: Value) -> Vec<Value> {
    match value {
        Value::Object(_) => vec![value],
        Value::Array(list) => list.into_iter().filter(Value::is_object).collect(),
        _ => Vec::new(),
    }
}

fn string(object: &Value, key: &str) -> String {
    object.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn string_or(object: &Value, key: &str, fallback: &str) -> String {
    object.get(key).and_then(Value::as_str).unwrap_or(fallback).to_owned()
}

fn flag(object: &Value, key: &str) -> bool {
    object.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn number(object: &Value, key: &str) -> f64 {
    object.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn array(object: &Value, key: &str) -> Vec<Value> {
    object.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
}

fn row(key: &str, title: &str, icon: &str, kind: i64) -> Value {
    json!({"key": key, "title": title, "icon": icon, "kind": kind})
}

fn with(mut base: Value, extra: Value) -> Value {
    if let (Some(base), Value::Object(extra)) = (base.as_object_mut(), extra) {
        base.extend(extra);
    }
    base
}

fn section(title: &str, rows: Vec<Value>) -> Value {
    json!({"title": title, "rows": objects(Value::Array(rows))})
}

fn page(title: &str, sections: Vec<Value>) -> Value {
    let filled: Vec<Value> = sections.into_iter().filter(|section| !array(section, "rows").is_empty()).collect();
    json!({"title": title, "sections": objects(Value::Array(filled))})
}

fn plugin_with_id(identifier: &str) -> Option<Value> {
    plugins().into_iter().find(|plugin| string(plugin, "id") == identifier)
}

fn local_time(seconds: i64) -> String {
    let time = seconds as libc::time_t;
    let mut parts: libc::tm = unsafe { core::mem::zeroed() };
    let mut buffer = [0u8; 64];
    let written = unsafe {
        libc::localtime_r(&time, &mut parts);
        libc::strftime(buffer.as_mut_ptr().cast(), buffer.len(), c"%Y-%m-%d %H:%M".as_ptr(), &parts)
    };
    String::from_utf8_lossy(&buffer[..written]).into_owned()
}

fn report_time(report: &Value) -> String {
    let when = string(report, "when");
    if !when.is_empty() {
        return when;
    }
    local_time(number(report, "time") as i64)
}

fn reports_section() -> Value {
    let count = host_list("crashReports").len();
    section(
        tr("ASTRAL_REPORTS"),
        vec![with(
            row("crashes", tr("ASTRAL_RECENT_CRASHES"), "res://ic_mana_bug", ROW_LINK),
            json!({"detail": count.to_string()}),
        )],
    )
}

fn blamed_plugin(report: &Value, installed: &[Value]) -> Option<Value> {
    let identifier = string(report, "plugin");
    installed
        .iter()
        .find(|plugin| !identifier.is_empty() && string(plugin, "id") == identifier)
        .cloned()
}

fn crash_status(report: &Value) -> String {
    if let Some(number) = report.get("issue").and_then(|issue| issue.get("number")).and_then(Value::as_u64) {
        return tr_with("ASTRAL_CRASH_ISSUE", &[("number", number.to_string())]);
    }
    if flag(report, "sent") {
        return tr("ASTRAL_CRASH_REPORT_SENT").to_owned();
    }
    tr("ASTRAL_CRASH_TAP_TO_REPORT").to_owned()
}

fn crash_row(index: usize, report: &Value, installed: &[Value]) -> Value {
    let icon = if string(report, "kind") == "plugin" {
        "res://ic_mana_puzzle_piece_retry"
    } else {
        "res://ic_mana_bug"
    };
    let plugin = blamed_plugin(report, installed);
    let mut details = vec![report_time(report)];
    if let Some(plugin) = &plugin {
        details.push(string(plugin, "name"));
    }
    details.push(crash_status(report));
    let mut result = with(
        row(&format!("report.{index}"), &string(report, "title"), icon, ROW_LINK),
        json!({"subtitle": details.join(" · ")}),
    );
    if plugin.as_ref().is_some_and(plugin_enabled) {
        result["button"] = json!({
            "key": format!("crash-disable.{index}"),
            "title": tr("ASTRAL_CRASH_DISABLE_PLUGIN"),
            "destructive": true,
        });
    }
    result
}

fn crashes_page() -> Value {
    let reports = host_list("crashReports");
    let installed = plugins();
    let mut rows: Vec<Value> = reports
        .iter()
        .enumerate()
        .map(|(index, report)| crash_row(index, report, &installed))
        .collect();
    if rows.is_empty() {
        rows.push(row(
            "no-reports",
            tr("ASTRAL_NO_CRASHES_OR_PLUGIN_FAILURES"),
            "res://ic_mana_circle_check",
            ROW_INFO,
        ));
    }
    let automatic = with(
        row("crash-reports", tr("ASTRAL_CRASH_AUTO_REPORT"), "res://ic_mana_bug", ROW_SWITCH),
        json!({"on": setting("crash-reports"), "subtitle": tr("ASTRAL_CRASH_AUTO_REPORT_SUBTITLE")}),
    );
    let mut sections = vec![section("", vec![automatic]), section("", rows)];
    if !reports.is_empty() {
        sections.push(section(
            "",
            vec![row("crash-clear", tr("ASTRAL_CRASH_CLEAR"), "res://ic_mana_trash", ROW_ACTION)],
        ));
    }
    page(tr("ASTRAL_RECENT_CRASHES"), sections)
}

fn disable_blamed_plugin(index: usize) {
    let reports = host_list("crashReports");
    let Some(plugin) = reports.get(index).and_then(|report| blamed_plugin(report, &plugins())) else {
        return;
    };
    set_enabled(&string(&plugin, "id"), false);
}

struct Context {
    discord_version: String,
    compatibility: String,
}

fn context() -> Context {
    let value = host("context", &json!([]));
    Context {
        discord_version: string(&value, "discordVersion"),
        compatibility: string(&value, "compatibility"),
    }
}

fn sync_row() -> Value {
    let folder = host_text("syncFolder");
    with(
        row("sync", tr("ASTRAL_SYNC"), "res://ic_mana_refresh", ROW_LINK),
        json!({
            "detail": if folder.is_empty() { tr("ASTRAL_SYNC_OFF").to_owned() } else { folder },
            "subtitle": tr("ASTRAL_SYNC_SUBTITLE"),
        }),
    )
}

fn developer_subtitle() -> String {
    if setting("developer-mode") {
        tr_with("ASTRAL_PAIRING_CODE", &[("code", host_text("pairingCode"))])
    } else {
        tr("ASTRAL_RUN_PLUGINS_THAT_ASTRAL_HAS_NOT").to_owned()
    }
}

fn staff_subtitle() -> &'static str {
    if capable("restartGatewaySession") {
        tr("ASTRAL_UNLOCK_DISCORDS_STAFF_DEVTOOLS")
    } else {
        tr("ASTRAL_UNLOCK_DISCORDS_STAFF_DEVTOOLS_RELAUNCH_DISCORD")
    }
}

pub const LAYOUT_VALUES: [&str; 10] = [
    "version",
    "discord-version",
    "developer-subtitle",
    "staff-subtitle",
    "emoji-animated",
    "astral-status",
    "astral-installed",
    "discord-support",
    "auto-update",
    "update-notifications",
];
pub const LAYOUT_ROWS: [&str; 7] = [
    "sync",
    "themes",
    "icon-packs",
    "emoji-packs",
    "font-packs",
    "addon-updates",
    "check-refresh",
];
pub const LAYOUT_SECTIONS: [&str; 1] = ["reports"];

struct PageSource {
    context: Context,
}

impl layout::Source for PageSource {
    fn value(&self, name: &str) -> Value {
        match name {
            "version" => json!(version_with_commit()),
            "discord-version" => json!(self.context.discord_version),
            "developer-subtitle" => json!(developer_subtitle()),
            "staff-subtitle" => json!(staff_subtitle()),
            "emoji-animated" => json!(host("emojiAnimated", &json!([])).as_bool().unwrap_or(false)),
            "astral-status" => json!(astral_status()),
            "astral-installed" => json!(tr_with("ASTRAL_INSTALLED_DETAIL", &[("version", version())])),
            "discord-support" => json!(if self.context.compatibility == "ready" {
                tr("ASTRAL_SUPPORTED")
            } else {
                tr("ASTRAL_UNSUPPORTED")
            }),
            "auto-update" => json!(auto_updates()),
            "update-notifications" => json!(update_notifications()),
            _ => Value::Null,
        }
    }

    fn rows(&self, name: &str) -> Vec<Value> {
        match name {
            "sync" => vec![sync_row()],
            "themes" => choice_rows(
                &host_list("themes"),
                &host_text("activeTheme"),
                "theme.",
                "res://ic_mana_paint_palette",
            ),
            "icon-packs" => icon_pack_rows(),
            "emoji-packs" => choice_rows(
                &host_list("emojiPacks"),
                &host_text("activeEmojiPack"),
                "emoji-pack.",
                "res://ic_mana_reaction",
            ),
            "font-packs" => choice_rows(
                &host_list("fontPacks"),
                &host_text("activeFontPack"),
                "font-pack.",
                "res://ic_mana_letters",
            ),
            "addon-updates" => addon_update_rows(),
            "check-refresh" => vec![check_row("refresh", tr("ASTRAL_CHECK_FOR_UPDATES"))],
            _ => Vec::new(),
        }
    }

    fn section(&self, name: &str) -> Option<Value> {
        (name == "reports").then(reports_section)
    }

    fn setting(&self, key: &str) -> bool {
        setting(key)
    }
}

fn declared_page(route: &str, context: Context) -> Value {
    layout::render(route, &PageSource { context }).unwrap_or_else(|| page("astral", Vec::new()))
}

fn plugin_enabled(plugin: &Value) -> bool {
    flag(plugin, "enabled") && !flag(plugin, "failed")
}

fn filter() -> String {
    let current = FILTER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
    if current.is_empty() { "all".into() } else { current }
}

fn matches_filter(plugin: &Value, current: &str) -> bool {
    match current {
        "enabled" => plugin_enabled(plugin),
        "disabled" => !plugin_enabled(plugin),
        _ => true,
    }
}

pub fn mana_asset(name: &str) -> String {
    if name.starts_with("res://") {
        return name.to_owned();
    }
    let Some(stem) = name.strip_suffix("Icon").filter(|stem| !stem.is_empty()) else {
        return "res://astral_plug".into();
    };
    let mut asset = String::from("res://ic_mana");
    let characters = stem.as_bytes();
    for (index, &character) in characters.iter().enumerate() {
        let previous_digit = index > 0 && characters[index - 1].is_ascii_digit();
        if character.is_ascii_uppercase() || (character.is_ascii_digit() && !previous_digit) {
            asset.push('_');
        }
        asset.push(character.to_ascii_lowercase() as char);
    }
    asset
}

fn plugin_icon(plugin: &Value) -> String {
    if !string(plugin, "iconSvg").is_empty()
        && let Some(registered) = host("pluginIconSVG", &json!([plugin])).as_str()
    {
        return registered.to_owned();
    }
    mana_asset(&string(plugin, "icon"))
}

fn permission_description(permission: &str) -> (String, &'static str) {
    match Capability::parse(permission) {
        Some(capability) => (capability.description().to_owned(), capability.icon()),
        None => (
            tr_with("ASTRAL_UNKNOWN_PERMISSION", &[("permission", permission.to_owned())]),
            "res://ic_mana_circle_information",
        ),
    }
}

fn author_names(plugin: &Value) -> String {
    array(plugin, "authors")
        .iter()
        .map(|author| string(author, "name"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn author_avatars(plugin: &Value) -> Vec<Value> {
    if flag(plugin, "internal") {
        return vec![json!(crate::app::network::ASTRAL_ICON_URL)];
    }
    array(plugin, "authors")
        .iter()
        .take(3)
        .enumerate()
        .map(
            |(index, author)| match host("authorAvatar", &json!([string(author, "id"), index])) {
                Value::String(avatar) => Value::String(avatar),
                _ => Value::String(format!("https://cdn.discordapp.com/embed/avatars/{}.png", index % 6)),
            },
        )
        .collect()
}

fn has_plugin_settings(plugin: &Value) -> bool {
    ["switches", "textSettings", "settingsButtons", "settingsNotices"]
        .iter()
        .any(|kind| !array(plugin, kind).is_empty())
}

fn plugin_card(plugin: &Value) -> Value {
    let version = string(plugin, "version");
    let mut card = json!({
        "key": format!("plugin.{}", string(plugin, "id")),
        "title": string(plugin, "name"),
        "authors": author_names(plugin),
        "avatars": author_avatars(plugin),
        "hasSettings": has_plugin_settings(plugin),
        "description": string(plugin, "description"),
        "version": if flag(plugin, "signed") { format!("v{version}") } else { tr_with("ASTRAL_VERSION_UNSIGNED", &[("version", version.clone())]) },
        "icon": plugin_icon(plugin),
        "on": plugin_enabled(plugin),
        "failed": flag(plugin, "failed"),
        "locked": flag(plugin, "internal"),
    });
    if flag(plugin, "internal") {
        card["group"] = json!(tr("ASTRAL_REQUIRED_PLUGINS"));
    }
    if flag(plugin, "failed") {
        card["error"] = json!(tr_with("ASTRAL_STOPPED_AFTER_ERRORS_DETAIL", &[("error", string(plugin, "error"))]));
    } else if let Some(conflict) = conflict_detail(plugin) {
        card["error"] = json!(conflict);
    }
    card
}

fn conflict_detail(plugin: &Value) -> Option<String> {
    let conflicts = array(plugin, "conflicts");
    let first = conflicts.first()?;
    let names: Vec<String> = conflicts.iter().map(|conflict| string(conflict, "name")).collect();
    let target = array(first, "on").first().and_then(Value::as_str).unwrap_or_default().to_owned();
    Some(tr_with(
        "ASTRAL_PLUGIN_CONFLICT",
        &[("plugins", names.join(", ")), ("target", target)],
    ))
}

fn plugins_page() -> Value {
    let plugins = plugins();
    let current = filter();
    let enabled = plugins.iter().filter(|plugin| plugin_enabled(plugin)).count();
    let (internal, installed): (Vec<&Value>, Vec<&Value>) = plugins
        .iter()
        .filter(|plugin| matches_filter(plugin, &current))
        .partition(|plugin| flag(plugin, "internal"));
    let cards: Vec<Value> = installed.into_iter().chain(internal).map(plugin_card).collect();
    let chips = json!([
        {"key": "filter.all", "title": tr_with("ASTRAL_FILTER_ALL", &[("count", plugins.len().to_string())]), "selected": current == "all"},
        {"key": "filter.enabled", "title": tr_with("ASTRAL_FILTER_ENABLED", &[("count", enabled.to_string())]), "selected": current == "enabled"},
        {"key": "filter.disabled", "title": tr_with("ASTRAL_FILTER_DISABLED", &[("count", (plugins.len() - enabled).to_string())]), "selected": current == "disabled"},
    ]);
    let mut result = page(tr("ASTRAL_PLUGINS"), Vec::new());
    result["toolbar"] = json!({"chips": chips, "buttonKey": "browse", "buttonIcon": "res://ic_mana_download"});
    if cards.is_empty() {
        let empty = if plugins.is_empty() {
            tr("ASTRAL_NO_PLUGINS_INSTALLED")
        } else {
            tr("ASTRAL_NO_PLUGINS_MATCH_THIS_FILTER")
        };
        result["sections"] = json!([section(
            tr("ASTRAL_PLUGINS"),
            vec![row("none", empty, "res://ic_mana_filters_horizontal", ROW_INFO)]
        )]);
    }
    result["cards"] = Value::Array(cards);
    result
}

fn missing_plugin_page() -> Value {
    page(
        tr("ASTRAL_PLUGIN"),
        vec![section(
            tr("ASTRAL_PLUGIN"),
            vec![row(
                "missing",
                tr("ASTRAL_THIS_PLUGIN_IS_NO_LONGER_INSTALLED"),
                "res://ic_mana_puzzle_piece_minus",
                ROW_INFO,
            )],
        )],
    )
}

fn size_text(bytes: u64) -> String {
    const KILOBYTE: u64 = 1 << 10;
    const MEGABYTE: u64 = 1 << 20;
    if bytes >= MEGABYTE {
        format!("{:.1} MB", bytes as f64 / MEGABYTE as f64)
    } else {
        format!("{} KB", bytes.div_ceil(KILOBYTE))
    }
}

fn plugin_page(identifier: &str) -> Value {
    let Some(plugin) = plugin_with_id(identifier) else {
        return missing_plugin_page();
    };
    let mut about = Vec::new();
    if !string(&plugin, "description").is_empty() {
        about.push(row(
            "description",
            &string(&plugin, "description"),
            "res://ic_mana_circle_information",
            ROW_INFO,
        ));
    }
    about.push(with(
        row("plugin-version", tr("ASTRAL_VERSION"), "res://ic_mana_settings_info", ROW_INFO),
        json!({"detail": string(&plugin, "version")}),
    ));
    if !array(&plugin, "authors").is_empty() {
        about.push(with(
            row("authors", tr("ASTRAL_AUTHORS"), "res://ic_mana_user", ROW_INFO),
            json!({"subtitle": author_names(&plugin)}),
        ));
    }
    let (used, quota) = crate::lua::host::api::storage_usage(identifier);
    if used > 0 {
        about.push(with(
            row("storage", tr("ASTRAL_STORAGE"), "res://ic_mana_folder", ROW_INFO),
            json!({"detail": tr_with("ASTRAL_STORAGE_USED", &[("used", size_text(used)), ("quota", size_text(quota))])}),
        ));
    }
    let mut permissions: Vec<Value> = array(&plugin, "permissions")
        .iter()
        .filter_map(Value::as_str)
        .map(|permission| {
            let (description, icon) = permission_description(permission);
            row(&format!("permission.{permission}"), &description, icon, ROW_INFO)
        })
        .collect();
    if flag(&plugin, "wantsFullAccess") && !flag(&plugin, "internal") {
        let allowed = setting(&crate::lua::host::full_access_key(identifier));
        let subtitle = if setting("developer-mode") {
            tr("ASTRAL_FULL_ACCESS_SUBTITLE")
        } else {
            tr("ASTRAL_FULL_ACCESS_NEEDS_DEVELOPER_MODE")
        };
        permissions.push(with(
            row("full-access", tr("ASTRAL_FULL_ACCESS"), "res://ic_mana_warning", ROW_SWITCH),
            json!({"on": allowed && setting("developer-mode"), "subtitle": subtitle}),
        ));
        if flag(&plugin, "unrestricted") {
            permissions.push(row(
                "full-access-active",
                tr("ASTRAL_FULL_ACCESS_ACTIVE"),
                "res://ic_mana_bug",
                ROW_INFO,
            ));
        }
    }
    if permissions.is_empty() {
        permissions.push(row(
            "permission.none",
            tr("ASTRAL_NO_ACCESS_TO_DISCORD_DATA"),
            "res://ic_mana_shield",
            ROW_INFO,
        ));
    }
    let mut status = vec![if flag(&plugin, "internal") {
        with(
            row("required", tr("ASTRAL_REQUIRED"), "res://ic_mana_shield", ROW_INFO),
            json!({"subtitle": tr("ASTRAL_REQUIRED_SUBTITLE")}),
        )
    } else {
        with(
            row("enabled", tr("ASTRAL_ENABLED"), "res://ic_mana_puzzle_piece", ROW_SWITCH),
            json!({"on": plugin_enabled(&plugin)}),
        )
    }];
    if flag(&plugin, "failed") {
        status.push(with(
            row("error", tr("ASTRAL_STOPPED_AFTER_ERRORS"), "res://ic_mana_bug", ROW_INFO),
            json!({"subtitle": string(&plugin, "error")}),
        ));
        status.push(row("retry", tr("ASTRAL_TRY_AGAIN"), "res://ic_mana_refresh", ROW_LINK));
    }
    let mut manage = vec![reset_row()];
    if !flag(&plugin, "internal") {
        manage.push(row("uninstall", tr("ASTRAL_UNINSTALL"), "res://ic_mana_trash", ROW_LINK));
    }
    page(
        &string(&plugin, "name"),
        vec![
            section(tr("ASTRAL_ABOUT"), about),
            section(tr("ASTRAL_PERMISSIONS"), permissions),
            section(tr("ASTRAL_STATUS"), status),
            section(tr("ASTRAL_MANAGE"), manage),
        ],
    )
}

fn reset_row() -> Value {
    with(
        row("reset", tr("ASTRAL_RESET_SETTINGS"), "res://ic_mana_refresh", ROW_LINK),
        json!({"subtitle": tr("ASTRAL_RETURN_EVERY_OPTION_TO_ITS_DEFAULT")}),
    )
}

fn setting_icon(entry: &Value) -> String {
    let icon = string(entry, "icon");
    if icon.is_empty() || icon.starts_with("res://") || icon.starts_with("https://") {
        return icon;
    }
    mana_asset(&icon)
}

const COLOR_PRESETS: [(&str, u32); 14] = [
    ("Blurple", 0xFF58_65F2),
    ("ASTRAL_BLUE", 0xFF3B_82F6),
    ("ASTRAL_CYAN", 0xFF06_B6D4),
    ("ASTRAL_TEAL", 0xFF14_B8A6),
    ("ASTRAL_GREEN", 0xFF23_A55A),
    ("ASTRAL_LIME", 0xFF84_CC16),
    ("ASTRAL_YELLOW", 0xFFF0_B232),
    ("ASTRAL_ORANGE", 0xFFF9_7316),
    ("ASTRAL_RED", 0xFFF2_3F43),
    ("ASTRAL_PINK", 0xFFEC_4899),
    ("ASTRAL_PURPLE", 0xFF8B_5CF6),
    ("ASTRAL_GREY", 0xFF80_848E),
    ("ASTRAL_WHITE", 0xFFFF_FFFF),
    ("ASTRAL_BLACK", 0xFF00_0000),
];

fn swatch(argb: u32) -> String {
    String::from_utf8_lossy(&swatch_uri(argb)).into_owned()
}

fn color_icon(value: &str) -> String {
    parse_color(value.as_bytes()).map_or_else(|| "res://ic_mana_paint_palette".to_owned(), swatch)
}

fn is_color_text(value: &str) -> bool {
    value.is_empty() || parse_color(value.as_bytes()).is_some()
}

fn color_row(entry: &Value) -> Value {
    let value = string(entry, "value");
    let detail = if value.is_empty() {
        tr("ASTRAL_AUTOMATIC").to_owned()
    } else {
        value.clone()
    };
    with(
        row(
            &format!("color.{}", string(entry, "key")),
            &string(entry, "title"),
            &color_icon(&value),
            ROW_LINK,
        ),
        json!({"detail": detail}),
    )
}

fn text_setting_for(plugin: &Value, key: &str) -> Option<Value> {
    array(plugin, "textSettings").into_iter().find(|entry| string(entry, "key") == key)
}

fn split_target(target: &str) -> Option<(&str, &str)> {
    target.rsplit_once(':')
}

fn plugin_color_page(target: &str) -> Value {
    let Some((identifier, key)) = split_target(target) else {
        return plugin_page(target);
    };
    let Some(entry) = plugin_with_id(identifier).and_then(|plugin| text_setting_for(&plugin, key)) else {
        return plugin_page(identifier);
    };
    let value = string(&entry, "value");
    let current = parse_color(value.as_bytes());
    let mut matched = value.is_empty();
    let mut presets = vec![row(
        "swatch.auto",
        tr("ASTRAL_AUTOMATIC"),
        "res://ic_mana_paint_palette",
        if value.is_empty() { ROW_SELECTED } else { ROW_CHOICE },
    )];
    for (name, argb) in COLOR_PRESETS {
        let hex = color_text(argb);
        let selected = current == Some(argb);
        matched = matched || selected;
        presets.push(row(
            &format!("swatch.{}", &hex[1..]),
            tr(name),
            &swatch(argb),
            if selected { ROW_SELECTED } else { ROW_CHOICE },
        ));
    }
    let custom = vec![with(
        row("hex", tr("ASTRAL_HEX_CODE"), &color_icon(&value), ROW_LINK),
        json!({"detail": if matched { tr("ASTRAL_EDIT").to_owned() } else { value.clone() }, "subtitle": tr("ASTRAL_HEX_HINT")}),
    )];
    page(
        &string(&entry, "title"),
        vec![section(tr("ASTRAL_COLORS"), presets), section(tr("ASTRAL_CUSTOM"), custom)],
    )
}

fn plugin_color_action(target: &str, key: &str, changed: &Changed) -> Option<String> {
    let (identifier, setting_key) = split_target(target)?;
    let Some(entry) = plugin_with_id(identifier).and_then(|plugin| text_setting_for(&plugin, setting_key)) else {
        return Some("..".into());
    };
    if key == "swatch.auto" {
        set_text(identifier, setting_key, "");
    } else if let Some(hex) = key.strip_prefix("swatch.") {
        set_text(identifier, setting_key, &format!("#{hex}"));
    } else if key == "hex" && capable("editText") {
        let (identifier, setting_key, changed) = (identifier.to_owned(), setting_key.to_owned(), changed.clone());
        host_reply(
            "editText",
            &json!([string(&entry, "title"), string(&entry, "value"), 9]),
            Arc::new(move |edited: Option<String>| {
                if let Some(edited) = edited.filter(|edited| is_color_text(edited)) {
                    set_text(&identifier, &setting_key, &edited);
                }
                changed();
            }),
        );
    }
    None
}

fn set_text(identifier: &str, key: &str, value: &str) {
    host("setText", &json!([identifier, key, value]));
}

fn format_number(value: f64) -> String {
    if value == value.floor() {
        return format!("{value:.0}");
    }
    general(value)
}

fn trim_fraction(text: &str) -> &str {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text
    }
}

pub fn general(value: f64) -> String {
    if !value.is_finite() {
        return value.to_string();
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    let exponent = value.abs().log10().floor() as i32;
    if !(GENERAL_MIN_EXPONENT..GENERAL_DIGITS).contains(&exponent) {
        let scientific = format!("{:.*e}", (GENERAL_DIGITS - 1) as usize, value);
        let (mantissa, power) = scientific.split_once('e').unwrap_or((&scientific, "0"));
        let power: i32 = power.parse().unwrap_or(0);
        let sign = if power < 0 { '-' } else { '+' };
        return format!("{}e{sign}{:02}", trim_fraction(mantissa), power.abs());
    }
    let decimals = (GENERAL_DIGITS - 1 - exponent).max(0) as usize;
    trim_fraction(&format!("{value:.decimals$}")).to_owned()
}

const GENERAL_DIGITS: i32 = 6;
const GENERAL_MIN_EXPONENT: i32 = -4;

fn number_row(entry: &Value) -> Value {
    let (minimum, step, value) = (number(entry, "min"), number(entry, "step"), number(entry, "value"));
    let steps = ((number(entry, "max") - minimum) / step).round() as i32;
    let position = ((value - minimum) / step).round() as i32;
    with(
        row(
            &format!("number.{}", string(entry, "key")),
            &string(entry, "title"),
            &setting_icon(entry),
            ROW_NUMBER,
        ),
        json!({"detail": format_number(value), "steps": steps, "position": position}),
    )
}

fn setting_row(entry: &Value, text_setting: bool) -> Value {
    let key = string(entry, "key");
    let title = string(entry, "title");
    let notice = string(entry, "notice");
    let mut result = if !notice.is_empty() {
        row(&format!("notice.{key}"), &title, notice_icon(&notice), ROW_INFO)
    } else if flag(entry, "button") {
        with(
            row(&format!("button.{key}"), &title, &setting_icon(entry), ROW_LINK),
            json!({"detail": string(entry, "detail")}),
        )
    } else if text_setting && flag(entry, "color") {
        color_row(entry)
    } else if text_setting {
        with(
            row(&format!("text.{key}"), &title, &setting_icon(entry), ROW_LINK),
            json!({"detail": tr("ASTRAL_EDIT")}),
        )
    } else if flag(entry, "number") {
        number_row(entry)
    } else {
        with(
            row(&format!("setting.{key}"), &title, &setting_icon(entry), ROW_SWITCH),
            json!({"on": flag(entry, "on")}),
        )
    };
    let subtitle = string(entry, "subtitle");
    if !subtitle.is_empty() {
        result["subtitle"] = json!(subtitle);
    }
    result
}

fn notice_icon(tone: &str) -> &'static str {
    match tone {
        "danger" => "res://ic_mana_warning",
        _ => "res://ic_mana_circle_information",
    }
}

fn choice_setting_rows(entry: &Value) -> Vec<Value> {
    array(entry, "options")
        .iter()
        .map(|option| {
            let selected = string(option, "value") == string(entry, "value");
            let mut choice = row(
                &format!("choice.{}.{}", string(entry, "key"), string(option, "value")),
                &string(option, "title"),
                "",
                if selected { ROW_SELECTED } else { ROW_CHOICE },
            );
            let subtitle = string(option, "subtitle");
            if !subtitle.is_empty() {
                choice["subtitle"] = json!(subtitle);
            }
            choice
        })
        .collect()
}

fn selected_option_title(entry: &Value) -> String {
    let value = string(entry, "value");
    array(entry, "options")
        .iter()
        .find(|option| string(option, "value") == value)
        .map(|option| string(option, "title"))
        .unwrap_or(value)
}

fn searchable_choice_row(entry: &Value) -> Value {
    let mut result = with(
        row(
            &format!("pick.{}", string(entry, "key")),
            &string(entry, "title"),
            &setting_icon(entry),
            ROW_LINK,
        ),
        json!({"detail": selected_option_title(entry)}),
    );
    let subtitle = string(entry, "subtitle");
    if !subtitle.is_empty() {
        result["subtitle"] = json!(subtitle);
    }
    result
}

fn choice_query() -> &'static Mutex<String> {
    static QUERY: OnceLock<Mutex<String>> = OnceLock::new();
    QUERY.get_or_init(|| Mutex::new(String::new()))
}

fn current_choice_query() -> String {
    choice_query().lock().map(|query| query.clone()).unwrap_or_default()
}

fn set_choice_query(text: &str) {
    if let Ok(mut query) = choice_query().lock() {
        *query = text.trim().to_owned();
    }
}

fn option_matches(option: &Value, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let needle = query.to_lowercase();
    ["title", "subtitle", "value"]
        .iter()
        .any(|field| string(option, field).to_lowercase().contains(&needle))
}

fn choice_setting_for(identifier: &str, key: &str) -> Option<Value> {
    array(&plugin_with_id(identifier)?, "switches")
        .into_iter()
        .find(|entry| string(entry, "key") == key)
}

fn plugin_choice_page(target: &str) -> Value {
    let Some((identifier, key)) = split_target(target) else {
        return plugin_page(target);
    };
    let Some(entry) = choice_setting_for(identifier, key) else {
        return plugin_settings_page(identifier);
    };
    let query = current_choice_query();
    let search = with(
        row("search", tr("ASTRAL_SEARCH"), &mana_asset("MagnifyingGlassIcon"), ROW_LINK),
        json!({"detail": if query.is_empty() { tr("ASTRAL_EDIT").to_owned() } else { query.clone() }}),
    );
    let mut matches: Vec<Value> = choice_setting_rows(&entry)
        .into_iter()
        .zip(array(&entry, "options"))
        .filter(|(_, option)| option_matches(option, &query))
        .map(|(choice, _)| choice)
        .collect();
    if matches.is_empty() {
        matches.push(row("none", tr("ASTRAL_NO_MATCHES"), "", ROW_INFO));
    }
    page(
        &string(&entry, "title"),
        vec![
            section(tr("ASTRAL_SEARCH"), vec![search]),
            section(&string(&entry, "title"), matches),
        ],
    )
}

fn plugin_choice_action(target: &str, key: &str, changed: &Changed) -> Option<String> {
    let (identifier, setting_key) = split_target(target)?;
    choice_setting_for(identifier, setting_key)?;
    if key == "search" && capable("editText") {
        let changed = changed.clone();
        host_reply(
            "editText",
            &json!([tr("ASTRAL_SEARCH"), current_choice_query(), 64]),
            Arc::new(move |edited: Option<String>| {
                if let Some(edited) = edited {
                    set_choice_query(&edited);
                }
                changed();
            }),
        );
        return None;
    }
    let value = key.strip_prefix(&format!("choice.{setting_key}."))?;
    host("setChoice", &json!([identifier, setting_key, value]));
    set_choice_query("");
    Some("..".into())
}

fn plugin_settings_page(identifier: &str) -> Value {
    let Some(plugin) = plugin_with_id(identifier) else {
        return plugin_page(identifier);
    };
    let mut entries: Vec<(Value, bool)> = Vec::new();
    entries.extend(array(&plugin, "switches").into_iter().map(|entry| (entry, false)));
    entries.extend(array(&plugin, "textSettings").into_iter().map(|entry| (entry, true)));
    entries.extend(array(&plugin, "settingsButtons").into_iter().map(|entry| (entry, false)));
    entries.extend(array(&plugin, "settingsNotices").into_iter().map(|entry| (entry, false)));
    entries.sort_by(|left, right| {
        number(&left.0, "order")
            .partial_cmp(&number(&right.0, "order"))
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    let mut order: Vec<String> = Vec::new();
    let mut grouped: HashMap<String, Vec<Value>> = HashMap::new();
    let mut titles: HashMap<String, String> = HashMap::new();
    for (entry, text_setting) in &entries {
        if !text_setting && flag(entry, "searchable") {
            let name = Some(string_or(entry, "section", tr("ASTRAL_SETTINGS")))
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| tr("ASTRAL_SETTINGS").into());
            if !grouped.contains_key(&name) {
                grouped.insert(name.clone(), Vec::new());
                order.push(name.clone());
            }
            grouped.entry(name).or_default().push(searchable_choice_row(entry));
            continue;
        }
        if !text_setting && !array(entry, "options").is_empty() {
            let choice = format!("choice:{}", string(entry, "key"));
            grouped.insert(choice.clone(), choice_setting_rows(entry));
            titles.insert(choice.clone(), string(entry, "title"));
            order.push(choice);
            continue;
        }
        let name = Some(string_or(entry, "section", tr("ASTRAL_SETTINGS")))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| tr("ASTRAL_SETTINGS").into());
        if !grouped.contains_key(&name) {
            grouped.insert(name.clone(), Vec::new());
            order.push(name.clone());
        }
        grouped.entry(name).or_default().push(setting_row(entry, *text_setting));
    }
    let mut sections: Vec<Value> = order
        .iter()
        .map(|name| section(titles.get(name).unwrap_or(name), grouped.get(name).cloned().unwrap_or_default()))
        .collect();
    sections.push(section(tr("ASTRAL_MANAGE"), vec![reset_row()]));
    page(&string(&plugin, "name"), sections)
}

fn choice_rows(items: &[Value], active: &str, prefix: &str, icon: &str) -> Vec<Value> {
    items
        .iter()
        .map(|item| {
            let id = string(item, "id");
            let mut choice = row(
                &format!("{prefix}{id}"),
                &string(item, "name"),
                icon,
                if id == active { ROW_SELECTED } else { ROW_CHOICE },
            );
            if let Some(description) = item.get("description").filter(|description| description.is_string()) {
                choice["subtitle"] = description.clone();
            }
            choice
        })
        .collect()
}

fn icon_pack_rows() -> Vec<Value> {
    let active_pack = host_text("activeIconPack");
    host_list("iconPacks")
        .iter()
        .map(|pack| {
            let id = string(pack, "id");
            let mut choice = row(
                &format!("icon-pack.{id}"),
                &string(pack, "name"),
                "res://ic_mana_image",
                if id == active_pack { ROW_SELECTED } else { ROW_CHOICE },
            );
            let description = string(pack, "description");
            let count = number(pack, "count") as i64;
            choice["subtitle"] = json!(if count != 0 {
                format!("{description} · {count} icons")
            } else {
                description
            });
            choice
        })
        .collect()
}

fn installed_version(identifier: &str, kind: &str) -> Option<String> {
    let listed = match kind {
        "theme" => "themes",
        "icon-pack" => "iconPacks",
        "emoji-pack" => "emojiPacks",
        "font-pack" => "fontPacks",
        _ => "",
    };
    if !listed.is_empty() {
        return host_list(listed)
            .iter()
            .find(|entry| string(entry, "id") == identifier)
            .map(|entry| string(entry, "version"));
    }
    plugin_with_id(identifier).map(|plugin| string(&plugin, "version"))
}

fn install_status(identifier: &str) -> Option<String> {
    host("installStatus", &json!([identifier])).as_str().map(str::to_owned)
}

fn package_icon(package: &Value, identifier: &str) -> String {
    if let Some(plugin) = plugin_with_id(identifier) {
        return plugin_icon(&plugin);
    }
    let icon = string(package, "icon");
    if !icon.is_empty() {
        mana_asset(&icon)
    } else {
        "res://ic_mana_puzzle_piece_plus".into()
    }
}

fn check_row(key: &str, title: &str) -> Value {
    let status = match host_text("catalogState").as_str() {
        "loading" => json!({"detail": tr("ASTRAL_LOADING_THE_CATALOG")}),
        "failed" => json!({"detail": tr("ASTRAL_COULD_NOT_LOAD_THE_CATALOG"), "subtitle": host_text("catalogError")}),
        _ => json!({}),
    };
    with(row(key, title, "res://ic_mana_refresh", ROW_LINK), status)
}

fn catalog() -> Value {
    let value = host("catalog", &json!([]));
    if value.is_object() { value } else { json!({}) }
}

fn package_card(package: &Value, kind: &str) -> Value {
    let identifier = string(package, "id");
    let installed = installed_version(&identifier, kind);
    let newer = installed
        .as_ref()
        .is_some_and(|installed| version_is_newer(&string(package, "version"), installed));
    let status = install_status(&identifier);
    let action = status.clone().unwrap_or_else(|| match &installed {
        None => tr("ASTRAL_GET").into(),
        Some(_) if newer => tr("ASTRAL_UPDATE").into(),
        Some(_) => tr("ASTRAL_INSTALLED").into(),
    });
    let icon = match kind {
        "theme" => "res://ic_mana_paint_palette".to_owned(),
        "icon-pack" => "res://ic_mana_image".to_owned(),
        "emoji-pack" => "res://ic_mana_reaction".to_owned(),
        "font-pack" => "res://ic_mana_letters".to_owned(),
        _ => package_icon(package, &identifier),
    };
    json!({
        "key": format!("{kind}.{identifier}"),
        "title": string(package, "name"),
        "authors": author_names(package),
        "avatars": author_avatars(package),
        "description": string(package, "description"),
        "version": format!("v{}", string(package, "version")),
        "icon": icon,
        "action": action,
        "actionPrimary": status.is_none() && (installed.is_none() || newer),
    })
}

fn market_kind() -> String {
    let current = MARKET_KIND.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
    if current.is_empty() { "plugin".into() } else { current }
}

fn marketplace_page() -> Value {
    let packages = catalog();
    let current = market_kind();
    let counts = |kind: &str| array(&packages, &format!("{kind}s")).len().to_string();
    let chips: Vec<Value> = MARKET_KINDS
        .iter()
        .map(|(kind, title)| {
            json!({
                "key": format!("market.{kind}"),
                "title": tr_with(title, &[("count", counts(kind))]),
                "selected": current == *kind,
            })
        })
        .collect();
    let cards: Vec<Value> = by_name(array(&packages, &format!("{current}s")))
        .iter()
        .map(|package| package_card(package, &current))
        .collect();
    let mut result = page(
        tr("ASTRAL_MARKETPLACE"),
        vec![
            section(
                tr("ASTRAL_SOURCE"),
                vec![
                    with(
                        row("catalog-url", tr("ASTRAL_CATALOG"), "res://ic_mana_link", ROW_INFO),
                        json!({"subtitle": host_text("catalogURL")}),
                    ),
                    check_row("refresh", tr("ASTRAL_REFRESH")),
                ],
            ),
            section(tr("ASTRAL_REPOSITORIES"), repository_rows()),
        ],
    );
    result["toolbar"] = json!({"chips": chips});
    result["cards"] = Value::Array(cards);
    result
}

fn repository_rows() -> Vec<Value> {
    crate::plugins::repositories::trusted()
        .iter()
        .map(|repository| {
            let subtitle = tr_with(
                "ASTRAL_REPOSITORY_SUBTITLE",
                &[("fingerprint", crate::plugins::repositories::fingerprint(&repository.key))],
            );
            with(
                row(
                    &format!("repository.{}", repository.url),
                    &repository.name,
                    "res://ic_mana_shop",
                    ROW_ACTION,
                ),
                json!({"subtitle": subtitle}),
            )
        })
        .collect()
}

fn remove_repository(url: &str) {
    let remaining = crate::plugins::repositories::removed(crate::plugins::repositories::trusted(), url);
    store_setting(
        crate::plugins::repositories::SETTING,
        crate::plugins::repositories::encode(&remaining),
    );
    crate::plugins::marketplace::refresh_catalog();
}

fn api_supported(package: &Value) -> bool {
    let wanted = string(package, "min_api_version");
    wanted.is_empty() || crate::plugins::package::ApiVersion::parse(&wanted).is_some_and(|wanted| wanted <= crate::lua::API_VERSION)
}

pub fn reinstall_plugin(identifier: &str) -> bool {
    if !capable("installPackage") {
        return false;
    }
    let Some(package) = catalog_package("plugin", identifier).filter(api_supported) else {
        return false;
    };
    host_with("installPackage", &json!([package, "plugin"]), std::sync::Arc::new(|| {}));
    true
}

fn pending_updates() -> Vec<(Value, &'static str)> {
    let packages = catalog();
    let mut pending = Vec::new();
    for kind in ["plugin", "theme"] {
        for package in array(&packages, &format!("{kind}s")) {
            if !api_supported(&package) {
                continue;
            }
            if installed_version(&string(&package, "id"), kind)
                .is_some_and(|installed| version_is_newer(&string(&package, "version"), &installed))
            {
                pending.push((package, kind));
            }
        }
    }
    pending
}

fn auto_updates() -> bool {
    with_settings(true, |settings| settings.get_boolean("astral", "auto-update", true))
}

const UPDATE_NOTIFICATIONS: &str = "update-notifications";
const UPDATES_LINK: &str = "astral://settings/updates";

fn update_notifications() -> bool {
    with_settings(true, |settings| settings.get_boolean("astral", UPDATE_NOTIFICATIONS, true))
}

fn post_update_notification(version: &str) {
    if !update_notifications() {
        return;
    }
    let title = tr_with("ASTRAL_UPDATE_AVAILABLE", &[("version", version.to_owned())]);
    let payload = json!({ "body": tr("ASTRAL_UPDATE_NOTIFICATION_BODY"), "link": UPDATES_LINK }).to_string();
    crate::app::host::request(crate::app::host::Request::Notify {
        delay_ms: 0,
        title: &title,
        payload: &payload,
    });
}

fn latest_astral_version() -> String {
    catalog()
        .get("astral")
        .filter(|astral| astral.is_object())
        .map(|astral| string(astral, "version"))
        .unwrap_or_default()
}

fn notice_astral_update() {
    let latest = latest_astral_version();
    if latest.is_empty() || !version_is_newer(&latest, &version()) || !has_settings() {
        return;
    }
    if with_settings(None, |settings| settings.get_string("astral", "update-notice")).as_deref() == Some(latest.as_str()) {
        return;
    }
    store_setting("update-notice", json!(latest));
    post_update_notification(&latest);
    host(
        "notify",
        &json!([
            tr_with("ASTRAL_UPDATE_AVAILABLE", &[("version", latest.to_string())]),
            tr("ASTRAL_SEE_SETTINGS_ASTRAL_UPDATES")
        ]),
    );
}

fn install_pending_updates(changed: &Changed) {
    if !capable("installPackage") {
        return;
    }
    for (package, kind) in pending_updates() {
        host_with("installPackage", &json!([package, kind]), changed.clone());
    }
}

fn catalog_refreshed(changed: &Changed) {
    if host_text("catalogState") == "loading" {
        changed();
        return;
    }
    if auto_updates() {
        install_pending_updates(changed);
    }
    notice_astral_update();
    changed();
}

fn last_catalog_refresh() -> i64 {
    with_settings(None, |settings| settings.get("astral", "catalog-refreshed-at"))
        .and_then(|value| value.as_i64())
        .unwrap_or(0)
}

fn astral_status() -> String {
    let latest = latest_astral_version();
    if latest.is_empty() {
        tr("ASTRAL_UNKNOWN").to_owned()
    } else if version_is_newer(&latest, &version()) {
        tr_with("ASTRAL_UPDATE_TO", &[("version", latest.to_string())])
    } else {
        tr("ASTRAL_UP_TO_DATE").to_owned()
    }
}

fn addon_update_rows() -> Vec<Value> {
    let mut addons: Vec<Value> = pending_updates()
        .iter()
        .map(|(package, kind)| {
            let identifier = string(package, "id");
            let status = install_status(&identifier).unwrap_or_else(|| format!("v{}", string(package, "version")));
            with(
                row(
                    &format!("{kind}.{identifier}"),
                    &string(package, "name"),
                    "res://ic_mana_cloud_download",
                    ROW_LINK,
                ),
                json!({"detail": status, "subtitle": tr_with("ASTRAL_INSTALLED_VERSION", &[("version", installed_version(&identifier, kind).unwrap_or_default())])}),
            )
        })
        .collect();
    if addons.len() > 1 {
        addons.push(row("update-all", tr("ASTRAL_UPDATE_ALL"), "res://ic_mana_download", ROW_LINK));
    }
    if addons.is_empty() {
        addons.push(row(
            "current",
            tr("ASTRAL_EVERYTHING_IS_UP_TO_DATE"),
            "res://ic_mana_circle_check",
            ROW_INFO,
        ));
    }
    addons
}

fn catalog_package(kind: &str, identifier: &str) -> Option<Value> {
    array(&catalog(), &format!("{kind}s"))
        .into_iter()
        .find(|package| string(package, "id") == identifier)
}

fn install_from_key(key: &str, changed: &Changed) {
    let Some((kind, identifier)) = key.split_once('.') else { return };
    if !capable("installPackage") {
        return;
    }
    let Some(package) = catalog_package(kind, identifier).filter(api_supported) else {
        return;
    };
    let installed = installed_version(identifier, kind);
    if installed.is_none_or(|installed| version_is_newer(&string(&package, "version"), &installed)) {
        host_with("installPackage", &json!([package, kind]), changed.clone());
    }
}

pub struct LinkedPackage {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub byline: String,
}

pub fn link_package(kind: &str, identifier: &str) -> Option<LinkedPackage> {
    let package = catalog_package(kind, identifier)?;
    let authors: Vec<String> = array(&package, "authors")
        .iter()
        .map(|author| string(author, "name"))
        .filter(|name| !name.is_empty())
        .collect();
    let version = string(&package, "version");
    let byline = [
        authors.join(", "),
        if version.is_empty() { String::new() } else { format!("v{version}") },
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    Some(LinkedPackage {
        name: string(&package, "name"),
        description: string(&package, "description"),
        icon: if kind == "plugin" {
            mana_asset(&string(&package, "icon"))
        } else {
            link_kind_icon(kind).to_owned()
        },
        byline,
    })
}

fn link_kind_icon(kind: &str) -> &'static str {
    match kind {
        "theme" => "res://ic_mana_paint_palette",
        "icon-pack" => "res://ic_mana_image",
        "emoji-pack" => "res://ic_mana_reaction",
        "font-pack" => "res://ic_mana_letters",
        _ => "res://astral_plug",
    }
}

pub fn install_linked(kind: &str, identifier: &str, done: Changed) {
    let finished: Changed = Arc::new(move || {
        crate::settings::navigator::refresh();
        done();
    });
    install_from_key(&format!("{kind}.{identifier}"), &finished);
}

pub fn install_package(package: &Value, kind: &str, done: Changed) {
    let finished: Changed = Arc::new(move || {
        crate::settings::navigator::refresh();
        done();
    });
    if capable("installPackage") {
        host_with("installPackage", &json!([package, kind]), finished);
    }
}

pub fn linked_installed(kind: &str, identifier: &str) -> bool {
    installed_version(identifier, kind).is_some()
}

fn set_enabled(identifier: &str, enabled: bool) {
    host("setEnabled", &json!([identifier, enabled]));
}

fn toggle_enabled(identifier: &str, plugin: &Value) {
    if flag(plugin, "internal") && !flag(plugin, "failed") {
        return;
    }
    set_enabled(identifier, flag(plugin, "failed") || !flag(plugin, "enabled"));
}

fn plugin_action(identifier: &str, key: &str, changed: &Changed) -> Option<String> {
    let Some(plugin) = plugin_with_id(identifier) else {
        return Some("..".into());
    };
    if key == "switch.enabled" || key == "retry" {
        toggle_enabled(identifier, &plugin);
    } else if key == "switch.full-access" && flag(&plugin, "wantsFullAccess") && !flag(&plugin, "internal") {
        if setting("developer-mode") {
            toggle(&crate::lua::host::full_access_key(identifier));
            // Restart so the plugin comes back with (or without) full access.
            if plugin_enabled(&plugin) {
                set_enabled(identifier, true);
            }
        }
        changed();
    } else if let Some(setting_key) = key.strip_prefix("switch.setting.") {
        for entry in array(&plugin, "switches")
            .iter()
            .filter(|entry| string(entry, "key") == setting_key)
        {
            host("setSwitch", &json!([identifier, setting_key, !flag(entry, "on")]));
        }
    } else if let Some(button) = key.strip_prefix("button.") {
        host("pressSettingsButton", &json!([identifier, button]));
        changed();
    } else if let Some(rest) = key.strip_prefix("number.") {
        if let Some((setting_key, position)) = rest.rsplit_once('=') {
            let position = leading_integer(position);
            for entry in array(&plugin, "switches")
                .iter()
                .filter(|entry| flag(entry, "number") && string(entry, "key") == setting_key)
            {
                host(
                    "setNumber",
                    &json!([
                        identifier,
                        setting_key,
                        number(entry, "min") + position as f64 * number(entry, "step")
                    ]),
                );
            }
        }
    } else if let Some(setting_key) = key.strip_prefix("text.") {
        if capable("editText")
            && let Some(entry) = array(&plugin, "textSettings")
                .into_iter()
                .find(|entry| string(entry, "key") == setting_key)
        {
            let maximum = number(&entry, "maxLength").max(0.0) as usize;
            let (identifier, setting_key, changed) = (identifier.to_owned(), setting_key.to_owned(), changed.clone());
            host_reply(
                "editText",
                &json!([string(&entry, "title"), string(&entry, "value"), maximum]),
                Arc::new(move |edited: Option<String>| {
                    if let Some(edited) = edited {
                        set_text(&identifier, &setting_key, &edited);
                    }
                    changed();
                }),
            );
        }
    } else if let Some(setting_key) = key.strip_prefix("color.") {
        return Some(format!("{PLUGIN_COLOR_ROUTE}{identifier}:{setting_key}"));
    } else if let Some(setting_key) = key.strip_prefix("pick.") {
        set_choice_query("");
        return Some(format!("{PLUGIN_CHOICE_ROUTE}{identifier}:{setting_key}"));
    } else if let Some(rest) = key.strip_prefix("choice.") {
        if let Some((setting_key, value)) = rest.split_once('.') {
            host("setChoice", &json!([identifier, setting_key, value]));
        }
    } else if key == "reset" {
        host("resetSettings", &json!([identifier]));
    } else if key == "uninstall" && !flag(&plugin, "internal") {
        let directory = std::path::PathBuf::from(string(&plugin, "directory"));
        let _ = std::fs::remove_dir_all(&directory);
        if let Some(root) = directory.parent() {
            crate::plugins::rollback::forget(root, identifier);
        }
        crate::support::image_cache::forget_owner(identifier);
        host("removeStorage", &json!([identifier]));
        host("remove", &json!([identifier]));
        host("rescan", &json!([]));
        changed();
        return Some("..".into());
    }
    None
}

fn leading_integer(text: &str) -> i64 {
    let trimmed = text.trim_start();
    let sign = if trimmed.starts_with('-') { -1 } else { 1 };
    let digits: String = trimmed
        .trim_start_matches(['-', '+'])
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse::<i64>().map_or(0, |value| value * sign)
}

pub fn catalog_refresh_due(now: i64, last: i64) -> bool {
    last <= 0 || now < last || now - last >= CATALOG_REFRESH_SECONDS
}

pub fn refresh_catalog_if_due(now: i64, force: bool, changed: Changed) {
    if !capable("refreshCatalog") || (!force && !catalog_refresh_due(now, last_catalog_refresh())) {
        return;
    }
    store_setting("catalog-refreshed-at", json!(now));
    host_with("refreshCatalog", &json!([]), Arc::new(move || catalog_refreshed(&changed)));
}

fn check_for_updates(changed: Changed) {
    if host_text("catalogState") == "loading" {
        host("notify", &json!([tr("ASTRAL_CHECK_FOR_UPDATES"), tr("ASTRAL_LOADING_THE_CATALOG")]));
        return;
    }
    let completion_shown = std::sync::atomic::AtomicBool::new(false);
    refresh_catalog_if_due(
        crate::support::bridge::epoch_ms() / 1000,
        true,
        Arc::new(move || {
            if host_text("catalogState") != "loading" && !completion_shown.swap(true, std::sync::atomic::Ordering::Relaxed) {
                let message = if !host_text("catalogError").is_empty() {
                    tr("ASTRAL_COULD_NOT_LOAD_THE_CATALOG")
                } else if pending_updates().is_empty() && !version_is_newer(&latest_astral_version(), &version()) {
                    tr("ASTRAL_EVERYTHING_IS_UP_TO_DATE")
                } else {
                    tr("ASTRAL_UPDATE_CHECK_COMPLETE")
                };
                host("notify", &json!([tr("ASTRAL_CHECK_FOR_UPDATES"), message]));
            }
            changed();
        }),
    );
}

pub fn category() -> Value {
    json!({"title": "astral", "rows": [
        {"key": "general", "title": "astral", "icon": "res://astral_logo"},
        {"key": "plugins", "title": tr("ASTRAL_PLUGINS"), "icon": "res://ic_mana_puzzle_piece"},
        {"key": "design", "title": tr("ASTRAL_DESIGN"), "icon": "res://ic_mana_paint_palette"},
        {"key": "marketplace", "title": tr("ASTRAL_MARKETPLACE"), "icon": "res://ic_mana_shop"},
        {"key": "updates", "title": tr("ASTRAL_UPDATES"), "icon": "res://ic_mana_download"},
    ]})
}

pub fn version_is_newer(candidate: &str, installed: &str) -> bool {
    if candidate.is_empty() {
        return false;
    }
    if installed.is_empty() {
        return true;
    }
    match (semantic_version(candidate), semantic_version(installed)) {
        (Some(candidate), Some(installed)) => candidate.cmp_precedence(&installed).is_gt(),
        _ => naturally_newer(candidate, installed),
    }
}

fn semantic_version(text: &str) -> Option<semver::Version> {
    semver::Version::parse(text.trim().trim_start_matches('v')).ok()
}

fn naturally_newer(candidate: &str, installed: &str) -> bool {
    let (left, right) = (candidate.as_bytes(), installed.as_bytes());
    let (mut left_index, mut right_index) = (0, 0);
    while left_index < left.len() || right_index < right.len() {
        if left_index < left.len() && right_index < right.len() && left[left_index].is_ascii_digit() && right[right_index].is_ascii_digit()
        {
            let left_end = left_index + left[left_index..].iter().take_while(|byte| byte.is_ascii_digit()).count();
            let right_end = right_index + right[right_index..].iter().take_while(|byte| byte.is_ascii_digit()).count();
            let left_value = digits_value(&left[left_index..left_end]);
            let right_value = digits_value(&right[right_index..right_end]);
            if left_value != right_value {
                return left_value > right_value;
            }
            (left_index, right_index) = (left_end, right_end);
            continue;
        }
        if left_index >= left.len() {
            return false;
        }
        if right_index >= right.len() {
            return true;
        }
        if left[left_index] != right[right_index] {
            return left[left_index] > right[right_index];
        }
        left_index += 1;
        right_index += 1;
    }
    false
}

fn digits_value(digits: &[u8]) -> u64 {
    std::str::from_utf8(digits)
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(u64::MAX)
}

pub fn model(route: &str) -> Value {
    let context = context();
    if route == "general" {
        return declared_page("general", context);
    }
    if route == "plugins" || route.is_empty() {
        return plugins_page();
    }
    if let Some(target) = route.strip_prefix(PLUGIN_COLOR_ROUTE) {
        return plugin_color_page(target);
    }
    if let Some(target) = route.strip_prefix(PLUGIN_CHOICE_ROUTE) {
        return plugin_choice_page(target);
    }
    if let Some(identifier) = route.strip_prefix(PLUGIN_SETTINGS_ROUTE) {
        return plugin_settings_page(identifier);
    }
    if let Some(identifier) = route.strip_prefix(PLUGIN_ROUTE) {
        return plugin_page(identifier);
    }
    match route {
        "design" => declared_page("design", context),
        "marketplace" => marketplace_page(),
        "updates" => declared_page("updates", context),
        "crashes" => crashes_page(),
        _ => page("astral", Vec::new()),
    }
}

fn simple(method: &str, arguments: &Value) -> Option<String> {
    host(method, arguments);
    None
}

pub fn action(route: &str, key: &str, changed: Changed) -> Option<String> {
    if let Some(target) = route.strip_prefix(PLUGIN_COLOR_ROUTE) {
        return plugin_color_action(target, key, &changed);
    }
    if let Some(target) = route.strip_prefix(PLUGIN_CHOICE_ROUTE) {
        return plugin_choice_action(target, key, &changed);
    }
    if let Some(identifier) = route.strip_prefix(PLUGIN_SETTINGS_ROUTE) {
        return plugin_action(identifier, key, &changed);
    }
    if let Some(identifier) = route.strip_prefix(PLUGIN_ROUTE) {
        return plugin_action(identifier, key, &changed);
    }
    if key == "browse" {
        return Some("marketplace".into());
    }
    if key == "crashes" {
        host("refreshCrashIssues", &json!([]));
        return Some("crashes".into());
    }
    if key == "switch.crash-reports" {
        toggle("crash-reports");
        return simple("sendPendingCrashes", &json!([]));
    }
    if key == "crash-clear" {
        return simple("clearCrashReports", &json!([]));
    }
    if let Some(index) = key.strip_prefix("crash-disable.") {
        disable_blamed_plugin(leading_integer(index).max(0) as usize);
        return None;
    }
    if let Some(identifier) = key.strip_prefix("switch.plugin.") {
        if let Some(plugin) = plugin_with_id(identifier) {
            toggle_enabled(identifier, &plugin);
        }
        return None;
    }
    if let Some(identifier) = key.strip_prefix("settings.plugin.") {
        return Some(format!("{PLUGIN_SETTINGS_ROUTE}{identifier}"));
    }
    if let Some(identifier) = key.strip_prefix("more.plugin.") {
        return Some(format!("{PLUGIN_ROUTE}{identifier}"));
    }
    if let Some(current) = key.strip_prefix("filter.") {
        *FILTER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = current.to_owned();
        return None;
    }
    match key {
        "import-unbound-theme" => {
            if capable("editText") {
                host_reply(
                    "editText",
                    &json!([tr("ASTRAL_IMPORT_THEME_PROMPT"), "", IMPORT_THEME_LIMIT]),
                    Arc::new(move |edited: Option<String>| {
                        let Some(source) = edited.filter(|source| !source.trim().is_empty()) else {
                            return;
                        };
                        // Downloading and converting can take a moment; keep it off the caller.
                        std::thread::spawn(move || match crate::app::import_theme(&source) {
                            Ok(name) => {
                                host("notify", &json!([tr_with("ASTRAL_THEME_IMPORTED", &[("name", name)]), ""]));
                            }
                            Err(error) => {
                                host("notify", &json!([tr("ASTRAL_THEME_IMPORT_FAILED"), error]));
                            }
                        });
                    }),
                );
            }
            return None;
        }
        "export-backup" => return simple("exportBackup", &json!([])),
        "whats-new" => return simple("openChangelog", &json!([])),
        "sync" => return simple("toggleSync", &json!([])),
        "import-backup" => {
            host_with("importBackup", &json!([]), changed);
            return None;
        }
        "switch.developer-mode" => {
            toggle("developer-mode");
            for plugin in plugins()
                .iter()
                .filter(|plugin| flag(plugin, "enabled") && (!flag(plugin, "signed") || flag(plugin, "wantsFullAccess")))
            {
                set_enabled(&string(plugin, "id"), true);
            }
            return None;
        }
        "switch.auto-update" => {
            if has_settings() {
                store_setting("auto-update", json!(!auto_updates()));
            }
            return None;
        }
        "switch.update-notifications" => {
            if has_settings() {
                store_setting(UPDATE_NOTIFICATIONS, json!(!update_notifications()));
            }
            return None;
        }
        "switch.staff-devtools" => {
            toggle("staff-devtools");
            return simple("restartGatewaySession", &json!([]));
        }
        "switch.fps-overlay" => {
            toggle("fps-overlay");
            return simple("fpsOverlay", &json!([setting("fps-overlay")]));
        }
        "switch.safe-mode" => {
            toggle("safe-mode");
            return None;
        }
        "soft-restart" => return simple("softRestart", &json!([])),
        "reload" => {
            for plugin in plugins().iter().filter(|plugin| flag(plugin, "enabled")) {
                set_enabled(&string(plugin, "id"), true);
            }
            return None;
        }
        "refresh" => {
            if route == "updates" {
                check_for_updates(changed);
            } else {
                refresh_catalog_if_due(crate::support::bridge::epoch_ms() / 1000, true, changed);
            }
            return None;
        }
        "update-all" => {
            install_pending_updates(&changed);
            return None;
        }
        _ => {}
    }
    if let Some(index) = key.strip_prefix("report.") {
        return simple("openReport", &json!([leading_integer(index).max(0)]));
    }
    if route == "design" {
        if let Some(pack) = key.strip_prefix("emoji-pack.") {
            return simple("selectEmojiPack", &json!([pack]));
        }
        if let Some(pack) = key.strip_prefix("font-pack.") {
            return simple("selectFontPack", &json!([pack]));
        }
        if key == "switch.emoji-animated" {
            let animated = host("emojiAnimated", &json!([])).as_bool().unwrap_or(false);
            return simple("setEmojiAnimated", &json!([!animated]));
        }
        if let Some(pack) = key.strip_prefix("icon-pack.") {
            return simple("selectIconPack", &json!([pack]));
        }
        if let Some(theme) = key.strip_prefix("theme.") {
            return simple("applyTheme", &json!([theme]));
        }
    }
    if route == "marketplace"
        && let Some(url) = key.strip_prefix("repository.")
    {
        remove_repository(url);
        return None;
    }
    if route == "marketplace"
        && let Some(kind) = key.strip_prefix("market.")
    {
        *MARKET_KIND.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = kind.to_owned();
        return None;
    }
    if route == "marketplace" || route == "updates" {
        install_from_key(key, &changed);
    }
    None
}

pub fn configure(host: Option<HostCall>, settings: *const AstralSettingsHandle, version: String) {
    let mut platform = PLATFORM.write().unwrap_or_else(|poisoned| poisoned.into_inner());
    *platform = Platform {
        host,
        settings: settings as usize,
        version,
    };
}

fn json_string(value: &Value) -> AstralRustString {
    AstralRustString::new(value.to_string().into_bytes())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_settings_pages_configure(
    host: Option<HostCall>,
    settings: *const AstralSettingsHandle,
    version: *const c_char,
    version_length: usize,
) {
    configure(host, settings, text(version, version_length));
}

#[unsafe(no_mangle)]
pub extern "C" fn astral_settings_pages_category() -> AstralRustString {
    json_string(&category())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_settings_pages_model(route: *const c_char, length: usize) -> AstralRustString {
    json_string(&model(&text(route, length)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_settings_pages_action(
    route: *const c_char,
    route_length: usize,
    key: *const c_char,
    key_length: usize,
    changed: AstralCallback,
) -> AstralRustString {
    optional(action(&text(route, route_length), &text(key, key_length), adopt_changed(changed)).map(String::into_bytes))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_settings_pages_version_is_newer(
    candidate: *const c_char,
    candidate_length: usize,
    installed: *const c_char,
    installed_length: usize,
) -> c_int {
    c_int::from(version_is_newer(
        &text(candidate, candidate_length),
        &text(installed, installed_length),
    ))
}

#[unsafe(no_mangle)]
pub extern "C" fn astral_settings_pages_catalog_refresh_due(now: i64, last: i64) -> c_int {
    c_int::from(catalog_refresh_due(now, last))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_settings_pages_refresh_catalog_if_due(now: i64, force: c_int, changed: AstralCallback) {
    refresh_catalog_if_due(now, force != 0, adopt_changed(changed));
}
