//! The Objective-C runtime behind `astral.objc`, for plugins the user has
//! given full app access.
//!
//! Messages go through `NSInvocation`, so any method with any signature can
//! be called with arguments the core marshals into bytes. Hooks point a
//! method at `_objc_msgForward` and take over the class's
//! `forwardInvocation:`, so a hooked call arrives here as an `NSInvocation`
//! whatever its signature; the original implementation stays reachable
//! under an alias selector.

use core::ffi::{CStr, c_char, c_uint, c_void};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::CString;
use std::sync::{Mutex, MutexGuard};

use astral_core::lua::host::objc::{self, Fired, Runtime};
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::ffi;
use objc2::rc::autoreleasepool;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::NSString;

unsafe extern "C" {
    fn NSGetSizeAndAlignment(
        types: *const c_char,
        size: *mut usize,
        alignment: *mut usize,
    ) -> *const c_char;
    fn object_isClass(object: *const AnyObject) -> bool;
    fn object_setIvarWithStrongDefault(
        object: *mut AnyObject,
        ivar: *const c_void,
        value: *mut AnyObject,
    );
}

const ALIAS_PREFIX: &str = "astralOriginal_";
const FORWARD_TYPES: &CStr = c"v@:@";

fn sel_of(pointer: usize) -> Sel {
    unsafe { Sel::__internal_from_ptr(pointer as *const u8) }
}

fn sel_value(selector: Sel) -> usize {
    unsafe { core::mem::transmute::<Sel, usize>(selector) }
}

fn register_selector(name: &str) -> Option<Sel> {
    let name = CString::new(name).ok()?;
    unsafe { ffi::sel_registerName(name.as_ptr()) }
}

fn as_object(pointer: usize) -> *mut AnyObject {
    pointer as *mut AnyObject
}

fn as_class(pointer: usize) -> *const AnyClass {
    pointer as *const AnyClass
}

fn c_text(text: *const c_char) -> String {
    if text.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    }
}

fn on_main() -> bool {
    unsafe { libc::pthread_main_np() != 0 }
}

/// Runs `work` on the main thread and waits for it.
fn main_sync<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    if on_main() {
        return work();
    }
    let mut result = None;
    let slot = &mut result;
    DispatchQueue::main().exec_sync(move || *slot = Some(work()));
    result.unwrap_or_else(|| unreachable!("the main queue ran the work"))
}

fn size_of_type(encoding: *const c_char) -> usize {
    let (mut size, mut alignment) = (0usize, 0usize);
    unsafe { NSGetSizeAndAlignment(encoding, &mut size, &mut alignment) };
    size
}

/// Runs an Objective-C call, turning a thrown exception into an error so a
/// plugin's bad message can't take the app down.
fn guarded<T>(work: impl FnOnce() -> T + std::panic::UnwindSafe) -> Result<T, String> {
    objc2::exception::catch(work).map_err(|exception| match exception {
        Some(exception) => {
            let pointer = objc2::rc::Retained::as_ptr(&exception)
                .cast::<AnyObject>()
                .cast_mut();
            let reason: *mut AnyObject = unsafe { msg_send![pointer, reason] };
            let name: *mut AnyObject = unsafe { msg_send![pointer, name] };
            format!(
                "Objective-C exception {}: {}",
                text_of(name as usize).unwrap_or_default(),
                text_of(reason as usize).unwrap_or_default()
            )
        }
        None => "Objective-C exception".into(),
    })
}

// ---- simple queries ----

fn class_named(name: &str) -> usize {
    let Ok(name) = CString::new(name) else {
        return 0;
    };
    unsafe { ffi::objc_lookUpClass(name.as_ptr()) as usize }
}

fn class_of(object: usize) -> usize {
    if object == 0 {
        return 0;
    }
    unsafe { ffi::object_getClass(as_object(object)) as usize }
}

fn superclass_of(class: usize) -> usize {
    if class == 0 {
        return 0;
    }
    unsafe { ffi::class_getSuperclass(as_class(class)) as usize }
}

fn name_of_class(class: usize) -> String {
    if class == 0 {
        return "nil".into();
    }
    c_text(unsafe { ffi::class_getName(as_class(class)) })
}

fn is_class(object: usize) -> bool {
    object != 0 && unsafe { object_isClass(as_object(object)) }
}

fn retain(object: usize) {
    if object != 0 {
        unsafe { ffi::objc_retain(as_object(object)) };
    }
}

fn release(object: usize) {
    if object != 0 {
        unsafe { ffi::objc_release(as_object(object)) };
    }
}

fn text_of(object: usize) -> Option<String> {
    if object == 0 {
        return None;
    }
    let object = as_object(object);
    let is_string: bool = unsafe { msg_send![object, isKindOfClass: class!(NSString)] };
    if !is_string {
        return None;
    }
    let text: *const c_char = unsafe { msg_send![object, UTF8String] };
    (!text.is_null()).then(|| c_text(text))
}

fn describe(object: usize) -> String {
    if object == 0 {
        return "nil".into();
    }
    main_sync(move || {
        autoreleasepool(|_| {
            guarded(|| {
                let description: *mut AnyObject =
                    unsafe { msg_send![as_object(object), description] };
                text_of(description as usize).unwrap_or_default()
            })
            .unwrap_or_else(|error| error)
        })
    })
}

fn make_string(text: &str) -> usize {
    objc2::rc::Retained::into_raw(NSString::from_str(text)) as usize
}

fn make_number(value: f64, boolean: bool) -> usize {
    let number: *mut AnyObject = if boolean {
        unsafe { msg_send![class!(NSNumber), numberWithBool: value != 0.0] }
    } else if value.fract() == 0.0 && value.abs() < 9.0e15 {
        unsafe { msg_send![class!(NSNumber), numberWithLongLong: value as i64] }
    } else {
        unsafe { msg_send![class!(NSNumber), numberWithDouble: value] }
    };
    retain(number as usize);
    number as usize
}

fn make_json(text: &str) -> usize {
    autoreleasepool(|_| {
        let data: *mut AnyObject = unsafe {
            msg_send![class!(NSData), dataWithBytes: text.as_ptr().cast::<c_void>(), length: text.len()]
        };
        let mut failure: *mut AnyObject = core::ptr::null_mut();
        // NSJSONReadingMutableContainers | NSJSONReadingFragmentsAllowed
        let options: usize = 1 | 4;
        let object: *mut AnyObject = unsafe {
            msg_send![class!(NSJSONSerialization), JSONObjectWithData: data, options: options, error: &raw mut failure]
        };
        retain(object as usize);
        object as usize
    })
}

fn selector(name: &str) -> usize {
    register_selector(name).map_or(0, sel_value)
}

fn selector_name(selector: usize) -> String {
    if selector == 0 {
        return String::new();
    }
    sel_of(selector).name().to_string_lossy().into_owned()
}

fn signature_types(signature: *mut AnyObject) -> Vec<String> {
    let count: usize = unsafe { msg_send![signature, numberOfArguments] };
    let result: *const c_char = unsafe { msg_send![signature, methodReturnType] };
    let mut types = vec![c_text(result)];
    for index in 2..count {
        let kind: *const c_char = unsafe { msg_send![signature, getArgumentTypeAtIndex: index] };
        types.push(c_text(kind));
    }
    types
}

fn signature(target: usize, selector: usize) -> Option<Vec<String>> {
    if target == 0 || selector == 0 {
        return None;
    }
    autoreleasepool(|_| {
        let signature: *mut AnyObject =
            unsafe { msg_send![as_object(target), methodSignatureForSelector: sel_of(selector)] };
        (!signature.is_null()).then(|| signature_types(signature))
    })
}

/// Fills an invocation's arguments, checking each against its type's size.
fn set_arguments(
    invocation: *mut AnyObject,
    signature: *mut AnyObject,
    arguments: &[Vec<u8>],
) -> Result<(), String> {
    let count: usize = unsafe { msg_send![signature, numberOfArguments] };
    if count < 2 || count - 2 != arguments.len() {
        return Err(format!(
            "expected {} arguments, got {}",
            count.saturating_sub(2),
            arguments.len()
        ));
    }
    for (offset, bytes) in arguments.iter().enumerate() {
        let index = offset + 2;
        let kind: *const c_char = unsafe { msg_send![signature, getArgumentTypeAtIndex: index] };
        let size = size_of_type(kind);
        if size != bytes.len() {
            return Err(format!(
                "argument {} is {} bytes; the method takes {size}",
                offset + 1,
                bytes.len()
            ));
        }
        let mut buffer = bytes.clone();
        unsafe {
            let _: () = msg_send![invocation, setArgument: buffer.as_mut_ptr().cast::<c_void>(), atIndex: index as isize];
        }
    }
    Ok(())
}

fn return_bytes(invocation: *mut AnyObject, signature: *mut AnyObject) -> Vec<u8> {
    let length: usize = unsafe { msg_send![signature, methodReturnLength] };
    let mut bytes = vec![0u8; length];
    if length > 0 {
        unsafe {
            let _: () = msg_send![invocation, getReturnValue: bytes.as_mut_ptr().cast::<c_void>()];
        }
    }
    bytes
}

fn invoke(target: usize, selector: usize, arguments: Vec<Vec<u8>>) -> Result<Vec<u8>, String> {
    main_sync(move || {
        autoreleasepool(|_| {
            let target = as_object(target);
            let selector = sel_of(selector);
            let signature: *mut AnyObject =
                unsafe { msg_send![target, methodSignatureForSelector: selector] };
            if signature.is_null() {
                return Err(format!(
                    "does not respond to {}",
                    selector.name().to_string_lossy()
                ));
            }
            let invocation: *mut AnyObject = unsafe {
                msg_send![class!(NSInvocation), invocationWithMethodSignature: signature]
            };
            unsafe {
                let _: () = msg_send![invocation, setTarget: target];
                let _: () = msg_send![invocation, setSelector: selector];
            }
            set_arguments(invocation, signature, &arguments)?;
            let address = invocation as usize;
            guarded(move || unsafe {
                let _: () = msg_send![as_object(address), invoke];
            })?;
            Ok(return_bytes(invocation, signature))
        })
    })
}

// ---- hooks ----

struct Hooked {
    /// The implementation before the hook; `None` for methods a plugin added.
    original: Option<Imp>,
    types: CString,
}

#[derive(Default)]
struct Hooks {
    methods: HashMap<(usize, usize), Hooked>,
    /// Classes whose `forwardInvocation:` was taken over, and the
    /// implementation they had before.
    forwarders: HashMap<usize, Imp>,
    /// Methods a plugin added and then removed: they answer with zeros.
    orphans: HashSet<(usize, usize)>,
}

static HOOKS: Mutex<Option<Hooks>> = Mutex::new(None);

fn hooks() -> MutexGuard<'static, Option<Hooks>> {
    HOOKS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

thread_local! {
    /// Hooked invocations being handled on this thread, innermost last.
    static INFLIGHT: RefCell<Vec<(usize, Sel, Sel)>> = const { RefCell::new(Vec::new()) };
}

fn message_forward() -> Imp {
    unsafe { core::mem::transmute::<*const (), Imp>(ffi::_objc_msgForward as *const ()) }
}

fn our_forwarder() -> Imp {
    unsafe {
        core::mem::transmute::<unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject), Imp>(
            forward_invocation,
        )
    }
}

fn alias_of(selector: Sel) -> Option<Sel> {
    register_selector(&format!(
        "{ALIAS_PREFIX}{}",
        selector.name().to_string_lossy()
    ))
}

fn take_over_forwarding(class: usize, table: &mut Hooks) {
    if table.forwarders.contains_key(&class) {
        return;
    }
    let method = unsafe { ffi::class_getInstanceMethod(as_class(class), sel!(forwardInvocation:)) };
    let Some(previous) = (!method.is_null())
        .then(|| unsafe { ffi::method_getImplementation(method) })
        .flatten()
    else {
        return;
    };
    unsafe {
        ffi::class_replaceMethod(
            class as *mut AnyClass,
            sel!(forwardInvocation:),
            our_forwarder(),
            FORWARD_TYPES.as_ptr(),
        )
    };
    table.forwarders.insert(class, previous);
}

fn hook(class: usize, selector: usize, added_types: Option<&str>) -> Result<(), String> {
    if class == 0 || selector == 0 {
        return Err("no such class or selector".into());
    }
    let selector = sel_of(selector);
    let mut guard = hooks();
    let table = guard.get_or_insert_with(Hooks::default);
    let key = (class, sel_value(selector));
    if table.methods.contains_key(&key) {
        return Err("that method is already hooked".into());
    }
    match added_types {
        Some(types) => {
            let types = CString::new(types).map_err(|_| "bad type encoding")?;
            if table.orphans.remove(&key) {
                // The forwarding stub is still in place from last time.
            } else {
                let added = unsafe {
                    ffi::class_addMethod(
                        class as *mut AnyClass,
                        selector,
                        message_forward(),
                        types.as_ptr(),
                    )
                };
                if !added.as_bool() {
                    return Err(format!(
                        "{} already has a method {}",
                        name_of_class(class),
                        selector.name().to_string_lossy()
                    ));
                }
            }
            take_over_forwarding(class, table);
            table.methods.insert(
                key,
                Hooked {
                    original: None,
                    types,
                },
            );
        }
        None => {
            let method = unsafe { ffi::class_getInstanceMethod(as_class(class), selector) };
            if method.is_null() {
                return Err(format!(
                    "{} has no method {}",
                    name_of_class(class),
                    selector.name().to_string_lossy()
                ));
            }
            let original = unsafe { ffi::method_getImplementation(method) }
                .ok_or("method has no implementation")?;
            if original as usize == message_forward() as usize {
                return Err("that method is already forwarded by something else".into());
            }
            let types = CString::new(c_text(unsafe { ffi::method_getTypeEncoding(method) }))
                .unwrap_or_default();
            let alias = alias_of(selector).ok_or("could not make an alias selector")?;
            let added = unsafe {
                ffi::class_addMethod(class as *mut AnyClass, alias, original, types.as_ptr())
            };
            if !added.as_bool() {
                unsafe {
                    ffi::class_replaceMethod(
                        class as *mut AnyClass,
                        alias,
                        original,
                        types.as_ptr(),
                    )
                };
            }
            take_over_forwarding(class, table);
            unsafe {
                ffi::class_replaceMethod(
                    class as *mut AnyClass,
                    selector,
                    message_forward(),
                    types.as_ptr(),
                )
            };
            table.methods.insert(
                key,
                Hooked {
                    original: Some(original),
                    types,
                },
            );
        }
    }
    Ok(())
}

fn unhook(class: usize, selector: usize) {
    let mut guard = hooks();
    let Some(table) = guard.as_mut() else { return };
    let key = (class, selector);
    let Some(hooked) = table.methods.remove(&key) else {
        return;
    };
    match hooked.original {
        Some(original) => unsafe {
            ffi::class_replaceMethod(
                class as *mut AnyClass,
                sel_of(selector),
                original,
                hooked.types.as_ptr(),
            );
        },
        None => {
            table.orphans.insert(key);
        }
    }
}

/// The hooked class `object`'s implementation of `selector` was found on.
fn hooked_class(object: *mut AnyObject, selector: Sel, table: &Hooks) -> Option<(usize, bool)> {
    let mut class = unsafe { ffi::object_getClass(object) } as usize;
    while class != 0 {
        let key = (class, sel_value(selector));
        if table.methods.contains_key(&key) {
            return Some((class, false));
        }
        if table.orphans.contains(&key) {
            return Some((class, true));
        }
        class = superclass_of(class);
    }
    None
}

/// The `forwardInvocation:` that was in place before ours, for `object`.
fn previous_forwarder(object: *mut AnyObject, table: &Hooks) -> Option<Imp> {
    let ours = our_forwarder() as usize;
    let mut class = unsafe { ffi::object_getClass(object) } as usize;
    while class != 0 {
        if let Some(previous) = table.forwarders.get(&class)
            && *previous as usize != ours
        {
            return Some(*previous);
        }
        class = superclass_of(class);
    }
    None
}

unsafe extern "C-unwind" fn forward_invocation(
    this: *mut AnyObject,
    command: Sel,
    invocation: *mut AnyObject,
) {
    let selector: Sel = unsafe { msg_send![invocation, selector] };
    let (found, previous) = {
        let guard = hooks();
        match guard.as_ref() {
            Some(table) => (
                hooked_class(this, selector, table),
                previous_forwarder(this, table),
            ),
            None => (None, None),
        }
    };
    match found {
        Some((class, false)) => handle_hooked(class, this, selector, invocation),
        Some((_, true)) => {
            // An added method whose plugin has gone: answer with zeros.
            let signature: *mut AnyObject = unsafe { msg_send![invocation, methodSignature] };
            let length: usize = unsafe { msg_send![signature, methodReturnLength] };
            let mut zero = vec![0u8; length];
            if !zero.is_empty() {
                unsafe {
                    let _: () =
                        msg_send![invocation, setReturnValue: zero.as_mut_ptr().cast::<c_void>()];
                }
            }
        }
        None => match previous {
            Some(previous) => {
                let previous = unsafe {
                    core::mem::transmute::<
                        Imp,
                        unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject),
                    >(previous)
                };
                unsafe { previous(this, command, invocation) };
            }
            None => unsafe {
                let _: () = msg_send![this, doesNotRecognizeSelector: selector];
            },
        },
    }
}

fn handle_hooked(class: usize, this: *mut AnyObject, selector: Sel, invocation: *mut AnyObject) {
    let signature: *mut AnyObject = unsafe { msg_send![invocation, methodSignature] };
    let types = signature_types(signature);
    let count: usize = unsafe { msg_send![signature, numberOfArguments] };
    let arguments: Vec<Vec<u8>> = (2..count)
        .map(|index| {
            let kind: *const c_char = unsafe { msg_send![signature, getArgumentTypeAtIndex: index] };
            let mut bytes = vec![0u8; size_of_type(kind)];
            unsafe {
                let _: () = msg_send![invocation, getArgument: bytes.as_mut_ptr().cast::<c_void>(), atIndex: index as isize];
            }
            bytes
        })
        .collect();
    let alias = alias_of(selector).unwrap_or(selector);
    INFLIGHT.with(|inflight| {
        inflight
            .borrow_mut()
            .push((invocation as usize, alias, selector))
    });
    let fired = objc::fire(
        class,
        sel_value(selector),
        this as usize,
        &types,
        &arguments,
    );
    INFLIGHT.with(|inflight| inflight.borrow_mut().pop());
    match fired {
        Fired::Original => unsafe {
            let _: () = msg_send![invocation, setSelector: alias];
            let _: () = msg_send![invocation, invoke];
            let _: () = msg_send![invocation, setSelector: selector];
        },
        Fired::Return(mut bytes) => {
            let length: usize = unsafe { msg_send![signature, methodReturnLength] };
            if length > 0 && bytes.len() == length {
                unsafe {
                    let _: () =
                        msg_send![invocation, setReturnValue: bytes.as_mut_ptr().cast::<c_void>()];
                }
            }
        }
    }
}

fn call_original(arguments: Option<Vec<Vec<u8>>>) -> Result<Vec<u8>, String> {
    let (address, alias, selector) = INFLIGHT
        .with(|inflight| inflight.borrow().last().copied())
        .ok_or("no hooked call is in flight on this thread")?;
    let invocation = as_object(address);
    let signature: *mut AnyObject = unsafe { msg_send![invocation, methodSignature] };
    if let Some(arguments) = arguments {
        set_arguments(invocation, signature, &arguments)?;
    }
    unsafe {
        let _: () = msg_send![invocation, setSelector: alias];
    }
    let invoked = guarded(move || unsafe {
        let _: () = msg_send![as_object(address), invoke];
    });
    unsafe {
        let _: () = msg_send![invocation, setSelector: selector];
    }
    invoked?;
    Ok(return_bytes(invocation, signature))
}

// ---- classes, introspection, blocks ----

fn subclass(name: &str, superclass: usize) -> Result<usize, String> {
    let name = CString::new(name).map_err(|_| "bad class name")?;
    let class = unsafe { ffi::objc_allocateClassPair(as_class(superclass), name.as_ptr(), 0) };
    if class.is_null() {
        return Err("could not make the class (is the name taken?)".into());
    }
    unsafe { ffi::objc_registerClassPair(class) };
    Ok(class as usize)
}

fn methods(class: usize) -> Vec<(String, String)> {
    let mut count: c_uint = 0;
    let list = unsafe { ffi::class_copyMethodList(as_class(class), &mut count) };
    if list.is_null() {
        return Vec::new();
    }
    let entries = (0..count as usize)
        .map(|index| {
            let method = unsafe { *list.add(index) };
            let name = unsafe { ffi::method_getName(method) }.map_or_else(String::new, |name| {
                name.name().to_string_lossy().into_owned()
            });
            (name, c_text(unsafe { ffi::method_getTypeEncoding(method) }))
        })
        .collect();
    unsafe { ffi::free(list.cast()) };
    entries
}

fn ivars(class: usize) -> Vec<(String, String)> {
    let mut count: c_uint = 0;
    let list = unsafe { ffi::class_copyIvarList(as_class(class), &mut count) };
    if list.is_null() {
        return Vec::new();
    }
    let entries = (0..count as usize)
        .map(|index| {
            let ivar = unsafe { *list.add(index) };
            (
                c_text(unsafe { ffi::ivar_getName(ivar) }),
                c_text(unsafe { ffi::ivar_getTypeEncoding(ivar) }),
            )
        })
        .collect();
    unsafe { ffi::free(list.cast()) };
    entries
}

fn ivar(class: usize, name: &str) -> Option<(isize, String)> {
    let name = CString::new(name).ok()?;
    let ivar = unsafe { ffi::class_getInstanceVariable(as_class(class), name.as_ptr()) };
    if ivar.is_null() {
        return None;
    }
    Some((
        unsafe { ffi::ivar_getOffset(ivar) },
        c_text(unsafe { ffi::ivar_getTypeEncoding(ivar) }),
    ))
}

fn set_object_ivar(object: usize, name: &str, value: usize) -> bool {
    let Ok(name) = CString::new(name) else {
        return false;
    };
    let ivar = unsafe {
        ffi::class_getInstanceVariable(ffi::object_getClass(as_object(object)), name.as_ptr())
    };
    if ivar.is_null() {
        return false;
    }
    unsafe { object_setIvarWithStrongDefault(as_object(object), ivar.cast(), as_object(value)) };
    true
}

type IntegerBlock = dyn Fn(u64, u64, u64, u64, u64, u64, f64, f64, f64, f64, f64, f64) -> u64;
type FloatBlock = dyn Fn(u64, u64, u64, u64, u64, u64, f64, f64, f64, f64, f64, f64) -> f64;

fn make_block(identifier: u64, returns_float: bool) -> usize {
    // On arm64, integer-like arguments fill x1… and floating-point ones d0…
    // independently, so one shape of block serves every scalar signature.
    if returns_float {
        let block: RcBlock<FloatBlock> = RcBlock::new(
            move |x1: u64,
                  x2: u64,
                  x3: u64,
                  x4: u64,
                  x5: u64,
                  x6: u64,
                  d0: f64,
                  d1: f64,
                  d2: f64,
                  d3: f64,
                  d4: f64,
                  d5: f64| {
                objc::fire_block(
                    identifier,
                    [x1, x2, x3, x4, x5, x6],
                    [d0, d1, d2, d3, d4, d5],
                )
                .1
            },
        );
        RcBlock::into_raw(block) as usize
    } else {
        let block: RcBlock<IntegerBlock> = RcBlock::new(
            move |x1: u64,
                  x2: u64,
                  x3: u64,
                  x4: u64,
                  x5: u64,
                  x6: u64,
                  d0: f64,
                  d1: f64,
                  d2: f64,
                  d3: f64,
                  d4: f64,
                  d5: f64| {
                objc::fire_block(
                    identifier,
                    [x1, x2, x3, x4, x5, x6],
                    [d0, d1, d2, d3, d4, d5],
                )
                .0
            },
        );
        RcBlock::into_raw(block) as usize
    }
}

fn hook_on_main(class: usize, selector: usize, types: Option<&str>) -> Result<(), String> {
    let types = types.map(str::to_owned);
    main_sync(move || hook(class, selector, types.as_deref()))
}

fn unhook_on_main(class: usize, selector: usize) {
    main_sync(move || unhook(class, selector));
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralInstallObjcBridge() {
    objc::register(Runtime {
        class_named,
        class_of,
        superclass_of,
        name_of_class,
        is_class,
        retain,
        release,
        describe,
        text: text_of,
        make_string,
        make_number,
        make_json,
        selector,
        selector_name,
        signature,
        invoke,
        hook: hook_on_main,
        unhook: unhook_on_main,
        call_original,
        subclass,
        methods,
        ivars,
        ivar,
        set_object_ivar,
        make_block,
        on_main,
    });
}
