# Themes

An astral theme is a TOML file with an `id`, a `name` and at least one colour
table. Discord turns its design tokens into plain colours before astral sees
them, so astral recolours by value: each table says "this colour becomes that
colour". Since astral 0.7.0 a theme can also name Discord's tokens directly, the
way Kettu, Bunny and Vendetta themes do, and astral works out the values.

## Colour tables

| Table | Keys | Values | Applies to |
| --- | --- | --- | --- |
| `[tokens]` | Discord semantic tokens, such as `BACKGROUND_PRIMARY` or `TEXT_NORMAL` | a token value (below) | the token's role, for every Discord base (dark, ash, onyx, light) |
| `[raw]` | Discord raw palette names, such as `PLUM_12` | a token value | every property, and every token built from that raw colour, at the token's own opacity |
| `[colors]` | original colour, `AARRGGBB` | new colour, `AARRGGBB` or `RRGGBB` | every property; beats `[tokens]` and `[raw]` |
| `[roles.background]`, `[roles.text]`, `[roles.border]`, `[roles.icon]` | original colour, `AARRGGBB` | new colour | only that kind of property; beats everything else for it |

### Roles

A colour is looked up in the palette for the property it is on first, then in
the shared palette, then the theme's tint:

- **background**: backgrounds, pressed backgrounds and background gradients
- **text**: text and placeholder colours
- **border**: borders, including focused and pressed borders
- **icon**: icon tints

`[tokens]` entries go to a role by the token's name: `*BORDER*` to border,
`ICON*` to icon, `INTERACTIVE*` to text and icon, `TEXT*`, `HEADER_*` and
`*FOREGROUND*` to text, and `BACKGROUND*`, `BG_*`, `*_BACKGROUND*`, cards,
modals, surfaces and dividers to background. Anything else goes to the shared
palette. Roles let two tokens that Discord draws in the same colour (a card
background and a border, say) take different colours, which `[colors]` alone
can't do. Two tokens of the same role that share a colour still have to agree;
the replacement most tokens ask for wins.

### Token values

`[tokens]` and `[raw]` use CSS colour order, unlike `[colors]`:

```toml
[raw]
PLUM_12 = "#504945"

[tokens]
TEXT_NORMAL = "#EBDBB2"                          # #RGB, #RGBA, #RRGGBB, #RRGGBBAA or transparent
TEXT_MUTED = "PLUM_12"                           # a raw palette name (the theme's [raw] first)
MENTION_BACKGROUND = { color = "#D3869B", opacity = 0.2 }
BACKGROUND_PRIMARY = { raw = "PLUM_12", opacity = 0.5 }
HEADER_PRIMARY = { dark = "#EBDBB2", light = "#3C3836" } # per Discord base; ash and onyx fall back to dark
TEXT_LINK = ["#83A598", "#076678"]               # [dark, light], as in Vendetta themes
```

Newer tokens fall back to the older names Vendetta themes set, as Kettu does:
`BG_BASE_PRIMARY` uses `BACKGROUND_PRIMARY` when only that is set, and so on.

## Other tables

```toml
[background]
gradient = ["#2A120B", "#1A0C08"]   # replaces Discord's background gradients
image = "https://example.com/sky.png"
opacity = 0.4

[tint]                              # recolours what no table names
color = "#F97316"
saturation = 0.42
neutral = 0.3

[tint.backgrounds]                  # also [tint.text] and [tint.accents]
color = "#2A120B"

[radius]
scale = 1.5                         # multiplies every corner radius

[font]
scale = 1.1                         # multiplies every font size
```

## Importing themes

Settings → Themes → Import a theme takes a link to a theme, or the theme's JSON,
in any of these formats, and saves it as an astral theme with `[tokens]` and
`[raw]`, so no token is lost:

- **Kettu and Bunny** (spec 3): `main.semantic`, `main.raw`, `main.background`
- **Vendetta** (spec 2): `semanticColors`, `rawColors`, `background`
- **Enmity** (spec 1): `theme_color_map`, `colours`, `unsafe_colors`
- **Unbound**: `semantic`, `raw`, `background`

A background's `url` and `opacity` (or `alpha`) carry over. Its `blur` is kept
in the file, but astral doesn't blur background images yet.
