//! `astral.objc`: an Objective-C runtime bridge for plugins with full app
//! access. Plugins can message any object, read and write instance
//! variables, replace or add methods on any class, make classes and blocks.
//!
//! The platform host registers a [`Runtime`] with the primitive operations;
//! this module owns marshalling, object handles and the Lua side.

pub mod types;

use core::ffi::c_int;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use serde_json::{Map, Value, json};

use self::types::{Kind, Marshal};
use super::api::{Outcome, check_text, require_permission};
use super::{Plugin, find, plugin_of};
use crate::lua::api::{self as lua, LuaState};
use crate::lua::json::{push_json, to_json};
use crate::plugins::capability::Capability;

pub type Bytes = Vec<u8>;
pub type Entries = Vec<(String, String)>;

/// Primitive runtime operations, supplied by the iOS host.
pub struct Runtime {
    pub class_named: fn(&str) -> usize,
    pub class_of: fn(usize) -> usize,
    pub superclass_of: fn(usize) -> usize,
    pub name_of_class: fn(usize) -> String,
    pub is_class: fn(usize) -> bool,
    pub retain: fn(usize),
    pub release: fn(usize),
    pub describe: fn(usize) -> String,
    /// The UTF-8 text of an NSString, or `None` for anything else.
    pub text: fn(usize) -> Option<String>,
    /// +1 NSString.
    pub make_string: fn(&str) -> usize,
    /// +1 NSNumber; `boolean` makes `@YES`/`@NO`.
    pub make_number: fn(f64, bool) -> usize,
    /// +1 NSArray/NSDictionary/… from JSON text.
    pub make_json: fn(&str) -> usize,
    pub selector: fn(&str) -> usize,
    pub selector_name: fn(usize) -> String,
    /// Return and argument types (after `self` and `_cmd`), or `None` when
    /// the receiver does not respond to the selector.
    pub signature: fn(usize, usize) -> Option<Vec<String>>,
    /// Sends a message on the main thread, blocking until it returns.
    pub invoke: fn(usize, usize, Vec<Bytes>) -> Result<Bytes, String>,
    /// Routes `class`'s implementation of `selector` through [`fire`]. With
    /// `types`, adds the method when the class does not have it.
    pub hook: fn(usize, usize, Option<&str>) -> Result<(), String>,
    pub unhook: fn(usize, usize),
    /// Runs the original implementation of the hooked call in flight on
    /// this thread, with new arguments if given.
    pub call_original: fn(Option<Vec<Bytes>>) -> Result<Bytes, String>,
    pub subclass: fn(&str, usize) -> Result<usize, String>,
    /// `(name, type encoding)` of a class's own methods.
    pub methods: fn(usize) -> Entries,
    pub ivars: fn(usize) -> Entries,
    /// Offset and type of an instance variable, searched up the hierarchy.
    pub ivar: fn(usize, &str) -> Option<(isize, String)>,
    /// Stores an object in an instance variable with its declared ownership.
    pub set_object_ivar: fn(usize, &str, usize) -> bool,
    /// +1 heap block that calls [`fire_block`] with `identifier`.
    pub make_block: fn(u64, bool) -> usize,
    pub on_main: fn() -> bool,
}

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

pub fn register(runtime: Runtime) {
    let _ = RUNTIME.set(runtime);
}

pub fn available() -> bool {
    RUNTIME.get().is_some()
}

fn runtime() -> Result<&'static Runtime, String> {
    RUNTIME.get().ok_or_else(|| "astral.objc is only available on iOS".to_owned())
}

pub const HANDLE_FIELD: &str = "__objc";
const MAIN_THREAD_PATIENCE: Duration = Duration::from_millis(250);
const MAX_HANDLES_PER_PLUGIN: usize = 1 << 16;
/// Blocks are called with integer-like arguments in x1… and floating-point
/// ones in d0…; this many of each reach a plugin.
pub const BLOCK_INTEGERS: usize = 6;
pub const BLOCK_FLOATS: usize = 6;

#[derive(Default)]
struct Handles {
    next: u64,
    by_id: HashMap<u64, (usize, String)>,
    by_pointer: HashMap<(String, usize), u64>,
    counts: HashMap<String, usize>,
}

static HANDLES: Mutex<Option<Handles>> = Mutex::new(None);

fn handles() -> MutexGuard<'static, Option<Handles>> {
    HANDLES.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Holds one reference to `pointer` for `owner` and returns its handle.
/// `retained` says the caller already owns a reference it hands over.
fn adopt(owner: &str, pointer: usize, retained: bool) -> Result<u64, String> {
    let runtime = runtime()?;
    let mut guard = handles();
    let table = guard.get_or_insert_with(Handles::default);
    if let Some(&id) = table.by_pointer.get(&(owner.to_owned(), pointer)) {
        if retained {
            (runtime.release)(pointer);
        }
        return Ok(id);
    }
    if table.counts.get(owner).copied().unwrap_or(0) >= MAX_HANDLES_PER_PLUGIN {
        if retained {
            (runtime.release)(pointer);
        }
        return Err("astral.objc: too many live objects; release some with astral.objc.release".into());
    }
    if !retained {
        (runtime.retain)(pointer);
    }
    table.next += 1;
    let id = table.next;
    table.by_id.insert(id, (pointer, owner.to_owned()));
    table.by_pointer.insert((owner.to_owned(), pointer), id);
    *table.counts.entry(owner.to_owned()).or_default() += 1;
    Ok(id)
}

fn pointer_of(owner: &str, id: u64) -> Option<usize> {
    let guard = handles();
    let (pointer, holder) = guard.as_ref()?.by_id.get(&id)?;
    (holder == owner).then_some(*pointer)
}

fn release_handle(owner: &str, id: u64) {
    let removed = {
        let mut guard = handles();
        let Some(table) = guard.as_mut() else { return };
        match table.by_id.get(&id) {
            Some((pointer, holder)) if holder == owner => {
                let pointer = *pointer;
                table.by_id.remove(&id);
                table.by_pointer.remove(&(owner.to_owned(), pointer));
                if let Some(count) = table.counts.get_mut(owner) {
                    *count = count.saturating_sub(1);
                }
                Some(pointer)
            }
            _ => None,
        }
    };
    if let (Some(pointer), Ok(runtime)) = (removed, runtime()) {
        (runtime.release)(pointer);
    }
}

fn handle_value(id: u64) -> Value {
    let mut object = Map::new();
    object.insert(HANDLE_FIELD.into(), json!(id));
    Value::Object(object)
}

fn handle_id(value: &Value) -> Option<u64> {
    match value {
        Value::Object(fields) if fields.len() == 1 => fields.get(HANDLE_FIELD)?.as_u64(),
        _ => None,
    }
}

struct Hook {
    owner: String,
    reference: c_int,
    selector_name: String,
    added: bool,
}

struct Block {
    owner: String,
    reference: c_int,
    types: Vec<Kind>,
}

#[derive(Default)]
struct Registry {
    hooks: BTreeMap<(usize, usize), Hook>,
    blocks: BTreeMap<u64, Block>,
    next_block: u64,
}

static REGISTRY: Mutex<Option<Registry>> = Mutex::new(None);

fn registry() -> MutexGuard<'static, Option<Registry>> {
    REGISTRY.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Marshalling for one call: objects resolve through `owner`'s handles,
/// and anything made for the call is released when it ends.
struct CallMarshal<'a> {
    owner: &'a str,
    runtime: &'static Runtime,
    temporaries: Vec<usize>,
    strings: Vec<std::ffi::CString>,
    failure: Option<String>,
}

impl<'a> CallMarshal<'a> {
    fn new(owner: &'a str, runtime: &'static Runtime) -> Self {
        CallMarshal {
            owner,
            runtime,
            temporaries: Vec::new(),
            strings: Vec::new(),
            failure: None,
        }
    }
}

impl Drop for CallMarshal<'_> {
    fn drop(&mut self) {
        for pointer in self.temporaries.drain(..) {
            (self.runtime.release)(pointer);
        }
    }
}

impl Marshal for CallMarshal<'_> {
    fn object(&mut self, value: &Value, kind: &Kind) -> Result<usize, String> {
        if let Some(id) = handle_id(value) {
            return pointer_of(self.owner, id).ok_or_else(|| "astral.objc: that object was released".to_owned());
        }
        let made = match (value, kind) {
            (Value::Null, _) => return Ok(0),
            (Value::String(name), Kind::Class) => {
                let class = (self.runtime.class_named)(name);
                return if class == 0 {
                    Err(format!("astral.objc: no class named {name}"))
                } else {
                    Ok(class)
                };
            }
            (Value::String(text), _) => (self.runtime.make_string)(text),
            (Value::Bool(flag), _) => (self.runtime.make_number)(f64::from(u8::from(*flag)), true),
            (Value::Number(number), _) => (self.runtime.make_number)(number.as_f64().unwrap_or(0.0), false),
            (other, _) => (self.runtime.make_json)(&other.to_string()),
        };
        if made == 0 {
            return Err(format!("astral.objc: cannot pass {value} as an object"));
        }
        self.temporaries.push(made);
        Ok(made)
    }

    fn wrap(&mut self, pointer: usize, retained: bool) -> Value {
        match adopt(self.owner, pointer, retained) {
            Ok(id) => handle_value(id),
            Err(error) => {
                self.failure = Some(error);
                Value::Null
            }
        }
    }

    fn selector(&mut self, name: &str) -> usize {
        (self.runtime.selector)(name)
    }

    fn selector_name(&mut self, selector: usize) -> String {
        (self.runtime.selector_name)(selector)
    }

    fn c_string(&mut self, text: &str) -> usize {
        let owned = std::ffi::CString::new(text.replace('\0', "")).unwrap_or_default();
        let pointer = owned.as_ptr() as usize;
        self.strings.push(owned);
        pointer
    }

    fn read_c_string(&mut self, pointer: usize) -> Option<String> {
        let text = unsafe { std::ffi::CStr::from_ptr(pointer as *const core::ffi::c_char) };
        Some(text.to_string_lossy().into_owned())
    }
}

fn parse_kinds(encodings: &[String]) -> Result<Vec<Kind>, String> {
    encodings
        .iter()
        .map(|encoding| match types::parse(encoding) {
            Kind::Unsupported(what) => Err(format!("astral.objc: unsupported type {what}")),
            kind => Ok(kind),
        })
        .collect()
}

fn owner_of(state: *mut LuaState) -> Result<(*mut Plugin, String), String> {
    unsafe { require_permission(state, Capability::Unrestricted) }?;
    let plugin = plugin_of(state);
    if plugin.is_null() || !unsafe { (*plugin).unrestricted } {
        return Err("astral.objc needs full app access; allow it on the plugin's page in astral's settings".into());
    }
    Ok((plugin, unsafe { (*plugin).identifier().to_owned() }))
}

unsafe fn argument(state: *mut LuaState, index: c_int) -> Result<Value, String> {
    unsafe { to_json(state, index, 0) }.ok_or_else(|| format!("astral.objc: argument #{index} cannot cross the bridge"))
}

/// A receiver: an object handle, or a class name.
fn receiver(owner: &str, value: &Value, runtime: &Runtime) -> Result<usize, String> {
    if let Some(id) = handle_id(value) {
        return pointer_of(owner, id).ok_or_else(|| "astral.objc: that object was released".to_owned());
    }
    match value {
        Value::String(name) => match (runtime.class_named)(name) {
            0 => Err(format!("astral.objc: no class named {name}")),
            class => Ok(class),
        },
        _ => Err("astral.objc: expected an object or a class name".into()),
    }
}

/// Runs `work` on the main thread without holding the plugin lock while it
/// waits, so main-thread hooks can still reach Lua.
fn off_lock<T>(runtime: &Runtime, work: impl FnOnce() -> T) -> T {
    if (runtime.on_main)() { work() } else { super::while_unlocked(work) }
}

fn send_value(owner: &str, target: usize, selector_name: &str, arguments: &[Value]) -> Result<Value, String> {
    let runtime = runtime()?;
    if target == 0 {
        return Ok(Value::Null);
    }
    let selector = (runtime.selector)(selector_name);
    let encodings = (runtime.signature)(target, selector).ok_or_else(|| {
        format!(
            "astral.objc: {} does not respond to {selector_name}",
            (runtime.name_of_class)((runtime.class_of)(target))
        )
    })?;
    let kinds = parse_kinds(&encodings)?;
    let (result_kind, parameter_kinds) = kinds.split_first().ok_or("astral.objc: empty signature")?;
    if parameter_kinds.len() != arguments.len() {
        return Err(format!(
            "astral.objc: {selector_name} takes {} arguments, got {}",
            parameter_kinds.len(),
            arguments.len()
        ));
    }
    let mut marshal = CallMarshal::new(owner, runtime);
    let encoded = parameter_kinds
        .iter()
        .zip(arguments)
        .map(|(kind, value)| types::encode(kind, value, &mut marshal))
        .collect::<Result<Vec<_>, _>>()?;
    if types::consumes_receiver(selector_name) {
        (runtime.retain)(target);
    }
    let result = off_lock(runtime, || (runtime.invoke)(target, selector, encoded))?;
    let value = types::decode(result_kind, &result, types::returns_retained(selector_name), &mut marshal);
    match marshal.failure.take() {
        Some(error) => Err(error),
        None => Ok(value),
    }
}

unsafe fn push_values(state: *mut LuaState, values: &[Value]) -> c_int {
    for value in values {
        unsafe { push_json(state, value, 0) };
    }
    values.len() as c_int
}

// ---- Lua functions ----

pub unsafe fn class(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let name = unsafe { check_text(state, 1) }?;
    let runtime = runtime()?;
    match (runtime.class_named)(&name) {
        0 => Ok(0),
        class => {
            let id = adopt(&owner, class, false)?;
            unsafe { push_json(state, &handle_value(id), 0) };
            Ok(1)
        }
    }
}

pub unsafe fn send(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let runtime = runtime()?;
    let target = unsafe { argument(state, 1) }?;
    let target = receiver(&owner, &target, runtime)?;
    let selector = unsafe { check_text(state, 2) }?;
    let count = unsafe { lua::lua_gettop(state) };
    let arguments = (3..=count)
        .map(|index| unsafe { argument(state, index) })
        .collect::<Result<Vec<_>, _>>()?;
    let value = send_value(&owner, target, &selector, &arguments)?;
    Ok(unsafe { push_values(state, &[value]) })
}

pub unsafe fn responds(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let runtime = runtime()?;
    let target = receiver(&owner, &unsafe { argument(state, 1) }?, runtime)?;
    let selector = (runtime.selector)(&unsafe { check_text(state, 2) }?);
    unsafe { lua::lua_pushboolean(state, c_int::from((runtime.signature)(target, selector).is_some())) };
    Ok(1)
}

pub unsafe fn release(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    if let Some(id) = handle_id(&unsafe { argument(state, 1) }?) {
        release_handle(&owner, id);
    }
    Ok(0)
}

pub unsafe fn inspect(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let runtime = runtime()?;
    let target = receiver(&owner, &unsafe { argument(state, 1) }?, runtime)?;
    let is_class = (runtime.is_class)(target);
    let class = if is_class { target } else { (runtime.class_of)(target) };
    let info = json!({
        "class": (runtime.name_of_class)(class),
        "is_class": is_class,
        "address": target,
        "description": off_lock(runtime, || (runtime.describe)(target)),
        "text": (runtime.text)(target),
    });
    unsafe { push_json(state, &info, 0) };
    Ok(1)
}

pub unsafe fn text(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let runtime = runtime()?;
    let value = unsafe { argument(state, 1) }?;
    let Some(id) = handle_id(&value) else { return Ok(0) };
    let pointer = pointer_of(&owner, id).ok_or("astral.objc: that object was released")?;
    match (runtime.text)(pointer) {
        Some(text) => {
            unsafe { lua::push_str(state, &text) };
            Ok(1)
        }
        None => Ok(0),
    }
}

pub unsafe fn from_address(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let address = unsafe { argument(state, 1) }?.as_u64().unwrap_or(0) as usize;
    if address == 0 {
        return Ok(0);
    }
    let id = adopt(&owner, address, false)?;
    unsafe { push_json(state, &handle_value(id), 0) };
    Ok(1)
}

fn class_target(owner: &str, value: &Value, selector: &str, runtime: &Runtime) -> Result<(usize, String), String> {
    let mut class = receiver(owner, value, runtime)?;
    if !(runtime.is_class)(class) {
        class = (runtime.class_of)(class);
    }
    match selector.strip_prefix('+') {
        Some(name) => Ok(((runtime.class_of)(class), name.to_owned())),
        None => Ok((class, selector.trim_start_matches('-').to_owned())),
    }
}

fn list(entries: Vec<(String, String)>) -> Value {
    Value::Array(
        entries
            .into_iter()
            .map(|(name, types)| json!({"name": name, "types": types}))
            .collect(),
    )
}

pub unsafe fn methods(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let runtime = runtime()?;
    let target = unsafe { argument(state, 1) }?;
    let selector = if unsafe { lua::lua_toboolean(state, 2) } != 0 { "+" } else { "" };
    let (class, _) = class_target(&owner, &target, selector, runtime)?;
    unsafe { push_json(state, &list((runtime.methods)(class)), 0) };
    Ok(1)
}

pub unsafe fn ivars(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let runtime = runtime()?;
    let (class, _) = class_target(&owner, &unsafe { argument(state, 1) }?, "", runtime)?;
    unsafe { push_json(state, &list((runtime.ivars)(class)), 0) };
    Ok(1)
}

fn ivar_slot(owner: &str, value: &Value, name: &str, runtime: &Runtime) -> Result<(usize, isize, Kind), String> {
    let object = receiver(owner, value, runtime)?;
    let (offset, encoding) =
        (runtime.ivar)((runtime.class_of)(object), name).ok_or_else(|| format!("astral.objc: no instance variable named {name}"))?;
    let kind = parse_kinds(&[encoding])?.remove(0);
    Ok((object, offset, kind))
}

pub unsafe fn get_ivar(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let runtime = runtime()?;
    let name = unsafe { check_text(state, 2) }?;
    let (object, offset, kind) = ivar_slot(&owner, &unsafe { argument(state, 1) }?, &name, runtime)?;
    let size = kind.size().ok_or("astral.objc: unsupported instance variable type")?;
    let bytes = unsafe { core::slice::from_raw_parts((object as isize + offset) as *const u8, size) }.to_vec();
    let mut marshal = CallMarshal::new(&owner, runtime);
    let value = types::decode(&kind, &bytes, false, &mut marshal);
    Ok(unsafe { push_values(state, &[value]) })
}

pub unsafe fn set_ivar(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let runtime = runtime()?;
    let name = unsafe { check_text(state, 2) }?;
    let target = unsafe { argument(state, 1) }?;
    let value = unsafe { argument(state, 3) }?;
    let (object, offset, kind) = ivar_slot(&owner, &target, &name, runtime)?;
    let mut marshal = CallMarshal::new(&owner, runtime);
    if matches!(kind, Kind::Object(_) | Kind::Block | Kind::Class) {
        let pointer = marshal.object(&value, &kind)?;
        if !(runtime.set_object_ivar)(object, &name, pointer) {
            return Err(format!("astral.objc: could not set {name}"));
        }
        return Ok(0);
    }
    let bytes = types::encode(&kind, &value, &mut marshal)?;
    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), (object as isize + offset) as *mut u8, bytes.len()) };
    Ok(0)
}

unsafe fn check_function(state: *mut LuaState, index: c_int) -> Result<c_int, String> {
    if !unsafe { lua::is_function(state, index) } {
        return Err(format!("bad argument #{index} (function expected)"));
    }
    unsafe {
        lua::lua_pushvalue(state, index);
        Ok(lua::reference(state))
    }
}

fn install_hook(
    state: *mut LuaState,
    owner: &str,
    class: usize,
    selector_name: &str,
    added_types: Option<&str>,
    reference: c_int,
) -> Result<(), String> {
    let runtime = runtime()?;
    let selector = (runtime.selector)(selector_name);
    {
        let guard = registry();
        if let Some(existing) = guard.as_ref().and_then(|registry| registry.hooks.get(&(class, selector))) {
            unsafe { lua::release(state, reference) };
            return Err(format!(
                "astral.objc: {selector_name} on {} is already hooked by {}",
                (runtime.name_of_class)(class),
                existing.owner
            ));
        }
    }
    if let Some(types) = added_types {
        let kinds = types::parse_signature(types).unwrap_or_default();
        if kinds.len() < 3 || kinds[1] != Kind::Object(None) || kinds[2] != Kind::Selector {
            unsafe { lua::release(state, reference) };
            return Err("astral.objc: method types must be the return type, then @ and : (like \"v@:@\")".into());
        }
    }
    if let Err(error) = off_lock(runtime, || (runtime.hook)(class, selector, added_types)) {
        unsafe { lua::release(state, reference) };
        return Err(error);
    }
    registry().get_or_insert_with(Registry::default).hooks.insert(
        (class, selector),
        Hook {
            owner: owner.to_owned(),
            reference,
            selector_name: selector_name.to_owned(),
            added: added_types.is_some(),
        },
    );
    Ok(())
}

pub unsafe fn hook(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let runtime = runtime()?;
    let selector = unsafe { check_text(state, 2) }?;
    let (class, selector) = class_target(&owner, &unsafe { argument(state, 1) }?, &selector, runtime)?;
    let reference = unsafe { check_function(state, 3) }?;
    install_hook(state, &owner, class, &selector, None, reference)?;
    unsafe { lua::lua_pushboolean(state, 1) };
    Ok(1)
}

pub unsafe fn add_method(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let runtime = runtime()?;
    let selector = unsafe { check_text(state, 2) }?;
    let (class, selector) = class_target(&owner, &unsafe { argument(state, 1) }?, &selector, runtime)?;
    let types = unsafe { check_text(state, 3) }?;
    let reference = unsafe { check_function(state, 4) }?;
    install_hook(state, &owner, class, &selector, Some(&types), reference)?;
    unsafe { lua::lua_pushboolean(state, 1) };
    Ok(1)
}

pub unsafe fn unhook(state: *mut LuaState) -> Outcome {
    let (plugin, owner) = owner_of(state)?;
    let runtime = runtime()?;
    let selector = unsafe { check_text(state, 2) }?;
    let (class, selector) = class_target(&owner, &unsafe { argument(state, 1) }?, &selector, runtime)?;
    let selector = (runtime.selector)(&selector);
    let removed = {
        let mut guard = registry();
        let Some(registry) = guard.as_mut() else { return Ok(0) };
        match registry.hooks.get(&(class, selector)) {
            Some(hook) if hook.owner == owner => registry.hooks.remove(&(class, selector)),
            _ => None,
        }
    };
    if let Some(hook) = removed {
        off_lock(runtime, || (runtime.unhook)(class, selector));
        unsafe { lua::release((*plugin).state(), hook.reference) };
    }
    Ok(0)
}

pub unsafe fn subclass(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let runtime = runtime()?;
    let name = unsafe { check_text(state, 1) }?;
    let superclass = receiver(&owner, &unsafe { argument(state, 2) }?, runtime)?;
    let class = match (runtime.class_named)(&name) {
        0 => off_lock(runtime, || (runtime.subclass)(&name, superclass))?,
        existing if (runtime.superclass_of)(existing) == superclass => existing,
        _ => return Err(format!("astral.objc: a different class named {name} already exists")),
    };
    let id = adopt(&owner, class, false)?;
    unsafe { push_json(state, &handle_value(id), 0) };
    Ok(1)
}

pub unsafe fn block(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let runtime = runtime()?;
    let signature = unsafe { check_text(state, 1) }?;
    let kinds = types::parse_signature(&signature).ok_or("astral.objc: bad block signature")?;
    let (result, parameters) = kinds.split_first().ok_or("astral.objc: empty block signature")?;
    let scalar = |kind: &Kind| {
        !matches!(
            kind,
            Kind::Struct { .. } | Kind::Union { .. } | Kind::Array { .. } | Kind::Unsupported(_)
        )
    };
    if !scalar(result) || !parameters.iter().all(scalar) {
        return Err("astral.objc: blocks take and return only numbers, booleans, objects, selectors and pointers".into());
    }
    let floats = parameters.iter().filter(|kind| matches!(kind, Kind::Float | Kind::Double)).count();
    let integers = parameters.len() - floats;
    if integers > BLOCK_INTEGERS || floats > BLOCK_FLOATS || parameters.contains(&Kind::Void) {
        return Err("astral.objc: blocks take at most 6 integer-like and 6 floating-point arguments".into());
    }
    let reference = unsafe { check_function(state, 2) }?;
    let identifier = {
        let mut guard = registry();
        let registry = guard.get_or_insert_with(Registry::default);
        registry.next_block += 1;
        let identifier = registry.next_block;
        registry.blocks.insert(
            identifier,
            Block {
                owner: owner.clone(),
                reference,
                types: kinds.clone(),
            },
        );
        identifier
    };
    let pointer = (runtime.make_block)(identifier, matches!(result, Kind::Float | Kind::Double));
    let id = adopt(&owner, pointer, true)?;
    unsafe { push_json(state, &handle_value(id), 0) };
    Ok(1)
}

// ---- calls from the runtime into plugins ----

struct Firing {
    owner: String,
    parameters: Vec<Kind>,
    result: Kind,
    selector_name: String,
    original: Option<Vec<u8>>,
}

thread_local! {
    static FIRING: RefCell<Vec<Firing>> = const { RefCell::new(Vec::new()) };
}

/// What a hooked call should do once the plugin has seen it.
pub enum Fired {
    /// Run the original implementation untouched.
    Original,
    /// Return these bytes (empty for `void`).
    Return(Vec<u8>),
}

fn lock_for_callback(runtime: &Runtime) -> Option<super::Held> {
    if (runtime.on_main)() {
        super::try_lock_within(MAIN_THREAD_PATIENCE)
    } else {
        Some(super::lock())
    }
}

fn running_plugin(owner: &str) -> Option<*mut Plugin> {
    find(owner).filter(|plugin| unsafe { (**plugin).running() && (**plugin).unrestricted })
}

fn stop_if_failed(plugin: *mut Plugin) {
    if unsafe { (*plugin).failed } {
        let identifier = unsafe { (*plugin).identifier().to_owned() };
        crate::support::executor::spawn(move || {
            let _held = super::lock();
            if let Some(plugin) = find(&identifier) {
                super::stop_plugin(plugin);
            }
        });
    }
}

/// Called by the runtime for every message to a hooked method.
/// `class` is the hooked class the implementation was found on.
pub fn fire(class: usize, selector: usize, receiver: usize, encodings: &[String], arguments: &[Vec<u8>]) -> Fired {
    let Ok(runtime) = runtime() else { return Fired::Original };
    let Some(_held) = lock_for_callback(runtime) else {
        return Fired::Original;
    };
    let (owner, reference, selector_name, added) = {
        let guard = registry();
        let Some(hook) = guard.as_ref().and_then(|registry| registry.hooks.get(&(class, selector))) else {
            return Fired::Original;
        };
        (hook.owner.clone(), hook.reference, hook.selector_name.clone(), hook.added)
    };
    let Some(plugin) = running_plugin(&owner) else {
        return Fired::Original;
    };
    let Ok(kinds) = parse_kinds(encodings) else {
        return Fired::Original;
    };
    let Some((result, parameters)) = kinds.split_first() else {
        return Fired::Original;
    };
    let state = unsafe { (*plugin).state() };
    let top = unsafe { lua::lua_gettop(state) };
    let mut marshal = CallMarshal::new(&owner, runtime);
    let receiver = marshal.wrap(receiver, false);
    let values: Vec<Value> = parameters
        .iter()
        .zip(arguments)
        .map(|(kind, bytes)| types::decode(kind, bytes, false, &mut marshal))
        .collect();
    drop(marshal);
    FIRING.with(|firing| {
        firing.borrow_mut().push(Firing {
            owner: owner.clone(),
            parameters: parameters.to_vec(),
            result: result.clone(),
            selector_name: if added { String::new() } else { selector_name.clone() },
            original: None,
        });
    });
    unsafe {
        lua::push_reference(state, reference);
        push_json(state, &receiver, 0);
        lua::push_str(state, &selector_name);
        push_values(state, &values);
    }
    let called = super::call(plugin, 2 + values.len() as c_int, 1, "objc hook");
    let firing = FIRING.with(|firing| firing.borrow_mut().pop());
    let returned = if called { unsafe { to_json(state, -1, 0) } } else { None };
    unsafe { lua::lua_settop(state, top) };
    let Some(firing) = firing else { return Fired::Original };
    if !called {
        stop_if_failed(plugin);
        return match firing.original {
            Some(bytes) => Fired::Return(bytes),
            None if added => Fired::Return(vec![0; result.size().unwrap_or(0)]),
            None => Fired::Original,
        };
    }
    let returned = returned.unwrap_or(Value::Null);
    if *result == Kind::Void {
        return Fired::Return(Vec::new());
    }
    let owned_result = types::returns_retained(&selector_name);
    let bytes = if returned.is_null() {
        match firing.original {
            Some(bytes) => bytes,
            None => vec![0; result.size().unwrap_or(0)],
        }
    } else {
        let mut marshal = CallMarshal::new(&owner, runtime);
        match types::encode(result, &returned, &mut marshal) {
            Ok(bytes) => {
                // The value must outlive this call: keep made objects alive
                // by adopting them into the plugin's handles.
                for pointer in core::mem::take(&mut marshal.temporaries) {
                    let _ = adopt(&owner, pointer, true);
                }
                bytes
            }
            Err(error) => {
                drop(marshal);
                super::report(plugin, "objc hook", &error);
                stop_if_failed(plugin);
                return match firing.original {
                    Some(bytes) => Fired::Return(bytes),
                    None => Fired::Original,
                };
            }
        }
    };
    if owned_result && matches!(result, Kind::Object(_)) && bytes.len() == 8 {
        let mut word = [0u8; 8];
        word.copy_from_slice(&bytes);
        let pointer = u64::from_le_bytes(word) as usize;
        if pointer != 0 {
            (runtime.retain)(pointer);
        }
    }
    Fired::Return(bytes)
}

/// `astral.objc.original(...)`, valid only inside a hook: runs the method's
/// own implementation, with new arguments if any are given.
pub unsafe fn original(state: *mut LuaState) -> Outcome {
    let (_, owner) = owner_of(state)?;
    let runtime = runtime()?;
    let (parameters, result, selector_name) = FIRING
        .with(|firing| {
            firing
                .borrow()
                .last()
                .filter(|firing| firing.owner == owner)
                .map(|firing| (firing.parameters.clone(), firing.result.clone(), firing.selector_name.clone()))
        })
        .ok_or("astral.objc.original can only be called inside a hook, on the hook's own thread")?;
    if selector_name.is_empty() {
        return Err("astral.objc.original: a method added with add_method has no original".into());
    }
    let count = unsafe { lua::lua_gettop(state) } as usize;
    let mut marshal = CallMarshal::new(&owner, runtime);
    let arguments = if count == 0 {
        None
    } else if count != parameters.len() {
        return Err(format!(
            "astral.objc.original: {selector_name} takes {} arguments, got {count}",
            parameters.len()
        ));
    } else {
        let mut encoded = Vec::with_capacity(count);
        for (index, kind) in parameters.iter().enumerate() {
            let value = unsafe { argument(state, index as c_int + 1) }?;
            encoded.push(types::encode(kind, &value, &mut marshal)?);
        }
        Some(encoded)
    };
    let bytes = (runtime.call_original)(arguments)?;
    let owned = types::returns_retained(&selector_name);
    let value = types::decode(&result, &bytes, owned, &mut marshal);
    FIRING.with(|firing| {
        if let Some(firing) = firing.borrow_mut().last_mut() {
            firing.original = Some(bytes);
        }
    });
    Ok(unsafe { push_values(state, &[value]) })
}

/// Called by a block made with `astral.objc.block`. Integer-like arguments
/// arrive in `integers`, floating-point ones in `floats`, in order.
pub fn fire_block(identifier: u64, integers: [u64; BLOCK_INTEGERS], floats: [f64; BLOCK_FLOATS]) -> (u64, f64) {
    let Ok(runtime) = runtime() else { return (0, 0.0) };
    let Some(_held) = lock_for_callback(runtime) else { return (0, 0.0) };
    let (owner, reference, kinds) = {
        let guard = registry();
        let Some(block) = guard.as_ref().and_then(|registry| registry.blocks.get(&identifier)) else {
            return (0, 0.0);
        };
        (block.owner.clone(), block.reference, block.types.clone())
    };
    let Some(plugin) = running_plugin(&owner) else { return (0, 0.0) };
    let Some((result, parameters)) = kinds.split_first() else {
        return (0, 0.0);
    };
    let mut marshal = CallMarshal::new(&owner, runtime);
    let (mut next_integer, mut next_float) = (0, 0);
    let values: Vec<Value> = parameters
        .iter()
        .map(|kind| {
            let bytes = match kind {
                Kind::Float => {
                    next_float += 1;
                    (f32::from_bits(floats[next_float - 1].to_bits() as u32)).to_le_bytes().to_vec()
                }
                Kind::Double => {
                    next_float += 1;
                    floats[next_float - 1].to_le_bytes().to_vec()
                }
                _ => {
                    next_integer += 1;
                    integers[next_integer - 1].to_le_bytes().to_vec()
                }
            };
            types::decode(kind, &bytes, false, &mut marshal)
        })
        .collect();
    let state = unsafe { (*plugin).state() };
    let top = unsafe { lua::lua_gettop(state) };
    unsafe {
        lua::push_reference(state, reference);
        push_values(state, &values);
    }
    let called = super::call(plugin, values.len() as c_int, 1, "objc block");
    let returned = if called { unsafe { to_json(state, -1, 0) } } else { None };
    unsafe { lua::lua_settop(state, top) };
    if !called {
        stop_if_failed(plugin);
        return (0, 0.0);
    }
    let returned = returned.unwrap_or(Value::Null);
    let Ok(bytes) = types::encode(result, &returned, &mut marshal) else {
        return (0, 0.0);
    };
    for pointer in core::mem::take(&mut marshal.temporaries) {
        let _ = adopt(&owner, pointer, true);
    }
    match result {
        Kind::Void => (0, 0.0),
        Kind::Float => {
            let mut buffer = [0u8; 4];
            buffer.copy_from_slice(&bytes[..4]);
            (0, f64::from_bits(u64::from(u32::from_le_bytes(buffer))))
        }
        Kind::Double => {
            let mut buffer = [0u8; 8];
            buffer.copy_from_slice(&bytes[..8]);
            (0, f64::from_le_bytes(buffer))
        }
        _ => {
            let mut buffer = [0u8; 8];
            buffer[..bytes.len().min(8)].copy_from_slice(&bytes[..bytes.len().min(8)]);
            (u64::from_le_bytes(buffer), 0.0)
        }
    }
}

/// Undoes everything a plugin did through the bridge: hooks come off,
/// blocks stop calling it, and its objects are released.
pub fn stop(plugin: &Plugin) {
    let Some(runtime) = RUNTIME.get() else { return };
    let owner = plugin.identifier();
    let state = plugin.state();
    let (hooks, blocks) = {
        let mut guard = registry();
        let Some(registry) = guard.as_mut() else { return };
        let hooks: Vec<((usize, usize), c_int)> = registry
            .hooks
            .iter()
            .filter(|(_, hook)| hook.owner == owner)
            .map(|(key, hook)| (*key, hook.reference))
            .collect();
        for (key, _) in &hooks {
            registry.hooks.remove(key);
        }
        let blocks: Vec<(u64, c_int)> = registry
            .blocks
            .iter()
            .filter(|(_, block)| block.owner == owner)
            .map(|(identifier, block)| (*identifier, block.reference))
            .collect();
        for (identifier, _) in &blocks {
            registry.blocks.remove(identifier);
        }
        (hooks, blocks)
    };
    for ((class, selector), reference) in hooks {
        off_lock(runtime, || (runtime.unhook)(class, selector));
        unsafe { lua::release(state, reference) };
    }
    for (_, reference) in blocks {
        unsafe { lua::release(state, reference) };
    }
    let released: Vec<usize> = {
        let mut guard = handles();
        let Some(table) = guard.as_mut() else { return };
        let ids: Vec<u64> = table
            .by_id
            .iter()
            .filter(|(_, (_, holder))| holder == owner)
            .map(|(id, _)| *id)
            .collect();
        table.counts.remove(owner);
        ids.into_iter()
            .filter_map(|id| {
                let (pointer, holder) = table.by_id.remove(&id)?;
                table.by_pointer.remove(&(holder, pointer));
                Some(pointer)
            })
            .collect()
    };
    for pointer in released {
        (runtime.release)(pointer);
    }
}
