//! Kettu-style theming for astral themes: `[tokens]` names Discord's semantic
//! colour tokens and `[raw]` its raw palette, the way Kettu, Bunny and
//! Vendetta themes do. Discord resolves tokens to plain colours before astral
//! sees them, so each token becomes "this original colour, on this kind of
//! property, becomes that colour", for every Discord base theme.
//!
//! Token values, in `[tokens]` and `[raw]`, use CSS order (`#RGB`, `#RGBA`,
//! `#RRGGBB`, `#RRGGBBAA`, or `transparent`) and may also be:
//! - a raw palette name, such as `"PLUM_12"` (the theme's own `[raw]` first);
//! - `{ color = "#..", opacity = 0.5 }` or `{ raw = "PLUM_12", opacity = 0.5 }`;
//! - `{ dark = .., light = .., ash = .., onyx = .. }`, per Discord base, where a
//!   missing base falls back to `dark`;
//! - `[dark, light]`, as in Vendetta themes.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::wire::theme::{ROLE_BACKGROUND, ROLE_BORDER, ROLE_ICON, ROLE_TEXT, ROLES};

/// Discord's base themes, in the order the semantic palette lists them.
pub const BASES: [&str; 4] = ["dark", "ash", "onyx", "light"];

/// A token the theme names itself always beats one that only follows a
/// `[raw]` override.
const NAMED_WEIGHT: u32 = 1000;
const FOLLOWED_WEIGHT: u32 = 1;

/// Newer Discord tokens and the older names Vendetta themes still set, as
/// Kettu falls back between them.
const FALLBACKS: [(&str, &str); 10] = [
    ("BG_BACKDROP", "BACKGROUND_FLOATING"),
    ("BG_BASE_PRIMARY", "BACKGROUND_PRIMARY"),
    ("BG_BASE_SECONDARY", "BACKGROUND_SECONDARY"),
    ("BG_BASE_TERTIARY", "BACKGROUND_SECONDARY_ALT"),
    ("BG_MOD_FAINT", "BACKGROUND_MODIFIER_ACCENT"),
    ("BG_MOD_STRONG", "BACKGROUND_MODIFIER_ACCENT"),
    ("BG_MOD_SUBTLE", "BACKGROUND_MODIFIER_ACCENT"),
    ("BG_SURFACE_OVERLAY", "BACKGROUND_FLOATING"),
    ("BG_SURFACE_OVERLAY_TMP", "BACKGROUND_FLOATING"),
    ("BG_SURFACE_RAISED", "BACKGROUND_MOBILE_PRIMARY"),
];

fn hex_digit(byte: u8) -> Option<u32> {
    char::from(byte).to_digit(16)
}

/// Parses a CSS hex colour (`#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA`) or
/// `transparent` into ARGB.
pub fn css_color(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("transparent") {
        return Some(0);
    }
    let hex = text.strip_prefix('#')?;
    let digits: Vec<u32> = hex.bytes().map(hex_digit).collect::<Option<_>>()?;
    let (rgb, alpha) = match digits.len() {
        3 | 4 => {
            let double = |digit: u32| digit * 17;
            let rgb = (double(digits[0]) << 16) | (double(digits[1]) << 8) | double(digits[2]);
            (rgb, digits.get(3).map_or(255, |alpha| double(*alpha)))
        }
        6 | 8 => {
            let pair = |at: usize| (digits[at] << 4) | digits[at + 1];
            (
                (pair(0) << 16) | (pair(2) << 8) | pair(4),
                if digits.len() == 8 { pair(6) } else { 255 },
            )
        }
        _ => return None,
    };
    Some((alpha << 24) | rgb)
}

fn with_opacity(color: u32, opacity: f64) -> u32 {
    let alpha = (f64::from(color >> 24) * opacity.clamp(0.0, 1.0)).round() as u32;
    (color & 0x00FF_FFFF) | (alpha.min(255) << 24)
}

/// The roles a token paints, judged from its name. An empty list means the
/// token's role is unclear, so it goes in the shared palette.
pub fn roles_of(token: &str) -> &'static [usize] {
    let token = token.to_ascii_uppercase();
    let has = |part: &str| token.contains(part);
    if has("BORDER") || has("OUTLINE") || has("STROKE") {
        &[ROLE_BORDER]
    } else if token.starts_with("ICON") || has("_ICON") {
        &[ROLE_ICON]
    } else if token.starts_with("INTERACTIVE") {
        &[ROLE_TEXT, ROLE_ICON]
    } else if token.starts_with("TEXT")
        || has("_TEXT")
        || token.starts_with("HEADER_")
        || has("FOREGROUND")
        || has("PLACEHOLDER")
        || token.starts_with("CHANNELS_DEFAULT")
    {
        &[ROLE_TEXT]
    } else if token.starts_with("BACKGROUND")
        || token.starts_with("BG_")
        || has("_BACKGROUND")
        || has("_BG")
        || has("SCROLLBAR")
        || has("DIVIDER")
        || has("CARD")
        || has("SURFACE")
        || has("MODAL")
        || has("_FILL")
    {
        &[ROLE_BACKGROUND]
    } else {
        &[]
    }
}

/// A Discord semantic token's colour for one base, from Discord's palettes.
pub fn discord_token(entry: &Value, base: &str, discord_raw: &Value) -> Option<(u32, String, f64)> {
    let pair = entry.get(base)?.as_array()?;
    let name = pair.first()?.as_str()?;
    let opacity = pair.get(1).and_then(Value::as_f64).unwrap_or(1.0);
    let raw = discord_raw.get(name)?.as_str().and_then(css_color)?;
    Some((with_opacity(raw, opacity), name.to_owned(), opacity))
}

/// Resolves a raw palette name: the theme's own `[raw]` first, then Discord's.
fn raw_color(name: &str, theme_raw: &Value, discord_raw: &Value) -> Option<u32> {
    let lookup = |table: &Value| {
        table
            .get(name)
            .or_else(|| table.get(name.to_ascii_uppercase()))
            .and_then(Value::as_str)
            .and_then(css_color)
    };
    lookup(theme_raw).or_else(|| lookup(discord_raw))
}

/// Resolves one token value (see the module documentation) for `base`.
pub fn resolve(value: &Value, base: &str, theme_raw: &Value, discord_raw: &Value) -> Option<u32> {
    match value {
        Value::String(text) => css_color(text).or_else(|| raw_color(text, theme_raw, discord_raw)),
        Value::Array(values) => {
            let pick = if base == "light" {
                values.get(1).filter(|value| value.is_string())
            } else {
                None
            };
            resolve(pick.or_else(|| values.first())?, base, theme_raw, discord_raw)
        }
        Value::Object(table) => {
            if let Some(per_base) = table.get(base).or_else(|| table.get("dark")) {
                return resolve(per_base, base, theme_raw, discord_raw);
            }
            let opacity = table.get("opacity").and_then(Value::as_f64).unwrap_or(1.0);
            let color = if let Some(raw) = table.get("raw").and_then(Value::as_str) {
                raw_color(raw, theme_raw, discord_raw)?
            } else {
                let text = table.get("color").or_else(|| table.get("value"))?.as_str()?;
                css_color(text).or_else(|| raw_color(text, theme_raw, discord_raw))?
            };
            Some(with_opacity(color, opacity))
        }
        _ => None,
    }
}

#[derive(Default)]
struct Votes(BTreeMap<u32, BTreeMap<u32, u32>>);

impl Votes {
    fn add(&mut self, from: u32, to: u32, weight: u32) {
        *self.0.entry(from).or_default().entry(to).or_default() += weight;
    }

    /// For each original colour, the replacement with the most weight.
    fn winners(&self) -> BTreeMap<u32, u32> {
        self.0
            .iter()
            .filter_map(|(from, choices)| {
                choices
                    .iter()
                    .max_by(|left, right| left.1.cmp(right.1).then(right.0.cmp(left.0)))
                    .map(|(to, _)| (*from, *to))
            })
            .collect()
    }
}

/// Palettes resolved from a theme's `[tokens]` and `[raw]`.
#[derive(Default)]
pub struct Resolved {
    pub shared: BTreeMap<u32, u32>,
    pub roles: [BTreeMap<u32, u32>; ROLES],
}

/// Resolves `[tokens]` and `[raw]` against Discord's palettes.
pub fn resolve_theme(tokens: &Value, theme_raw: &Value, discord_raw: &Value, semantic: &Value) -> Resolved {
    let empty = Map::new();
    let tokens = tokens.as_object().unwrap_or(&empty);
    let mut shared = Votes::default();
    let mut roles: [Votes; ROLES] = Default::default();

    for (name, value) in theme_raw.as_object().unwrap_or(&empty) {
        let (Some(from), Some(to)) = (
            discord_raw.get(name).and_then(Value::as_str).and_then(css_color),
            resolve(value, "dark", theme_raw, discord_raw),
        ) else {
            continue;
        };
        if from != to {
            shared.add(from, to, FOLLOWED_WEIGHT);
        }
    }

    let fallback = |name: &str| {
        FALLBACKS
            .iter()
            .find(|(newer, _)| newer.eq_ignore_ascii_case(name))
            .and_then(|(_, older)| tokens.get(*older))
    };
    for (name, entry) in semantic.as_object().unwrap_or(&empty) {
        let named = tokens.get(name).or_else(|| fallback(name));
        for base in BASES {
            let Some((from, raw_name, opacity)) = discord_token(entry, base, discord_raw) else {
                continue;
            };
            let (to, weight) = if let Some(value) = named {
                (resolve(value, base, theme_raw, discord_raw), NAMED_WEIGHT)
            } else if let Some(raw) = theme_raw.get(&raw_name) {
                // The token follows an overridden raw colour, with its own opacity.
                (
                    resolve(raw, base, theme_raw, discord_raw).map(|color| with_opacity(color, opacity)),
                    FOLLOWED_WEIGHT,
                )
            } else {
                (None, 0)
            };
            let Some(to) = to.filter(|to| *to != from) else {
                continue;
            };
            let token_roles = roles_of(name);
            if token_roles.is_empty() {
                shared.add(from, to, weight);
            }
            for role in token_roles {
                roles[*role].add(from, to, weight);
            }
        }
    }

    Resolved {
        shared: shared.winners(),
        roles: roles.map(|votes| votes.winners()),
    }
}
