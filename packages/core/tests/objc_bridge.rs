//! The Objective-C bridge against a fake runtime: marshalling, handles,
//! hooks, `original`, blocks and the full-access gate.

use crate::support;

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;

use astral_core::lua::host::objc::types::{self, Kind, Marshal};
use astral_core::lua::host::objc::{self, Fired, Runtime};
use serde_json::{Value, json};
use support::{developer_settings, eval, set_setting, start_host, stop_host, write};

// ---- type encodings ----

struct Plain;

impl Marshal for Plain {
    fn object(&mut self, value: &Value, _: &Kind) -> Result<usize, String> {
        Ok(value.as_u64().unwrap_or(0) as usize)
    }
    fn wrap(&mut self, pointer: usize, _: bool) -> Value {
        json!(pointer)
    }
    fn selector(&mut self, _: &str) -> usize {
        7
    }
    fn selector_name(&mut self, _: usize) -> String {
        "seven".into()
    }
    fn c_string(&mut self, _: &str) -> usize {
        0
    }
    fn read_c_string(&mut self, _: usize) -> Option<String> {
        None
    }
}

#[test]
fn parses_method_signatures() {
    let kinds = types::parse_signature("v32@0:8{CGRect={CGPoint=dd}{CGSize=dd}}16Q48r^v56@\"NSString\"64@?<v@?B>72").expect("signature");
    assert_eq!(kinds[0], Kind::Void);
    assert_eq!(kinds[1], Kind::Object(None));
    assert_eq!(kinds[2], Kind::Selector);
    assert!(matches!(&kinds[3], Kind::Struct { name, .. } if name == "CGRect"));
    assert_eq!(kinds[3].layout(), Some((32, 8)));
    assert_eq!(kinds[4], Kind::Int { bytes: 8, signed: false });
    assert_eq!(kinds[5], Kind::Pointer);
    assert_eq!(kinds[6], Kind::Object(Some("NSString".into())));
    assert_eq!(kinds[7], Kind::Block);
    assert_eq!(types::parse("{_NSRange=QQ}").layout(), Some((16, 8)));
    assert_eq!(types::parse("{mixed=cid}").layout(), Some((16, 8)));
    assert_eq!(types::parse("[4f]").layout(), Some((16, 4)));
    assert!(matches!(types::parse("{opaque}"), Kind::Unsupported(_)));
    assert!(types::parse("{bits=b3b5}").layout().is_none());
}

#[test]
fn converts_values_both_ways() {
    let rect = types::parse("{CGRect={CGPoint=dd}{CGSize=dd}}");
    let bytes = types::encode(&rect, &json!({"x": 1, "y": 2.5, "width": 30, "height": 40}), &mut Plain).expect("rect");
    assert_eq!(bytes.len(), 32);
    assert_eq!(
        types::decode(&rect, &bytes, false, &mut Plain),
        json!({"x": 1.0, "y": 2.5, "width": 30.0, "height": 40.0})
    );
    let nested = types::encode(
        &rect,
        &json!({"origin": {"x": 3, "y": 4}, "size": {"width": 5, "height": 6}}),
        &mut Plain,
    )
    .expect("nested");
    assert_eq!(types::decode(&rect, &nested, false, &mut Plain)["height"], json!(6.0));
    let positional = types::encode(&rect, &json!([9, 8, 7, 6]), &mut Plain).expect("array");
    assert_eq!(types::decode(&rect, &positional, false, &mut Plain)["x"], json!(9.0));

    let signed = Kind::Int { bytes: 2, signed: true };
    let bytes = types::encode(&signed, &json!(-3), &mut Plain).expect("short");
    assert_eq!(types::decode(&signed, &bytes, false, &mut Plain), json!(-3));
    let flag = types::encode(&Kind::Bool, &json!(true), &mut Plain).expect("bool");
    assert_eq!(types::decode(&Kind::Bool, &flag, false, &mut Plain), json!(true));
    let single = types::encode(&Kind::Float, &json!(0.5), &mut Plain).expect("float");
    assert_eq!(types::decode(&Kind::Float, &single, false, &mut Plain), json!(0.5));
    let selector = types::encode(&Kind::Selector, &json!("anything"), &mut Plain).expect("selector");
    assert_eq!(types::decode(&Kind::Selector, &selector, false, &mut Plain), json!("seven"));
    assert!(types::encode(&Kind::Int { bytes: 4, signed: true }, &json!("text"), &mut Plain).is_err());

    assert!(types::returns_retained("alloc"));
    assert!(types::returns_retained("initWithFrame:"));
    assert!(types::returns_retained("copy"));
    assert!(types::returns_retained("newThing"));
    assert!(!types::returns_retained("newsletter"));
    assert!(!types::returns_retained("initialize2"));
    assert!(types::consumes_receiver("init"));
    assert!(!types::consumes_receiver("copy"));
}

// ---- a fake runtime ----

#[derive(Default)]
struct World {
    next: usize,
    /// pointer → (class name, retain count, text, counter value)
    objects: HashMap<usize, (String, i64, Option<String>, i64)>,
    selectors: Vec<String>,
    hooked: Vec<(usize, usize)>,
}

static WORLD: Mutex<Option<World>> = Mutex::new(None);

type Call = (usize, usize, Vec<Vec<u8>>);

thread_local! {
    static INFLIGHT: RefCell<Vec<Call>> = const { RefCell::new(Vec::new()) };
}

const COUNTER_CLASS: usize = 0x10;
const STRING_CLASS: usize = 0x20;

fn world<T>(work: impl FnOnce(&mut World) -> T) -> T {
    let mut guard = WORLD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    work(guard.get_or_insert_with(|| World {
        next: 0x1000,
        ..World::default()
    }))
}

fn make(class: &str, text: Option<String>) -> usize {
    world(|world| {
        world.next += 0x10;
        let pointer = world.next;
        world.objects.insert(pointer, (class.to_owned(), 1, text, 0));
        pointer
    })
}

fn class_named(name: &str) -> usize {
    match name {
        "Counter" => COUNTER_CLASS,
        "NSString" => STRING_CLASS,
        _ => 0,
    }
}

fn class_of(pointer: usize) -> usize {
    if pointer == COUNTER_CLASS || pointer == STRING_CLASS {
        return pointer + 1;
    }
    world(|world| world.objects.get(&pointer).map_or(0, |object| class_named(&object.0)))
}

fn name_of_class(class: usize) -> String {
    match class {
        COUNTER_CLASS => "Counter".into(),
        STRING_CLASS => "NSString".into(),
        _ => "Meta".into(),
    }
}

fn retain(pointer: usize) {
    world(|world| {
        if let Some(object) = world.objects.get_mut(&pointer) {
            object.1 += 1;
        }
    });
}

fn release(pointer: usize) {
    world(|world| {
        if let Some(object) = world.objects.get_mut(&pointer) {
            object.1 -= 1;
        }
    });
}

fn text(pointer: usize) -> Option<String> {
    world(|world| world.objects.get(&pointer).and_then(|object| object.2.clone()))
}

fn selector(name: &str) -> usize {
    world(|world| match world.selectors.iter().position(|known| known == name) {
        Some(index) => index + 1,
        None => {
            world.selectors.push(name.to_owned());
            world.selectors.len()
        }
    })
}

fn selector_name(selector: usize) -> String {
    world(|world| world.selectors.get(selector - 1).cloned().unwrap_or_default())
}

fn signature(target: usize, selector: usize) -> Option<Vec<String>> {
    let name = selector_name(selector);
    let types: &[&str] = match (target, name.as_str()) {
        (COUNTER_CLASS, "new") => &["@"],
        (STRING_CLASS, "stringWithString:") => &["@", "@"],
        (COUNTER_CLASS | STRING_CLASS, _) => return None,
        (_, "add:") => &["q", "q"],
        (_, "value") => &["q"],
        (_, "label") => &["@"],
        (_, "frame") => &["{CGRect={CGPoint=dd}{CGSize=dd}}"],
        _ => return None,
    };
    Some(types.iter().map(|kind| (*kind).to_owned()).collect())
}

fn word(bytes: &[u8]) -> u64 {
    let mut buffer = [0u8; 8];
    buffer.copy_from_slice(&bytes[..8]);
    u64::from_le_bytes(buffer)
}

fn run(target: usize, selector: usize, arguments: &[Vec<u8>]) -> Vec<u8> {
    match selector_name(selector).as_str() {
        "new" => (make("Counter", None) as u64).to_le_bytes().to_vec(),
        "stringWithString:" => {
            let source = text(word(&arguments[0]) as usize);
            let made = make("NSString", source);
            // Autoreleased: the caller does not own it.
            release(made);
            retain(made);
            world(|world| world.objects.get_mut(&made).map(|object| object.1 = 0));
            (made as u64).to_le_bytes().to_vec()
        }
        "add:" => world(|world| {
            let object = world.objects.get_mut(&target).expect("counter");
            object.3 += word(&arguments[0]) as i64;
            object.3.to_le_bytes().to_vec()
        }),
        "value" => world(|world| world.objects[&target].3.to_le_bytes().to_vec()),
        "label" => {
            let made = make("NSString", Some("counter".into()));
            world(|world| world.objects.get_mut(&made).map(|object| object.1 = 0));
            (made as u64).to_le_bytes().to_vec()
        }
        "frame" => [1.0f64, 2.0, 30.0, 40.0].iter().flat_map(|value| value.to_le_bytes()).collect(),
        _ => Vec::new(),
    }
}

#[allow(clippy::needless_pass_by_value, reason = "the runtime's signature hands the arguments over")]
fn invoke(target: usize, selector: usize, arguments: Vec<Vec<u8>>) -> Result<Vec<u8>, String> {
    let class = if target == COUNTER_CLASS || target == STRING_CLASS {
        target + 1
    } else {
        class_of(target)
    };
    if world(|world| world.hooked.contains(&(class, selector))) {
        let encodings = signature(target, selector).unwrap_or_default();
        INFLIGHT.with(|inflight| inflight.borrow_mut().push((target, selector, arguments.clone())));
        let fired = objc::fire(class, selector, target, &encodings, &arguments);
        INFLIGHT.with(|inflight| inflight.borrow_mut().pop());
        return Ok(match fired {
            Fired::Original => run(target, selector, &arguments),
            Fired::Return(bytes) => bytes,
        });
    }
    Ok(run(target, selector, &arguments))
}

fn hook(class: usize, selector: usize, _: Option<&str>) -> Result<(), String> {
    world(|world| world.hooked.push((class, selector)));
    Ok(())
}

fn unhook(class: usize, selector: usize) {
    world(|world| world.hooked.retain(|hooked| *hooked != (class, selector)));
}

fn call_original(arguments: Option<Vec<Vec<u8>>>) -> Result<Vec<u8>, String> {
    let (target, selector, original) = INFLIGHT
        .with(|inflight| inflight.borrow().last().cloned())
        .ok_or("no call in flight")?;
    Ok(run(target, selector, &arguments.unwrap_or(original)))
}

fn register() {
    objc::register(Runtime {
        class_named,
        class_of,
        superclass_of: |_| 0,
        name_of_class,
        is_class: |pointer| pointer == COUNTER_CLASS || pointer == STRING_CLASS,
        retain,
        release,
        describe: |pointer| format!("<object {pointer:#x}>"),
        text,
        make_string: |source| make("NSString", Some(source.to_owned())),
        make_number: |_, _| make("NSNumber", None),
        make_json: |_| make("NSDictionary", None),
        selector,
        selector_name,
        signature,
        invoke,
        hook,
        unhook,
        call_original,
        subclass: |_, _| Err("no subclasses here".into()),
        methods: |_| vec![("add:".into(), "q24@0:8q16".into())],
        ivars: |_| Vec::new(),
        ivar: |_, _| None,
        set_object_ivar: |_, _, _| false,
        make_block: |_, _| make("NSBlock", None),
        on_main: || true,
    });
}

const FULL: &str = "id = 'test.full'\nname = 'full'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['unrestricted', 'storage']\n";
const DECLARED: &str = "id = 'test.declared'\nname = 'declared'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['unrestricted']\n";
const PLAIN: &str = "id = 'test.plain'\nname = 'plain'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['storage']\n";

#[test]
fn plugins_with_full_access_drive_the_runtime() {
    let _guard = support::host_guard();
    // A test that panicked earlier may have left its host running.
    stop_host();
    register();
    let root = support::work("objc-bridge");
    for (folder, manifest) in [("full", FULL), ("declared", DECLARED), ("plain", PLAIN)] {
        write(&root.join("plugins").join(folder).join("manifest.toml"), manifest);
        write(&root.join("plugins").join(folder).join("main.lua"), "return true");
    }
    let settings = developer_settings(&root);
    set_setting(settings, "astral", "full-access.test.full", json!(true));
    start_host(&root, settings, None);

    // Only the plugin the user gave full access gets the bridge and the rest.
    assert_eq!(eval("test.declared", "astral.objc == nil"), "true");
    assert_eq!(eval("test.plain", "astral.objc == nil"), "true");
    assert_eq!(eval("test.full", "astral.objc ~= nil"), "true");
    assert_eq!(eval("test.full", "type(load)"), "function");
    assert_eq!(eval("test.plain", "type(load)"), "nil");
    assert_eq!(eval("test.full", "type(astral.phoenix.methods(''))"), "table");
    assert!(eval("test.plain", "astral.phoenix.methods('')").starts_with("error:"));

    let script = r#"
        local objc = astral.objc
        local counter = objc.classes.Counter:new()
        counter:add_(5)
        assert(counter:value() == 5, "add")
        assert(counter:frame().width == 30, "struct")
        assert(tostring(counter:label()) == "counter", "string")
        assert(tostring(objc.string("hello")) == "hello", "made string")
        assert(objc.classes.Counter == objc.class("Counter"), "classes cache")
        assert(not pcall(counter.missingThing, counter), "unknown selectors fail")
        objc.hook("Counter", "add:", function(self, amount)
            assert(self == counter, "self")
            return objc.original(amount * 10)
        end)
        counter:add_(1)
        assert(counter:value() == 15, "hooked add")
        objc.hook("Counter", "value", function(self) return 99 end)
        assert(counter:value() == 99, "replaced value")
        assert(not pcall(objc.hook, "Counter", "value", function() end), "one hook per method")
        objc.unhook("Counter", "value")
        objc.unhook("Counter", "add:")
        counter:add_(1)
        assert(counter:value() == 16, "unhooked")
        return "ok"
    "#;
    assert_eq!(eval("test.full", script), "ok");
    let loaded = eval("test.full", "local f = load('return 1 + 1'); return f()");
    assert_eq!(loaded, "2");

    stop_host();
    // Stopping releases every object the plugin still held.
    let leaked: Vec<(usize, i64)> = world(|world| {
        world
            .objects
            .iter()
            .filter(|(_, object)| object.0 == "Counter" && object.1 > 0)
            .map(|(pointer, object)| (*pointer, object.1))
            .collect()
    });
    assert!(leaked.is_empty(), "objects still retained after stop: {leaked:?}");
}
