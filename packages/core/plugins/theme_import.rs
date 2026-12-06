//! Reads Kettu (Bunny spec 3), Vendetta (spec 2), Enmity (spec 1) and Unbound
//! theme files and writes them as astral themes with `[tokens]` and `[raw]`,
//! keeping every token name so nothing is lost in conversion.

use serde_json::Value;

use crate::plugins::theme_tokens::css_color;

/// Which format a theme file came in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Kettu,
    Vendetta,
    Enmity,
    Unbound,
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Self::Kettu => "Kettu",
            Self::Vendetta => "Vendetta",
            Self::Enmity => "Enmity",
            Self::Unbound => "Unbound",
        }
    }
}

/// One token or raw colour, already written as a TOML value.
pub type Entry = (String, String);

pub struct Imported {
    pub format: Format,
    pub name: String,
    pub description: String,
    pub authors: Vec<(String, String)>,
    pub tokens: Vec<Entry>,
    pub raw: Vec<Entry>,
    pub image: String,
    pub opacity: f64,
    pub blur: f64,
}

fn text<'a>(object: &'a Value, key: &str) -> &'a str {
    object.get(key).and_then(Value::as_str).unwrap_or("")
}

fn quoted(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

/// A raw palette name: letters, digits and underscores only.
fn is_raw_name(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// A colour string as a TOML value, if it is a colour or a raw name.
fn color_value(text: &str) -> Option<String> {
    let text = text.trim();
    (css_color(text).is_some() || is_raw_name(text)).then(|| quoted(text))
}

fn with_opacity(text: &str, opacity: f64) -> Option<String> {
    let text = text.trim();
    if (opacity - 1.0).abs() < f64::EPSILON {
        return color_value(text);
    }
    let key = if css_color(text).is_some() {
        "color"
    } else if is_raw_name(text) {
        "raw"
    } else {
        return None;
    };
    Some(format!("{{ {key} = {}, opacity = {opacity} }}", quoted(text)))
}

/// Converts one semantic value from any format into a TOML value.
fn token_value(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => color_value(text),
        Value::Array(values) => {
            let dark = values.first()?.as_str()?;
            match values.get(1).and_then(Value::as_str) {
                Some(light) if light.trim() != dark.trim() && color_value(light).is_some() => {
                    Some(format!("{{ dark = {}, light = {} }}", color_value(dark)?, color_value(light)?))
                }
                _ => color_value(dark),
            }
        }
        // Kettu ({type: "raw"|"color", value}) and Unbound ({type, value}) use
        // the type names the opposite way round, so the value itself decides.
        Value::Object(object) => {
            let value = object.get("value").and_then(Value::as_str)?;
            with_opacity(value, object.get("opacity").and_then(Value::as_f64).unwrap_or(1.0))
        }
        _ => None,
    }
}

fn entries(table: Option<&Value>, convert: impl Fn(&str) -> String) -> Vec<Entry> {
    table
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(name, value)| Some((convert(name), token_value(value)?)))
        .collect()
}

fn same(name: &str) -> String {
    name.to_owned()
}

/// Enmity used its own names for the dark primary shades.
fn enmity_raw_name(name: &str) -> String {
    match name.strip_prefix("PRIMARY_DARK") {
        Some("") => "PRIMARY_100".to_owned(),
        Some(rest) => format!("PRIMARY{rest}"),
        None => name.to_owned(),
    }
}

/// Reads a theme file in any supported format.
pub fn read(parsed: &Value) -> Option<Imported> {
    if !parsed.is_object() {
        return None;
    }
    let spec = parsed.get("spec").and_then(Value::as_u64);
    let main = parsed.get("main").filter(|main| main.is_object());
    let (format, tokens, raw, background) = if spec == Some(3) || main.is_some() {
        let main = main?;
        (
            Format::Kettu,
            entries(main.get("semantic"), same),
            entries(main.get("raw"), same),
            main.get("background"),
        )
    } else if spec == Some(2) || parsed.get("semanticColors").is_some() || parsed.get("rawColors").is_some() {
        (
            Format::Vendetta,
            entries(parsed.get("semanticColors"), same),
            entries(parsed.get("rawColors"), same),
            parsed.get("background"),
        )
    } else if spec == Some(1) || parsed.get("theme_color_map").is_some() {
        let mut raw = entries(parsed.get("colours").or_else(|| parsed.get("colors")), enmity_raw_name);
        raw.extend(entries(parsed.get("unsafe_colors"), same));
        (
            Format::Enmity,
            entries(parsed.get("theme_color_map"), same),
            raw,
            parsed.get("background"),
        )
    } else if parsed.get("semantic").is_some() || parsed.get("raw").is_some() {
        (
            Format::Unbound,
            entries(parsed.get("semantic"), same),
            entries(parsed.get("raw"), same),
            parsed.get("background"),
        )
    } else {
        return None;
    };
    let background = background.cloned().unwrap_or(Value::Null);
    let image = text(&background, "url");
    let opacity = background
        .get("opacity")
        .or_else(|| background.get("alpha"))
        .and_then(Value::as_f64)
        .filter(|opacity| *opacity > 0.0)
        .unwrap_or(1.0);
    let authors = parsed
        .get("authors")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|author| {
            let name = author.as_str().map_or_else(|| text(author, "name").to_owned(), str::to_owned);
            (!name.is_empty()).then(|| (name, text(author, "id").to_owned()))
        })
        .collect();
    Some(Imported {
        format,
        name: text(parsed, "name").trim().to_owned(),
        description: text(parsed, "description").trim().to_owned(),
        authors,
        tokens,
        raw,
        image: if image.starts_with("https://") {
            image.to_owned()
        } else {
            String::new()
        },
        opacity: opacity.min(1.0),
        blur: background.get("blur").and_then(Value::as_f64).unwrap_or(0.0),
    })
}

/// Writes an imported theme as an astral theme file.
pub fn to_toml(theme: &Imported, identifier: &str, name: &str) -> String {
    let description = if theme.description.is_empty() {
        format!("Imported from a {} theme", theme.format.name())
    } else {
        theme.description.clone()
    };
    let mut out = format!(
        "id = {}\nname = {}\nversion = '1.0.0'\ndescription = {}\nformat = {}\n",
        quoted(identifier),
        quoted(name),
        quoted(&description),
        quoted(&theme.format.name().to_ascii_lowercase()),
    );
    for (author, id) in &theme.authors {
        out.push_str(&format!("\n[[authors]]\nname = {}\n", quoted(author)));
        if !id.is_empty() {
            out.push_str(&format!("id = {}\n", quoted(id)));
        }
    }
    if !theme.image.is_empty() {
        out.push_str(&format!(
            "\n[background]\nimage = {}\nopacity = {}\n",
            quoted(&theme.image),
            theme.opacity
        ));
        if theme.blur > 0.0 {
            out.push_str(&format!("blur = {}\n", theme.blur));
        }
    }
    let mut section = |title: &str, list: &[Entry]| {
        if list.is_empty() {
            return;
        }
        out.push_str(&format!("\n[{title}]\n"));
        let mut sorted: Vec<&Entry> = list.iter().collect();
        sorted.sort_by(|left, right| left.0.cmp(&right.0));
        for (key, value) in sorted {
            if is_raw_name(key) {
                out.push_str(&format!("{key} = {value}\n"));
            } else {
                out.push_str(&format!("{} = {value}\n", quoted(key)));
            }
        }
    };
    section("raw", &theme.raw);
    section("tokens", &theme.tokens);
    out
}
