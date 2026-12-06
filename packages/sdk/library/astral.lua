---@meta astral

---@alias astral.Argb integer
---@alias astral.ColorLike astral.Color|astral.Argb|string
---@alias astral.Snowflake string
---@alias astral.SettingValue boolean|string|number

---@class astral.Role
---@field id astral.Snowflake
---@field name string
---@field position integer
---@field hoist boolean shown apart in the member list
---@field colors? { primary_color?: integer, secondary_color?: integer, tertiary_color?: integer }

---@class astral.Guild
---@field id astral.Snowflake
---@field name string
---@field owner_id astral.Snowflake
---@field icon string the icon hash, empty without one; API 0.1.44
---@field roles table<astral.Snowflake, astral.Role>
---@field emojis { id: astral.Snowflake, name: string, animated: boolean, available: boolean }[]
---@field stickers { id: astral.Snowflake, name: string, available: boolean }[] API 0.1.20

---@class astral.Member
---@field roles astral.Snowflake[]
---@field nick? string
---@field joined_at? string
---@field flags? integer
---@field avatar? string
---@field communication_disabled_until? string

---@class astral.User
---@field id astral.Snowflake
---@field username string
---@field global_name? string
---@field bot? boolean
---@field avatar? string
---@field avatar_decoration_data? { asset: string }
---@field primary_guild? { identity_guild_id: astral.Snowflake, identity_enabled: boolean, tag: string, badge: string }
---@field premium_type? integer

---@class astral.MessageReference
---@field channel_id astral.Snowflake
---@field message_id astral.Snowflake
---@field guild_id? astral.Snowflake

---@class astral.Message
---@field id astral.Snowflake
---@field channel_id astral.Snowflake
---@field type astral.MessageType
---@field author astral.User
---@field webhook_id? astral.Snowflake
---@field reference? astral.MessageReference
---@field content? string cached text; needs discord.messages.content
---@field flags integer Discord's message flags, such as 4 for suppressed embeds
---@field embeds integer how many embeds the message has
---@field reactions { emoji_id?: astral.Snowflake, emoji_name?: string, count: integer, burst_count: integer, me: boolean }[]

---@class astral.Node
---@field kind astral.NodeKind
---@field text string
---@field user_id? astral.Snowflake
---@field author_id? astral.Snowflake
---@field channel_id? astral.Snowflake
---@field guild_id? astral.Snowflake
---@field message_id? astral.Snowflake
---@field emoji? string
---@field burst? boolean
---@field count? integer
---@field within? string for `avatar` text runs, the accessibility id of the nearest named ancestor, such as `navigation.channel:<id>` for voice users; API 0.1.44
---@field in_list? boolean for `avatar` text runs, true inside a list, such as a reaction's user sheet; API 0.1.44
local Node = {}
---@return astral.Message?
function Node:message() end
---@return astral.Guild?
function Node:guild() end
---@return astral.Member?
function Node:member() end
---@return astral.User?
function Node:user() end
---@return integer?
function Node:permissions() end
---@return boolean
function Node:is_bot() end

---@enum astral.Target
local Target = {
	MessageAuthor = "message.author",
	ChannelName = "channel.name",
	MemberName = "member.name",
	ComposerPlaceholder = "composer.placeholder",
	ProfileName = "profile.name",
}

---@enum astral.NodeKind
local NodeKind = {
	Author = "author",
	Reply = "reply",
	Channel = "channel",
	Member = "member",
	Composer = "composer",
	Profile = "profile",
}

---@enum astral.Shape
local Shape = {
	Pill = "pill",
	Op = "op",
	Text = "text",
	Bars = "bars",
}

---@enum astral.Event
local Event = {
	AppForeground = "app.foreground",
	AppBackground = "app.background",
	AppMemoryWarning = "app.memory_warning",
	AppScreenshot = "app.screenshot",
	ScreenChange = "screen.change",
	NetworkOnline = "network.online",
	NetworkOffline = "network.offline",
	MessageCreate = "message.create",
	MessageFilter = "message.filter",
	Gateway = "gateway",
	GatewaySend = "gateway.send",
	NotificationReply = "notification.reply",
	StickerPick = "picker.sticker",
	EmojiPick = "picker.emoji",
	GifPick = "picker.gif",
	LinkOpen = "link.open",
	PictureInPictureStart = "picture_in_picture.start",
	PictureInPictureStop = "picture_in_picture.stop",
	AudioPlayback = "audio.playback",
}

---@enum astral.SheetItemType
local SheetItemType = {
	Heading = "heading",
	Text = "text",
	Code = "code",
	Message = "message",
	Image = "image",
	Video = "video",
	Attachment = "attachment",
	Row = "row",
	Column = "column",
	Buttons = "buttons",
	Input = "input",
	Divider = "divider",
	Spacer = "spacer",
	Icon = "icon",
	Web = "web",
}

---@enum astral.SheetAlign
local SheetAlign = {
	Start = "start",
	Center = "center",
	End = "end",
	Top = "top",
}

---@enum astral.SheetColor
local SheetColor = {
	Primary = "primary",
	Muted = "muted",
	Link = "link",
	Positive = "positive",
	Danger = "danger",
}

---@enum astral.Direction
local Direction = {
	Row = "row",
	Column = "column",
}

---@enum astral.ButtonStyle
local ButtonStyle = {
	Primary = "primary",
	Secondary = "secondary",
	Danger = "danger",
}

---@enum astral.ScrollAlign
local ScrollAlign = {
	Start = "start",
	End = "end",
	Visible = "visible",
}

---@enum astral.PatchNodeType
local PatchNodeType = {
	View = "view",
	Text = "text",
	Image = "image",
	Stack = "stack",
}

---@enum astral.InsertNodeType
local InsertNodeType = {
	View = "view",
	Text = "text",
	Image = "image",
	Player = "player",
	Lottie = "lottie",
	Hscroll = "hscroll",
	Slider = "slider",
	Native = "native",
}

---@enum astral.InsertPosition
local InsertPosition = {
	Start = "start",
	End = "end",
}

---@enum astral.Justify
local Justify = {
	Start = "start",
	Center = "center",
	End = "end",
}

---@enum astral.Align
local Align = {
	Start = "start",
	Center = "center",
	End = "end",
	Stretch = "stretch",
}

---@enum astral.ReplyPlacement
local ReplyPlacement = {
	Above = "above",
	Bubble = "bubble",
	Inside = "inside",
}

---@enum astral.NamePlacement
local NamePlacement = {
	Above = "above",
	Inside = "inside",
}

---@enum astral.TimePlacement
local TimePlacement = {
	Header = "header",
	Inline = "inline",
	Hidden = "hidden",
}

---@enum astral.BubbleGrouping
local BubbleGrouping = {
	Grouped = "grouped",
	Separate = "separate",
	Joined = "joined",
}

---@enum astral.TextKind
local TextKind = {
	Avatar = "avatar",
	Header = "header",
	Voter = "voter",
	Typing = "typing",
	Mention = "mention",
	Message = "message",
}

---@enum astral.ImageItemType
local ImageItemType = {
	Rect = "rect",
	Circle = "circle",
	Text = "text",
}

---@enum astral.FontWeight
local FontWeight = {
	Regular = "regular",
	Semibold = "semibold",
	Bold = "bold",
}

---@enum astral.TextAlign
local TextAlign = {
	Left = "left",
	Center = "center",
	Right = "right",
}

---@enum astral.OptionType
local OptionType = {
	String = "string",
	Integer = "integer",
	Number = "number",
	Boolean = "boolean",
	User = "user",
	Channel = "channel",
	Role = "role",
}

---@enum astral.MediaKind
local MediaKind = {
	Video = "video",
	Image = "image",
}

---@enum astral.PickedMediaType
local PickedMediaType = {
	Image = "image",
	Video = "video",
	Audio = "audio",
	Unknown = "unknown",
}

---@enum astral.Relationship
local Relationship = {
	Friend = "friend",
	Blocked = "blocked",
	Incoming = "incoming",
	Outgoing = "outgoing",
}

---@enum astral.TextStyle
local TextStyle = {
	Bold = 1,
	Italic = 2,
	Underline = 4,
}

---@enum astral.MessageType
local MessageType = {
	Default = 0,
	RecipientAdd = 1,
	RecipientRemove = 2,
	Call = 3,
	ChannelNameChange = 4,
	ChannelIconChange = 5,
	ChannelPinnedMessage = 6,
	UserJoin = 7,
	GuildBoost = 8,
	ThreadCreated = 18,
	Reply = 19,
	ChatInputCommand = 20,
	ThreadStarterMessage = 21,
	ContextMenuCommand = 23,
	AutoModerationAction = 24,
	PollResult = 46,
}

---@enum astral.Permission
local Permission = {
	KICK_MEMBERS = 2,
	BAN_MEMBERS = 4,
	ADMINISTRATOR = 8,
	MANAGE_CHANNELS = 16,
	MANAGE_GUILD = 32,
	MANAGE_MESSAGES = 8192,
	EMBED_LINKS = 16384,
	MUTE_MEMBERS = 4194304,
	DEAFEN_MEMBERS = 8388608,
	MOVE_MEMBERS = 16777216,
	MANAGE_ROLES = 268435456,
	MANAGE_WEBHOOKS = 536870912,
	MANAGE_THREADS = 17179869184,
	MODERATE_MEMBERS = 1099511627776,
}

---@class astral.Color
---@field value astral.Argb
---@field Black astral.Color
---@field White astral.Color
---@field Blurple astral.Color
---@overload fun(argb: astral.Argb): astral.Color
local Color = {}
---@param argb astral.Argb
---@return astral.Color
function Color.new(argb) end
---@param argb astral.Argb
---@return astral.Color
function Color.argb(argb) end
---@param red integer
---@param green integer
---@param blue integer
---@param alpha? integer
---@return astral.Color
function Color.rgb(red, green, blue, alpha) end
---@param text string
---@return astral.Color
function Color.hex(text) end
---@param value astral.ColorLike
---@return astral.Color
function Color.from(value) end
---@param backgrounds astral.ColorLike[]
---@return astral.Color
function Color.contrasting(backgrounds) end
---@param value any
---@return boolean
function Color.is(value) end
---@return integer red, integer green, integer blue, integer alpha
function Color:channels() end
---@return astral.Color
function Color:opaque() end
---@param alpha integer
---@return astral.Color
function Color:with_alpha(alpha) end
---@return boolean
function Color:is_transparent() end
---@return number
function Color:luminance() end

---@class astral.PillOptions
---@field color? astral.ColorLike
---@field colors? astral.ColorLike[]
---@field text_color? astral.ColorLike
---@field shape? astral.Shape
---@field icon? string
---@field tint? astral.ColorLike
---@field sheen? boolean
---@field joins_badge? boolean
---@field trailing? boolean

---@class astral.BuiltPill
---@field text string
---@field color astral.Argb
---@field text_color astral.Argb
---@field colors? astral.Argb[]
---@field shape astral.Shape
---@field icon? string
---@field tint? astral.Argb
---@field sheen? boolean
---@field joins_badge? boolean
---@field trailing? boolean

---@class astral.Pill
---@field text string
---@field shape astral.Shape
---@field stops astral.Color[]
---@field text_color? astral.Color
---@overload fun(text: string, options?: astral.PillOptions): astral.Pill
local Pill = {}
---@param text string
---@param options? astral.PillOptions
---@return astral.Pill
function Pill.new(text, options) end
---@param value any
---@return boolean
function Pill.is(value) end
---@param color astral.ColorLike
---@return astral.Pill
function Pill:color(color) end
---@param colors astral.ColorLike[]
---@return astral.Pill
function Pill:gradient(colors) end
---@param color astral.ColorLike
---@return astral.Pill
function Pill:text_colored(color) end
---@param shape astral.Shape
---@return astral.Pill
function Pill:shaped(shape) end
---Sweeps a light band across a gradient pill, like Discord's holographic role colors.
---@param enabled? boolean
---@return astral.Pill
function Pill:sheen(enabled) end
---Takes over Discord's own badge in the author row, such as a forum post's OP badge: the pill reads "OP · <text>" and Discord's badge hides.
---@param enabled? boolean
---@return astral.Pill
function Pill:joins_badge(enabled) end
---Places the pill after the message timestamp instead of before it.
---@param enabled? boolean
---@return astral.Pill
function Pill:trailing(enabled) end
---Makes the pill tappable; the decorator's `on_press(node, action)` receives `action`.
---@param action string
---@return astral.Pill
function Pill:on_press(action) end
---@return astral.BuiltPill
function Pill:build() end

---@class astral.Class
---@field new fun(...): any
---@field is fun(value: any): boolean
---@field super? astral.Class

---@class astral.NumberOptions
---@field min number
---@field max number
---@field step? number
---@field default? number
---@field subtitle? string
---@field section? string
---@field icon? string

---@class astral.SettingOptions
---@field subtitle? string
---@field section? string
---@field icon? string
---@field searchable? boolean choice settings only: open the options on a page with search, up to 256 options, API 0.1.36

---@class astral.ChoiceOption
---@field value string
---@field title string
---@field subtitle? string

---@class astral.Section
---@field title string
local Section = {}
---@param key string
---@param title string
---@param default boolean
---@param options? string|astral.SettingOptions
---@return boolean
function Section:switch(key, title, default, options) end
---@param key string
---@param title string
---@param callback fun()
---@param options? string|{ subtitle: string?, icon: string?, detail: string? }
function Section:button(key, title, callback, options) end
---@param key string
---@param title string
---@param options? { subtitle: string?, tone: "info"|"danger"? }
function Section:notice(key, title, options) end
---@param key string
---@param title string
---@param default? string
---@param options? string|astral.SettingOptions
---@return string
function Section:color(key, title, default, options) end
function Section:text(key, title, default, options) end
---@param key string
---@param title string
---@param options astral.NumberOptions
---@return number
function Section:number(key, title, options) end
---@param key string
---@param title string
---@param choices astral.ChoiceOption[]
---@param default string
---@param options? string|astral.SettingOptions
---@return string
function Section:choice(key, title, choices, default, options) end

---@alias astral.Decoration astral.Pill|astral.PillOptions|(astral.Pill|astral.PillOptions)[]|nil

---@class astral
---@field on_reload? fun(previous: table<string, any>) runs after a hot reload with the previous `astral.state`
---@field on_stop? fun() runs once when the plugin stops, before its hooks are removed
---@field id string
---@field api string
astral = {}
astral.Target = Target
astral.NodeKind = NodeKind
astral.Shape = Shape
astral.Event = Event
astral.SheetItemType = SheetItemType
astral.SheetAlign = SheetAlign
astral.SheetColor = SheetColor
astral.Direction = Direction
astral.ButtonStyle = ButtonStyle
astral.ScrollAlign = ScrollAlign
astral.PatchNodeType = PatchNodeType
astral.InsertNodeType = InsertNodeType
astral.InsertPosition = InsertPosition
astral.Justify = Justify
astral.Align = Align
astral.ReplyPlacement = ReplyPlacement
astral.NamePlacement = NamePlacement
astral.TimePlacement = TimePlacement
astral.BubbleGrouping = BubbleGrouping
astral.TextKind = TextKind
astral.ImageItemType = ImageItemType
astral.FontWeight = FontWeight
astral.TextAlign = TextAlign
astral.OptionType = OptionType
astral.MediaKind = MediaKind
astral.PickedMediaType = PickedMediaType
astral.Relationship = Relationship
astral.TextStyle = TextStyle
astral.MessageType = MessageType
astral.Permission = Permission
astral.Color = Color
astral.Pill = Pill

---@param ... any
function astral.log(...) end

---@generic T: table
---@param name string
---@param members T
---@return T
function astral.enum(name, members) end

---@param name string
---@param parent? astral.Class
---@return astral.Class|table
function astral.class(name, parent) end

---@param key string
---@param value astral.SettingValue
function astral.on_setting(key, value) end

---@type table<string, any>
astral.state = {}

---@class astral.Signal
---@field value any
local Signal = {}
---Reads the value; a mounted view that reads it while drawing redraws when it changes.
---@return any
function Signal:get() end
---Changes the value and tells its subscribers and the mounted views that read it; an unchanged non-table value does nothing.
---@param value any
function Signal:set(value) end
---Sets the value to `change(value)`.
---@param change fun(value: any): any
function Signal:update(change) end
---Calls `watcher(value)` on each change; returns a function that stops it.
---@param watcher fun(value: any)
---@return fun()
function Signal:subscribe(watcher) end
---A value that redraws every `astral.ui.mount` view that read it with `get` when `set` changes it. API 0.1.42.
---@param initial? any
---@return astral.Signal
function astral.signal(initial) end

astral.settings = {}
---@type table<string, astral.SettingValue>
astral.settings.values = {}
---@param key string
---@param title string
---@param default boolean
---@param options? astral.SettingOptions
---@return boolean
function astral.settings.switch(key, title, default, options) end
---@param key string
---@param title string
---@param choices astral.ChoiceOption[]
---@param default string
---@param options? astral.SettingOptions
---@return string
function astral.settings.choice(key, title, choices, default, options) end
---@param key string
---@param title string
---@param options astral.NumberOptions
---@return number
function astral.settings.number(key, title, options) end
function astral.settings.text(key, title, default, options) end
---@param key string
---@param title string
---@param default? string
---@param options? astral.SettingOptions
---@return string
function astral.settings.color(key, title, default, options) end
---Adds a tappable row to the plugin's settings page that calls `callback` when pressed.
---@param key string
---@param title string
---@param callback fun()
---@param options? { subtitle: string?, section: string?, icon: string?, detail: string? }
function astral.settings.button(key, title, callback, options) end
---Adds a read-only notice row to the plugin's settings page, API 0.1.44.
---@param key string
---@param title string
---@param options? { subtitle: string?, section: string?, tone: "info"|"danger"? }
function astral.settings.notice(key, title, options) end
---@param key string
---@return astral.SettingValue?
function astral.settings.get(key, fallback) end
---@param key string
---@param value astral.SettingValue
function astral.settings.set(key, value) end
---@param title string
---@return astral.Section
function astral.settings.section(title) end
---@param value string
---@param title string
---@param subtitle? string
---@return astral.ChoiceOption
function astral.settings.option(value, title, subtitle) end
---@param key string
---@param listener fun(value: astral.SettingValue, key: string)
function astral.settings.on_change(key, listener) end

astral.i18n = {}
---@type string
astral.i18n.locale = ""
---@param key string
---@param values? table<string, string|number>
---@return string
function astral.i18n.t(key, values) end

astral.audio = {}
---@param text string
---@param options? { language: string?, rate: number? }
---@return boolean
function astral.audio.speak(text, options) end
---@param file string
---@param options? { volume: number? }
---@return boolean
function astral.audio.play(file, options) end
function astral.audio.stop() end
---Plays an https audio URL in Discord's own voice message player, which also fills the lock-screen now-playing card. Needs `audio`; API 0.1.33.
---@param url string
---@param options? { id: string?, title: string? }
---@return boolean started
function astral.audio.stream(url, options) end

astral.time = {}
---Milliseconds since the Unix epoch.
---@return integer
function astral.time.now_ms() end
---@param delay_ms integer
---@param callback fun()
---@return integer timer
function astral.time.after(delay_ms, callback) end
---@param interval_ms integer
---@param callback fun()
---@return integer timer
function astral.time.every(interval_ms, callback) end
astral.base64 = {}
---Encodes bytes as standard base64.
---@param text string
---@return string
function astral.base64.encode(text) end
---Decodes standard or URL-safe base64, or returns nil for anything else.
---@param text string
---@return string?
function astral.base64.decode(text) end

astral.text = {}
---Splits text into user-perceived characters (grapheme clusters), so an emoji with skin tone or a flag stays whole. API 0.1.42.
---@param text string up to 1 MiB
---@return string[]
function astral.text.graphemes(text) end
---Counts user-perceived characters (grapheme clusters). API 0.1.42.
---@param text string up to 1 MiB
---@return integer
function astral.text.length(text) end
---Shortens text to at most `limit` user-perceived characters, ending in `suffix` (default "…") when cut. API 0.1.42.
---@param text string up to 1 MiB
---@param limit integer
---@param suffix? string
---@return string
function astral.text.truncate(text, limit, suffix) end

astral.protobuf = {}
---Sets the boolean at a path of field numbers to true in a protobuf message, in every repeated match.
---@param text string the encoded message
---@param path integer[] field numbers from the outer message to the boolean
---@param options? { create?: boolean } creates missing messages along the path
---@return string? updated
---@return boolean changed
---@return boolean found
function astral.protobuf.set_bool_path(text, path, options) end
astral.snowflake = {}
---Milliseconds since 1970 for Discord's epoch (2015-01-01).
astral.snowflake.EPOCH = 1420070400000
---When a Discord id was created, in Unix milliseconds, or nil for anything that isn't an id.
---@param id string
---@return integer?
function astral.snowflake.timestamp(id) end
---The smallest id created at a Unix time in milliseconds, for `before`/`after` queries.
---@param milliseconds integer
---@return string?
function astral.snowflake.from_time(milliseconds) end
---Whether a string is a Discord id.
---@param id any
---@return boolean
function astral.snowflake.is_valid(id) end
---Orders two ids by creation: -1, 0 or 1, or nil when either isn't an id.
---@param left string
---@param right string
---@return integer?
function astral.snowflake.compare(left, right) end
---Formats a time, or now, as "YYYY-MM-DD HH:MM UTC", or in the device's time zone without the suffix with `{ local_time = true }`.
---@param milliseconds? integer
---@param options? { local_time: boolean? }
---@return string
function astral.time.iso(milliseconds, options) end
---@param timer integer
function astral.time.cancel(timer) end

---Runs `fn` as a task that can pause on `astral.await` and `astral.sleep`; returns its coroutine. API 0.1.21.
---@param fn fun(...)
---@return thread
function astral.async(fn, ...) end
---Calls `start(..., done)` and pauses the task until `done` is called, then returns what `done` received. Works with any callback-last API, such as `astral.discord.request` or `astral.ui.confirm`. Only inside `astral.async`. API 0.1.21.
---@param start function
---@return any ...
function astral.await(start, ...) end
---Pauses the task for `milliseconds`. Only inside `astral.async`. API 0.1.21.
---@param milliseconds integer
function astral.sleep(milliseconds) end

astral.ui = {}
function astral.ui.alert(title, message) end
---@class astral.ConfirmSpec
---@field title string
---@field message? string
---@field image? string https URL shown above the title
---@field icon? string a Discord icon name such as "StarIcon", or a res:// URI, shown in a tile above the title
---@field subtitle? string a short line under the title
---@field details? { icon?: string, text: string }[] up to 6 rows in a card under the message
---@field confirm? string
---@field cancel? string
---@field destructive? boolean
---Asks a yes/no question in a native sheet and calls `callback(accepted)`.
---@param spec astral.ConfirmSpec
---@param callback fun(accepted: boolean)
---@return integer request
function astral.ui.confirm(spec, callback) end
---@class astral.DatePickerSpec
---@field title? string
---@field mode? "date"|"time"|"datetime" defaults to "date"
---@field initial? integer Unix milliseconds shown first, now by default
---@field minimum? integer Unix milliseconds
---@field maximum? integer Unix milliseconds
---Asks for a date or time with the system picker and calls `callback(milliseconds)`, or `callback(nil)` when cancelled. Needs `ui.dialogs` and API 0.1.21.
---@param spec astral.DatePickerSpec
---@param callback fun(milliseconds: integer?)
---@return integer request
function astral.ui.pick_date(spec, callback) end
---@class (partial) astral.SheetItemFields : astral.SheetItem
---@class astral.SheetItem
---@field type astral.SheetItemType
---@field text? string
---@field url? string https image for `image`
---@field decoration_url? string https image overlaid on `image`
---@field runs? { start: integer, length: integer, style: string, image?: string }[] styled byte ranges in `text`; `image` style uses an https image
---@field author? { name: string, color?: astral.ColorLike, avatar_url?: string, decoration_url?: string, guild_tag?: string, guild_badge_url?: string } author displayed by a `message`
---@field content? string message body for `message`
---@field attachments? astral.SheetItem[] media and files displayed below a `message`
---@field filename? string file name displayed by an `attachment`
---@field items? astral.SheetItem[] children of `row` and `column`
---@field grow? boolean takes the room left in a `row`, pushing later items to its end
---@field buttons? { label: string, action: string, style: astral.ButtonStyle?, disabled: boolean? }[] a `disabled` button is greyed out and ignores taps
---@field background? astral.SheetColor|astral.Argb|string fills the item as a rounded card
---@field border? astral.SheetColor|astral.Argb|string outlines the item as a rounded card
---@field border_width? number outline width, 1 by default
---@field radius? number card corner radius
---@field padding? number card inner padding
---@field direction? astral.Direction how `buttons` are laid out
---@field align? astral.SheetAlign where text sits, or `astral.SheetAlign.Top` to top-align a row's children
---@field color? astral.SheetColor|astral.Argb|string text or icon colour
---@field name? string Discord icon name for `icon`
---@field size? number font, icon, image or spacer size
---@field width? number fixed width for `image` or `video`
---@field fit? "cover" | "contain" image or video scaling mode
---@field bold? boolean
---@field round? boolean a circular `image`
---@field spacing? number gap between the children of `row` and `column`
---@field lines? integer at most this many lines of text
---@field action? string sent to the handler when the item is tapped or the input is submitted; an `input` without it has no send button
---@field long_action? string sent to the handler when the item is held
---@field change_action? string sent with the input's text on every edit
---@field key? string an `input` keeps its typed text and focus across `update` while its key stays the same
---@field height? number fixed height for `image` or `video`, or height of a scrolling `code` block (minimum with `fill`)
---@field fill? boolean a `code` block grows into the sheet's free space and scrolls inside it
---@class astral.Sheet
---@field title? string
---@field items astral.SheetItem[]
---@field header? astral.SheetItem[] pinned between the subtitle and the scrolling items
---@field footer? astral.SheetItem[] pinned under the scrolling items, above the keyboard
---@field expanded? boolean open at full height
---@field dismissable? boolean false stops swipe-down and outside taps from closing it; API 0.1.22
---@field grabber? boolean false hides the drag handle; API 0.1.22
---@field compact? boolean sizes the sheet to its content instead of a fixed height; API 0.1.23
---@class astral.SheetHandle
---@field id integer
---@field update fun(self: astral.SheetHandle, spec: astral.Sheet)
---@field close fun(self: astral.SheetHandle)
---Element helpers for sheets: `heading`, `text`, `code` (text, fields), `row` and `column` (children or fields, children), `image` (url, fields), `icon` (name, fields), `button` (label, action, fields), `buttons` (entries, fields), `input` (action, fields), `divider()` and `spacer(size)`. API 0.1.21.
astral.ui.build = {}
---@param text string
---@param fields? astral.SheetItemFields
---@return astral.SheetItem
function astral.ui.build.heading(text, fields) end
---@param text string
---@param fields? astral.SheetItemFields
---@return astral.SheetItem
function astral.ui.build.text(text, fields) end
---@param text string
---@param fields? astral.SheetItemFields
---@return astral.SheetItem
function astral.ui.build.code(text, fields) end
---@param fields astral.SheetItem|astral.SheetItem[]
---@param children? astral.SheetItem[]
---@return astral.SheetItem
function astral.ui.build.row(fields, children) end
---@param fields astral.SheetItem|astral.SheetItem[]
---@param children? astral.SheetItem[]
---@return astral.SheetItem
function astral.ui.build.column(fields, children) end
---@param url string
---@param fields? astral.SheetItemFields
---@return astral.SheetItem
function astral.ui.build.image(url, fields) end
---@param name string
---@param fields? astral.SheetItemFields
---@return astral.SheetItem
function astral.ui.build.icon(name, fields) end
---@param label string
---@param action string
---@param fields? { style: astral.ButtonStyle?, disabled: boolean? }
---@return astral.SheetItem
function astral.ui.build.button(label, action, fields) end
---@param entries { label: string, action: string, style: astral.ButtonStyle?, disabled: boolean? }[]
---@param fields? astral.SheetItemFields
---@return astral.SheetItem
function astral.ui.build.buttons(entries, fields) end
---@param action string
---@param fields? astral.SheetItemFields
---@return astral.SheetItem
function astral.ui.build.input(action, fields) end
---@return astral.SheetItem
function astral.ui.build.divider() end
---@param size number
---@return astral.SheetItem
function astral.ui.build.spacer(size) end
---A web frame: an https URL or an HTML string, drawn `height` points tall (240 by default). Needs `network` and API 0.1.22.
---@param source string
---@param fields? table
---@return astral.SheetItem
function astral.ui.build.web(source, fields) end
---@class astral.MountedView
---@field state table
---@field update fun(changes: table?)
---@field close fun()
---Opens a sheet drawn by `render(state, view)`, which returns a sheet spec whose item lists may nest lists and skip `false`. A tap or submit on action `name` or `name:argument` calls `actions[name](state, value, argument, view)`; a returned table is merged into `state` and the sheet redraws. API 0.1.21.
---@param render fun(state: table, view: astral.MountedView): astral.Sheet
---@param state? table
---@param actions? table<string, fun(state: table, value: string, argument: string?, view: astral.MountedView): table?>
---@return astral.MountedView
function astral.ui.mount(render, state, actions) end
---Opens a Discord-styled bottom sheet. `handler(action, value)` gets taps and submitted input, then `"closed"` once.
---@param spec astral.Sheet
---@param handler fun(action: string, value: string)
---@return astral.SheetHandle
function astral.ui.sheet(spec, handler) end
---Shows a toast with a title and body; shorthand for `astral.toasts.show`. Needs `ui.toasts`.
---@param title string
---@param content? string
---@return astral.Toast
function astral.ui.toast(title, content) end
---@class astral.ToastButton
---@field content string
---@field variant? "primary"|"secondary"|"tertiary"
---@field on_press? fun(toast: astral.Toast) the toast stays open; call `toast:close()` to dismiss it
---@class astral.ToastOptions
---@field title? string
---@field content? string
---@field icon? string a `res://` asset such as `res://ic_mana_circle_check`
---@field tinted_icon? boolean tints the icon with the theme's icon colour; defaults to true
---@field duration? integer milliseconds before it closes; 0 keeps it until dismissed; defaults to 5000
---@field progress? number|false fills a bar to this fraction and holds the toast open; `false` clears it so the duration runs
---@field buttons? astral.ToastButton[]
---@field on_close? fun(toast: astral.Toast) runs once when the toast closes
---@class astral.Toast
---@field id integer
---@field options astral.ToastOptions
---@field update fun(self: astral.Toast, changes: astral.ToastOptions)
---@field close fun(self: astral.Toast)
astral.toasts = {}
---Shows a toast at the top of the screen like Unbound's; up to three show at once. Needs `ui.toasts`.
---@param options astral.ToastOptions
---@return astral.Toast
function astral.toasts.show(options) end
---@param title string
---@param options? astral.ToastOptions
---@return astral.Toast
function astral.toasts.success(title, options) end
---@param title string
---@param options? astral.ToastOptions
---@return astral.Toast
function astral.toasts.info(title, options) end
---@param title string
---@param options? astral.ToastOptions
---@return astral.Toast
function astral.toasts.warning(title, options) end
---@param title string
---@param options? astral.ToastOptions
---@return astral.Toast
function astral.toasts.error(title, options) end
---Shows a short tooltip above the point the user last touched; needs `ui.toasts`.
---@param text string
function astral.ui.tooltip(text) end
function astral.ui.web_auth(url, callback_url, callback) end
function astral.ui.cancel_web_auth(request) end
function astral.ui.copy(value) end
---@return string?
function astral.ui.paste() end
---@param url string
---@return boolean
function astral.ui.open(url) end
---Opens a channel inside Discord, optionally at a message.
---@param channel_id string
---@param message_id? string
---@return boolean opened
function astral.ui.open_channel(channel_id, message_id) end
---@class astral.ScrollOptions
---@field animated? boolean defaults to true
---@field align? astral.ScrollAlign defaults to `astral.ScrollAlign.Visible`, the least scrolling that shows it
---Scrolls the open chat to a message that is loaded in it.
---@param message_id string
---@param options? astral.ScrollOptions
---@return boolean scrolled false when the message is not loaded
function astral.ui.scroll_to(message_id, options) end
---@class astral.TextSpan
---@field text? string
---@field color? astral.ColorLike
---@field weight? integer
---@field link? string
---@field font? string
---@field bg? integer background colour behind the span, as ARGB
---@field bg_radius? number
---@field scale? number
---@field bold? boolean
---@field strike? boolean
---@field underline? boolean
---Changes how message text is drawn. Return a new list of spans, or nothing to keep Discord's.
---@param transform fun(spans: astral.TextSpan[], context: { message_id: string, author_id?: string }): astral.TextSpan[]?
function astral.ui.text_transform(transform) end
---Rewrites the URL of every image Discord draws whose URL starts with `prefix`.
---@param prefix string
---@param rewrite fun(url: string): string?
function astral.ui.image_rewrite(prefix, rewrite) end
---Presses Discord's own control with this accessibility id, or the first starting with it when it ends in "*". With `after`, presses the control that many places later in screen order (API 0.1.34).
---@param identifier string
---@param options? { after?: integer }
---@return boolean pressed
function astral.ui.press(identifier, options) end
---The identifier of the last Discord node astral names that the user pressed, such as "message.sticker:<id>".
---@return string?
function astral.ui.last_press() end
---@class astral.ViewNode
---@field id integer
---@field type? string such as "view", "stack", "text" or "image"
---@field identifier? string the node's accessibilityId
---@field label? string the node's accessibility label
---@field text? string the start of a text node's text
---@field parent? integer
---@field children integer[] child ids in Discord's order
---A node of the view tree on screen, such as `node.node` from a patch target; nil once Discord removes it. Needs `ui.patch`; API 0.1.41.
---@param id integer
---@return astral.ViewNode?
function astral.ui.node(id) end
---The message the user last touched in a chat, such as the one whose media they opened, or nil. Needs `discord.messages` and API 0.1.18.
---@return { channel_id: astral.Snowflake, message_id: astral.Snowflake }?
function astral.ui.last_message() end
---The https image, video and Lottie URLs Discord shows inside the node with this accessibility id, nearest first. Needs `ui.insert` and API 0.1.18.
---@param identifier string
---@return string[]
function astral.ui.media_under(identifier) end
---The text in the chat input right now.
---@return string
function astral.ui.composer_text() end
function astral.ui.can_send_staged() end
---Whether the chat input is replying to a message. Needs `ui.composer`.
---@return boolean
function astral.ui.composer_replying() end
---Runs every decoration, patch, insert and text transform again on what is on screen.
function astral.ui.refresh() end
---Types text into the chat input at the cursor, or replaces all of it.
---@param text string
---@param options? { replace?: boolean }
---@return boolean inserted
function astral.ui.insert_text(text, options) end
---Focuses the chat input, or hides the keyboard when `focus` is false.
---@param focus? boolean defaults to true
---@return boolean
function astral.ui.focus_composer(focus) end
---@param title string
---@param body string
---@param options? { delay: number?, channel_id: string?, message_id: string?, reply: { title: string, placeholder: string?, send: string? }? } `reply` adds a text reply action; the answer arrives as a `notification.reply` event with `channel_id`, `message_id` and `text`
---@return boolean
function astral.ui.notify(title, body, options) end
---Moves the playing video into a picture-in-picture window; `size` sets its aspect ratio. Needs `ui.navigate`.
---@param size? { width: number, height: number }
---@return boolean entered
function astral.ui.picture_in_picture(size) end
function astral.ui.haptic(strength) end
---Reads text aloud through VoiceOver or TalkBack when one is on, without moving focus. Needs no permission; API 0.1.29.
---@param text string
---@return boolean announced
function astral.ui.announce(text) end
---Plays haptics in a rhythm: strings are strengths ("light", "medium", "heavy"…), numbers are pauses in milliseconds before the next one. Needs `ui.haptics` and API 0.1.21.
---@param steps (string|integer)[]
function astral.ui.haptic_pattern(steps) end
---Keeps the screen on while `on` is true, such as during a long read or a video. Needs `background` and API 0.1.21.
---@param on boolean
---@return boolean applied
function astral.ui.keep_awake(on) end
---Opens the system share sheet with `text`, such as a link. Needs `media.offer` and API 0.1.21.
---@param text string
---@return boolean opened
function astral.ui.share(text) end
---Downloads the https file at `url` as `name` and hands it to the system: the share sheet on iOS, Downloads on Android. Calls `callback(saved)`. Needs `media.offer`, plus `network`, or `net.discord` for Discord media; API 0.1.26.
---@param url string
---@param name string
---@param callback fun(saved: boolean)
---@return integer request
function astral.ui.share_file(url, name, callback) end
---The width in points of `text` in the system font at `size` (16 by default) and `weight` (100–900, 400 by default), or nil where the build cannot measure. API 0.1.21.
---@param text string
---@param size? number
---@param weight? integer
---@return number?
function astral.ui.text_width(text, size, weight) end
---@class astral.ComposerRun
---@field start integer 1-based byte offset into the composer text
---@field length integer bytes
---@field style "bold"|"italic"|"underline"|"strike"|"code"|"spoiler"|"marker"|"heading1"|"heading2"|"heading3"|"subtext"|"quote"|"image"
---@field image? string for `image`: a Discord CDN image drawn over the run, whose text stays as typed
---Styles the composer as the user types; `context` names the open channel and its server.
---@param formatter fun(text: string, context: { channel_id?: astral.Snowflake, guild_id?: astral.Snowflake }): astral.ComposerRun[]
function astral.ui.composer(formatter) end
---Closes the sheets and pages Discord shows over its main screen.
---@return boolean dismissed
function astral.ui.dismiss() end
---@param target astral.Target
---@param decorator fun(node: astral.Node): astral.Decoration
---@param on_press? fun(node: astral.Node, action: string)
function astral.ui.decorate(target, decorator, on_press) end
---@param target astral.Target
---@param relabeler fun(node: astral.Node): string?
function astral.ui.relabel(target, relabeler) end
---@class astral.TextRunStyle
---@field color? astral.Color|integer|string the run's text colour
---@field image? string an https image shown beside the run (typing names and mentions)
---@field round? boolean round the image; true by default
---@field hide_at? boolean drop the @ of a mention
---@field after? boolean put a mention's image after its text
---@field still? boolean stop the typing dots beside typing names from animating (API 0.1.34)
---Styles runs of Discord's text: message author names, member-list headers, poll voters, typing names, mentions and whole message text. `node.kind` says which; return a style, a colour, or nil.
---@param styler fun(node: astral.Node): astral.TextRunStyle|astral.Color|integer|string|nil
function astral.ui.style_text(styler) end
---@class astral.PatchSelector
---@field id? string accessibilityId prefix, such as "message.content:"
---@field label? string patches only: matches nodes without an accessibilityId whose accessibility label is exactly this text
---@field text_suffix? string patches only: matches text nodes without an accessibilityId or label whose text ends with this text, such as Discord's "N blocked messages" rows
---@field source? string patches only: matches image, player and Lottie nodes without an accessibilityId or label whose source URL starts with this text; API 0.1.19
---@field within? string patches only: matches only nodes under a node with this accessibilityId, such as "xp.grid"; API 0.1.20
---@field type? astral.PatchNodeType
---@field path? string steps from each matching node: inserts accept ">" (first child) and "^" (parent); patches accept "^" only, so "^^" patches the grandparent

---@class astral.PatchTarget
---@field id string
---@field key string the part of id after the prefix, such as a message ID
---@field type string
---@field message_id? string
---@field author_id? string
---@field channel_id? string the open channel
---@field parent_id? string the accessibility id of an image selector's parent
---@field node? integer the node's id; a new node means Discord drew it again
---@field checked? boolean whether a checkbox or switch is on, as Discord drew it
---@field label? string the node's accessibility label
---@field text? string the text a `text_suffix` selector matched; API 0.1.20

---@class astral.NodePatch
---@field background? astral.Color|integer|string
---@field radius? number
---@field opacity? number
---@field padding? number|number[]
---@field margin? number|number[]
---@field border_color? astral.Color|integer|string
---@field border_width? number
---@field text_color? astral.Color|integer|string
---@field hidden? boolean
---@field reverse? boolean lays the node's children out in reverse order, so a row's buttons swap sides; API 0.1.40
---@field text_scale? number 0.5 to 3, scales every text inside the node
---@field size_scale? number 0.25 to 3, multiplies the fixed width and height of the node and the single-child views wrapping it; API 0.1.19
---@field gradient? { angle?: number, colors: (astral.Color|integer|string)[] } a background gradient of up to 8 colours
---@field see_through? boolean children painted with this node's own background turn transparent, so a new background shows through
---@field label? { text?: string, color?: astral.Color|integer|string, tint?: astral.Color|integer|string } sets the text and colour of the texts inside the node and tints its images; the patcher runs again when Discord flips `checked`

---@param selector string|astral.PatchSelector
---@param patcher fun(node: astral.PatchTarget): astral.NodePatch?
function astral.ui.patch(selector, patcher) end
---@class astral.InsertNode
---@field type? astral.InsertNodeType
---@field uri? string what a player plays: an https or content URL
---@field muted? boolean a player plays without sound
---@field fill_height? boolean take the full height of the parent
---@field cover? boolean an image fills its box, cropping instead of fitting
---@field animated? boolean an image plays its animation (GIF, APNG, animated WebP)
---@field fixed? boolean never shrink to make room for siblings
---@field text? string
---@field icon? string a Discord icon name, res:// URI, https URL or a png in the plugin folder
---@field color? astral.Color|integer|string text colour or the tint of an image, or "text" for the colour of Discord's own text near the target (API 0.1.44)
---@field background? astral.Color|integer|string
---@field radius? number
---@field padding? number|number[]
---@field margin? number|number[]
---@field size? number font size
---@field width? number
---@field height? number
---@field row? boolean lay children out in a row
---@field justify? astral.Justify where children sit along the main axis
---@field align? astral.Align where children sit across it
---@field fill? boolean take the full width of the parent
---@field bold? boolean
---@field weight? integer font weight from 100 to 900; bold is 600
---@field action? string passed to on_press when the node is tapped
---@field label? string what VoiceOver and TalkBack read for the node; API 0.1.25
---@field value? number a slider's starting position, 0 to 1; API 0.1.22
---@field steps? integer a slider's number of stops, 100 by default; API 0.1.22
---@field kind? string a `native` node's Phoenix view type, such as "ring"; API 0.1.22
---@field props? table<string, any> a `native` node's Phoenix properties by name; API 0.1.22
---@field pulse? number fades the node in and out forever, one cycle every this many milliseconds (200 to 10000)
---@field pulse_delay? number milliseconds the pulse is offset by, to stagger several nodes
---@field position? astral.InsertPosition where the nodes go among the target's children
---@field children? astral.InsertNode[]
---@field runs? { text: string, color?: astral.Color|integer|string, bold?: boolean, italic?: boolean, underline?: boolean }[] styled runs of a text node; code-block inserts only
---@field font? "monospace" code-block inserts only
---@field line_height? number code-block inserts only
---@field max_lines? integer code-block inserts only
---@field grow? boolean take the room left in a row; code-block inserts only

---@param selector string|astral.PatchSelector
---@param build fun(node: astral.PatchTarget): astral.InsertNode|astral.InsertNode[]|nil
---@param on_press? fun(node: astral.PatchTarget, action: string, value?: number) `value` is a slider's new position
function astral.ui.insert(selector, build, on_press) end
---Adds a tab to user profiles after Discord's own. Tapping it shows the nodes `build` returns in place of the tab pages; `node.author_id` is the profile's user. Needs `ui.insert`; at most 2 per plugin; API 0.1.31.
---@param label string 1 to 32 characters
---@param build fun(node: astral.PatchTarget): astral.InsertNode|astral.InsertNode[]|nil
---@param on_press? fun(node: astral.PatchTarget, action: string, value?: number)
function astral.ui.profile_tab(label, build, on_press) end
---@class astral.MessageBackgroundStyle
---@field color astral.Color|integer|string
---@field radius? number
---@field bubble? boolean
---@field reply? astral.ReplyPlacement
---@field name? astral.NamePlacement where the author line sits on the first message of a group
---@field time? astral.TimePlacement where the time sits: in the author line, beside the text, or nowhere
---@field grouping? astral.BubbleGrouping how one author's consecutive bubbles meet: corners squared by the avatar, all round, or touching
---@field padding_x? number horizontal padding inside a bubble
---@field padding_y? number vertical padding inside a bubble
---@field blur? number backdrop blur radius behind the bubble, API 0.1.35
---@field corner_curve? "continuous" | "circular" corner shape, API 0.1.35
---@field media_corners? "unchanged" | "concentric" | "flush" | "reround" how bubble and media corners meet, API 0.1.35
---@field round_outer? boolean keep the corners away from the avatar round, API 0.1.35
---@field group_spacing? number gap between bubbles of one group, API 0.1.35
---@field group_gap? number gap after the last bubble of a group, API 0.1.35
---@field roomy? boolean extra vertical room around each bubble, API 0.1.35
---@field border_color? astral.Color|integer|string outline colour, API 0.1.35
---@field border_width? number outline width, API 0.1.35
---@param decorator fun(node: astral.Node): astral.MessageBackgroundStyle?
function astral.ui.message_background(decorator) end
---@class astral.CodeBlock : astral.PatchTarget
---@field index integer which code block of the message, from 0
---@field code string
---@class astral.MessageActionOptions
---@field icon? string
---@field danger? boolean draws the row in Discord's red destructive style, like Delete
---@field when? fun(node: astral.Node): boolean|string shows the action only for messages it returns true for; a string shows it under that label
---@field keep_menu? boolean presents a plugin sheet over the menu and returns to it when the sheet closes
---@field place? "top" | "before_delete" where the row goes: the top of the menu, or just above Delete Message when the menu has one, API 0.1.44
---@param label string
---@param callback fun(node: astral.Node)
---@param options? astral.MessageActionOptions
function astral.ui.message_action(label, callback, options) end
---@class astral.Menu : astral.Node
---@field title string the menu's title, such as a server or folder name
---@field guild_id? astral.Snowflake the server the menu is for: the long-pressed server, or the channel's server
---@field channel_id? astral.Snowflake set when the menu is a long-pressed channel's sheet
---@class astral.MenuActionOptions
---@field icon? string
---@field danger? boolean
---@field when? fun(menu: astral.Menu): boolean|string shows the action only in menus it returns true for; a string shows it under that label
---Adds a row to Discord's popover menus: a long-pressed server's popover, or a long-pressed channel's sheet, after Copy Channel ID. Needs `ui.message_actions`.
---@param label string
---@param callback fun(menu: astral.Menu)
---@param options? astral.MenuActionOptions
function astral.ui.menu_action(label, callback, options) end
---Discord's current app background gradient, or the active theme's, as ARGB colours.
---@return { angle: number, colors: integer[] }?
function astral.ui.app_background() end
---The window's size, its safe-area insets and the regions the system draws over it, such as a camera cutout or a foldable's status area, in points. API 0.1.43.
---@return { width: number, height: number, insets: { top: number, left: number, bottom: number, right: number }, regions: { x: number, y: number, width: number, height: number }[] }?
function astral.ui.screen() end

astral.files = {}
function astral.files.pick(extensions, callback) end
function astral.files.cancel(request) end
---Opens the system picker for an audio file (MP3, M4A/AAC, ALAC, WAV, AIFF, CAF, FLAC, Ogg Vorbis or Opus, WebM/MKV audio, up to 64 MB) and converts it to a Discord voice message: mono 48 kHz Ogg Opus no larger than 1 MiB, its length in seconds, and Discord's waveform (up to 256 bars, base64). Conversion runs off the main thread; `astral.files.cancel` stops waiting. Needs `files.read`.
---@param callback fun(voice: { name: string, data: string, duration: number, waveform: string }?, reason: string?)
---@return integer request
function astral.files.pick_voice(callback) end
---Saves bytes to a file of this plugin's own, up to 16 MiB across all its files and 256 files; the plugin's page shows how much it uses. Needs `storage`; API 0.1.42.
---@param name string 1 to 128 letters, digits, `.`, `_` or `-`, not starting with `.`
---@param data string
---@return boolean saved
function astral.files.write(name, data) end
---Reads a file this plugin saved, or nil. Needs `storage`; API 0.1.42.
---@param name string
---@return string?
function astral.files.read(name) end
---Deletes a file this plugin saved. Needs `storage`; API 0.1.42.
---@param name string
---@return boolean removed
function astral.files.remove(name) end
---This plugin's files with their sizes in bytes. Needs `storage`; API 0.1.42.
---@return { name: string, size: integer }[]
function astral.files.list() end
---Bytes this plugin's files use and the quota. Needs `storage`; API 0.1.42.
---@return { used: integer, quota: integer }
function astral.files.usage() end

astral.events = {}
---@class astral.GatewayEvent
---@field type string the dispatch type, such as "MESSAGE_CREATE"
---@field seq? integer
---@field data any the event's payload
---@class astral.GatewayFrame
---@field op integer the gateway opcode; identify's presence arrives as op 3
---@field data any the frame's payload
---Subscribes to an event. `astral.Event.Gateway` sees every Discord gateway dispatch, or only the types listed in `types`;
---return `false` to drop the event or a table to replace its data.
---`astral.Event.GatewaySend` (needs `gateway.send`, API 0.1.37) gets each frame Discord sends as an `astral.GatewayFrame`, or only the opcodes in `types` ("3");
---identify reaches it only as its presence (op 3), never with the token. Return `false` to drop the frame or a table to replace its data.
---`astral.Event.AudioPlayback` (needs `audio`, API 0.1.33) gets `{ state = "start"|"pause"|"stop"|"finish", id, url, title }` for Discord's voice message player.
---`astral.Event.ScreenChange` (needs `events.lifecycle`, API 0.1.43) fires when the device folds or unfolds, and on Android when the window resizes. It can fire more than once for one change.
---@param event astral.Event
---@param callback fun(event: any): any
---@param types? string[] gateway event types to receive
---@return integer subscription
function astral.events.on(event, callback, types) end

astral.gateway = {}
---Delivers an event to Discord as if the gateway sent it. Only this device sees it.
---@param type string such as "MESSAGE_CREATE"
---@param data table
---@return boolean delivered
function astral.gateway.dispatch(type, data) end
---Sends Discord's last presence (op 3) again, so `astral.Event.GatewaySend` subscribers can change it. Needs `gateway.send`, API 0.1.37.
---@return boolean sent false before Discord has sent a presence
function astral.gateway.resend_presence() end

astral.image = {}
---@class astral.ImageItem
---@field type astral.ImageItemType
---@field x number
---@field y number
---@field w? number rect width
---@field h? number rect height
---@field r? number circle radius
---@field radius? number rect corner radius
---@field color? integer ARGB
---@field border? integer ARGB
---@field border_width? number
---@field text? string
---@field size? number
---@field weight? astral.FontWeight
---@field mono? boolean
---@field width? number text width; longer text is cut with an ellipsis
---@field align? astral.TextAlign
---@class astral.ImageSpec
---@field width number points, up to 2048
---@field height number points, up to 4096
---@field scale? number 1 to 3, defaults to 2
---@field background? integer ARGB
---@field items astral.ImageItem[]
---Draws shapes and text into a PNG on this device.
---@param spec astral.ImageSpec
---@return string? png
function astral.image.render(spec) end
---Width in points `text` takes in astral's image font, for laying out `astral.image.render` specs. API 0.1.32.
---@param text string
---@param size number 1 to 200
---@param weight? "regular"|"semibold"|"bold"
---@param mono? boolean
---@return number
function astral.image.measure(text, size, weight, mono) end
---@class astral.ConvertedImage
---@field data string PNG bytes
---@field width integer
---@field height integer
---Downloads an https image and converts SVG, TIFF, BMP or ICO to PNG off the Lua thread; needs `network`, or `net.discord` for Discord media (API 0.1.39).
---@param url string
---@param callback fun(png: astral.ConvertedImage?)
---@return integer request
function astral.image.convert(url, callback) end

astral.background = {}
astral.web = {}
---Runs `script` at document start in web pages Discord opens on these hosts or their subdomains.
---@param options { hosts: string[], script: string }
function astral.web.inject(options) end
---Keeps Discord connected while it is in the background. Returns false where that isn't available.
---@param on boolean
---@return boolean
function astral.background.keep_alive(on) end
---Whether this install registered for Discord's push notifications; Android installs always report true. Needs `background`.
---@return boolean
function astral.background.push_registered() end

astral.client = {}
---Discord's alternate icons that astral installed and the one in use (`current` is empty for Discord's own). Internal plugins only (`internal`).
---@return { supported: boolean, current: string, icons: string[] }
function astral.client.app_icons() end
---Switches the home screen icon; an empty name restores Discord's. Internal plugins only (`internal`).
---@param name string
---@return boolean
function astral.client.set_app_icon(name) end
---Shows or hides astral's logo in the screen cutout. Internal plugins only (`internal`).
---@param visible boolean
---@return boolean
function astral.client.set_cutout(visible) end
---Whether Discord API requests are being recorded. Internal plugins only (`internal`).
---@return boolean
function astral.client.network_recording() end
---Starts or stops recording Discord API requests, credentials masked. Internal plugins only (`internal`).
---@param on boolean
function astral.client.set_network_recording(on) end
---The recorded requests, oldest first: `id`, `method`, `url`, `status`, `duration_ms`, `outcome`, `request_headers`, `request`, `response_headers`, `response`. Internal plugins only (`internal`).
---@return table[]
function astral.client.network_requests() end
---Drops every recorded request. Internal plugins only (`internal`).
function astral.client.clear_network() end

astral.phoenix = {}
---Sends `Module.method` to Phoenix's host bridge with JSON-like arguments and an optional body; returns false and a reason when it can't. Internal plugins only (`internal`), API 0.1.44.
---@param module string
---@param method string
---@param arguments? table|string|number|boolean
---@param body? string
---@return boolean sent
---@return string? reason
function astral.phoenix.call(module, method, arguments, body) end
---Returns every resolved Phoenix host name containing `filter` with its number. Internal plugins only (`internal`), API 0.1.44.
---@param filter? string
---@return table<string, integer>
function astral.phoenix.methods(filter) end

astral.diagnostics = {}
---Returns astral's sanitized environment: versions, platform, install mode, device, report count and every plugin's state.
---@return table
function astral.diagnostics.environment() end
---A zip of astral's sanitized logs, crash records and state files. Internal plugins only (`internal`); API 0.1.32.
---@return string? zip
function astral.diagnostics.archive() end
---Packs debug-card JSON into the compressed alt-text format astral's support tools read. Internal plugins only (`internal`); API 0.1.32.
---@param json string
---@return string
function astral.diagnostics.pack(json) end

astral.commands = {}
---@class astral.CommandOption
---@field name string
---@field description? string
---@field type? astral.OptionType
---@field required? boolean
---@class astral.Command
---@field name string lower-case, up to 32 characters
---@field description string
---@field options? astral.CommandOption[]
---@field execute fun(args: table<string, any>, context: { channel_id: string, guild_id?: string }): string|table|nil
---Adds a slash command to Discord's own command picker. Return text or a message to reply only to you,
---or `{ send = { content, file = { name, data, content_type, description } } }`, or `files` with up to 10 of them, to have Discord send it to the channel; give binary files as `data_base64` (API 0.1.32). Return nil to answer later with `astral.messages.send_local`.
---@param command astral.Command
function astral.commands.register(command) end
---Removes a slash command this plugin registered. Needs `commands`.
---@param name string
function astral.commands.unregister(name) end
---Runs a slash command another running plugin registered and returns what its `execute` returned, or nil. Defaults to the open channel. Needs `commands`; API 0.1.42.
---@param name string
---@param args? table<string, any> option values by name
---@param context? { channel_id?: string, guild_id?: string }
---@return string|table|nil
function astral.commands.execute(name, args, context) end
---Every slash command running plugins registered: `{ name, description, options, plugin }`. Needs `commands`; API 0.1.42.
---@return { name: string, description: string, options: table[], plugin: string }[]
function astral.commands.list() end

astral.secrets = {}
---Reads a value this plugin stored with `astral.secrets.set`, or nil. Needs `secrets`; API 0.1.29.
---@param key string 1 to 64 letters, digits, `_`, `-` or `.`
---@return string?
function astral.secrets.get(key) end
---Stores up to 8 KiB in the Keychain (iOS) or an Android Keystore-sealed store, kept apart from plugin storage, backups and the debug card. Values of 4 bytes or more read or stored this session show as `[secret]` in logs and reports. Needs `secrets`; API 0.1.29.
---@param key string
---@param value string
---@return boolean stored
function astral.secrets.set(key, value) end
---Removes a stored value. Needs `secrets`; API 0.1.29.
---@param key string
---@return boolean removed
function astral.secrets.delete(key) end

---@class astral.images
astral.images = {}
---Downloads images into astral's on-disk cache in the background, so plugin sheets show them without waiting on the network. Takes one https URL or up to 64; needs `network`, or `net.discord` for Discord media; API 0.1.30.
---@param urls string|string[]
function astral.images.prefetch(urls) end
---Prefetches images and keeps them through cache eviction until `unpin`, or until the plugin is uninstalled. At most 512 per plugin; same permissions as `prefetch`; API 0.1.30.
---@param urls string|string[]
function astral.images.pin(urls) end
---Releases images pinned with `astral.images.pin`; they stay cached until evicted. API 0.1.30.
---@param urls string|string[]
function astral.images.unpin(urls) end
---Whether an image is in astral's on-disk cache. API 0.1.30.
---@param url string
---@return boolean
function astral.images.cached(url) end
astral.json = {}
---@param text string
---@return any value nil when the text is not JSON
function astral.json.decode(text) end
---Encodes a value as JSON with sorted keys; `indent` spaces pretty-print it.
---@param value any
---@param options? { indent: integer? }
---@return string
function astral.json.encode(value, options) end
---Marks a table as a JSON array, so it encodes as [] even when empty.
---@param table? table
---@return table
function astral.json.array(table) end

astral.toml = {}
---@param text string
---@return table? value nil when the text is not TOML
function astral.toml.decode(text) end
---Encodes a table as pretty TOML; nil values and mixed arrays cannot be encoded.
---@param value table
---@return string
function astral.toml.encode(value) end
function astral.events.off(subscription) end

astral.media = {}
---@class astral.MediaSave
---@field url string the media Discord downloaded for the save
---@field kind astral.MediaKind
---@field channel_id? astral.Snowflake the cached message that holds the media
---@field message_id? astral.Snowflake
---@class astral.MediaSaveOptions
---@field album? string files the saved item into this Photos album on iOS, or Pictures/<album> on Android (API 0.1.38)
---Runs when Discord saves media to Photos. Call `reply(url)` with an https URL to save that file instead, or `reply(nil)` to keep Discord's; `reply(url, {album = name})` also files the saved item into an album. Needs `media.save`.
---@param callback fun(save: astral.MediaSave, reply: fun(url: string?, options: astral.MediaSaveOptions?))
function astral.media.on_save(callback) end
---@class astral.PickedMedia
---@field size? integer bytes, when the photo library knows them
---@field duration number seconds, 0 for photos
---@field type astral.PickedMediaType
---@field url? string for a video, an https URL that plays it, or nil until astral has found its file (it refreshes the screen once found)
---Describes a media picker item from its picked:// image URI.
---@param uri string
---@return astral.PickedMedia?
function astral.media.picked(uri) end
---Plays the voice messages and other downloaded audio clips Discord plays at `rate`, including one already playing; Discord's own sounds keep their speed. Needs `audio` and API 0.1.18.
---@param rate number from 0.5 to 3
---@return boolean applied false where the build cannot change audio speed
function astral.media.set_audio_rate(rate) end
---Opens the system editor to crop and mark up the https image at `url`, saves the result to the photo library and calls `callback(saved)`. Needs `media.save` and API 0.1.22.
---@param url string
---@param callback fun(saved: boolean)
---@return integer request
function astral.media.edit(url, callback) end
---Answers Discord's next photo picker, opened within 20 seconds, with this image instead of showing the picker.
---@param bytes string the image file's bytes, up to 1 MiB
---@param name string a png, gif, webp or jpg file name
---@return boolean offered
function astral.media.offer_pick(bytes, name) end

astral.messages = {}
function astral.messages.transform(callback) end
---@param channel astral.Snowflake
---@param message astral.Snowflake
---@param text string?
---@param options? { note?: string }
function astral.messages.set_text(channel, message, text, options) end
---@param message astral.Snowflake
---@return string?
function astral.messages.get_text(message) end
---Shows a message only you see in a channel, from astral, with Discord's "Only you can see this" footer.
---@param channel_id string
---@param message string|table text, or message fields such as content and embeds
---@return string? message_id
function astral.messages.send_local(channel_id, message) end
---Changes a message on this device only, such as one from `send_local`: Discord shows the new fields until it reloads the message. Needs `messages.local`; API 0.1.42.
---@param channel_id string
---@param message_id string
---@param message string|table text, or message fields such as content and embeds
---@return boolean dispatched
function astral.messages.edit_local(channel_id, message_id, message) end
---Removes a message from this device's view only; Discord shows it again when it reloads the channel. Needs `messages.local`; API 0.1.42.
---@param channel_id string
---@param message_id string
---@return boolean dispatched
function astral.messages.delete_local(channel_id, message_id) end

astral.discord = {}
---@param id astral.Snowflake
---@return astral.Guild?
function astral.discord.guild(id) end
---@param guild astral.Snowflake
---@param user astral.Snowflake
---@return astral.Member?
function astral.discord.member(guild, user) end
---@param channel astral.Snowflake
---@return astral.Snowflake?
function astral.discord.channel_guild(channel) end
---@param guild astral.Snowflake
---@param user astral.Snowflake
---@param channel? astral.Snowflake
---@return integer?
function astral.discord.permissions(guild, user, channel) end
---@class astral.DiscordApiRequest
---@field path string an API path such as "/channels/1/messages/2"; the version prefix is added
---@field method? "GET"|"POST"|"PATCH"|"PUT"|"DELETE" defaults to GET
---@field body? string|table a table is sent as JSON
---Calls Discord's API as the signed-in account, with Discord's own headers. Needs `discord.api`.
---@param options astral.DiscordApiRequest
---@param callback fun(response: { ok: boolean, status: integer, body: string, error?: string })
---@return integer request
function astral.discord.request(options, callback) end
---Authorizes an OAuth2 app as the signed-in account without a browser, as Discord's own authorize screen does, and passes the code the app's server exchanges for a token. Needs `discord.api`; API 0.1.42.
---@param client_id string the app's id
---@param scopes string[] such as { "identify" }
---@param callback fun(code: string?, location: string?, error: string?)
---@param options? { redirect_uri?: string, state?: string, prompt?: string }
---@return integer request
function astral.discord.authorize(client_id, scopes, callback, options) end

---Makes one of Discord's own user settings read as `value` on this device, by rewriting the settings protobuf at `path` (field numbers, wrapper field included). Overrides from every plugin apply together and end when the plugin stops. Needs `discord.settings`.
---@param path integer[] such as `{ 6, 11, 1 }` for text and images → GIF autoplay
---@param value boolean|integer
---@return boolean changed
function astral.discord.override_setting(path, value) end

---Removes this plugin's override at `path`, so Discord's own value shows again. Needs `discord.settings`.
---@param path integer[]
---@return boolean changed
function astral.discord.clear_setting(path) end
---The signed-in account's user ID.
---@return astral.Snowflake?
function astral.discord.me() end
---Every server in Discord's cache, as `{ id, name }`.
---@return { id: astral.Snowflake, name: string }[]
function astral.discord.guilds() end
---A custom emoji's name and whether it is animated, from your servers or cached messages and reactions; `guild_id` and `available` are set for server emojis (API 0.1.20).
---@param id astral.Snowflake
---@return { id: astral.Snowflake, name: string, animated: boolean, guild_id?: astral.Snowflake, available?: boolean }?
function astral.discord.emoji(id) end
---A server sticker from your servers, with the server it belongs to. Needs `discord.guilds` and API 0.1.20.
---@param id astral.Snowflake
---@return { id: astral.Snowflake, name: string, guild_id: astral.Snowflake, available: boolean }?
function astral.discord.sticker(id) end
function astral.discord.emoji_named(name, guild_id) end
---@param channel astral.Snowflake
---@param message astral.Snowflake
---@return astral.Message?
function astral.discord.message(channel, message) end
---The full stored record of a message, without the author's private fields. Needs `discord.messages.content`.
---@param channel_id string
---@param message_id string
---@return discord.Message?
function astral.discord.raw_message(channel_id, message_id) end
---A record from Discord's on-device store, read-only, or nil. `key` joins ids with `:`. API 0.1.22.
---@param table "guilds"|"channels"|"channel_topics"|"channel_overwrites"|"channel_stubs"|"guild_emojis"|"guild_stickers"|"members"|"users"|"relationships"|"messages"|"message_channels"
---@param key string
---@return table?
function astral.discord.stored(table, key) end
---Up to `limit` records (50 by default, at most 200) whose key starts with the whole ids in `prefix`, in key order. API 0.1.22.
---@param table "guilds"|"channels"|"channel_topics"|"channel_overwrites"|"channel_stubs"|"guild_emojis"|"guild_stickers"|"members"|"users"|"relationships"|"messages"|"message_channels"
---@param prefix? string
---@param limit? integer
---@return { key: string, value: table }[]
function astral.discord.stored_scan(table, prefix, limit) end
---@param id astral.Snowflake
---@return astral.User?
function astral.discord.user(id) end
---@param id astral.Snowflake
---@return string?
function astral.discord.nickname(id) end
---@param id astral.Snowflake
---@return astral.Relationship?
function astral.discord.relationship(id) end
---@param id astral.Snowflake
---@return boolean ignored whether you ignore this user (blocked users count as blocked, not ignored)
function astral.discord.ignored(id) end
---@param channel astral.Snowflake
---@return boolean muted whether the channel, or the server it belongs to, is muted right now
function astral.discord.muted(channel) end

astral.storage = {}
---@alias astral.StorageValue string|number|boolean|table
---@param key string
---@param fallback? astral.StorageValue
---@return astral.StorageValue?
function astral.storage.get(key, fallback) end
---@param key string
---@param value astral.StorageValue?
function astral.storage.set(key, value) end
---@param key string
function astral.storage.remove(key) end
---@return string[]
function astral.storage.keys() end

astral.net = {}
---Calls an https URL. `options.body` is text up to 256 KiB; `options.body_base64` sends up to 1 MiB of binary data instead (API 0.1.27). Needs `network`.
function astral.net.request(options, callback) end
---@class astral.DiscordRequest
---@field id string pass to release or respond after returning astral.net.HOLD
---@field method string
---@field url string
---@field path string
---@field headers table<string, string> lower-case names; the token and cookies are never included
---@field body string
---@class astral.DiscordResponse
---@field status integer
---@field headers table<string, string>
---@field body string
---@class astral.Intercept
---@field path string a Lua pattern matched against the request path
---@field method? string
---@field request? fun(request: astral.DiscordRequest): table|string|nil nil sends it on; a table changes method, url, headers or body; a table with status answers locally; astral.net.HOLD waits
---@field response? fun(request: astral.DiscordRequest, response: astral.DiscordResponse): table|nil a table changes status, headers or body; body_base64 gives a binary body (API 0.1.39)
---Watches and changes Discord's own requests to its API.
---@param intercept astral.Intercept
function astral.net.intercept(intercept) end
---Sends a held request on, optionally changed.
---@param id string
---@param changes? table
function astral.net.release(id, changes) end
---Answers a held request locally instead of sending it.
---@param id string
---@param response table status, headers and body, or body_base64 for a binary body (API 0.1.39)
function astral.net.respond(id, response) end
---@type string
astral.net.HOLD = "hold"
function astral.net.cancel(request) end

---@param name string
---@return any
function require(name) end

astral.permissions = {}
---@param ... astral.Permission
---@return integer
function astral.permissions.combine(...) end
---@param granted integer?
---@param ... astral.Permission
---@return boolean
function astral.permissions.any(granted, ...) end
---@param granted integer?
---@param ... astral.Permission
---@return boolean
function astral.permissions.all(granted, ...) end

astral.list = {}
---@generic T, R
---@param items T[]
---@param transform fun(item: T, index: integer): R
---@return R[]
function astral.list.map(items, transform) end
---@generic T
---@param items T[]
---@param keep fun(item: T, index: integer): boolean
---@return T[]
function astral.list.filter(items, keep) end
---@generic T
---@param items T[]
---@param matches fun(item: T, index: integer): boolean
---@return T?, integer?
function astral.list.find(items, matches) end
---@generic T
---@param items T[]
---@param wanted T
---@return boolean
function astral.list.contains(items, wanted) end
---@generic T
---@param items T[]
---@param item T
---@return T[]
function astral.list.push_unique(items, item) end

astral.code = {}
---@class astral.HighlightResult
---@field found boolean whether the language has a grammar
---@field language string
---@field foreground integer
---@field background integer
---@field light boolean
---@field lines {[1]: string, [2]: integer, [3]: integer}[][]
---@param code string
---@param language? string fence language or file extension
---@param theme? string VS Code theme JSON
---@return astral.HighlightResult
function astral.code.highlight(code, language, theme) end
