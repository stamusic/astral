use astral_core::plugins::theme_import::{Format, read, to_toml};
use astral_core::plugins::theme_tokens::{css_color, resolve_theme, roles_of};
use astral_core::support::toml_json;
use astral_core::wire::theme::{ROLE_BACKGROUND, ROLE_BORDER, ROLE_ICON, ROLE_TEXT};
use serde_json::{Value, json};

/// A tiny stand-in for Discord's palettes: one grey used by a background, a
/// text and a border token (the kind of clash value-only theming can't split),
/// and a blurple used at full and at 24% opacity.
fn palettes() -> (Value, Value) {
    let raw = json!({ "GREY": "#202020", "PALE": "#EEEEEE", "BLURPLE": "#5865F2" });
    let semantic = json!({
        "BACKGROUND_PRIMARY": { "dark": ["GREY", 1], "light": ["PALE", 1] },
        "BG_BASE_PRIMARY": { "dark": ["GREY", 1], "light": ["PALE", 1] },
        "TEXT_MUTED": { "dark": ["GREY", 1], "light": ["PALE", 1] },
        "BORDER_SUBTLE": { "dark": ["GREY", 1] },
        "BRAND": { "dark": ["BLURPLE", 1] },
        "MENTION_BACKGROUND": { "dark": ["BLURPLE", 0.24] },
    });
    (raw, semantic)
}

fn role(resolved: &astral_core::plugins::theme_tokens::Resolved, role: usize, from: u32) -> Option<u32> {
    resolved.roles[role].get(&from).copied()
}

#[test]
fn parses_css_colors() {
    assert_eq!(css_color("#abc"), Some(0xFFAA_BBCC));
    assert_eq!(css_color("#abc8"), Some(0x88AA_BBCC));
    assert_eq!(css_color("#AABBCC"), Some(0xFFAA_BBCC));
    assert_eq!(css_color("#AABBCC80"), Some(0x80AA_BBCC));
    assert_eq!(css_color("transparent"), Some(0));
    assert_eq!(css_color("PLUM_12"), None);
    assert_eq!(css_color("#12345"), None);
}

#[test]
fn sorts_tokens_into_roles() {
    assert_eq!(roles_of("BACKGROUND_PRIMARY"), &[ROLE_BACKGROUND]);
    assert_eq!(roles_of("BG_SURFACE_RAISED"), &[ROLE_BACKGROUND]);
    assert_eq!(roles_of("MENTION_BACKGROUND"), &[ROLE_BACKGROUND]);
    assert_eq!(roles_of("TEXT_NORMAL"), &[ROLE_TEXT]);
    assert_eq!(roles_of("HEADER_PRIMARY"), &[ROLE_TEXT]);
    assert_eq!(roles_of("BORDER_SUBTLE"), &[ROLE_BORDER]);
    assert_eq!(roles_of("ICON_MUTED"), &[ROLE_ICON]);
    assert_eq!(roles_of("INTERACTIVE_NORMAL"), &[ROLE_TEXT, ROLE_ICON]);
    assert!(roles_of("BRAND").is_empty());
}

#[test]
fn keeps_tokens_that_share_a_colour_apart() {
    let (raw, semantic) = palettes();
    let tokens = json!({
        "BACKGROUND_PRIMARY": "#111111",
        "TEXT_MUTED": "#EBDBB2",
        "BORDER_SUBTLE": "#665C54",
    });
    let resolved = resolve_theme(&tokens, &json!({}), &raw, &semantic);
    assert_eq!(role(&resolved, ROLE_BACKGROUND, 0xFF20_2020), Some(0xFF11_1111));
    assert_eq!(role(&resolved, ROLE_TEXT, 0xFF20_2020), Some(0xFFEB_DBB2));
    assert_eq!(role(&resolved, ROLE_BORDER, 0xFF20_2020), Some(0xFF66_5C54));
    // The light base's colour gets the same treatment.
    assert_eq!(role(&resolved, ROLE_TEXT, 0xFFEE_EEEE), Some(0xFFEB_DBB2));
}

#[test]
fn resolves_every_value_form() {
    let (raw, semantic) = palettes();
    let tokens = json!({
        "BACKGROUND_PRIMARY": { "dark": "#111111", "light": "#FAFAFA" },
        "TEXT_MUTED": ["#AAAAAA", "#555555"],
        "BORDER_SUBTLE": { "raw": "ACCENT", "opacity": 0.5 },
        "BRAND": "ACCENT",
    });
    let theme_raw = json!({ "ACCENT": "#D3869B" });
    let resolved = resolve_theme(&tokens, &theme_raw, &raw, &semantic);
    assert_eq!(role(&resolved, ROLE_BACKGROUND, 0xFF20_2020), Some(0xFF11_1111));
    assert_eq!(role(&resolved, ROLE_BACKGROUND, 0xFFEE_EEEE), Some(0xFFFA_FAFA));
    assert_eq!(role(&resolved, ROLE_TEXT, 0xFF20_2020), Some(0xFFAA_AAAA));
    assert_eq!(role(&resolved, ROLE_TEXT, 0xFFEE_EEEE), Some(0xFF55_5555));
    assert_eq!(role(&resolved, ROLE_BORDER, 0xFF20_2020), Some(0x80D3_869B));
    assert_eq!(resolved.shared.get(&0xFF58_65F2), Some(&0xFFD3_869B));
}

#[test]
fn follows_raw_overrides_with_each_tokens_opacity() {
    let (raw, semantic) = palettes();
    let resolved = resolve_theme(&json!({}), &json!({ "BLURPLE": "#D3869B" }), &raw, &semantic);
    assert_eq!(resolved.shared.get(&0xFF58_65F2), Some(&0xFFD3_869B));
    // MENTION_BACKGROUND is blurple at 24%, so it becomes the new colour at 24%.
    assert_eq!(role(&resolved, ROLE_BACKGROUND, 0x3D58_65F2), Some(0x3DD3_869B));
}

#[test]
fn named_tokens_beat_followed_raw_colours() {
    let (raw, semantic) = palettes();
    let tokens = json!({ "MENTION_BACKGROUND": "#50494533" });
    let resolved = resolve_theme(&tokens, &json!({ "BLURPLE": "#D3869B" }), &raw, &semantic);
    assert_eq!(role(&resolved, ROLE_BACKGROUND, 0x3D58_65F2), Some(0x3350_4945));
}

#[test]
fn falls_back_from_new_tokens_to_old_names() {
    let (raw, semantic) = palettes();
    let semantic_without_old = json!({ "BG_BASE_PRIMARY": semantic["BG_BASE_PRIMARY"] });
    let resolved = resolve_theme(&json!({ "BACKGROUND_PRIMARY": "#123456" }), &json!({}), &raw, &semantic_without_old);
    assert_eq!(role(&resolved, ROLE_BACKGROUND, 0xFF20_2020), Some(0xFF12_3456));
}

#[test]
fn reads_kettu_themes() {
    let theme = read(&json!({
        "spec": 3,
        "name": "Kettu",
        "authors": [{ "name": "someone", "id": "1" }],
        "main": {
            "type": "dark",
            "semantic": {
                "TEXT_NORMAL": "#EBDBB2",
                "BACKGROUND_PRIMARY": { "type": "raw", "value": "#282828", "opacity": 0.5 },
                "TEXT_MUTED": { "type": "color", "value": "PLUM_12" },
            },
            "raw": { "BRAND_500": "#D3869B" },
            "background": { "url": "https://example.com/sky.png", "blur": 4, "opacity": 0.3 },
        },
    }))
    .expect("a Kettu theme");
    assert_eq!(theme.format, Format::Kettu);
    assert!(theme.tokens.contains(&("TEXT_NORMAL".to_owned(), "\"#EBDBB2\"".to_owned())));
    assert!(
        theme
            .tokens
            .contains(&("BACKGROUND_PRIMARY".to_owned(), "{ color = \"#282828\", opacity = 0.5 }".to_owned()))
    );
    assert!(theme.tokens.contains(&("TEXT_MUTED".to_owned(), "\"PLUM_12\"".to_owned())));
    assert_eq!(
        (theme.image.as_str(), theme.opacity, theme.blur),
        ("https://example.com/sky.png", 0.3, 4.0)
    );
    assert_eq!(theme.authors, vec![("someone".to_owned(), "1".to_owned())]);
}

#[test]
fn reads_vendetta_enmity_and_unbound_themes() {
    let vendetta = read(&json!({
        "spec": 2,
        "name": "Vendetta",
        "semanticColors": { "TEXT_NORMAL": ["#EEEEEE", "#111111"], "TEXT_MUTED": ["#999999", false] },
        "rawColors": { "PLUM_12": "#504945" },
        "background": { "url": "https://example.com/a.png", "alpha": 0.5 },
    }))
    .expect("a Vendetta theme");
    assert_eq!(vendetta.format, Format::Vendetta);
    assert!(
        vendetta
            .tokens
            .contains(&("TEXT_NORMAL".to_owned(), "{ dark = \"#EEEEEE\", light = \"#111111\" }".to_owned()))
    );
    assert!(vendetta.tokens.contains(&("TEXT_MUTED".to_owned(), "\"#999999\"".to_owned())));
    assert_eq!(vendetta.opacity, 0.5);

    let enmity = read(&json!({
        "name": "Enmity",
        "theme_color_map": { "TEXT_NORMAL": ["#EEEEEE", "#111111"] },
        "colours": { "PRIMARY_DARK_600": "#202020", "PRIMARY_DARK": "#101010" },
    }))
    .expect("an Enmity theme");
    assert_eq!(enmity.format, Format::Enmity);
    assert!(enmity.raw.contains(&("PRIMARY_600".to_owned(), "\"#202020\"".to_owned())));
    assert!(enmity.raw.contains(&("PRIMARY_100".to_owned(), "\"#101010\"".to_owned())));

    let unbound = read(&json!({
        "name": "Unbound",
        "semantic": { "TEXT_NORMAL": { "type": "color", "value": "#EEEEEE" } },
        "raw": { "PLUM_12": "#504945" },
    }))
    .expect("an Unbound theme");
    assert_eq!(unbound.format, Format::Unbound);
    assert!(unbound.tokens.contains(&("TEXT_NORMAL".to_owned(), "\"#EEEEEE\"".to_owned())));

    assert!(read(&json!([])).is_none());
    assert!(read(&json!({ "name": "nothing" })).is_none());
}

#[test]
fn writes_themes_astral_reads_back() {
    let theme = read(&json!({
        "spec": 2,
        "name": "Round trip",
        "description": "Says \"hi\"",
        "authors": [{ "name": "a" }],
        "semanticColors": { "TEXT_NORMAL": ["#EEEEEE", "#111111"], "BACKGROUND_PRIMARY": ["#282828"] },
        "rawColors": { "PLUM_12": "#504945" },
        "background": { "url": "https://example.com/a.png", "alpha": 0.5, "blur": 2 },
    }))
    .expect("a theme");
    let parsed = toml_json::parse(&to_toml(&theme, "imported-round-trip", "Round trip")).expect("valid TOML");
    assert_eq!(parsed["id"], "imported-round-trip");
    assert_eq!(parsed["description"], "Says \"hi\"");
    assert_eq!(parsed["format"], "vendetta");
    assert_eq!(parsed["tokens"]["TEXT_NORMAL"]["light"], "#111111");
    assert_eq!(parsed["tokens"]["BACKGROUND_PRIMARY"], "#282828");
    assert_eq!(parsed["raw"]["PLUM_12"], "#504945");
    assert_eq!(parsed["background"]["image"], "https://example.com/a.png");
    assert_eq!(parsed["background"]["opacity"], 0.5);
    assert_eq!(parsed["authors"][0]["name"], "a");
}
