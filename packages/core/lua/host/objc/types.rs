//! Objective-C type encodings: parsing, arm64 layout, and conversion between
//! the bytes an `NSInvocation` holds and the JSON-like values plugins see.
//!
//! Everything here is plain Rust so it can be tested off-device. Objects,
//! selectors and C strings go through [`Marshal`], which the bridge
//! implements with the real runtime.

use serde_json::{Map, Number, Value, json};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Void,
    /// `@`, with the class name when the encoding carries one (`@"NSString"`).
    Object(Option<String>),
    Block,
    Class,
    Selector,
    CString,
    Bool,
    Int {
        bytes: u8,
        signed: bool,
    },
    Float,
    Double,
    /// Any other pointer (`^…`, `?`, `^?`), passed as an address.
    Pointer,
    Struct {
        name: String,
        fields: Vec<Kind>,
    },
    Union {
        fields: Vec<Kind>,
    },
    Array {
        count: usize,
        item: Box<Kind>,
    },
    /// Bitfields and anything this parser does not know; such values cannot
    /// cross the bridge.
    Unsupported(String),
}

const QUALIFIERS: &[u8] = b"rnNoORVAj+";

fn skip_qualifiers(text: &[u8], mut at: usize) -> usize {
    while at < text.len() && QUALIFIERS.contains(&text[at]) {
        at += 1;
    }
    at
}

fn skip_digits(text: &[u8], mut at: usize) -> usize {
    while at < text.len() && (text[at].is_ascii_digit() || text[at] == b'-') {
        at += 1;
    }
    at
}

fn closing(text: &[u8], open_at: usize, open: u8, close: u8) -> Option<usize> {
    let mut depth = 0usize;
    let mut quoted = false;
    for (index, &byte) in text.iter().enumerate().skip(open_at) {
        if byte == b'"' {
            quoted = !quoted;
            continue;
        }
        if quoted {
            continue;
        }
        if byte == open {
            depth += 1;
        } else if byte == close {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

/// Parses one type starting at `at`; returns it and where the next begins.
fn parse_at(text: &[u8], at: usize) -> Option<(Kind, usize)> {
    let at = skip_qualifiers(text, at);
    let byte = *text.get(at)?;
    let simple = |kind: Kind| Some((kind, at + 1));
    match byte {
        b'v' => simple(Kind::Void),
        b'B' => simple(Kind::Bool),
        b'c' => simple(Kind::Int { bytes: 1, signed: true }),
        b'C' => simple(Kind::Int { bytes: 1, signed: false }),
        b's' => simple(Kind::Int { bytes: 2, signed: true }),
        b'S' => simple(Kind::Int { bytes: 2, signed: false }),
        b'i' | b'l' => simple(Kind::Int { bytes: 4, signed: true }),
        b'I' | b'L' => simple(Kind::Int { bytes: 4, signed: false }),
        b'q' => simple(Kind::Int { bytes: 8, signed: true }),
        b'Q' => simple(Kind::Int { bytes: 8, signed: false }),
        b'f' => simple(Kind::Float),
        b'd' => simple(Kind::Double),
        b'D' => simple(Kind::Unsupported("long double".into())),
        b'*' => simple(Kind::CString),
        b'#' => simple(Kind::Class),
        b':' => simple(Kind::Selector),
        b'?' => simple(Kind::Pointer),
        b'@' => match text.get(at + 1) {
            Some(b'?') => {
                // Blocks may carry their own signature: @?<v@?B>.
                let mut next = at + 2;
                if text.get(next) == Some(&b'<') {
                    next = closing(text, next, b'<', b'>')? + 1;
                }
                Some((Kind::Block, next))
            }
            Some(b'"') => {
                let end = text[at + 2..].iter().position(|&byte| byte == b'"')? + at + 2;
                let name = String::from_utf8_lossy(&text[at + 2..end]).into_owned();
                let name = (!name.is_empty() && !name.starts_with('<')).then_some(name);
                Some((Kind::Object(name), end + 1))
            }
            _ => simple(Kind::Object(None)),
        },
        b'^' => {
            // A pointer to anything is just an address here.
            let (_, next) = parse_at(text, at + 1).unwrap_or((Kind::Void, at + 2));
            Some((Kind::Pointer, next))
        }
        b'b' => {
            let next = skip_digits(text, at + 1);
            Some((Kind::Unsupported("bitfield".into()), next))
        }
        b'[' => {
            let end = closing(text, at, b'[', b']')?;
            let digits_end = skip_digits(text, at + 1);
            let count = std::str::from_utf8(&text[at + 1..digits_end]).ok()?.parse().ok()?;
            let (item, _) = parse_at(text, digits_end)?;
            Some((
                Kind::Array {
                    count,
                    item: Box::new(item),
                },
                end + 1,
            ))
        }
        b'{' | b'(' => {
            let (open, close) = if byte == b'{' { (b'{', b'}') } else { (b'(', b')') };
            let end = closing(text, at, open, close)?;
            let body = &text[at + 1..end];
            let equals = body.iter().position(|&byte| byte == b'=');
            let (name, fields_text) = match equals {
                Some(position) => (String::from_utf8_lossy(&body[..position]).into_owned(), &body[position + 1..]),
                None => (String::from_utf8_lossy(body).into_owned(), &[][..]),
            };
            let mut fields = Vec::new();
            let mut cursor = 0;
            while cursor < fields_text.len() {
                // Field names may appear quoted: {CGPoint="x"d"y"d}.
                if fields_text[cursor] == b'"' {
                    let end = fields_text[cursor + 1..].iter().position(|&byte| byte == b'"')? + cursor + 1;
                    cursor = end + 1;
                    continue;
                }
                let (field, next) = parse_at(fields_text, cursor)?;
                fields.push(field);
                cursor = next;
            }
            let kind = if byte == b'{' {
                if equals.is_none() {
                    Kind::Unsupported(format!("opaque struct {name}"))
                } else {
                    Kind::Struct { name, fields }
                }
            } else {
                Kind::Union { fields }
            };
            Some((kind, end + 1))
        }
        _ => None,
    }
}

/// Parses a single type, such as one `-[NSMethodSignature getArgumentTypeAtIndex:]` returns.
pub fn parse(encoding: &str) -> Kind {
    parse_at(encoding.as_bytes(), 0).map_or_else(|| Kind::Unsupported(encoding.to_owned()), |(kind, _)| kind)
}

/// Parses a whole method or block signature (`v24@0:8B16`): return type first.
pub fn parse_signature(encoding: &str) -> Option<Vec<Kind>> {
    let text = encoding.as_bytes();
    let mut kinds = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let (kind, next) = parse_at(text, at)?;
        kinds.push(kind);
        at = skip_digits(text, next);
    }
    Some(kinds)
}

impl Kind {
    /// Size and alignment under the arm64 Apple ABI.
    pub fn layout(&self) -> Option<(usize, usize)> {
        Some(match self {
            Kind::Void => (0, 1),
            Kind::Bool => (1, 1),
            Kind::Int { bytes, .. } => (usize::from(*bytes), usize::from(*bytes)),
            Kind::Float => (4, 4),
            Kind::Double | Kind::Object(_) | Kind::Block | Kind::Class | Kind::Selector | Kind::CString | Kind::Pointer => (8, 8),
            Kind::Array { count, item } => {
                let (size, align) = item.layout()?;
                (size * count, align)
            }
            Kind::Struct { fields, .. } => {
                let mut offset = 0usize;
                let mut align = 1;
                for field in fields {
                    let (size, field_align) = field.layout()?;
                    offset = offset.next_multiple_of(field_align);
                    offset += size;
                    align = align.max(field_align);
                }
                (offset.next_multiple_of(align), align)
            }
            Kind::Union { fields } => {
                let mut size = 0;
                let mut align = 1;
                for field in fields {
                    let (field_size, field_align) = field.layout()?;
                    size = size.max(field_size);
                    align = align.max(field_align);
                }
                (size.next_multiple_of(align), align)
            }
            Kind::Unsupported(_) => return None,
        })
    }

    pub fn size(&self) -> Option<usize> {
        self.layout().map(|(size, _)| size)
    }

    fn leaves(&self, base: usize, into: &mut Vec<(usize, Kind)>) -> Option<()> {
        match self {
            Kind::Struct { fields, .. } => {
                let mut offset = 0usize;
                for field in fields {
                    let (size, align) = field.layout()?;
                    offset = offset.next_multiple_of(align);
                    field.leaves(base + offset, into)?;
                    offset += size;
                }
            }
            Kind::Array { count, item } => {
                let size = item.size()?;
                for index in 0..*count {
                    item.leaves(base + index * size, into)?;
                }
            }
            Kind::Union { .. } | Kind::Unsupported(_) | Kind::Void => return None,
            scalar => into.push((base, scalar.clone())),
        }
        Some(())
    }
}

/// Names for the flattened fields of structs plugins meet most, so they can
/// write `{ x = 0, y = 0, width = 10, height = 10 }` instead of an array.
pub fn struct_names(name: &str) -> Option<&'static [&'static str]> {
    Some(match name.trim_start_matches('_') {
        "CGPoint" => &["x", "y"],
        "CGSize" => &["width", "height"],
        "CGRect" => &["x", "y", "width", "height"],
        "CGVector" => &["dx", "dy"],
        "UIEdgeInsets" => &["top", "left", "bottom", "right"],
        "NSDirectionalEdgeInsets" => &["top", "leading", "bottom", "trailing"],
        "UIOffset" => &["horizontal", "vertical"],
        "NSRange" => &["location", "length"],
        "CGAffineTransform" => &["a", "b", "c", "d", "tx", "ty"],
        "CATransform3D" => &[
            "m11", "m12", "m13", "m14", "m21", "m22", "m23", "m24", "m31", "m32", "m33", "m34", "m41", "m42", "m43", "m44",
        ],
        _ => return None,
    })
}

/// What the bridge supplies for values that live in the runtime.
pub trait Marshal {
    /// The object pointer a value stands for. `owned` pointers made here
    /// (strings, numbers) must be released by the bridge after the call.
    fn object(&mut self, value: &Value, kind: &Kind) -> Result<usize, String>;
    /// The value an object pointer becomes. `retained` says the pointer
    /// already carries a reference the caller hands over.
    fn wrap(&mut self, pointer: usize, retained: bool) -> Value;
    fn selector(&mut self, name: &str) -> usize;
    fn selector_name(&mut self, selector: usize) -> String;
    /// Keeps a C string alive for the call and returns its address.
    fn c_string(&mut self, text: &str) -> usize;
    fn read_c_string(&mut self, pointer: usize) -> Option<String>;
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::Bool(flag) => Some(f64::from(u8::from(*flag))),
        Value::Null => Some(0.0),
        _ => None,
    }
}

fn integer(value: &Value) -> Option<i128> {
    match value {
        Value::Number(number) => number
            .as_i64()
            .map(i128::from)
            .or_else(|| number.as_u64().map(i128::from))
            .or_else(|| number.as_f64().map(|float| float as i128)),
        Value::Bool(flag) => Some(i128::from(*flag)),
        Value::Null => Some(0),
        _ => None,
    }
}

fn write_scalar(kind: &Kind, value: &Value, into: &mut [u8], marshal: &mut dyn Marshal) -> Result<(), String> {
    let bad = || format!("cannot pass {value} as {kind:?}");
    match kind {
        Kind::Bool => {
            into[0] = u8::from(match value {
                Value::Bool(flag) => *flag,
                other => integer(other).ok_or_else(bad)? != 0,
            })
        }
        Kind::Int { bytes, .. } => {
            let integer = integer(value).ok_or_else(bad)?;
            let bytes = usize::from(*bytes);
            into[..bytes].copy_from_slice(&(integer as i64).to_le_bytes()[..bytes]);
        }
        Kind::Float => into[..4].copy_from_slice(&(number(value).ok_or_else(bad)? as f32).to_le_bytes()),
        Kind::Double => into[..8].copy_from_slice(&number(value).ok_or_else(bad)?.to_le_bytes()),
        Kind::Object(_) | Kind::Block | Kind::Class => {
            let pointer = marshal.object(value, kind)?;
            into[..8].copy_from_slice(&(pointer as u64).to_le_bytes());
        }
        Kind::Selector => {
            let pointer = match value {
                Value::Null => 0,
                Value::String(name) => marshal.selector(name),
                _ => return Err(bad()),
            };
            into[..8].copy_from_slice(&(pointer as u64).to_le_bytes());
        }
        Kind::CString => {
            let pointer = match value {
                Value::Null => 0,
                Value::String(text) => marshal.c_string(text),
                other => integer(other).ok_or_else(bad)? as usize,
            };
            into[..8].copy_from_slice(&(pointer as u64).to_le_bytes());
        }
        Kind::Pointer => {
            let pointer = integer(value).ok_or_else(bad)? as u64;
            into[..8].copy_from_slice(&pointer.to_le_bytes());
        }
        _ => return Err(bad()),
    }
    Ok(())
}

/// Turns a plugin value into the bytes of one argument or return value.
pub fn encode(kind: &Kind, value: &Value, marshal: &mut dyn Marshal) -> Result<Vec<u8>, String> {
    let size = kind.size().ok_or_else(|| format!("unsupported type {kind:?}"))?;
    let mut bytes = vec![0u8; size];
    match kind {
        Kind::Void => {}
        Kind::Struct { .. } | Kind::Array { .. } => {
            let mut leaves = Vec::new();
            kind.leaves(0, &mut leaves).ok_or_else(|| format!("unsupported type {kind:?}"))?;
            let names = match kind {
                Kind::Struct { name, .. } => struct_names(name).filter(|names| names.len() == leaves.len()),
                _ => None,
            };
            for (index, (offset, leaf)) in leaves.iter().enumerate() {
                let item = match (value, names) {
                    (Value::Array(items), _) => items.get(index).cloned(),
                    (Value::Object(fields), Some(names)) => {
                        fields.get(names[index]).cloned().or_else(|| nested_field(fields, names[index]))
                    }
                    (Value::Null, _) => Some(Value::Null),
                    _ => return Err(format!("pass {kind:?} as an array or a table of named fields")),
                };
                let item = item.unwrap_or(Value::Null);
                let size = leaf.size().unwrap_or(0);
                write_scalar(leaf, &item, &mut bytes[*offset..*offset + size], marshal)?;
            }
        }
        scalar => write_scalar(scalar, value, &mut bytes, marshal)?,
    }
    Ok(bytes)
}

/// Accepts `{ origin = { x, y }, size = { width, height } }` for a CGRect too.
fn nested_field(fields: &Map<String, Value>, name: &str) -> Option<Value> {
    let parent = match name {
        "x" | "y" => "origin",
        "width" | "height" => "size",
        _ => return None,
    };
    fields.get(parent)?.get(name).cloned()
}

fn read_scalar(kind: &Kind, bytes: &[u8], retained: bool, marshal: &mut dyn Marshal) -> Value {
    let word = || {
        let mut buffer = [0u8; 8];
        buffer.copy_from_slice(&bytes[..8]);
        u64::from_le_bytes(buffer)
    };
    match kind {
        Kind::Bool => Value::Bool(bytes[0] != 0),
        Kind::Int { bytes: width, signed } => {
            let width = usize::from(*width);
            let mut buffer = [0u8; 8];
            buffer[..width].copy_from_slice(&bytes[..width]);
            let raw = u64::from_le_bytes(buffer);
            if *signed {
                let shift = 64 - width * 8;
                json!(((raw << shift) as i64) >> shift)
            } else {
                json!(raw)
            }
        }
        Kind::Float => {
            let mut buffer = [0u8; 4];
            buffer.copy_from_slice(&bytes[..4]);
            float(f64::from(f32::from_le_bytes(buffer)))
        }
        Kind::Double => {
            let mut buffer = [0u8; 8];
            buffer.copy_from_slice(&bytes[..8]);
            float(f64::from_le_bytes(buffer))
        }
        Kind::Object(_) | Kind::Block | Kind::Class => match word() {
            0 => Value::Null,
            pointer => marshal.wrap(pointer as usize, retained),
        },
        Kind::Selector => match word() {
            0 => Value::Null,
            pointer => Value::String(marshal.selector_name(pointer as usize)),
        },
        Kind::CString => match word() {
            0 => Value::Null,
            pointer => marshal.read_c_string(pointer as usize).map_or(Value::Null, Value::String),
        },
        Kind::Pointer => json!(word()),
        _ => Value::Null,
    }
}

fn float(value: f64) -> Value {
    Number::from_f64(value).map_or(Value::Null, Value::Number)
}

/// Turns the bytes of an argument or return value into a plugin value.
pub fn decode(kind: &Kind, bytes: &[u8], retained: bool, marshal: &mut dyn Marshal) -> Value {
    if kind.size().is_none_or(|size| bytes.len() < size) {
        return Value::Null;
    }
    match kind {
        Kind::Void => Value::Null,
        Kind::Struct { .. } | Kind::Array { .. } => {
            let mut leaves = Vec::new();
            if kind.leaves(0, &mut leaves).is_none() {
                return Value::Null;
            }
            let values: Vec<Value> = leaves
                .iter()
                .map(|(offset, leaf)| read_scalar(leaf, &bytes[*offset..], false, marshal))
                .collect();
            match kind {
                Kind::Struct { name, .. } => match struct_names(name).filter(|names| names.len() == values.len()) {
                    Some(names) => Value::Object(names.iter().map(|name| (*name).to_owned()).zip(values).collect()),
                    None => Value::Array(values),
                },
                _ => Value::Array(values),
            }
        }
        scalar => read_scalar(scalar, bytes, retained, marshal),
    }
}

/// Whether a method returns an object its caller owns (+1), by Cocoa's
/// naming conventions.
pub fn returns_retained(selector: &str) -> bool {
    ["alloc", "new", "copy", "mutableCopy", "init"]
        .into_iter()
        .any(|family| in_family(selector, family))
}

fn in_family(selector: &str, family: &str) -> bool {
    selector
        .trim_start_matches('_')
        .strip_prefix(family)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(':') || rest.chars().next().is_some_and(|next| next.is_ascii_uppercase()))
}

/// Whether a method consumes its receiver (the `init` family).
pub fn consumes_receiver(selector: &str) -> bool {
    in_family(selector, "init")
}
