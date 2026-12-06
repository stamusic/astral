# Plugins

Plugins are [Pluto](https://pluto-lang.org) 0.13 files, a superset of Lua 5.5: compound assignment (`count += 1`), `!=`, lambdas (`|x| -> x.id`), string interpolation (`$"{name} joined"`), `for list as item`, `continue`, `??` and `??=`, default arguments and the rest of Pluto's syntax work everywhere, and plain Lua still runs. Pluto's safe libraries are globals from API 0.1.28: `base64`, `base32`, `crypto` (hashes, `random`, AES, RSA), `url`, `xml`, `bigint` and `buffer`. `regex` takes JavaScript-style patterns (`regex.new("/(\\d+)kg/gi")`; a bare pattern has no flags) and runs on a linear-time engine, so a user's pattern can't stall Discord; it has no lookaround or backreferences, and a pattern it can't compile raises an error. `pattern:match(text)` returns the groups (`[0]` is the whole match, named groups by name) or nil, `pattern:search(text, offset)` returns the 1-based start and end, `pattern:replace(text, with)` puts in `with` literally and `pattern:substitute(text, with)` expands `$1`, `$&`, `$<name>` and `$$`; both replace every match with the `g` flag and the first one without it. Pluto's libraries that reach outside the sandbox (`http`, `socket`, `ffi`, `io` and the rest), and its `json` and `assert`, are not available; use `astral.json` and Lua's `assert`. Loop variables are constant, as in Lua 5.5. astral runs no native plugin code, so a plugin works the same on jailbroken and sideloaded installs and cannot crash Discord.

`astral lint` compiles every plugin with Pluto and fails on its warnings (unused locals, shadowed names, and type-hint mismatches such as `local count: number = "three"` or a `string` passed to a `value: number` parameter), and fails when a plugin calls an API whose permission its manifest doesn't declare (the map is `packages/sdk/permissions.toml`, which core's tests regenerate with `ASTRAL_UPDATE_PERMISSIONS=1`), and when a `res://` image is missing from `packages/sdk/res-images.txt`, the first column of Phoenix's `PhoenixFatClient.framework/rn_shared_images.txt`; there is no formatter for Pluto, so match the surrounding style.

## Translations

A plugin's strings live in `i18n/<locale>.toml` (flat `KEY = "text"` tables); astral finds them by scanning the folder. `astral.i18n.t(key, { name = value })` returns the string for the best of the device's preferred languages, falling back per key to English and then to the key; `astral.i18n.locale` names the table in use. Translations are part of the plugin's signature, and marketplace installs download and verify them. The two first-party plugins carry Unbound's 32 locales.

## Icons

A manifest's `iconSvg` carries the plugin's icon, as Unbound's catalog does; astral rasterises it on device into a template image Phoenix tints like its own icons. Without one, `icon` may name a Discord icon (`TextIcon`), drawn from Phoenix's `ic_mana_*` assets, and otherwise the card shows the plug. astral's own icons (`assets/*.svg`) are drawn the same way.

## Authors

Cards show each author's avatar the way Unbound does: Discord's local user cache first, then a `GET /users/{id}` with the signed-in session, cached in `Documents/astral/authors.json` for a week, then Discord's default avatar by the author's position.

## Naming

Locals, parameters, functions and fields are `snake_case`, and constants are `UPPER_SNAKE`. `PascalCase` is only for classes and enums, and for their members (`astral.Color.Blurple`, `astral.MessageType.Reply`). `astral check` enforces this.

Plugin settings take an optional `icon` (a Discord icon name such as `PaintPaletteIcon`, or a `res://` URI); rows without one show no icon. `astral.settings.color` stores `#RRGGBB` or `#AARRGGBB`, or an empty string for automatic, and opens a swatch page with a hex field.

## Patching nodes

`astral.ui.patch(selector, fn)` restyles any node whose `accessibilityId` starts with `selector.id` (and, when given, whose type is `selector.type`). `fn` gets `{ id, key, type }`, where `key` is the part after the prefix, plus `message_id`, `author_id` and `channel_id` for `message.*` nodes, and returns the props to set: `background`, `radius`, `opacity`, `padding`, `margin`, `border_color` with `border_width`, `text_color`, `text_scale` (0.5 to 3, applied to the font size of every text inside the node), `size_scale` (0.25 to 3, multiplies the fixed width and height of the node and of the single-child views wrapping it, so the space it takes follows; API 0.1.19), `gradient` (`{ angle, colors }`, up to eight colours), `see_through` (children painted with the node's own background turn transparent, so a new background shows through), `selectable` (every text inside the node can be selected and copied, like `text_scale` reaches them), `reverse` (lays the node's children out in reverse order, so a row's buttons swap sides; API 0.1.40) and `hidden`. Returning nothing puts Discord's own values back, and so does turning the plugin off. A selector `{ text_suffix = " blocked messages", path = "^^" }` matches text nodes with no accessibility id or label whose text ends with that text, then steps up with `path` (API 0.1.9). A selector `{ source = "https://media.discordapp.net/stickers/" }` matches image, player and Lottie nodes with no accessibility id or label whose source URL starts with that text, with `key` as the rest of the URL (API 0.1.19). Adding `within = "xp.grid"` to any selector limits it to nodes under the node with that accessibility id, and a `text_suffix` match passes the whole text as `node.text` (API 0.1.20). Needs the `ui.patch` permission. A plugin installed while Discord is open patches nodes drawn after it loads.

## Inserting nodes

`astral.ui.insert(selector, build, on_press)` adds up to thirty-two nodes to every node matching the selector. `build(node)` gets the same target as `astral.ui.patch` and returns one node or a list: `{ type = "view" | "text" | "image" | "player" | "lottie" | "slider" | "native", text, icon, uri, muted, color, background, radius, padding, margin, size, width, height, fill, fill_height, row, bold, action, children, position, cover, fixed, animated, absolute }`; `cover` crops an image to fill its box, `animated` plays an animated image (GIF, APNG, animated WebP) `fixed` keeps a node from shrinking, and `absolute` positions it relative to its parent without taking up space in the layout (API 0.1.4). A `player` plays the https or content `uri` on a loop, muted with `muted = true`; a `lottie` plays the Lottie JSON at `uri` on a loop, such as a sticker's `https://media.discordapp.net/stickers/<id>.json`. `position = "start"` puts them before Discord's own children. A selector `"image:<url prefix>"` targets the parent of every image whose URL starts with the prefix: `node.key` is the rest of the URL and `node.parent_id` the parent's accessibility id, if it has one. A selector `{ id, path }` reaches a node near the match: `^` steps to the parent, `>` to the first child and `+` to the next sibling (API 0.1.14), so `{ id = "channel.details.member:", path = ">>>>+>" }` reaches the name row of a member list entry. `color = "text"` gives a node the colour of Discord's own text near the target, as the text colour of a `text` node or the tint of an `image`, so it reads on themed profiles too, and a node keeps the default colour when no Discord text is near (API 0.1.44). A node with an `action` is tappable and calls `on_press(node, action)`. `label` sets what VoiceOver and TalkBack read for the node (API 0.1.25). A `slider` (API 0.1.22) starts at `value` (0 to 1) with `steps` stops (100 by default), draws its filled track in `color` and the rest in `background`, needs `fill = true` or a `width`, and calls `on_press(node, action, value)` with the new fraction when the user lets go. A `native` node (API 0.1.22) creates Phoenix's own view type `kind` and passes `props` by Phoenix property name: integers become ints (or longs past 32 bits, such as ARGB colors), other numbers doubles, and strings, booleans, lists and string-keyed tables pass through as they are; unknown names are dropped, and the style fields above win over the same name in `props`. `kind = "ring"` is Phoenix's activity spinner, with `thickness` for the stroke width. Nodes that appear on a view already on screen fade in with Phoenix's own animation while the view springs its layout to make room; a first render, such as a recycled list row, shows them at once. Returning nothing removes what the plugin added, and astral re-adds its nodes whenever Discord rebuilds the target, alongside Chat Bubbles' inline reply quotes. Needs the `ui.insert` permission.

`astral.ui.profile_tab(label, build, on_press)` adds a tab after Discord's own on every user profile, drawn in Discord's tab style (API 0.1.31). Tapping it hides Discord's tab pages and shows the nodes `build(node)` returns, with `node.author_id` set to the profile's user; tapping one of Discord's tabs gives the page back. It needs `ui.insert`, and a plugin may add two.

The selector `"code:"` targets every code block in a message: `node.code` is its text, `node.index` its position in the message (from 0), and `node.key` is `<message_id>.<index>`. What `build` returns replaces the block, drawn with no node limit beyond 4096. In these trees a `text` node also takes `runs` (`{ text, color, bold, italic, underline }`), `font = "monospace"`, `line_height` and `max_lines`; any node takes `grow` and a four-value `radius` (`{ top_left, top_right, bottom_right, bottom_left }`). Shiki Codeblocks draws its cards this way.

## Entry points

Plugins add their own buttons to Discord's screens with `astral.ui.insert` and these selectors; give each node an explicit `type`, and set `position = astral.InsertPosition.Start` to go before Discord's own buttons.

| Where | Selector |
| ----- | -------- |
| Channel header, beside Search | `{ id = "search.entry", path = "^" }` |
| You bar on the home screen, beside Notifications | `{ id = "you_bar_notifications_button", path = "^" }` |
| You page dock, after Settings | `{ id = "you_tab_settings_button", path = "^" }` |
| Account sheet, under the Switch Accounts list | `{ id = "switch-account-", path = "^" }` |
| Chat input, beside the emoji button | `{ id = "composer.expressions", path = "^" }` |

`astral.Event.EmojiPick` and `astral.Event.StickerPick` run before Discord handles a tap in the emoji or sticker picker.

## Package

```
packages/addons/plugins/<name>/manifest.toml   {"id", "name", "description", "authors": [{"name", "id"}], "version", "main": "main.lua"}
packages/addons/plugins/<name>/main.lua        at most 256 KB
packages/addons/plugins/<name>/**/*.lua        modules, loaded with require("lib.util"), at most 1 MB together; "shared_modules" in the manifest lets other plugins require them as "@<id>/lib.util"
packages/addons/plugins/<name>/tests/*.lua     run by astral test against a mocked `astral` table and the prelude
```

`astral test` also starts every marketplace plugin in the real core host against a stand-in Phoenix (`astral stand-in [--plugin <folder>]`): a scripted gateway (READY, messages, edits, typing, presence, reactions, deletes), a message-history response and fake host modules. A plugin that fails to start or logs an error fails the run.

`astral pluto update [--tag <tag>]` moves `vendor/pluto` to the newest Pluto release (or the tag given) and reruns every plugin test, the stand-in and the compile check against it; `--check` only reports whether a newer release is out.

`min_api_version` uses three numeric components, such as `"0.1.0"`. astral skips a plugin whose minimum exceeds the client API version in `astral.api`; a missing field means `"0.0.0"`. The plugin API stays below `1.0.0` until its first release.

astral ships no plugins. Every plugin comes from the marketplace and lives in `Documents/astral/plugins`; developer pushes land there too.

## Signing

`astral sign` compiles every plugin `.lua` file to Lua bytecode next to it (`main.luac`, `lib/x.luac`) with the vendored Lua, keeping debug info so errors still name the plugin, module and line, and signs both. astral runs the bytecode only for plugins signed by astral; unsigned and developer-pushed plugins always load from source, because Lua does not verify bytecode. The prelude is embedded in astral as bytecode too.

Marketplace plugins and the catalog are signed with astral's Ed25519 key (`keys/plugin-signing.pub`, compiled into astral and checked with ed25519-dalek). A plugin's `signature` is a small TOML file listing the SHA-256 of `manifest.toml`, every Lua file outside `tests/` and every `i18n/*.toml`, with an Ed25519 signature over that list (`astral-plugin-v2`); marketplace installs read it first and download exactly the files it names. The catalog's `index.toml.sig` covers the catalog. `astral sign` signs everything and `astral test` fails on a stale signature. Bundled plugins ship inside the package; anything else that is unsigned stays off, marked "unsigned", unless Developer mode is on. Downloads are verified before they are written.

## Sandbox

Each plugin gets its own `lua_State` with `base`, `table`, `string`, `math`, `utf8` and `coroutine`. `dofile`, `loadfile`, `load`, `require` and `collectgarbage` are removed (plugins with [full app access](#full-app-access) get a text-only `load`). A state has an 8 MB heap and a 200,000-instruction budget per call; five errors stop the plugin, and its card shows the error.

## API 0.1.0

| Call | Purpose |
| --- | --- |
| `astral.log(...)`, `astral.id`, `astral.api` | Logging and identity |
| `astral.settings.section(title)` | A settings section; `section:switch(key, title, default, subtitle)` and `section:choice(key, title, options, default, subtitle)` declare rows and return the current value |
| `astral.settings.switch/choice(key, title, ..., { subtitle, section })` | The same rows without a section object |
| `astral.settings.option(value, title, subtitle)` | One choice option; a setting can contain up to 64 options |
| `astral.settings.number(key, title, { min, max, step, default, subtitle, section })` | A number drawn as Phoenix's slider row; returns the current value |
| `astral.settings.text(key, title, default, { max_length, subtitle, section })` | A multiline value edited in a native sheet; text length is limited to 16 KiB by default |
| `astral.settings.button(key, title, fn, { subtitle, section, icon, detail })` | A tappable row on the plugin's settings page that calls `fn()`; sections created with `astral.settings.section` offer `:button` too |
| `astral.settings.notice(key, title, { subtitle, section, tone })` | A read-only row with an info icon, or a warning icon when `tone = "danger"`; calling it again with the same key updates the text; sections offer `:notice` too; API 0.1.44 |
| `astral.settings.values` | Live values of every declared setting, kept current by astral |
| `astral.settings.on_change(key, fn)`, `astral.settings.get/set` | Change listeners and persisted values |
| `astral.audio.speak(text, { language, rate })` | Reads up to 4 KiB of text aloud with the system voice; `language` is a BCP 47 tag and `rate` runs from 0 (slowest) to 1. Requires `audio` |
| `astral.audio.play(file, { volume })`, `astral.audio.stop()` | Plays an mp3, m4a, wav, caf or aac file from the plugin's folder at `volume` 0 to 1, replacing the sound already playing; `stop` ends speech and sound. Requires `audio` |
| `astral.time.now_ms()` | Current Unix time in milliseconds |
| `astral.time.after(ms, fn)`, `astral.time.every(ms, fn)`, `astral.time.cancel(timer)` | Runs `fn` once after `ms` milliseconds (up to a day), or every `ms` milliseconds (at least 16); returns a timer to cancel. A plugin keeps at most 64 timers, and stopping it cancels them |
| `astral.base64.encode(text)`, `decode(text)` | Standard base64; `decode` also reads the URL-safe alphabet and returns `nil` for invalid input |
| `astral.text.graphemes(text)`, `length(text)`, `truncate(text, limit, suffix?)` | Grapheme-safe splitting, counting and shortening, so emoji with modifiers, flags and combining marks stay whole; `truncate` ends a cut string in `suffix`, `…` by default (API 0.1.42) |
| `astral.snowflake.timestamp(id)`, `from_time(ms)`, `is_valid(id)`, `compare(a, b)` | Discord id helpers: creation time in Unix milliseconds, the smallest id for a time, validation and ordering without losing precision |
| `astral.ui.decorate(Target.MessageAuthor, fn)` | `fn(node)` returns a `Pill`, a list of pills, or plain `{ text, color, colors, text_color, shape }` tables, shown after the guild tag. A pill with `icon` draws a 16-point image instead: a `res://` or `https://` URI, or a PNG or WebP up to 64 KiB in the plugin folder; `tint` colours it and `text` becomes its accessibility label. `Pill:on_press(action)` makes a pill tappable, and the optional third argument `on_press(node, action)` receives the tap; `Shape.Text` draws plain muted text instead of a pill |
| `astral.ui.relabel(target, fn)` | `fn(node)` returns new text; plugins chain. Targets: `MessageAuthor` (authors and reply previews, `node.kind` `NodeKind.Author`/`NodeKind.Reply`), `ChannelName`, `MemberName`, `ComposerPlaceholder`, `ProfileName` (the name on a profile sheet, `node.user_id` from its avatar) |
| `astral.ui.message_background(fn)` | `fn(node)` returns `{ color, radius, bubble }` for a Phoenix message row (with `bubble = true` the color sits behind the message content as a bubble sized to it, otherwise behind the whole row); the node carries message, author and channel IDs when Phoenix exposes them. Colors accept `astral.Color`, an ARGB integer or a hex string; radius is 0 to 32 points. Requires `ui.message_background` |
| `astral.ui.message_action(label, fn, { icon, danger, when, keep_menu, place })` | Adds a row at the top of Discord's message long-press menu; a tap closes the menu and calls `fn(node)` with message and channel IDs. `icon` is a `res://` icon and defaults to a puzzle piece; `danger = true` draws the row in Discord's red destructive style, copied from its own Delete row; `when(node)` shows the row only for messages it returns true for. `when` can also return a string, which shows the row with that string as its label (API 0.1.15). Set `keep_menu = true` to present a plugin sheet over the message menu and return to it when the sheet closes (API 0.1.3). `place = "before_delete"` puts the row just above Delete Message, falling back to the top when the menu has no Delete row (API 0.1.44). Requires `ui.message_actions`; reading a cached message requires `discord.messages`, and reading its text also requires `discord.messages.content` |
| `astral.ui.menu_action(label, fn, { icon, danger, when })` | Adds a row to Discord's popover menus, such as the one a long-pressed server opens; `fn(menu)` and `when(menu)` get `menu.title` and, when the title names exactly one cached server, `menu.guild_id`. Requires `ui.message_actions` |
| `astral.ui.style_text(fn)` | `fn(node)` styles each run of Discord's text; `node.kind` (`TextKind`) is `avatar` (a name beside an avatar, with `within`, the accessibility id of its nearest named ancestor such as `navigation.channel:<id>` for voice users in the channel list, and `in_list`, true inside a list such as a reaction's user sheet; API 0.1.44), `header` (member-list role header), `voter`, `typing`, `mention` (a mention chip, with `text` and `index`) or `message` (a whole message's text, with `reply_to_me` under `discord.messages`). It returns a colour, or `{ color, image, round, hide_at, after, still }`: `still` (API 0.1.34) stops the typing dots beside typing names from animating, `image` draws an https image beside typing names and inside mention chips, `hide_at` drops a mention's `@`, `after` puts its image after the text. A message colour's alpha says how strongly it blends into each span |
| `astral.ui.app_background()` | Discord's current app background gradient, or the active theme's, as `{ angle, colors }` |
| `astral.ui.alert(title, message)` | Shows a native alert after the plugin declares `ui.dialogs` |
| `astral.ui.share_file(url, name, fn)` | Downloads an https file as `name` and hands it to the system: the share sheet on iOS, Downloads on Android; `fn(saved)` reports the outcome. Needs `media.offer`, plus `network`, or `net.discord` for Discord media (API 0.1.26) |
| `astral.ui.sheet({ title?, items, expanded?, compact?, dismissable?, grabber? }, fn)` | Opens a Discord-styled bottom sheet built from `heading`, `text`, `code`, `image`, `row`, `column`, `buttons`, `input`, `divider` and `spacer` items; `fn(action, value)` gets taps and submitted input, then `"closed"`. An item with `long_action` sends that action when held. Any item with `background` or `border` (plus `border_width`, `radius`, `padding`) is drawn as a rounded card, and a button with `disabled = true` is greyed out and ignores taps. A `web` item shows an https `url` or an `html` string in a frame `height` points tall (240 by default), with JavaScript but no storage that outlives it and no bridge to the plugin; it needs `network` (API 0.1.22). `dismissable = false` stops swipe-down and outside taps from closing it (close it from a button), and `grabber = false` hides the drag handle (API 0.1.22). `compact = true` sizes the sheet to its content, for short prompts (API 0.1.23). Returns a handle with `:update(spec)` and `:close()`; needs `ui.dialogs` |
| `astral.media.on_save(fn)` | Calls `fn(save, reply)` when Discord saves media to Photos, with `save.url`, `save.kind` and the `channel_id`/`message_id` of the cached message that holds it; `reply(url)` saves that https file instead and `reply(nil)` keeps Discord's; `reply(url, {album = name})` also files the saved item into a Photos album on iOS, or `Pictures/<album>` (`Movies/<album>` for videos) on Android (API 0.1.38); needs `media.save` |
| `astral.media.edit(url, fn)` | Downloads the https image at `url` and opens the system editor to crop and mark it up. On iOS the edited copy is saved to Photos and `fn(true)` is called, or `fn(false)` when the editor closes without saving. On Android the image is saved to Pictures/Discord first, the system editor opens on it, and `fn(true)` reports that it was saved. One editor at a time; needs `media.save` and API 0.1.22 |
| `astral.media.set_audio_rate(rate)` | Plays the voice messages and other downloaded audio clips Discord plays at `rate` (0.5 to 3), including one already playing; Discord's own sounds keep their speed. Returns `false` where the build cannot change it; needs `audio` and API 0.1.18 |
| `astral.media.picked(uri)` | Describes a media picker item from its `picked://` image URI: `size` in bytes when known, `duration` in seconds, `type`, and for a video `url`, an https URL that plays it (nil while astral is still finding its file; it refreshes the screen once found); nil when the item is gone; needs `media.picker` |
| `astral.ui.confirm({ title, message?, image?, confirm?, cancel?, destructive? }, fn)` | Asks a yes/no question in a native sheet, with an optional `https` image above the title, and calls `fn(accepted)`; needs `ui.dialogs` |
| `astral.toasts.show(options)` | Shows a toast at the top of the screen like Unbound's: `title`, `content`, `icon`, `duration` (ms, 0 keeps it), `progress`, `buttons = { { content, variant, on_press } }` and `on_close`. Returns a handle with `update(changes)` and `close()`; `success`, `info`, `warning` and `error(title, options)` add the matching icon. Requires `ui.toasts` |
| `astral.ui.toast(title, content)` | Shorthand for `astral.toasts.show({ title, content })` |
| `astral.ui.tooltip(text)` | Shows a short tooltip above the point the user last touched, such as a tapped decoration; needs `ui.toasts` |
| `astral.ui.web_auth(url, callback_url, callback)` | Opens one in-app HTTPS sign-in flow at a time and calls back with its matching URL, cookies changed during that flow and error after the plugin declares `ui.web_auth`; the callback must use the authorization URL's host or start its `redirect_uri` |
| `astral.ui.cancel_web_auth(request)` | Cancels a pending in-app sign-in flow after the plugin declares `ui.web_auth` |
| `astral.ui.copy(value)` | Copies up to 16 KiB of text to the system clipboard after the plugin declares `ui.clipboard` |
| `astral.ui.paste()` | Returns up to 16 KiB of text from the system clipboard, or `nil`, after the plugin declares `ui.clipboard`; iOS may ask the user to allow the paste |
| `astral.ui.notify(title, body, { delay, channel_id, message_id })` | Posts a system notification now or after `delay` seconds (up to a week) under `ui.notifications`; with `channel_id` (and `message_id`) a tap opens that channel or message. iOS schedules it with the system; Android posts it after the delay while Discord is running |
| `astral.ui.open(url)` | Opens an `https://` or `discord://` link, which Discord handles itself when it can |
| `astral.ui.open_channel(channel_id, message_id?)` | Opens a channel inside Discord, at a message when one is given; needs `ui.navigate` |
| `astral.ui.scroll_to(message_id, {animated, align}?)` | Scrolls the open chat to a loaded message with Discord's own list scroll; returns `false` when the message isn't loaded; needs `ui.navigate` |
| `astral.ui.text_transform(fn)` | `fn(spans, {message_id, author_id})` gets a message's text as a list of spans (`text`, `color`, `weight`, `link`, `font`, `bg`, `bg_radius`, `scale`, `bold`, `strike`, `underline`) and returns a new list to show, for pills, highlighting and replacements; parts astral doesn't model, such as inline emoji, are kept as they were; needs `ui.text` |
| `astral.ui.image_rewrite(prefix, fn)` | `fn(url)` returns a different `http(s)` URL for every image Discord draws whose URL starts with `prefix` (for example animated avatars); applies to images drawn after it is registered; needs `ui.images` |
| `astral.ui.last_message()` | `{ channel_id, message_id }` of the message the user last touched in a chat, such as the one whose image or video they opened in the media viewer, or `nil`; needs `discord.messages` and API 0.1.18 |
| `astral.ui.media_under(identifier)` | The https image, video and Lottie URLs Discord shows inside the node whose accessibility id is `identifier`, nearest first, such as the GIF in the sheet a long-pressed GIF opens (`gif-sheet`); needs `ui.insert` and API 0.1.18 |
| `astral.ui.node(id)` | A node of the view tree on screen: `{ id, type, identifier, label, text, parent, children }`, with child ids in Discord's order, or `nil` once Discord removes it. Start from a patch target's `node`. Needs `ui.patch` (API 0.1.41) |
| `astral.ui.screen()` | The window's size, its safe-area insets and the regions the system draws over it, such as a camera cutout or the status area of a foldable, in points: `{ width, height, insets = { top, left, bottom, right }, regions = { { x, y, width, height }, ... } }`, or `nil` when the platform can't answer (API 0.1.43) |
| `astral.ui.last_press()` | The identifier of the last Discord node astral names that the user pressed, such as `message.sticker:<id>` for a sticker in chat (API 0.1.13) |
| `astral.web.inject({ hosts, script })` | Runs `script` at document start in the web pages Discord opens (in-app browser, embeds, activities) whose host is one of `hosts` or a subdomain of one; frames included on iOS. Up to 8 scripts of 512 KiB per plugin, applied to web views created after the call. Needs `web.inject` and API 0.1.16 |
| `astral.ui.press(identifier, {after?})` | Presses the Discord control whose `accessibilityId` is `identifier` (or starts with it, when it ends in `*`), the way an accessibility tool would; with `after = n` (up to 32) it presses the control `n` places later in screen order, for an unnamed button beside a named one (API 0.1.34); needs `ui.press` |
| `astral.background.keep_alive(on)` | Keeps Discord connected while it is in the background (a silent audio session on iOS); returns `false` where it isn't needed or available; needs `background` |
| `astral.events.on(astral.Event.StickerPick, fn)` | Calls `fn({channel_id, sticker_id})` before Discord handles a sticker picker tap. Return true to handle the tap in the plugin. Requires `ui.composer` and API 0.1.5. |
| `astral.events.on(astral.Event.EmojiPick, fn)` | Calls `fn({channel_id, emoji_id})` for a custom emoji or `fn({channel_id, emoji})` with the emoji itself for a standard one, before Discord handles an emoji picker tap, in the composer and when reacting. Return true to handle the tap in the plugin. Requires `ui.composer` and API 0.1.42. |
| `astral.events.on(astral.Event.LinkOpen, fn)` | Calls `fn({url})` before Discord opens a tapped http or https link in its browser or another app; return true to handle it in the plugin instead. Requires `ui.navigate` and API 0.1.17 |
| `astral.events.on(astral.Event.GifPick, fn)` | Calls `fn({channel_id, url})` before Discord handles a GIF picker result with a known link. Return true to handle the tap in the plugin. Requires `ui.composer` and API 0.1.8. |
| `astral.ui.insert("picker-image:picked://", build)` | Matches an image in the media picker’s long-press preview sheet. It skips the picker grid, staged attachments, and chat. Requires API 0.1.7. |
| `astral.ui.can_send_staged()` | Checks whether an empty composer can show a Send control for staged content. Discord retains control of drafts with text, native attachments, or a detected pending reply. Requires `ui.composer` and API 0.1.6. |
| `astral.ui.composer_text()` | The text in the chat input right now; needs `ui.composer` |
| `astral.ui.refresh()` | Asks every decoration, patch, insert and text transform to run again on what is on screen, after a plugin's own state changed |
| `astral.ui.insert_text(text, {replace?})` | Types text into the chat input at the cursor, as if the user typed it, or replaces everything in it with `replace = true`; needs `ui.composer` |
| `astral.ui.focus_composer(focus?)` | Focuses the chat input, or hides the keyboard with `false`; needs `ui.navigate` |
| `astral.ui.dismiss()` | Closes the sheets and pages Discord shows over its main screen; needs `ui.navigate` |
| `astral.ui.composer(fn)` | Passes unsent composer text to `fn(text)`, which returns up to 128 one-based UTF-8 byte ranges per plugin using `bold`, `italic`, `underline`, `strike`, `code`, `spoiler`, `marker`, `heading1` to `heading3`, `subtext` or `quote`; input is limited to 8 KiB and requires `ui.composer` |
| `astral.ui.haptic(strength)` | Triggers `light`, `medium` or `heavy` native haptic feedback after the plugin declares `ui.haptics` |
| `astral.files.pick(extensions, callback)`, `astral.files.cancel(request)` | Opens the system document picker after the plugin declares `files.read`; the callback receives `{ name, data }` or `nil, reason`, and file contents are limited to 1 MiB |
| `astral.files.pick_voice(callback)` | Opens the system picker for an audio file (MP3, M4A/AAC, ALAC, WAV, AIFF, CAF, FLAC, Ogg Vorbis or Opus, WebM/MKV audio, up to 64 MB) after the plugin declares `files.read`, and converts it off the main thread to a Discord voice message; the callback receives `{ name, data, duration, waveform }` (mono 48 kHz Ogg Opus up to 1 MiB, seconds, and up to 256 waveform bars as base64) or `nil, reason` |
| `astral.events.on(event, fn)`, `astral.events.off(subscription)` | Subscribes to `app.foreground`, `app.background`, `app.memory_warning`, `app.screenshot`, `network.online`, `network.offline` or `screen.change` with `events.lifecycle`, metadata-only `message.create` events with `events.messages`, incoming `message.filter` events with `events.messages.filter`, or every gateway dispatch with `gateway` and `events.gateway` (an optional third argument lists the types); a filter callback returning `true` prevents that new message from reaching Phoenix state, and a gateway callback returns `false` to drop the event or a table to replace its data |
| `astral.gateway.dispatch(type, data)` | Delivers a gateway event to Discord on this device only; needs `messages.local` |
| `astral.messages.send_local(channel_id, text or message)` | Shows a message only you see, from astral, with Discord's own "Only you can see this" footer; returns its id; needs `messages.local` |
| `astral.messages.edit_local(channel_id, message_id, text or fields)`, `delete_local(channel_id, message_id)` | Changes or removes a message on this device only, until Discord reloads it; needs `messages.local` (API 0.1.42) |
| `astral.net.intercept{path, method?, request?, response?}` | Watches and changes Discord's own API requests on its own network stack. `request(req)` returns nothing to send it on, a table to change `method`, `url`, `headers` or `body`, a table with `status` to answer locally, or `astral.net.HOLD` to wait for `astral.net.release(id, changes?)` or `astral.net.respond(id, response)`. `response(req, res)` returns a table to change `status`, `headers` or `body`; any answer or change may give `body_base64` for a binary body (API 0.1.39). The token and cookies are never shown. Needs `net.discord` |
| `astral.commands.register{name, description, options?, execute}` | Adds a slash command under an "astral" app in Discord's own command picker. `options` lists `{name, description, type, required}` with `type` one of `string`, `integer`, `number`, `boolean`, `user`, `channel` or `role`. `execute(args, {channel_id, guild_id})` returns text or a message table, shown as a reply only you see, or `{send = {content, file = {name, data, content_type}}}` (or `files`, a list of up to ten), which Discord itself sends to the channel as a real message. Needs `commands` |
| `astral.commands.unregister(name)` | Removes a command this plugin registered; the picker drops it the next time Discord loads its commands. Needs `commands` |
| `astral.commands.execute(name, args?, context?)`, `list()` | Runs a command another running plugin registered, with `args` as option values by name and the open channel unless `context` names one, and returns what its `execute` returned; `list` gives `{name, description, options, plugin}` for every registered command. Nesting stops at four levels. Needs `commands` (API 0.1.42) |
| `astral.image.render{width, height, scale?, background?, items}` | Draws `rect`, `circle` and `text` items into a PNG on the device, for cards and previews |
| `astral.diagnostics.environment()` | astral's sanitized environment (versions, platform, install mode, device, reports) plus every plugin's state; needs `diagnostics` |
| `astral.diagnostics.archive()`, `astral.diagnostics.pack(json)` | A zip of sanitized logs, crash records and state, and the compressed alt-text format support tools read; only astral's internal plugins, which declare `internal` (API 0.1.32) |
| `astral.phoenix.call(module, method, arguments, body)`, `astral.phoenix.methods(filter)` | Sends any `Module.method` the compat scan resolved to Phoenix's host bridge, with a JSON-like arguments table and an optional body, returning `true` or `false` and a reason; `methods` lists the resolved names containing `filter` with their numbers. Only astral's internal plugins, which declare `internal` (API 0.1.44) |
| `astral.image.measure(text, size, weight?, mono?)` | Width in points of `text` in the image font, for laying out `astral.image.render` specs (API 0.1.32) |
| `astral.image.convert(url, fn)` | Downloads the https image at `url` and converts it to PNG off the Lua thread: SVG is drawn at twice its size (scripts never run), TIFF, BMP and ICO are decoded; sides are capped at 4096. `fn(png)` gets `{data, width, height}` or `nil`. Needs `network`, or `net.discord` for Discord media (API 0.1.39) |
| `astral.json.decode(text)`, `encode(value, { indent }?)`, `array(table?)` | JSON for plugins with sorted keys; `indent` pretty-prints, and `array` keeps an empty table encoding as `[]` |
| `astral.toml.decode(text)`, `encode(table)` | TOML for plugins: `decode` returns a table or nil, `encode` writes pretty TOML from a table (API 0.1.24) |
| `astral.discord.raw_message(channel_id, message_id)` | The full stored message record without the author's private fields; needs `discord.messages.content` |
| `astral.discord.stored(table, key)`, `astral.discord.stored_scan(table, prefix?, limit?)` | Reads Discord's on-device store, read-only: the JSON record under `key` (ids joined with `:`, such as `guild_id:user_id` in `members`), or up to `limit` (50 by default, at most 200) `{ key, value }` rows whose key starts with the whole ids in `prefix`, in key order. Tables: `guilds`, `channels`, `channel_topics`, `channel_overwrites`, `channel_stubs`, `guild_emojis`, `guild_stickers` (`discord.guilds`), `members` (`discord.members`), `users` (`discord.users`), `relationships` (`discord.relationships`), `messages` (`discord.messages` and `discord.messages.content`) and `message_channels` (`discord.messages`). Records are Discord's own and may change between builds (API 0.1.22) |
| `astral.messages.set_text(channel_id, message_id, text, { note })` | Shows `text` in place of a message's content on this device, followed by a dimmed `(note)`; `nil` restores the original. Requires `messages.display` |
| `astral.messages.get_text(message_id)` | Returns the text set with `set_text`, or `nil`. Requires `messages.display` |
| `astral.messages.transform(fn)` | Transforms outgoing message content before Discord sends or edits it; `fn(content, { channel_id, operation })` returns new content or `nil` after declaring `discord.messages.send`. On Android the text is rewritten when the send button is pressed, so edits also report `operation = "send"` |
| `node:message()`, `node:guild()`, `node:member()`, `node:user()`, `node:permissions()`, `node:is_bot()` | Cached lookups for the node a callback receives |
| `astral.discord.request({ method, path, body }, fn)` | Calls Discord's API as the signed-in account; `path` such as `/channels/1/messages/2` (the version prefix is added) and a table `body` is sent as JSON. The call copies Discord's own last request and goes out through Discord's own client, so the token is never exposed. `fn(response)` gets `ok`, `status`, `body` and `error`. Needs `discord.api` |
| `astral.discord.authorize(client_id, scopes, callback, options?)` | Authorizes an OAuth2 app as the signed-in account, without a browser, and calls back with the code (or `nil, nil, error`); `options` takes `redirect_uri`, `state` and `prompt`. Needs `discord.api` (API 0.1.42) |
| `astral.discord.override_setting(path, value)`, `astral.discord.clear_setting(path)` | Makes one of Discord's own user settings read as `value` on this device by rewriting its settings protobuf at `path` (field numbers, wrapper field included, such as `{ 6, 11, 1 }` for GIF autoplay). Every plugin's overrides apply together, Discord gets the result at once, and they end when the plugin stops. Needs `discord.settings` and API 0.1.10 |
| `astral.discord.guild/member/message/user/nickname/channel_guild/permissions/sticker` | Read-only views of Discord's own cache; messages carry `type`, `author`, `reference`, `mentions` (`id`, `username`, `global_name`, `nick`, `avatar`) and `mention_roles`; guild roles carry `icon` and `hoist`, permissions apply channel overwrites; guilds carry `emojis` and `stickers` with `available`, and `emoji(id)` and `sticker(id)` name the server they belong to in `guild_id` (API 0.1.20) |
| `astral.permissions.any/all/combine(granted, Permission.X, ...)` | Permission bit checks |
| `astral.storage.get/set/remove/keys` | The plugin's own data (strings, numbers, booleans, tables), kept in a SQLite database on the device, up to 512 KB per plugin and removed on uninstall |
| `astral.files.write(name, data)`, `read(name)`, `remove(name)`, `list()`, `usage()` | Files of the plugin's own for larger data, up to 16 MiB and 256 files per plugin, removed with the plugin; the plugin's page shows the storage it uses. Needs `storage` (API 0.1.42) |
| `require("lib.util")` | Loads `lib/util.lua` from the plugin's folder once and returns what it returns |
| `require("@astral.other/lib.util")` | Loads `lib/util.lua` from another installed plugin that lists `"lib.util"` in its manifest's `shared_modules`. The module runs in the calling plugin's own state, with the caller's permissions; an unsigned owner needs Developer mode |

## Permissions

A `message.create` event contains `message_id`, `channel_id`, `guild_id` (in servers), `author_id`, `from_me`, `mentioned`, `everyone`, `role_mentioned`, `direct` and `open`; it never includes message content or raw Discord payloads. `mentioned` covers direct user mentions, `everyone` is true for @everyone and @here, and `role_mentioned` is true when the message mentions one of your roles in that server. A synchronous `message.filter` callback receives `message_id`, `channel_id`, `author_id`, `referenced_author_id`, `content`, `from_me`, `direct` and `open` before an incoming `MESSAGE_CREATE` reaches Phoenix; returning boolean `true` suppresses that new message. Edits arrive with `edited = true`; returning `true` for an edit removes the message from this device. Messages already loaded can be hidden with `astral.ui.patch("message-row", ...)`, whose target carries `message_id`, `author_id` and `channel_id`.

A manifest declares what a plugin reads with `permissions = [...]`; calls outside it raise an error, and the plugin page lists them. `discord.guilds` (`guild`, `channel_guild`, `sticker`), `discord.members` (`member`), `discord.permissions` (`permissions`), `discord.messages` (`message` metadata, `node.reply_to_me`), `discord.api` (`astral.discord.request`), `discord.messages.content` (cached message text returned by `message`), `discord.users` (`user`), `discord.relationships` (`nickname`, `relationship`), `storage` (`astral.storage`), `secrets` (`astral.secrets`: tokens in the Keychain or an Android Keystore-sealed store, kept out of storage, backups and the debug card), `network` (`astral.net.request`; `body_base64` sends up to 1 MiB of binary data in place of a text `body` (API 0.1.27); valid JSON response bodies up to 64 KiB are parsed into `response.json`; a body that is not UTF-8 text, such as an image, arrives as `response.body_base64`), `ui.dialogs` (`astral.ui.alert`), `ui.toasts` (`astral.toasts`, `astral.ui.toast`, `astral.ui.tooltip`), `ui.notifications` (`astral.ui.notify`), `audio` (`astral.audio`), `ui.web_auth` (in-app HTTPS sign-in), `ui.clipboard` (`astral.ui.copy`, `astral.ui.paste`), `ui.composer` (`astral.ui.composer`), `ui.message_background` (`astral.ui.message_background`), `ui.haptics` (`astral.ui.haptic`), `ui.message_actions` (`astral.ui.message_action`), `web.inject` (`astral.web.inject`), `messages.display` (`astral.messages.set_text`, `get_text`), `files.read` (`astral.files`), `media.save` (`astral.media.on_save`), `media.picker` (`astral.media.picked`), `events.lifecycle` (`app.foreground`, `app.background`, `app.memory_warning`, `app.screenshot`, `network.online`, `network.offline`, `screen.change`), `events.messages` (`message.create`) and `events.messages.filter` (`message.filter` plus incoming message content). File selection uses the platform's system picker and reads only the file the user selects. `astral.ui.announce(text)` needs no permission: it reads text aloud through VoiceOver or TalkBack when one is on, so a plugin's feedback reaches screen-reader users (API 0.1.29). `astral.images.prefetch(urls)` and `astral.images.pin(urls)` download images into a 128 MiB on-disk cache that plugin sheets read before the network; pinned images survive eviction until `astral.images.unpin` or uninstall, and both need `network`, or `net.discord` for Discord media (API 0.1.30).

```lua
astral.files.pick({ "json" }, function(file, reason)
	if not file then
		astral.log("File selection ended:", reason)
		return
	end
	astral.log("Selected:", file.name)
end)
```

## Internal plugins

Client features written as plugins live in `packages/addons/internal/` and ship inside astral: Support Gate, Debug Card (adds `/debug`), App Icons, Cutout Logo and Network Inspector. They always run, cannot be removed, load their committed `.luac` (rebuilt by `cargo astral sign`, checked by `cargo astral test`), and may declare `internal`, which unlocks APIs no marketplace plugin can call. A marketplace plugin that declares `internal` still gets an error from those APIs. `astral.client` holds the internal calls behind those three: `app_icons`, `set_app_icon`, `set_cutout`, `network_recording`, `set_network_recording`, `network_requests` and `clear_network`.

## Full app access

A plugin that declares `unrestricted` can ask for full app access. It gets it only while Developer mode is on and the user has turned on **Allow full app access** on the plugin's page; turning either off and the plugin restarts with just what it declared. With full access a plugin:

- passes every permission check and can call the internal APIs above, including `astral.phoenix.call` and `astral.phoenix.methods` for any Phoenix host method;
- gets a 96 MB heap and 100 times the instruction budget per call;
- gets `load(source, name)` back, for source text (never bytecode), so it can build or download code and run it;
- gets `astral.objc`, a bridge to the Objective-C runtime on iOS. See [full-access.md](full-access.md).

Full access can read your Discord token and everything else in the app, so it is meant for plugins you wrote or trust completely.

## Builtins

astral runs a prelude (`packages/core/lua/prelude.lua`, compiled into astral) before each plugin:

| Builtin | Purpose |
| --- | --- |
| `astral.Target`, `NodeKind`, `Shape`, `MessageType`, `Permission` | Read-only enums; reading a member that does not exist is an error |
| `astral.Color` | `Color.hex("#5865F2")`, `Color.rgb(r, g, b, a)`, `Color.from(value)`, `:opaque()`, `:with_alpha(a)`, `:luminance()`, `Color.contrasting(backgrounds)`, `Color.Black/White/Blurple` |
| `astral.Pill` | `Pill("Mod"):color("#4E7FFF")`, `:gradient(colors)`, `:shaped(Shape.Op)`, `:text_colored(color)`, `:sheen()` (a light band sweeping across a gradient pill, API 0.1.11), `:joins_badge()` (takes over Discord's own badge in the row, such as a forum post's OP badge, reading "OP · Mod", API 0.1.12), `:trailing()` (after the timestamp instead of before it, API 0.1.14); the text colour defaults to the best contrast |
| `astral.class(name, parent)`, `astral.enum(name, members)` | Classes with `.new`/call construction, `init`, `is` and inheritance; frozen enums |
| `astral.list.map/filter/find/contains/push_unique` | List helpers |

A pill with two or three colours draws Phoenix's native `backgroundGradient`; `Shape.Op` draws Discord's original poster style.

## Replay

`astral vphone capture <dir>` records the ViewWire batches Phoenix sends while you use Discord. `astral replay <plugin folder>... <dir>` then runs those batches through the rewriter on the Mac with the plugins loaded in the same sandbox and prelude, and prints every decoration and relabel they return. Discord's cache is absent there, so `astral.discord` lookups return nothing.

## Autocomplete

`packages/sdk/library/astral.lua` describes the whole API for lua-language-server (the Lua extension in VS Code, Zed, Neovim and others), and `.luarc.json` loads it, so `astral.` completes, enums list their members and typos are flagged. `packages/sdk/pluto.lua` is a lua-language-server plugin that rewrites Pluto's interpolation, lambdas, `for list as item`, `??`, `??=` and `..=` into plain Lua before checking, and `runtime.nonstandardSymbol` covers `!=`, compound assignment and `continue`, so Pluto code type-checks with no syntax errors. Plugins outside this repository run `astral sdk install`, which copies both and writes a `.luarc.json` that uses them; editors ask once before running the plugin. `astral lint` type-checks every plugin and fails on any warning. `packages/sdk/library/discord.lua` types Discord's own payloads as `discord.*` classes (`discord.Message`, `discord.MessageEmbed`, `discord.MessageAttachment`, `discord.Poll`, every message component, guilds, members, channels and users), generated from [discord-api-spec](https://github.com/discord/discord-api-spec) with `astral sdk discord-types <openapi.json>`; annotate gateway data with them, as in `---@type discord.Message`.

## Decorations

The ViewWire rewriter tracks `message.author`, `message.avatar`, `message.timestamp` and `navigation.channel` nodes. The author's user id comes from the avatar image's URL (two levels below the avatar node), the channel from the selected channel row or, before the channel list exists, from the message's row in the cache. Pills are created under ids from `0x7b000000`, inserted before the timestamp, replaced when the row renders again and removed with it.

## Discord cache

`Application Support/store/<account>/cache.sqlite` holds JSON in key-value tables whose keys are snowflakes zero-padded to 20 digits: `guilds` (guild), `members` (guild:user), `channels` (guild:channel), `channel_overwrites` (guild:channel), `messages` (channel:message) and `users` (user).

## Backup

Export settings writes `astral-backup.toml` (format 1) through the share sheet: astral's settings, each installed plugin's enabled state and settings, and the marketplace addons installed. Import settings reads one back from Files, applies it and reinstalls missing marketplace items from the catalog. `astral dev backup export|import` does the same over the development API.

## Reports

Reports use schema 2 with platform, install mode, client version, architecture, locale and running plugin IDs. Plugin error details redact token-shaped strings, authorization values, URL query strings and common private paths. Older reports are scrubbed when loaded. Reports do not intentionally include account tokens, message contents or private files. iOS records MetricKit crashes and hangs with stacks filtered to the Discord process; Android records process crash and ANR exit details and includes a system trace when Android provides one. The astral page lists the latest five; tapping one copies the report and opens a pre-filled issue in astral-app/astral.

The cross-platform public API currently supports native alerts, clipboard writes, haptics, editable multiline settings, a system file picker, app lifecycle events, metadata-only message-create events, incoming message filtering and outgoing message transforms. Phoenix does not yet have a verified extension point for slash commands, arbitrary Discord event payloads, plugin notifications, background work or font registration, so those APIs are not exposed. Plugin assets are limited to the package's own Lua modules and declared icons; general asset registration is not available.

## Settings UI

The astral category in Discord's settings has astral, Plugins, Design, Marketplace and Updates rows, cloned from Discord's own settings rows. Pages are pushed onto the settings navigator, up to four deep. The Plugins page draws Unbound-style cards: plug tile, name, author avatars, settings and overflow buttons, switch, description and version tag, with filter chips and an install button.

## Themes

A theme (TOML) maps ARGB colours to ARGB colours under `[colors]` (gradient stops included), can replace the stops of Discord's own background gradients, which Nitro app themes draw with, using `[background] gradient = ["#RRGGBB", ...]`, can draw a picture behind the messages of every chat with `[background] image = "https://..."` and `opacity` (0 to 1; Unbound themes' `background.url` and `opacity` import into these), and can scale corner radii (`[radius] scale`) and font sizes and line heights (`[font] scale`). The rewriter applies all of it in place in each batch before Discord's host decodes it, so Discord draws its own views with the theme; astral's own cards are built separately and keep their sizes.

"Import Unbound theme" on the Design page (or `astral dev theme import`) converts an Unbound theme's `raw` and `semanticColors` overrides into colour mappings. Raw names resolve through Discord's raw palette (`packages/addons/themes/palettes/discord-raw.toml`) and semantic tokens through Discord's semantic table (`packages/addons/themes/palettes/discord-semantic.toml`, from `astral palette semantic`), using each token's dark-theme raw colour and opacity, which is what Phoenix sends. Overrides apply wherever Phoenix draws with those values; Nitro app themes paint their own gradient backgrounds, which stay.

## Sync

astral's settings page offers a Sync folder under Backup. On iOS you pick any folder in Files, such as one in iCloud Drive; on Android any folder the system document picker offers. astral keeps `astral-sync.toml` there: the same TOML as an exported backup with a `[sync]` footer naming the device and the time it was written. Leaving Discord writes the file; returning to Discord applies it when another device wrote it more recently than anything applied here. There is no server; whatever syncs the folder carries the file.

## Third-party repositories

Anyone can publish addons from their own repository with their own Ed25519 key. A repository is a folder with `index.toml` (the same format as `packages/catalog/index.toml`, with `base` paths relative to it), `index.toml.sig`, and one folder per addon under `plugins/`, `icon-packs/`, `emoji-packs/` or `font-packs/`.

Authors outside this repository use `astral-dev`, which needs no checkout:

```sh
cargo install --locked --git https://github.com/astral-app/astral astral-tools --bin astral-dev
```

- `astral-dev create <id>` scaffolds a plugin with a test and a `.luarc.json` for LuaLS; `astral-dev sdk` reinstalls the editor library.
- `astral-dev test [<folder> ...]` runs each plugin's `tests/*.lua` against astral's own Pluto, with the same harness the repository's plugins use.
- `astral-dev lint [<folder> ...]` compiles every module and checks permissions and `res://` images.
- `astral-dev keygen <dir>` writes `repo-signing.pem` (keep it secret) and `repo-signing.pub`.
- `astral-dev sign --key <pem> <dir>` compiles and signs every addon in the folder, then `index.toml`.
- `astral-dev link --url <https URL of index.toml> --public <pub> --name <name>` prints an `astral://repo/add?...` link.
- `astral-dev push <folder>`, `eval`, `logs`, `status` and `network` reach a device with Developer mode on (`DEVICE=<ip>` or `DEVICE=android`).

Inside this repository the same commands are `cargo astral repo keygen|sign|link` and `cargo astral dev ...`.

Opening the link asks the user to trust the repository and shows its key fingerprint. Its addons then appear in the marketplace, are verified with that repository's key when installed, and run as signed. Settings → Marketplace → Repositories lists them; tapping one removes it.

`astral://install/url?url=<plugin folder URL>` installs a single plugin from an https or `file://` folder holding `manifest.toml` and `signature`, if astral's key or a trusted repository's key signed it.

## Async tasks

`astral.async(fn, ...)` runs `fn` as a task. Inside it, `astral.await(start, ...)` calls `start(..., done)` and pauses until `done` is called, returning its arguments, so any callback-last API reads top to bottom; `astral.sleep(ms)` pauses for a while (API 0.1.21).

```lua
astral.async(function()
	local response = astral.await(astral.discord.request, { path = "/users/@me" })
	if response.ok and astral.await(astral.ui.confirm, { title = "Continue?" }) then
		astral.sleep(500)
		astral.ui.toast("Done")
	end
end)
```

## Declarative sheets

`astral.ui.build` has element helpers and `astral.ui.mount(render, state, actions)` keeps a sheet in step with state: `render` returns the spec, item lists may nest lists and skip `false`, and an action handler's returned table is merged into the state before the sheet redraws (API 0.1.21).

```lua
local b = astral.ui.build
astral.ui.mount(function(state)
	return {
		title = "Counter",
		items = { b.heading(tostring(state.count)), state.count > 3 and b.text("That's a lot") },
		footer = { b.button("Add", "add") },
	}
end, { count = 0 }, {
	add = function(state)
		return { count = state.count + 1 }
	end,
})
```

`astral.signal(value)` holds a value outside any one sheet. A mounted view that calls `signal:get()` while drawing redraws whenever `signal:set(value)` or `signal:update(change)` changes it, and stops listening once the sheet closes; `signal:subscribe(watcher)` runs code on each change and returns a function that stops it (API 0.1.42).

```lua
local unread = astral.signal(0)
astral.events.on(astral.Event.Gateway, function()
	unread:update(|count| -> count + 1)
end, { "MESSAGE_CREATE" })
astral.ui.mount(|| -> { title = $"Unread {unread:get()}", items = {} })
```

## Device helpers

`astral.ui.haptic_pattern({ "light", 80, "heavy" })` plays haptics in a rhythm (`ui.haptics`), `astral.ui.keep_awake(on)` keeps the screen on (`background`), `astral.ui.share(text)` opens the system share sheet (`media.offer`), and `astral.ui.text_width(text, size, weight)` measures text in the system font in points (API 0.1.21).

`astral.ui.pick_date({ title, mode = "date"|"time"|"datetime", initial, minimum, maximum }, callback)` shows the system date picker and calls back with Unix milliseconds, or nil when cancelled (`ui.dialogs`, API 0.1.21).
