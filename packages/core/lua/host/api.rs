use crate::lua::enums::{Relationship, ScrollAlign};
use crate::plugins::capability::Capability;
use core::ffi::c_int;
use std::sync::{OnceLock, RwLock};

use serde_json::Value;

use crate::discord::cache as discord;
use crate::lua::api::{self as lua, LuaState};
use crate::lua::json::{push_array_metatable, push_json, to_json};
use crate::plugins::files::{self as plugin_files, Written};
use crate::plugins::storage::{self as plugin_storage, Storage};
use crate::support::bridge::epoch_ms;

const STORAGE_LIMIT: usize = 512 << 10;
const MAXIMUM_JSON_TEXT: usize = 4 << 20;

static STORAGE_PATH: RwLock<String> = RwLock::new(String::new());
static STORAGE: OnceLock<Storage> = OnceLock::new();

pub type Outcome = Result<c_int, String>;

unsafe fn identifier(state: *mut LuaState) -> String {
    let plugin = crate::lua::host::plugin_of(state);
    if plugin.is_null() {
        String::new()
    } else {
        unsafe { (*plugin).identifier().to_owned() }
    }
}

unsafe fn directory(state: *mut LuaState) -> String {
    let plugin = crate::lua::host::plugin_of(state);
    if plugin.is_null() {
        String::new()
    } else {
        unsafe { (*plugin).package.directory.clone() }
    }
}

use crate::lua::host::Platform;

fn platform_call(method: &str, arguments: &Value) -> Platform {
    crate::lua::host::platform(method, arguments)
}

fn platform_flag(method: &str, arguments: &Value) -> bool {
    crate::lua::host::platform_flag(method, arguments)
}

pub unsafe fn has_permission(state: *mut LuaState, capability: Capability) -> bool {
    let plugin = crate::lua::host::plugin_of(state);
    !plugin.is_null() && unsafe { (*plugin).unrestricted || (*plugin).permissions.contains(&capability) }
}

pub unsafe fn require_permission(state: *mut LuaState, capability: Capability) -> Result<(), String> {
    if unsafe { has_permission(state, capability) } {
        Ok(())
    } else {
        Err(format!("permission '{}' is not declared in manifest.toml", capability.value()))
    }
}

pub unsafe fn require_internal(state: *mut LuaState, call: &str) -> Result<(), String> {
    unsafe { require_permission(state, Capability::Internal) }?;
    let plugin = crate::lua::host::plugin_of(state);
    if !plugin.is_null() && unsafe { (*plugin).internal || (*plugin).unrestricted } {
        Ok(())
    } else {
        Err(format!("{call} is only available to astral's internal plugins"))
    }
}

pub fn set_storage_path(path: &str) {
    *STORAGE_PATH.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = path.to_owned();
}

pub fn remove_storage(identifier: &str) {
    storage().remove_all(identifier);
    if let Some(root) = files_root() {
        plugin_files::remove_all(&root, identifier);
    }
}

fn files_root() -> Option<std::path::PathBuf> {
    let path = STORAGE_PATH.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
    std::path::Path::new(&path).parent().map(|parent| parent.join("plugin-files"))
}

pub fn storage_usage(identifier: &str) -> (u64, u64) {
    let files = files_root().map_or(0, |root| plugin_files::used(&root, identifier));
    (
        storage().used(identifier) as u64 + files,
        STORAGE_LIMIT as u64 + plugin_files::QUOTA,
    )
}

pub unsafe fn check_type(state: *mut LuaState, index: c_int, kind: c_int) -> Result<(), String> {
    let actual = unsafe { lua::lua_type(state, index) };
    if actual == kind {
        Ok(())
    } else {
        Err(format!(
            "bad argument #{index} ({} expected, got {})",
            type_name(kind),
            type_name(actual)
        ))
    }
}

pub unsafe fn check_integer(state: *mut LuaState, index: c_int) -> Result<i64, String> {
    if unsafe { lua::lua_isinteger(state, index) } != 0 {
        return Ok(unsafe { lua::to_integer(state, index) });
    }
    let mut converted = 0;
    let value = unsafe { lua::lua_tointegerx(state, index, &mut converted) };
    if converted != 0 {
        return Ok(value);
    }
    let kind = unsafe { lua::lua_type(state, index) };
    if kind == lua::TNUMBER {
        return Err(format!("bad argument #{index} (number has no integer representation)"));
    }
    Err(format!("bad argument #{index} (number expected, got {})", type_name(kind)))
}

pub unsafe fn opt_text(state: *mut LuaState, index: c_int, fallback: &str) -> Result<String, String> {
    if unsafe { lua::is_none_or_nil(state, index) } {
        Ok(fallback.to_owned())
    } else {
        unsafe { check_text(state, index) }
    }
}

pub unsafe fn raise(state: *mut LuaState, message: String) -> c_int {
    unsafe { lua::lua_pushlstring(state, message.as_ptr().cast(), message.len()) };
    drop(message);
    unsafe { lua::lua_error(state) }
}

pub unsafe fn guarded(state: *mut LuaState, body: unsafe fn(*mut LuaState) -> Outcome) -> c_int {
    let outcome = unsafe { body(state) };
    match outcome {
        Ok(results) => results,
        Err(message) => unsafe { raise(state, message) },
    }
}

pub fn type_name(kind: c_int) -> &'static str {
    match kind {
        lua::TNIL => "nil",
        lua::TBOOLEAN => "boolean",
        lua::TNUMBER => "number",
        lua::TSTRING => "string",
        lua::TTABLE => "table",
        -1 => "no value",
        lua::TFUNCTION => "function",
        2 => "userdata",
        _ => "value",
    }
}

pub unsafe fn check_bytes<'a>(state: *mut LuaState, index: c_int) -> Result<&'a [u8], String> {
    let kind = unsafe { lua::lua_type(state, index) };
    if kind != lua::TSTRING && kind != lua::TNUMBER {
        return Err(format!("bad argument #{index} (string expected, got {})", type_name(kind)));
    }
    Ok(unsafe { lua::to_bytes(state, index) }.unwrap_or_default())
}

pub unsafe fn check_text(state: *mut LuaState, index: c_int) -> Result<String, String> {
    Ok(String::from_utf8_lossy(unsafe { check_bytes(state, index) }?).into_owned())
}

pub unsafe fn push_text(state: *mut LuaState, value: &str) {
    unsafe { lua::lua_pushlstring(state, value.as_ptr().cast(), value.len()) };
}

pub unsafe fn table_flag(state: *mut LuaState, index: c_int, field: &core::ffi::CStr) -> bool {
    if unsafe { lua::lua_type(state, index) } != lua::TTABLE {
        return false;
    }
    unsafe {
        lua::lua_getfield(state, index, field.as_ptr());
        let flag = lua::lua_toboolean(state, -1) != 0;
        lua::pop(state, 1);
        flag
    }
}

unsafe fn decode_json(state: *mut LuaState) -> Outcome {
    let text = unsafe { check_bytes(state, 1) }?;
    if text.len() > MAXIMUM_JSON_TEXT {
        return Err("astral.json.decode: text exceeds 4 MB".into());
    }
    let Ok(value) = serde_json::from_slice::<Value>(text) else {
        return Ok(0);
    };
    unsafe { push_json(state, &value, 0) };
    Ok(1)
}

unsafe fn mark_json_array(state: *mut LuaState) -> Outcome {
    let kind = unsafe { lua::lua_type(state, 1) };
    if kind == -1 {
        unsafe { lua::new_table(state) };
    } else if kind != lua::TTABLE {
        return Err(format!("bad argument #1 (table expected, got {})", type_name(kind)));
    }
    unsafe {
        lua::lua_settop(state, 1);
        push_array_metatable(state);
        lua::lua_setmetatable(state, 1);
    }
    Ok(1)
}

fn encode(value: &Value, indent: Option<usize>) -> String {
    let Some(indent) = indent else { return value.to_string() };
    let spaces = vec![b' '; indent];
    let mut output = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(&spaces);
    let mut serializer = serde_json::Serializer::with_formatter(&mut output, formatter);
    if serde::Serialize::serialize(value, &mut serializer).is_err() {
        return value.to_string();
    }
    String::from_utf8(output).unwrap_or_default()
}

unsafe fn encode_json(state: *mut LuaState) -> Outcome {
    let Some(value) = (unsafe { to_json(state, 1, 0) }) else {
        return Err("astral.json.encode: value is not JSON-compatible".into());
    };
    let mut indent = None;
    if unsafe { lua::lua_type(state, 2) } == lua::TTABLE {
        unsafe { lua::lua_getfield(state, 2, c"indent".as_ptr()) };
        if unsafe { lua::lua_isinteger(state, -1) } != 0 {
            indent = Some(unsafe { lua::to_integer(state, -1) }.clamp(0, 8) as usize);
        }
        unsafe { lua::pop(state, 1) };
    }
    let text = encode(&value, indent);
    unsafe { push_text(state, &text) };
    Ok(1)
}

unsafe fn decode_toml(state: *mut LuaState) -> Outcome {
    let text = unsafe { check_bytes(state, 1) }?;
    if text.len() > MAXIMUM_JSON_TEXT {
        return Err("astral.toml.decode: text exceeds 4 MB".into());
    }
    let Some(value) = core::str::from_utf8(text).ok().and_then(|text| toml::from_str::<Value>(text).ok()) else {
        return Ok(0);
    };
    unsafe { push_json(state, &value, 0) };
    Ok(1)
}

unsafe fn encode_toml(state: *mut LuaState) -> Outcome {
    let Some(value @ Value::Object(_)) = (unsafe { to_json(state, 1, 0) }) else {
        return Err("astral.toml.encode: value is not a table of TOML values".into());
    };
    let text = toml::to_string_pretty(&value).map_err(|error| format!("astral.toml.encode: {error}"))?;
    unsafe { push_text(state, &text) };
    Ok(1)
}

unsafe fn time_now(state: *mut LuaState) -> Outcome {
    unsafe { lua::lua_pushinteger(state, epoch_ms()) };
    Ok(1)
}

pub fn gateway_timestamp(milliseconds: i64) -> String {
    let seconds = milliseconds / 1000;
    let (days, rest) = (seconds / 86400, seconds % 86400);
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}000+00:00",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60,
        milliseconds % 1000
    )
}

fn local_minutes(milliseconds: i64) -> Option<String> {
    let seconds = (milliseconds / 1000) as libc::time_t;
    let mut parts: libc::tm = unsafe { core::mem::zeroed() };
    let mut buffer = [0u8; 32];
    if unsafe { libc::localtime_r(&seconds, &mut parts) }.is_null() {
        return None;
    }
    let written = unsafe { libc::strftime(buffer.as_mut_ptr().cast(), buffer.len(), c"%Y-%m-%d %H:%M".as_ptr(), &parts) };
    (written > 0).then(|| String::from_utf8_lossy(&buffer[..written]).into_owned())
}

unsafe fn time_iso(state: *mut LuaState) -> Outcome {
    let milliseconds = if unsafe { lua::lua_isinteger(state, 1) } != 0 {
        unsafe { lua::to_integer(state, 1) }
    } else {
        epoch_ms()
    };
    if unsafe { table_flag(state, 2, c"local_time") } {
        let Some(text) = local_minutes(milliseconds) else { return Ok(0) };
        unsafe { push_text(state, &text) };
        return Ok(1);
    }
    let mut iso: String = gateway_timestamp(milliseconds).chars().take(16).collect();
    iso.replace_range(10..11, " ");
    iso.push_str(" UTC");
    unsafe { push_text(state, &iso) };
    Ok(1)
}

pub fn storage() -> &'static Storage {
    STORAGE.get_or_init(|| Storage::open(&STORAGE_PATH.read().unwrap_or_else(|poisoned| poisoned.into_inner()), STORAGE_LIMIT))
}

unsafe fn available_storage(state: *mut LuaState) -> Result<&'static Storage, String> {
    unsafe { require_permission(state, Capability::Storage) }?;
    let storage = storage();
    if storage.available() {
        Ok(storage)
    } else {
        Err("astral.storage is unavailable".into())
    }
}

unsafe fn storage_get(state: *mut LuaState) -> Outcome {
    let storage = unsafe { available_storage(state) }?;
    let key = unsafe { check_text(state, 1) }?;
    match storage.get(&unsafe { identifier(state) }, &key) {
        Some(value) => unsafe { push_json(state, &value, 0) },
        None => unsafe { lua::lua_pushvalue(state, 2) },
    }
    Ok(1)
}

unsafe fn storage_set(state: *mut LuaState) -> Outcome {
    let storage = unsafe { available_storage(state) }?;
    let key = unsafe { check_text(state, 1) }?;
    let Some(value) = (unsafe { to_json(state, 2, 0) }) else {
        return Err(format!("astral.storage.set: '{key}' holds a value that cannot be stored"));
    };
    let plugin = unsafe { identifier(state) };
    match storage.set(&plugin, &key, &value) {
        plugin_storage::SAVED | plugin_storage::REMOVED => Ok(0),
        plugin_storage::OVER_LIMIT => Err(format!("astral.storage: {plugin} would exceed {} KB", STORAGE_LIMIT >> 10)),
        _ => Err(format!("astral.storage.set: could not save '{key}'")),
    }
}

unsafe fn storage_remove(state: *mut LuaState) -> Outcome {
    let storage = unsafe { available_storage(state) }?;
    let key = unsafe { check_text(state, 1) }?;
    storage.remove(&unsafe { identifier(state) }, &key);
    Ok(0)
}

unsafe fn storage_keys(state: *mut LuaState) -> Outcome {
    let storage = unsafe { available_storage(state) }?;
    let keys = storage.keys(&unsafe { identifier(state) });
    unsafe { lua::lua_createtable(state, keys.len() as c_int, 0) };
    for (position, key) in keys.iter().enumerate() {
        unsafe {
            push_text(state, key);
            lua::lua_rawseti(state, -2, position as i64 + 1);
        }
    }
    Ok(1)
}

unsafe fn plugin_files_place(state: *mut LuaState, function: &str) -> Result<(std::path::PathBuf, String), String> {
    unsafe { require_permission(state, Capability::Storage) }?;
    let plugin = unsafe { identifier(state) };
    match files_root() {
        Some(root) if plugin_files::valid_name(&plugin) => Ok((root, plugin)),
        _ => Err(format!("{function}: file storage is unavailable")),
    }
}

unsafe fn file_name(state: *mut LuaState, function: &str) -> Result<String, String> {
    let name = unsafe { check_text(state, 1) }?;
    if plugin_files::valid_name(&name) {
        Ok(name)
    } else {
        Err(format!(
            "{function}: names are 1 to 128 letters, digits, '.', '_' or '-', not starting with '.'"
        ))
    }
}

unsafe fn files_write(state: *mut LuaState) -> Outcome {
    let (root, plugin) = unsafe { plugin_files_place(state, "astral.files.write") }?;
    let name = unsafe { file_name(state, "astral.files.write") }?;
    let data = unsafe { check_bytes(state, 2) }?;
    match plugin_files::write(&root, &plugin, &name, data) {
        Written::Saved => unsafe { push_flag(state, true) },
        Written::OverQuota => Err(format!(
            "astral.files.write: {plugin} would exceed {} MB of files",
            plugin_files::QUOTA >> 20
        )),
        Written::TooMany => Err("astral.files.write: at most 256 files per plugin".into()),
        Written::Failed => Err(format!("astral.files.write: could not save '{name}'")),
    }
}

unsafe fn files_read(state: *mut LuaState) -> Outcome {
    let (root, plugin) = unsafe { plugin_files_place(state, "astral.files.read") }?;
    let name = unsafe { file_name(state, "astral.files.read") }?;
    match plugin_files::read(&root, &plugin, &name) {
        Some(data) => unsafe { lua::push_bytes(state, &data) },
        None => unsafe { lua::lua_pushnil(state) },
    }
    Ok(1)
}

unsafe fn files_remove(state: *mut LuaState) -> Outcome {
    let (root, plugin) = unsafe { plugin_files_place(state, "astral.files.remove") }?;
    let name = unsafe { file_name(state, "astral.files.remove") }?;
    unsafe { push_flag(state, plugin_files::remove(&root, &plugin, &name)) }
}

unsafe fn files_list(state: *mut LuaState) -> Outcome {
    let (root, plugin) = unsafe { plugin_files_place(state, "astral.files.list") }?;
    let listed: Vec<Value> = plugin_files::list(&root, &plugin)
        .into_iter()
        .map(|(name, size)| serde_json::json!({"name": name, "size": size}))
        .collect();
    unsafe { push_json(state, &Value::Array(listed), 0) };
    Ok(1)
}

unsafe fn files_usage(state: *mut LuaState) -> Outcome {
    let (root, plugin) = unsafe { plugin_files_place(state, "astral.files.usage") }?;
    let usage = serde_json::json!({"used": plugin_files::used(&root, &plugin), "quota": plugin_files::QUOTA});
    unsafe { push_json(state, &usage, 0) };
    Ok(1)
}

pub unsafe fn push_optional_json(state: *mut LuaState, value: Option<Value>) {
    match value {
        Some(value) => unsafe { push_json(state, &value, 0) },
        None => unsafe { lua::lua_pushnil(state) },
    }
}

unsafe fn push_optional_text(state: *mut LuaState, value: Option<String>) {
    match value {
        Some(value) => unsafe { push_text(state, &value) },
        None => unsafe { lua::lua_pushnil(state) },
    }
}

pub unsafe fn optional_text(state: *mut LuaState, index: c_int) -> Option<String> {
    let kind = unsafe { lua::lua_type(state, index) };
    (kind == lua::TSTRING || kind == lua::TNUMBER)
        .then(|| String::from_utf8_lossy(unsafe { lua::to_bytes(state, index) }.unwrap_or_default()).into_owned())
}

unsafe fn discord_guild(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordGuilds) }?;
    let id = unsafe { check_text(state, 1) }?;
    unsafe { push_optional_json(state, discord::guild(&id)) };
    Ok(1)
}

unsafe fn discord_guilds(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordGuilds) }?;
    unsafe { push_json(state, &discord::guilds(), 0) };
    Ok(1)
}

unsafe fn discord_me(state: *mut LuaState) -> Outcome {
    unsafe { push_optional_text(state, discord::current_user()) };
    Ok(1)
}

unsafe fn discord_emoji(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordMessages) }?;
    let id = unsafe { check_text(state, 1) }?;
    unsafe { push_optional_json(state, discord::emoji(&id)) };
    Ok(1)
}

unsafe fn discord_sticker(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordGuilds) }?;
    let id = unsafe { check_text(state, 1) }?;
    unsafe { push_optional_json(state, discord::sticker(&id)) };
    Ok(1)
}

unsafe fn discord_emoji_named(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordGuilds) }?;
    let name = unsafe { check_text(state, 1) }?;
    let guild_id = unsafe { optional_text(state, 2) };
    unsafe { push_optional_json(state, discord::emoji_named(&name, guild_id.as_deref())) };
    Ok(1)
}

unsafe fn discord_member(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordMembers) }?;
    let (guild, user) = (unsafe { check_text(state, 1) }?, unsafe { check_text(state, 2) }?);
    unsafe { push_optional_json(state, discord::member(&guild, &user)) };
    Ok(1)
}

unsafe fn discord_channel_guild(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordGuilds) }?;
    let channel = unsafe { check_text(state, 1) }?;
    unsafe { push_optional_text(state, discord::channel_guild(&channel)) };
    Ok(1)
}

unsafe fn discord_user(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordUsers) }?;
    let user = unsafe { check_text(state, 1) }?;
    unsafe { push_optional_json(state, discord::user(&user)) };
    Ok(1)
}

unsafe fn discord_nickname(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordRelationships) }?;
    let user = unsafe { check_text(state, 1) }?;
    unsafe { push_optional_text(state, discord::friend_nickname(&user)) };
    Ok(1)
}

unsafe fn discord_relationship(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordRelationships) }?;
    let user = unsafe { check_text(state, 1) }?;
    let relationship = discord::relationship_type(&user).and_then(Relationship::from_discord);
    unsafe { push_optional_text(state, relationship.map(|relationship| relationship.value().to_owned())) };
    Ok(1)
}

unsafe fn discord_ignored(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordRelationships) }?;
    let user = unsafe { check_text(state, 1) }?;
    unsafe { lua::lua_pushboolean(state, c_int::from(discord::user_ignored(&user))) };
    Ok(1)
}

unsafe fn discord_muted(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordGuilds) }?;
    let channel = unsafe { check_text(state, 1) }?;
    let now = gateway_timestamp(crate::support::bridge::epoch_ms());
    unsafe { lua::lua_pushboolean(state, c_int::from(discord::channel_muted(&channel, &now))) };
    Ok(1)
}

unsafe fn discord_message(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordMessages) }?;
    let (channel, message) = (unsafe { check_text(state, 1) }?, unsafe { check_text(state, 2) }?);
    let mut found = discord::message(&channel, &message);
    if !unsafe { has_permission(state, Capability::DiscordMessagesContent) }
        && let Some(object) = found.as_mut().and_then(Value::as_object_mut)
    {
        object.remove("content");
    }
    unsafe { push_optional_json(state, found) };
    Ok(1)
}

fn stored_permissions(table: &str) -> &'static [Capability] {
    match table {
        "members" => &[Capability::DiscordMembers],
        "users" => &[Capability::DiscordUsers],
        "relationships" => &[Capability::DiscordRelationships],
        "messages" => &[Capability::DiscordMessages, Capability::DiscordMessagesContent],
        "message_channels" => &[Capability::DiscordMessages],
        _ => &[Capability::DiscordGuilds],
    }
}

unsafe fn stored_table(state: *mut LuaState, function: &str) -> Result<String, String> {
    let table = unsafe { check_text(state, 1) }?;
    if !discord::STORED_TABLES.contains(&table.as_str()) {
        return Err(format!("{function}: table is one of {}", discord::STORED_TABLES.join(", ")));
    }
    for capability in stored_permissions(&table) {
        unsafe { require_permission(state, *capability) }?;
    }
    Ok(table)
}

unsafe fn discord_stored(state: *mut LuaState) -> Outcome {
    let table = unsafe { stored_table(state, "astral.discord.stored") }?;
    let key = unsafe { check_text(state, 2) }?;
    unsafe { push_optional_json(state, discord::stored(&table, &key)) };
    Ok(1)
}

const DEFAULT_STORED_SCAN: usize = 50;

unsafe fn discord_stored_scan(state: *mut LuaState) -> Outcome {
    let table = unsafe { stored_table(state, "astral.discord.stored_scan") }?;
    let prefix = unsafe { optional_text(state, 2) }.unwrap_or_default();
    let limit = unsafe { lua::lua_isinteger(state, 3) != 0 }
        .then(|| unsafe { lua::to_integer(state, 3) })
        .and_then(|limit| usize::try_from(limit).ok())
        .unwrap_or(DEFAULT_STORED_SCAN);
    let rows: Vec<Value> = discord::stored_scan(&table, &prefix, limit)
        .into_iter()
        .map(|(key, value)| serde_json::json!({ "key": key, "value": value }))
        .collect();
    unsafe { push_json(state, &Value::Array(rows), 0) };
    Ok(1)
}

unsafe fn discord_raw_message(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordMessages) }?;
    unsafe { require_permission(state, Capability::DiscordMessagesContent) }?;
    let (channel, message) = (unsafe { check_text(state, 1) }?, unsafe { check_text(state, 2) }?);
    unsafe { push_optional_json(state, discord::raw_message(&channel, &message)) };
    Ok(1)
}

unsafe fn discord_permissions(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::DiscordPermissions) }?;
    let (guild, user) = (unsafe { check_text(state, 1) }?, unsafe { check_text(state, 2) }?);
    let channel = unsafe { optional_text(state, 3) };
    match discord::permissions(&guild, &user, channel.as_deref()) {
        Some(granted) => unsafe { lua::lua_pushinteger(state, granted as i64) },
        None => unsafe { lua::lua_pushnil(state) },
    }
    Ok(1)
}

fn snowflake_text(value: &str) -> bool {
    !value.is_empty() && value.len() <= 20 && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn openable_url(url: &str) -> bool {
    url.len() <= 2048 && (url.starts_with("https://") || url.starts_with("discord://"))
}

pub unsafe fn table_text(state: *mut LuaState, index: c_int, field: &core::ffi::CStr) -> Option<String> {
    if unsafe { lua::lua_type(state, index) } != lua::TTABLE {
        return None;
    }
    unsafe { lua::lua_getfield(state, index, field.as_ptr()) };
    let value = unsafe { optional_text(state, -1) };
    unsafe { lua::pop(state, 1) };
    value
}

pub unsafe fn table_number(state: *mut LuaState, index: c_int, field: &core::ffi::CStr) -> Option<f64> {
    if unsafe { lua::lua_type(state, index) } != lua::TTABLE {
        return None;
    }
    unsafe { lua::lua_getfield(state, index, field.as_ptr()) };
    let kind = unsafe { lua::lua_type(state, -1) };
    let mut converted = 0;
    let number = unsafe { lua::lua_tonumberx(state, -1, &mut converted) };
    unsafe { lua::pop(state, 1) };
    (kind == lua::TNUMBER || (kind == lua::TSTRING && converted != 0)).then_some(number)
}

pub unsafe fn push_flag(state: *mut LuaState, flag: bool) -> Outcome {
    unsafe { lua::lua_pushboolean(state, c_int::from(flag)) };
    Ok(1)
}

pub fn channel_link(channel: &str, message: &str) -> String {
    let guild = discord::channel_guild(channel)
        .filter(|guild| snowflake_text(guild))
        .unwrap_or_else(|| "@me".into());
    let mut link = format!("https://discord.com/channels/{guild}/{channel}");
    if !message.is_empty() {
        link.push('/');
        link.push_str(message);
    }
    link
}

unsafe fn ui_tooltip(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::UiToasts) }?;
    let text = unsafe { check_text(state, 1) }?;
    if text.is_empty() || text.len() > 240 {
        return Err("astral.ui.tooltip: text must be 1 to 240 bytes".into());
    }
    match platform_call("showTooltip", &serde_json::json!([text])) {
        Platform::Missing => Err("astral.ui.tooltip: tooltips are unavailable on this build".into()),
        Platform::Threw => Err("astral.ui.tooltip: could not show the tooltip".into()),
        Platform::Value(_) => Ok(0),
    }
}

unsafe fn ui_copy(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::UiClipboard) }?;
    let text = unsafe { check_bytes(state, 1) }?;
    if text.len() > 16384 {
        return Err("astral.ui.copy: text exceeds 16384 bytes".into());
    }
    match platform_call("writeClipboard", &serde_json::json!([String::from_utf8_lossy(text)])) {
        Platform::Missing => Err("astral.ui.copy: clipboard is unavailable on this build".into()),
        reply => unsafe { push_flag(state, matches!(reply, Platform::Value(Value::Bool(true)))) },
    }
}

unsafe fn ui_paste(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::UiClipboard) }?;
    match platform_call("readClipboard", &serde_json::json!([])) {
        Platform::Missing => Err("astral.ui.paste: clipboard is unavailable on this build".into()),
        Platform::Value(Value::String(text)) => {
            let end = text.len().min(16384);
            unsafe { lua::lua_pushlstring(state, text.as_ptr().cast(), end) };
            Ok(1)
        }
        _ => Ok(0),
    }
}

unsafe fn ui_open(state: *mut LuaState) -> Outcome {
    let url = unsafe { check_text(state, 1) }?;
    if !openable_url(&url) {
        return Err("astral.ui.open: only https:// and discord:// links up to 2048 bytes".into());
    }
    match platform_call("openURL", &serde_json::json!([url])) {
        Platform::Missing => Err("astral.ui.open: opening links is unavailable on this build".into()),
        reply => unsafe { push_flag(state, matches!(reply, Platform::Value(Value::Bool(true)))) },
    }
}

unsafe fn ui_haptic(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::UiHaptics) }?;
    let strength = unsafe { check_text(state, 1) }?;
    if !matches!(strength.as_str(), "light" | "medium" | "heavy") {
        return Err("astral.ui.haptic: strength must be light, medium or heavy".into());
    }
    match platform_call("triggerHaptic", &serde_json::json!([strength])) {
        Platform::Missing => Err("astral.ui.haptic: haptics are unavailable on this build".into()),
        reply => unsafe { push_flag(state, matches!(reply, Platform::Value(Value::Bool(true)))) },
    }
}

const MAX_SECRET_KEY: usize = 64;
const MAX_SECRET_VALUE: usize = 8192;

unsafe fn secret_name(state: *mut LuaState, function: &str) -> Result<String, String> {
    unsafe { require_permission(state, Capability::Secrets) }?;
    let key = unsafe { check_text(state, 1) }?;
    let valid = !key.is_empty()
        && key.len() <= MAX_SECRET_KEY
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'));
    if !valid {
        return Err(format!("{function}: key must be 1 to 64 letters, digits, '_', '-' or '.'"));
    }
    let plugin = crate::lua::host::plugin_of(state);
    Ok(format!("{}/{key}", unsafe { (*plugin).identifier() }))
}

unsafe fn secrets_get(state: *mut LuaState) -> Outcome {
    let name = unsafe { secret_name(state, "astral.secrets.get") }?;
    match platform_call("readSecret", &serde_json::json!([name])) {
        Platform::Missing => Err("astral.secrets.get: secure storage is unavailable on this build".into()),
        Platform::Value(Value::String(value)) => {
            crate::support::secret_mask::remember(&value);
            unsafe { push_text(state, &value) };
            Ok(1)
        }
        _ => {
            unsafe { lua::lua_pushnil(state) };
            Ok(1)
        }
    }
}

unsafe fn write_secret(state: *mut LuaState, name: &str, value: &str, function: &str) -> Outcome {
    match platform_call("writeSecret", &serde_json::json!([name, value])) {
        Platform::Missing => Err(format!("{function}: secure storage is unavailable on this build")),
        reply => unsafe { push_flag(state, matches!(reply, Platform::Value(Value::Bool(true)))) },
    }
}

unsafe fn secrets_set(state: *mut LuaState) -> Outcome {
    let name = unsafe { secret_name(state, "astral.secrets.set") }?;
    let value = unsafe { check_text(state, 2) }?;
    if value.is_empty() || value.len() > MAX_SECRET_VALUE {
        return Err("astral.secrets.set: value must be 1 to 8192 bytes; use astral.secrets.delete to remove it".into());
    }
    crate::support::secret_mask::remember(&value);
    unsafe { write_secret(state, &name, &value, "astral.secrets.set") }
}

unsafe fn secrets_delete(state: *mut LuaState) -> Outcome {
    let name = unsafe { secret_name(state, "astral.secrets.delete") }?;
    unsafe { write_secret(state, &name, "", "astral.secrets.delete") }
}

const MAX_ANNOUNCEMENT: usize = 1000;

unsafe fn ui_announce(state: *mut LuaState) -> Outcome {
    let text = unsafe { check_text(state, 1) }?;
    if text.trim().is_empty() || text.len() > MAX_ANNOUNCEMENT {
        return Err("astral.ui.announce: text must be 1 to 1000 bytes".into());
    }
    match platform_call("announce", &serde_json::json!([text])) {
        Platform::Missing => Err("astral.ui.announce: announcements are unavailable on this build".into()),
        reply => unsafe { push_flag(state, matches!(reply, Platform::Value(Value::Bool(true)))) },
    }
}

const MIN_AUDIO_RATE: f64 = 0.5;
const MAX_AUDIO_RATE: f64 = 3.0;

unsafe fn media_set_audio_rate(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::Audio) }?;
    let rate = unsafe { lua::to_number(state, 1) };
    if !(MIN_AUDIO_RATE..=MAX_AUDIO_RATE).contains(&rate) {
        return Err("astral.media.set_audio_rate: rate must be between 0.5 and 3".into());
    }
    unsafe { push_flag(state, platform_flag("setAudioRate", &serde_json::json!([rate]))) }
}

const DEFAULT_TEXT_SIZE: f64 = 16.0;
const DEFAULT_TEXT_WEIGHT: f64 = 400.0;
const MAX_MEASURED_TEXT: usize = 4096;

unsafe fn ui_keep_awake(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::Background) }?;
    let on = unsafe { lua::lua_toboolean(state, 1) } != 0;
    unsafe { push_flag(state, platform_flag("keepAwake", &serde_json::json!([on]))) }
}

unsafe fn ui_share(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::MediaOffer) }?;
    let text = unsafe { check_text(state, 1) }?;
    unsafe { push_flag(state, platform_flag("shareText", &serde_json::json!([text]))) }
}

unsafe fn ui_text_width(state: *mut LuaState) -> Outcome {
    let text = unsafe { check_text(state, 1) }?;
    if text.len() > MAX_MEASURED_TEXT {
        return Err("astral.ui.text_width: text is longer than 4096 bytes".into());
    }
    let number = |index| {
        let value = unsafe { lua::to_number(state, index) };
        (value.is_finite() && value > 0.0).then_some(value)
    };
    let size = number(2).unwrap_or(DEFAULT_TEXT_SIZE);
    let weight = number(3).unwrap_or(DEFAULT_TEXT_WEIGHT);
    match platform_call("measureText", &serde_json::json!([text, size, weight])) {
        Platform::Value(Value::Number(width)) => unsafe { lua::lua_pushnumber(state, width.as_f64().unwrap_or(0.0)) },
        _ => unsafe { lua::lua_pushnil(state) },
    }
    Ok(1)
}

unsafe fn ui_screen(state: *mut LuaState) -> Outcome {
    match platform_call("screen", &serde_json::json!([])) {
        Platform::Value(screen @ Value::Object(_)) => unsafe { push_json(state, &screen, 0) },
        _ => unsafe { lua::lua_pushnil(state) },
    }
    Ok(1)
}

unsafe fn background_keep_alive(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::Background) }?;
    let on = unsafe { lua::lua_toboolean(state, 1) } != 0;
    unsafe { push_flag(state, platform_flag("keepAlive", &serde_json::json!([on]))) }
}

unsafe fn background_push_registered(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::Background) }?;
    unsafe { push_flag(state, platform_flag("pushRegistered", &serde_json::json!([]))) }
}

unsafe fn audio_speak(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::Audio) }?;
    let text = unsafe { check_text(state, 1) }?;
    if text.is_empty() || text.len() > 4096 {
        return Err("astral.audio.speak: text is 1 to 4096 bytes".into());
    }
    let language = unsafe { table_text(state, 2, c"language") }.unwrap_or_default();
    let rate = unsafe { table_number(state, 2, c"rate") }.unwrap_or(0.5);
    if !rate.is_finite() || !(0.0..=1.0).contains(&rate) {
        return Err("astral.audio.speak: rate is 0 to 1".into());
    }
    if language.len() > 35 {
        return Err("astral.audio.speak: language is a BCP 47 tag".into());
    }
    match platform_call("speak", &serde_json::json!([text, language, rate])) {
        Platform::Missing => Err("astral.audio.speak: speech is unavailable on this build".into()),
        reply => unsafe { push_flag(state, matches!(reply, Platform::Value(Value::Bool(true)))) },
    }
}

unsafe fn audio_stream(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::Audio) }?;
    let url = unsafe { check_text(state, 1) }?;
    if !url.starts_with("https://") || url.len() > 4096 {
        return Err("astral.audio.stream: url is an https URL".into());
    }
    let id = unsafe { table_text(state, 2, c"id") }.unwrap_or_default();
    let title = unsafe { table_text(state, 2, c"title") }.unwrap_or_default();
    unsafe { push_flag(state, crate::wire::playback::play(&url, &id, &title).is_ok()) }
}

fn plugin_sound_path(directory: &str, relative: &str) -> Option<String> {
    let requested = std::path::Path::new(relative);
    if relative.is_empty() || requested.is_absolute() || requested.components().any(|part| part.as_os_str() == "..") {
        return None;
    }
    let extension = requested.extension()?.to_str()?.to_ascii_lowercase();
    if !["mp3", "m4a", "wav", "caf", "aac"].contains(&extension.as_str()) {
        return None;
    }
    let full = std::path::Path::new(directory).join(requested);
    full.is_file().then(|| full.to_string_lossy().into_owned())
}

unsafe fn audio_play(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::Audio) }?;
    let file = unsafe { check_text(state, 1) }?;
    let volume = unsafe { table_number(state, 2, c"volume") }.unwrap_or(1.0);
    if !volume.is_finite() || !(0.0..=1.0).contains(&volume) {
        return Err("astral.audio.play: volume is 0 to 1".into());
    }
    let Some(path) = plugin_sound_path(&unsafe { directory(state) }, &file) else {
        return Err(format!(
            "astral.audio.play: {file} is not an mp3, m4a, wav, caf or aac file in the plugin"
        ));
    };
    match platform_call("playSound", &serde_json::json!([path, volume])) {
        Platform::Missing => Err("astral.audio.play: sound is unavailable on this build".into()),
        reply => unsafe { push_flag(state, matches!(reply, Platform::Value(Value::Bool(true)))) },
    }
}

unsafe fn audio_stop(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::Audio) }?;
    platform_call("stopAudio", &serde_json::json!([]));
    Ok(0)
}

static NOTIFICATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

unsafe fn notification_reply(state: *mut LuaState, channel: &str, message: &str) -> Result<Value, String> {
    if !unsafe { lua::is_table(state, 3) } {
        return Ok(Value::Null);
    }
    unsafe { lua::get_field(state, 3, "reply") };
    let asked = unsafe { lua::is_table(state, -1) };
    let field = |key: &std::ffi::CStr| unsafe { table_text(state, -1, key) }.unwrap_or_default();
    let labels = asked.then(|| (field(c"title"), field(c"placeholder"), field(c"send")));
    unsafe { lua::lua_settop(state, -2) };
    let Some((title, placeholder, send)) = labels else {
        return Ok(Value::Null);
    };
    if channel.is_empty() {
        return Err("astral.ui.notify: a reply needs channel_id".into());
    }
    if title.is_empty() || title.len() > 64 || placeholder.len() > 120 || send.len() > 64 {
        return Err("astral.ui.notify: reply labels are too long or the title is empty".into());
    }
    Ok(serde_json::json!({
        "plugin": unsafe { identifier(state) },
        "channel_id": channel,
        "message_id": message,
        "title": title,
        "placeholder": placeholder,
        "send": send,
    }))
}

unsafe fn ui_notify(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::UiNotifications) }?;
    let (title, body) = (unsafe { check_text(state, 1) }?, unsafe { check_text(state, 2) }?);
    if title.len() > 120 || body.len() > 2048 {
        return Err("astral.ui.notify: text exceeds its limit".into());
    }
    let delay = unsafe { table_number(state, 3, c"delay") }.unwrap_or(0.0);
    let channel = unsafe { table_text(state, 3, c"channel_id") }.unwrap_or_default();
    let message = unsafe { table_text(state, 3, c"message_id") }.unwrap_or_default();
    if (!channel.is_empty() && !snowflake_text(&channel)) || (!message.is_empty() && (channel.is_empty() || !snowflake_text(&message))) {
        return Err("astral.ui.notify: channel_id and message_id must be Discord ids".into());
    }
    let link = if channel.is_empty() {
        String::new()
    } else {
        channel_link(&channel, &message)
    };
    if !delay.is_finite() || !(0.0..=604_800.0).contains(&delay) {
        return Err("astral.ui.notify: delay is 0 to 604800 seconds".into());
    }
    let identifier = format!(
        "astral.{}.{}",
        unsafe { identifier(state) },
        NOTIFICATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let reply = unsafe { notification_reply(state, &channel, &message) }?;
    match platform_call("notify", &serde_json::json!([identifier, title, body, delay, link, reply])) {
        Platform::Missing => Err("astral.ui.notify: notifications are unavailable on this build".into()),
        reply => unsafe { push_flag(state, matches!(reply, Platform::Value(Value::Bool(true)))) },
    }
}

unsafe fn ui_open_channel(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::UiNavigate) }?;
    let channel = unsafe { check_text(state, 1) }?;
    let message = unsafe { optional_text(state, 2) }.unwrap_or_default();
    if !snowflake_text(&channel) {
        return Err(format!("astral.ui.open_channel: '{channel}' is not a channel id"));
    }
    if !message.is_empty() && !snowflake_text(&message) {
        return Err(format!("astral.ui.open_channel: '{message}' is not a message id"));
    }
    unsafe {
        push_flag(
            state,
            platform_flag("openURL", &serde_json::json!([channel_link(&channel, &message)])),
        )
    }
}

pub unsafe fn message_argument(state: *mut LuaState, index: c_int) -> Result<u64, String> {
    let text = unsafe { check_text(state, index) }?;
    let digits = text.trim_start().trim_start_matches('+');
    match digits.parse::<u64>() {
        Ok(parsed) if parsed != 0 => Ok(parsed),
        _ => Err(format!("astral.messages: '{text}' is not a message id")),
    }
}

unsafe fn ui_scroll_to(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::UiNavigate) }?;
    let message = unsafe { message_argument(state, 1) }?;
    let mut animated = true;
    if unsafe { lua::lua_type(state, 2) } == lua::TTABLE {
        unsafe { lua::lua_getfield(state, 2, c"animated".as_ptr()) };
        if unsafe { lua::lua_type(state, -1) } != lua::TNIL {
            animated = unsafe { lua::lua_toboolean(state, -1) } != 0;
        }
        unsafe { lua::pop(state, 1) };
    }
    let align = unsafe { table_text(state, 2, c"align") }
        .as_deref()
        .and_then(ScrollAlign::parse)
        .unwrap_or(ScrollAlign::Visible)
        .value();
    unsafe {
        push_flag(
            state,
            platform_flag("scrollToMessage", &serde_json::json!([message, animated, align])),
        )
    }
}

unsafe fn ui_focus_composer(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::UiNavigate) }?;
    let kind = unsafe { lua::lua_type(state, 1) };
    let focus = kind == lua::TNIL || kind == -1 || unsafe { lua::lua_toboolean(state, 1) } != 0;
    unsafe { push_flag(state, platform_flag("focusComposer", &serde_json::json!([focus]))) }
}

unsafe fn ui_dismiss(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::UiNavigate) }?;
    unsafe { push_flag(state, platform_flag("dismissSheets", &serde_json::json!([]))) }
}

unsafe fn ui_picture_in_picture(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::UiNavigate) }?;
    let size = if unsafe { lua::is_table(state, 1) } {
        let read = |field: &str| unsafe {
            lua::get_field(state, 1, field);
            let value = if lua::lua_isnumber(state, -1) != 0 {
                lua::to_number(state, -1)
            } else {
                0.0
            };
            lua::pop(state, 1);
            value.clamp(0.0, 100_000.0).round() as u64
        };
        (read("width"), read("height"))
    } else {
        (0, 0)
    };
    unsafe { push_flag(state, platform_flag("pictureInPicture", &serde_json::json!([size.0, size.1]))) }
}

unsafe fn ui_insert_text(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::UiComposer) }?;
    let text = unsafe { check_bytes(state, 1) }?;
    let replace = unsafe { table_flag(state, 2, c"replace") };
    if (text.is_empty() && !replace) || text.len() > 4000 {
        return Err("astral.ui.insert_text: text is 1 to 4000 bytes".into());
    }
    let text = String::from_utf8_lossy(text).into_owned();
    unsafe { push_flag(state, platform_flag("insertComposerText", &serde_json::json!([text, replace]))) }
}

unsafe fn ui_composer_text(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::UiComposer) }?;
    let mut buffer = vec![0u8; 8192];
    let length = unsafe { crate::wire::composer::astral_wire_composer_text(buffer.as_mut_ptr().cast(), buffer.len()) };
    unsafe { lua::lua_pushlstring(state, buffer.as_ptr().cast(), length.min(buffer.len())) };
    Ok(1)
}

unsafe fn ui_composer_replying(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::UiComposer) }?;
    unsafe { push_flag(state, crate::wire::composer::replying()) }
}

unsafe fn ui_can_send_staged(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::UiComposer) }?;
    unsafe { push_flag(state, crate::wire::composer::can_send_staged()) }
}

unsafe fn ui_refresh(_state: *mut LuaState) -> Outcome {
    platform_call("refreshDecorations", &serde_json::json!([]));
    Ok(0)
}

unsafe fn diagnostics_environment(state: *mut LuaState) -> Outcome {
    unsafe { require_permission(state, Capability::Diagnostics) }?;
    let mut environment = match platform_call("environment", &serde_json::json!([])) {
        Platform::Value(value @ Value::Object(_)) => value,
        _ => serde_json::json!({}),
    };
    environment["plugin_list"] = crate::lua::host::plugin_list();
    unsafe { push_json(state, &environment, 0) };
    Ok(1)
}

unsafe fn diagnostics_archive(state: *mut LuaState) -> Outcome {
    unsafe { require_internal(state, "astral.diagnostics.archive") }?;
    let environment = crate::app::debug::environment();
    match crate::app::debug::archive(&environment) {
        Some(zip) => unsafe { lua::push_bytes(state, &zip) },
        None => unsafe { lua::lua_pushnil(state) },
    }
    Ok(1)
}

unsafe fn diagnostics_pack(state: *mut LuaState) -> Outcome {
    unsafe { require_internal(state, "astral.diagnostics.pack") }?;
    let text = unsafe { check_text(state, 1) }?;
    unsafe { lua::push_str(state, &crate::app::debug_alt::pack(&text)) };
    Ok(1)
}

unsafe fn image_measure(state: *mut LuaState) -> Outcome {
    let text = unsafe { check_text(state, 1) }?;
    let size = unsafe { lua::to_number(state, 2) };
    if !(1.0..=200.0).contains(&size) {
        return Err("astral.image.measure: size is 1 to 200".into());
    }
    let weight = unsafe { optional_text(state, 3) }
        .and_then(|weight| crate::lua::enums::FontWeight::parse(&weight))
        .unwrap_or(crate::lua::enums::FontWeight::Regular);
    let mono = unsafe { lua::lua_toboolean(state, 4) } != 0;
    let width = crate::render::image::measure(&text, size as f32, weight, mono);
    unsafe { lua::lua_pushnumber(state, f64::from(width)) };
    Ok(1)
}

unsafe fn code_highlight(state: *mut LuaState) -> Outcome {
    let code = unsafe { check_bytes(state, 1) }?.to_vec();
    let language = unsafe { optional_text(state, 2) }.unwrap_or_default();
    let theme = unsafe { optional_text(state, 3) }.unwrap_or_else(|| "{}".into());
    let result = crate::support::bridge::take(unsafe {
        crate::render::highlight::astral_code_highlight(
            code.as_ptr().cast(),
            code.len(),
            language.as_ptr().cast(),
            language.len(),
            theme.as_ptr().cast(),
            theme.len(),
        )
    });
    let value: Value = serde_json::from_slice(&result).unwrap_or(Value::Null);
    unsafe { push_json(state, &value, 0) };
    Ok(1)
}

macro_rules! lua_function {
    ($name:ident, $body:ident) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(state: *mut LuaState) -> c_int {
            unsafe { guarded(state, $body) }
        }
    };
}

lua_function!(astral_lua_json_decode, decode_json);
lua_function!(astral_lua_json_encode, encode_json);
lua_function!(astral_lua_toml_decode, decode_toml);
lua_function!(astral_lua_toml_encode, encode_toml);
lua_function!(astral_lua_json_array, mark_json_array);
lua_function!(astral_lua_time_now_ms, time_now);
lua_function!(astral_lua_time_iso, time_iso);
lua_function!(astral_lua_storage_get, storage_get);
lua_function!(astral_lua_storage_set, storage_set);
lua_function!(astral_lua_storage_remove, storage_remove);
lua_function!(astral_lua_storage_keys, storage_keys);
lua_function!(astral_lua_files_write, files_write);
lua_function!(astral_lua_files_read, files_read);
lua_function!(astral_lua_files_remove, files_remove);
lua_function!(astral_lua_files_list, files_list);
lua_function!(astral_lua_files_usage, files_usage);
lua_function!(astral_lua_discord_guild, discord_guild);
lua_function!(astral_lua_discord_stored, discord_stored);
lua_function!(astral_lua_discord_stored_scan, discord_stored_scan);
lua_function!(astral_lua_discord_guilds, discord_guilds);
lua_function!(astral_lua_discord_me, discord_me);
lua_function!(astral_lua_discord_emoji, discord_emoji);
lua_function!(astral_lua_discord_sticker, discord_sticker);
lua_function!(astral_lua_discord_emoji_named, discord_emoji_named);
lua_function!(astral_lua_discord_member, discord_member);
lua_function!(astral_lua_discord_channel_guild, discord_channel_guild);
lua_function!(astral_lua_discord_user, discord_user);
lua_function!(astral_lua_discord_nickname, discord_nickname);
lua_function!(astral_lua_discord_relationship, discord_relationship);
lua_function!(astral_lua_discord_ignored, discord_ignored);
lua_function!(astral_lua_discord_muted, discord_muted);
lua_function!(astral_lua_discord_message, discord_message);
lua_function!(astral_lua_discord_raw_message, discord_raw_message);
lua_function!(astral_lua_discord_permissions, discord_permissions);
lua_function!(astral_lua_ui_tooltip, ui_tooltip);
lua_function!(astral_lua_ui_copy, ui_copy);
lua_function!(astral_lua_ui_paste, ui_paste);
lua_function!(astral_lua_ui_open, ui_open);
lua_function!(astral_lua_ui_haptic, ui_haptic);
lua_function!(astral_lua_ui_announce, ui_announce);
lua_function!(astral_lua_secrets_get, secrets_get);
lua_function!(astral_lua_secrets_set, secrets_set);
lua_function!(astral_lua_secrets_delete, secrets_delete);
lua_function!(astral_lua_media_set_audio_rate, media_set_audio_rate);
lua_function!(astral_lua_background_keep_alive, background_keep_alive);
lua_function!(astral_lua_ui_keep_awake, ui_keep_awake);
lua_function!(astral_lua_ui_share, ui_share);
lua_function!(astral_lua_ui_text_width, ui_text_width);
lua_function!(astral_lua_ui_screen, ui_screen);
lua_function!(astral_lua_background_push_registered, background_push_registered);
lua_function!(astral_lua_audio_speak, audio_speak);
lua_function!(astral_lua_audio_play, audio_play);
lua_function!(astral_lua_audio_stop, audio_stop);
lua_function!(astral_lua_audio_stream, audio_stream);
lua_function!(astral_lua_ui_notify, ui_notify);
lua_function!(astral_lua_ui_open_channel, ui_open_channel);
lua_function!(astral_lua_ui_scroll_to, ui_scroll_to);
lua_function!(astral_lua_ui_focus_composer, ui_focus_composer);
lua_function!(astral_lua_ui_dismiss, ui_dismiss);
lua_function!(astral_lua_ui_picture_in_picture, ui_picture_in_picture);
lua_function!(astral_lua_ui_insert_text, ui_insert_text);
lua_function!(astral_lua_ui_composer_text, ui_composer_text);
lua_function!(astral_lua_ui_can_send_staged, ui_can_send_staged);
lua_function!(astral_lua_ui_composer_replying, ui_composer_replying);
lua_function!(astral_lua_ui_refresh, ui_refresh);
lua_function!(astral_lua_diagnostics_environment, diagnostics_environment);
lua_function!(astral_lua_diagnostics_archive, diagnostics_archive);
lua_function!(astral_lua_diagnostics_pack, diagnostics_pack);
lua_function!(astral_lua_image_measure, image_measure);
lua_function!(astral_lua_code_highlight, code_highlight);
pub unsafe fn base64_encode(state: *mut LuaState) -> Outcome {
    let bytes = unsafe { check_bytes(state, 1) }?;
    if bytes.len() > super::MEMORY_LIMIT / 4 {
        return Err("astral.base64.encode: input exceeds 2 MB".into());
    }
    let encoded = super::install::encode_base64(bytes);
    unsafe { lua::push_str(state, &encoded) };
    Ok(1)
}

pub unsafe fn base64_decode(state: *mut LuaState) -> Outcome {
    let bytes = unsafe { check_bytes(state, 1) }?;
    if bytes.len() > super::MEMORY_LIMIT / 4 {
        return Err("astral.base64.decode: input exceeds 2 MB".into());
    }
    let decoded = core::str::from_utf8(bytes).ok().and_then(super::install::decode_base64);
    match decoded {
        Some(decoded) => unsafe { lua::push_bytes(state, &decoded) },
        None => unsafe { lua::lua_pushnil(state) },
    }
    Ok(1)
}

pub unsafe fn protobuf_set_bool_path(state: *mut LuaState) -> Outcome {
    let bytes = unsafe { check_bytes(state, 1) }?;
    if bytes.len() > super::MEMORY_LIMIT / 4 {
        return Err("astral.protobuf.set_bool_path: input exceeds 2 MB".into());
    }
    unsafe { check_type(state, 2, lua::TTABLE) }?;
    let count = unsafe { lua::luaL_len(state, 2) };
    if !(1..=16).contains(&count) {
        return Err("astral.protobuf.set_bool_path: path must contain 1 to 16 fields".into());
    }
    let mut path = Vec::with_capacity(count as usize);
    for index in 1..=count {
        unsafe { lua::lua_rawgeti(state, 2, index) };
        if unsafe { lua::lua_isinteger(state, -1) } == 0 {
            unsafe { lua::pop(state, 1) };
            return Err("astral.protobuf.set_bool_path: field numbers must be integers".into());
        }
        let field = unsafe { lua::to_integer(state, -1) };
        unsafe { lua::pop(state, 1) };
        if !(1..=((1 << 29) - 1)).contains(&field) {
            return Err("astral.protobuf.set_bool_path: field number is out of range".into());
        }
        path.push(field as u32);
    }
    let create = unsafe { lua::is_table(state, 3) } && {
        unsafe { lua::get_field(state, 3, "create") };
        let create = unsafe { lua::lua_toboolean(state, -1) } != 0;
        unsafe { lua::pop(state, 1) };
        create
    };
    let updated = if create {
        crate::lua::protobuf::set_bool_path_created(bytes, &path)
    } else {
        crate::lua::protobuf::set_bool_path_bytes(bytes, &path)
    };
    match updated {
        Some((updated, changed, found)) => unsafe {
            lua::push_bytes(state, &updated);
            lua::lua_pushboolean(state, c_int::from(changed));
            lua::lua_pushboolean(state, c_int::from(found));
        },
        None => unsafe {
            lua::lua_pushnil(state);
            lua::lua_pushboolean(state, 0);
            lua::lua_pushboolean(state, 0);
        },
    }
    Ok(3)
}
