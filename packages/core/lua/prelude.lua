local astral = astral
local native = {
	switch = astral.settings.switch,
	button = astral.settings.button,
	set = astral.settings.set,
	choice = astral.settings.choice,
	number = astral.settings.number,
	text = astral.settings.text,
	decorate = astral.ui.decorate,
	relabel = astral.ui.relabel,
	composer = astral.ui.composer,
	message_background = astral.ui.message_background,
	patch = astral.ui.patch,
	insert = astral.ui.insert,
	toast = astral.ui.toast,
	web_auth = astral.ui.web_auth,
	sheet = astral.ui.sheet,
	sheet_update = astral.ui.sheet_update,
	sheet_close = astral.ui.sheet_close,
	cancel_web_auth = astral.ui.cancel_web_auth,
	style_text = astral.ui.style_text,
	message_action = astral.ui.message_action,
	menu_action = astral.ui.menu_action,
	permission = astral.discord.permission,
	enums = astral.enums,
	picked = astral.media and astral.media.picked,
	picked_url = astral.media and astral.media.picked_url,
}
astral.enums = nil

if astral.media then
	astral.media.picked_url = nil
	function astral.media.picked(uri)
		local media = native.picked(uri)
		if media and media.type == astral.PickedMediaType.Video then
			media.url = native.picked_url(uri)
		end
		return media
	end
end

function astral.enum(name, members)
	local frozen = {}
	for key, value in members do
		frozen[key] = value
	end
	return setmetatable({}, {
		__name = name,
		__index = function(_, key)
			local value = frozen[key]
			if value == nil then
				error($"{name} has no member '{tostring(key)}'", 2)
			end
			return value
		end,
		__newindex = function()
			error($"{name} is read-only", 2)
		end,
		__pairs = function()
			return next, frozen, nil
		end,
		__tostring = || -> $"enum {name}",
	})
end

function astral.class(name, parent)
	local class = {}
	class.__index = class
	class.__name = name
	class.super = parent
	class.__tostring = function(instance)
		if instance.describe then
			return $"{name}({instance:describe()})"
		end
		return name
	end

	function class.new(...)
		local instance = setmetatable({}, class)
		if instance.init then
			instance:init(...)
		end
		return instance
	end

	function class.is(value)
		local meta = getmetatable(value)
		while meta do
			if meta == class then
				return true
			end
			meta = meta.super
		end
		return false
	end

	return setmetatable(class, {
		__index = parent,
		__call = function(_, ...)
			return class.new(...)
		end,
	})
end

for name, members in native.enums do
	astral[name] = astral.enum(name, members)
end

astral.Permission = astral.enum("Permission", native.permission)
astral.discord.permission = nil

local function combine(...)
	local bits = 0
	for index = 1, select("#", ...) do
		bits = bits | (select(index, ...) or 0)
	end
	return bits
end

astral.permissions = {
	combine = combine,
	any = function(granted, ...)
		return granted != nil and granted & combine(...) != 0
	end,
	all = function(granted, ...)
		local wanted = combine(...)
		return granted != nil and granted & wanted == wanted
	end,
}

local Color = astral.class("Color")

local function channel(value)
	return math.max(0, math.min(255, math.floor(value + 0.5)))
end

function Color:init(argb)
	self.value = math.tointeger(argb) or 0
end

function Color.argb(value)
	return Color.new(value)
end

function Color.rgb(red, green, blue, alpha)
	return Color.new((channel(alpha or 255) << 24) | (channel(red) << 16) | (channel(green) << 8) | channel(blue))
end

function Color.hex(text)
	local digits = tostring(text):gsub("^#", "")
	if #digits == 3 then
		digits = digits:gsub(".", "%0%0")
	end
	if #digits == 6 then
		digits = $"FF{digits}"
	end
	local value = #digits == 8 and tonumber(digits, 16)
	if not value then
		error($"Color.hex: '{tostring(text)}' is not #RGB, #RRGGBB or #AARRGGBB", 2)
	end
	return Color.new(value)
end

function Color.from(value)
	if Color.is(value) then
		return value
	end
	if type(value) == "string" then
		return Color.hex(value)
	end
	return Color.new(value)
end

function Color:channels()
	local value = self.value
	return (value >> 16) & 0xFF, (value >> 8) & 0xFF, value & 0xFF, (value >> 24) & 0xFF
end

function Color:opaque()
	return Color.new(0xFF000000 | (self.value & 0xFFFFFF))
end

function Color:with_alpha(alpha)
	return Color.new((channel(alpha) << 24) | (self.value & 0xFFFFFF))
end

function Color:is_transparent()
	return self.value & 0xFFFFFF == 0
end

function Color:luminance()
	local total = 0
	local red, green, blue = self:channels()
	for index, value in ipairs({ red, green, blue }) do
		local linear = value / 255
		linear = linear <= 0.04045 and linear / 12.92 or ((linear + 0.055) / 1.055) ^ 2.4
		total += linear * ({ 0.2126, 0.7152, 0.0722 })[index]
	end
	return total
end

function Color:describe()
	return string.format("#%08X", self.value & 0xFFFFFFFF)
end

Color.__eq = |left, right| -> left.value == right.value

Color.Black = Color.new(0xFF000000)
Color.White = Color.new(0xFFFFFFFF)
Color.Blurple = Color.new(0xFF5865F2)
Color.Muted = Color.new(0xFF949BA4)

function Color.contrasting(backgrounds)
	local white, black = math.huge, math.huge
	for _, background in ipairs(backgrounds) do
		local luminance = Color.from(background):luminance()
		white = math.min(white, 1.05 / (luminance + 0.05))
		black = math.min(black, (luminance + 0.05) / 0.05)
	end
	return black > white and Color.Black or Color.White
end

astral.Color = Color

local Pill = astral.class("Pill")

function Pill:init(text, options)
	options = options or {}
	self.text = text != nil and tostring(text) or ""
	self.icon = options.icon
	self.tint = options.tint and Color.from(options.tint) or nil
	self.shape = options.shape or astral.Shape.Pill
	self.stops = {}
	for _, stop in ipairs(options.colors or { options.color }) do
		self.stops[#self.stops + 1] = Color.from(stop)
	end
	self.text_color = options.text_color and Color.from(options.text_color) or nil
	self.shines = options.sheen == true
	self.joins = options.joins_badge == true
	self.after_time = options.trailing == true
end

function Pill:color(color)
	self.stops = { Color.from(color) }
	return self
end

function Pill:gradient(colors)
	self.stops = {}
	for _, stop in ipairs(colors) do
		self.stops[#self.stops + 1] = Color.from(stop)
	end
	return self
end

function Pill:text_colored(color)
	self.text_color = Color.from(color)
	return self
end

function Pill:shaped(shape)
	self.shape = shape
	return self
end

function Pill:sheen(enabled)
	self.shines = enabled != false
	return self
end

function Pill:joins_badge(enabled)
	self.joins = enabled != false
	return self
end

function Pill:trailing(enabled)
	self.after_time = enabled != false
	return self
end

function Pill:on_press(action)
	self.action = action
	return self
end

function Pill:describe()
	return self.text
end

function Pill:build()
	if self.icon then
		return {
			icon = self.icon,
			text = self.text,
			tint = self.tint and self.tint.value or nil,
			action = self.action,
			trailing = self.after_time or nil,
		}
	end
	if self.shape == astral.Shape.Text then
		return {
			action = self.action,
			text = self.text,
			color = 0,
			text_color = (self.text_color or Color.Muted).value,
			shape = self.shape,
		}
	end
	local stops = #self.stops > 0 and self.stops or { Color.Blurple }
	local built = {
		text = self.text,
		color = stops[1].value,
		text_color = (self.text_color or Color.contrasting(stops)).value,
		shape = self.shape,
		action = self.action,
		sheen = self.shines or nil,
		joins_badge = self.joins or nil,
		trailing = self.after_time or nil,
	}
	if #stops >= 2 then
		built.colors = {}
		for index, stop in ipairs(stops) do
			built.colors[index] = stop.value
		end
	end
	return built
end

astral.Pill = Pill

local BASE64_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
local BASE64_VALUES = {}
for index = 1, #BASE64_ALPHABET do
	BASE64_VALUES[BASE64_ALPHABET:byte(index)] = index - 1
end
BASE64_VALUES[("-"):byte()] = 62
BASE64_VALUES[("_"):byte()] = 63

astral.base64 = astral.base64
	or {
		encode = function(text)
			local out = {}
			for index = 1, #text, 3 do
				local a, b, c = text:byte(index, index + 2)
				local value = (a << 16) | ((b or 0) << 8) | (c or 0)
				out[#out + 1] = BASE64_ALPHABET:sub((value >> 18) + 1, (value >> 18) + 1)
					.. BASE64_ALPHABET:sub(((value >> 12) & 63) + 1, ((value >> 12) & 63) + 1)
					.. (b and BASE64_ALPHABET:sub(((value >> 6) & 63) + 1, ((value >> 6) & 63) + 1) or "=")
					.. (c and BASE64_ALPHABET:sub((value & 63) + 1, (value & 63) + 1) or "=")
			end
			return table.concat(out)
		end,
		decode = function(text)
			if type(text) != "string" then
				return nil
			end
			local out, bits, count = {}, 0, 0
			for index = 1, #text do
				local byte = text:byte(index)
				local value = BASE64_VALUES[byte]
				if value then
					bits = (bits << 6) | value
					count += 6
					if count >= 8 then
						count -= 8
						out[#out + 1] = string.char((bits >> count) & 255)
					end
				elseif byte != 61 and byte != 10 and byte != 13 then
					return nil
				end
			end
			return table.concat(out)
		end,
	}

local DISCORD_EPOCH = 1420070400000
local SNOWFLAKE_TIME_SHIFT = 22

local function snowflake_integer(id)
	local value = math.tointeger(tonumber(id))
	if not value or value < 0 then
		return nil
	end
	return value
end

local function resume_task(task, ...)
	local ok, failure = coroutine.resume(task, ...)
	if not ok then
		error(failure, 0)
	end
end

function astral.async(fn, ...)
	local task = coroutine.create(fn)
	resume_task(task, ...)
	return task
end

function astral.await(start, ...)
	local task, main = coroutine.running()
	if main then
		error("astral.await: call it inside astral.async", 2)
	end
	local finished, waiting, results = false, false, nil
	local arguments = table.pack(...)
	arguments.n += 1
	arguments[arguments.n] = function(...received)
		if finished then
			return
		end
		finished = true
		results = received
		if waiting then
			resume_task(task)
		end
	end
	start(table.unpack(arguments, 1, arguments.n))
	if not finished then
		waiting = true
		coroutine.yield()
	end
	return table.unpack(results, 1, results.n)
end

function astral.ui.haptic_pattern(steps)
	local delay = 0
	for _, step in ipairs(steps) do
		if type(step) == "number" then
			delay += math.max(0, step)
		elseif delay == 0 then
			astral.ui.haptic(step)
		else
			local strength = step
			astral.time.after(delay, function()
				astral.ui.haptic(strength)
			end)
		end
	end
end

function astral.sleep(milliseconds)
	astral.await(astral.time.after, milliseconds)
end

astral.snowflake = {
	EPOCH = DISCORD_EPOCH,
	timestamp = function(id)
		local value = snowflake_integer(id)
		return value and (value >> SNOWFLAKE_TIME_SHIFT) + DISCORD_EPOCH or nil
	end,
	from_time = function(milliseconds)
		local value = math.tointeger(milliseconds)
		if not value or value < DISCORD_EPOCH then
			return nil
		end
		return tostring((value - DISCORD_EPOCH) << SNOWFLAKE_TIME_SHIFT)
	end,
	is_valid = |id| -> type(id) == "string" and id:match("^%d+$") != nil and snowflake_integer(id) != nil,
	compare = function(left, right)
		local a, b = snowflake_integer(left), snowflake_integer(right)
		if not a or not b then
			return nil
		end
		return a < b and -1 or (a > b and 1 or 0)
	end,
}

astral.list = {
	map = function(items, transform)
		local result = {}
		for index, item in ipairs(items) do
			result[index] = transform(item, index)
		end
		return result
	end,
	filter = function(items, keep)
		local result = {}
		for index, item in ipairs(items) do
			if keep(item, index) then
				result[#result + 1] = item
			end
		end
		return result
	end,
	find = function(items, matches)
		for index, item in ipairs(items) do
			if matches(item, index) then
				return item, index
			end
		end
		return nil
	end,
	contains = function(items, wanted)
		for _, item in ipairs(items) do
			if item == wanted then
				return true
			end
		end
		return false
	end,
	push_unique = function(items, item)
		for _, existing in ipairs(items) do
			if existing == item then
				return items
			end
		end
		items[#items + 1] = item
		return items
	end,
}

local values = {}
local listeners = {}

astral.settings.values = values

function astral.settings.switch(key, title, default, options)
	values[key] = native.switch(key, title, default, options)
	return values[key]
end

function astral.settings.choice(key, title, choices, default, options)
	values[key] = native.choice(key, title, choices, default, options)
	return values[key]
end

function astral.settings.number(key, title, options)
	values[key] = native.number(key, title, options)
	return values[key]
end

function astral.settings.text(key, title, default, options)
	values[key] = native.text(key, title, default, options)
	return values[key]
end

function astral.settings.color(key, title, default, options)
	local merged = { color = true }
	for name, value in options or {} do
		merged[name] = value
	end
	values[key] = native.text(key, title, default or "", merged)
	return values[key]
end

function astral.settings.button(key, title, callback, options)
	native.button(key, title, callback, options)
end

function astral.settings.set(key, value)
	native.set(key, value)
	if values[key] != nil and values[key] != value then
		astral.on_setting(key, value)
	end
end

function astral.settings.on_change(key, listener)
	listeners[key] = listeners[key] or {}
	table.insert(listeners[key], listener)
end

local Section = astral.class("Section")

function Section:init(title)
	self.title = title
end

function Section:options(extra)
	local merged = { section = self.title }
	if type(extra) == "table" then
		for name, value in extra do
			merged[name] = value
		end
	else
		merged.subtitle = extra
	end
	return merged
end

function Section:switch(key, title, default, options)
	return astral.settings.switch(key, title, default, self:options(options))
end

function Section:button(key, title, callback, options)
	return astral.settings.button(key, title, callback, self:options(options))
end

function Section:notice(key, title, options)
	return astral.settings.notice(key, title, self:options(options))
end

function Section:choice(key, title, choices, default, options)
	return astral.settings.choice(key, title, choices, default, self:options(options))
end

function Section:color(key, title, default, options)
	return astral.settings.color(key, title, default, self:options(options))
end

function Section:number(key, title, options)
	return astral.settings.number(key, title, self:options(options))
end

function Section:text(key, title, default, options)
	return astral.settings.text(key, title, default, self:options(options))
end

function Section:describe()
	return tostring(self.title)
end

function astral.settings.section(title)
	return Section.new(title)
end

function astral.settings.option(value, title, subtitle)
	return { value = value, title = title, subtitle = subtitle }
end

astral.state = {}

function astral.on_setting(key, value)
	values[key] = value
	for _, listener in ipairs(listeners[key] or {}) do
		listener(value, key)
	end
end

local Node = {}
Node.__index = Node

local function cached(node, name, load)
	local cache = rawget(node, "_cache")
	if cache[name] == nil then
		cache[name] = load() or false
	end
	return cache[name] or nil
end

function Node:message()
	return cached(self, "message", || -> self.channel_id and self.message_id and astral.discord.message(self.channel_id, self.message_id))
end

function Node:guild()
	return cached(self, "guild", || -> self.guild_id and astral.discord.guild(self.guild_id))
end

function Node:member()
	return cached(self, "member", || -> self.guild_id and self.user_id and astral.discord.member(self.guild_id, self.user_id))
end

function Node:user()
	return cached(self, "user", || -> self.user_id and astral.discord.user(self.user_id))
end

function Node:permissions()
	return cached(self, "permissions", function()
		return self.guild_id
			and self.user_id
			and astral.discord.permissions(self.guild_id, self.user_id, self.channel_id)
	end)
end

function Node:is_bot()
	local message = self:message()
	return message != nil and message.author != nil and message.author.bot == true
end

local function wrap_node(node)
	rawset(node, "_cache", {})
	return setmetatable(node, Node)
end

local function build_pills(result)
	if result == nil then
		return nil
	end
	if Pill.is(result) then
		result = { result }
	end
	local built = {}
	for _, pill in ipairs(result) do
		if Pill.is(pill) then
			built[#built + 1] = pill:build()
		elseif pill then
			built[#built + 1] = Pill.new(pill.text, pill):build()
		end
	end
	return #built > 0 and built or nil
end

function astral.ui.decorate(target, decorator, on_press)
	return native.decorate(target, |node| -> build_pills(decorator(wrap_node(node))), on_press and function(node, action)
		on_press(wrap_node(node), action)
	end)
end

function astral.ui.message_background(decorator)
	return native.message_background(function(node)
		local style = decorator(wrap_node(node))
		if type(style) != "table" or style.color == nil then
			return nil
		end
		return {
			color = astral.Color.from(style.color).value,
			radius = style.radius or 0,
			bubble = style.bubble == true,
			reply = style.reply,
			name = style.name,
			time = style.time,
			grouping = style.grouping,
			padding_x = style.padding_x,
			padding_y = style.padding_y,
			blur = style.blur,
			corner_curve = style.corner_curve,
			media_corners = style.media_corners,
			round_outer = style.round_outer == true,
			group_spacing = style.group_spacing,
			group_gap = style.group_gap,
			roomy = style.roomy == true,
			border_color = style.border_color != nil and astral.Color.from(style.border_color).value or nil,
			border_width = style.border_width,
		}
	end)
end

function astral.ui.message_action(label, callback, options)
	local wrapped = options
	if options and options.when then
		wrapped = {
			icon = options.icon,
			danger = options.danger,
			keep_menu = options.keep_menu,
			place = options.place,
			when = function(node)
				local shown = options.when(wrap_node(node))
				return type(shown) == "string" and shown or shown == true
			end,
		}
	end
	return native.message_action(label, |node| -> callback(wrap_node(node)), wrapped)
end

function astral.ui.menu_action(label, callback, options)
	local wrapped = options
	if options and options.when then
		wrapped = {
			icon = options.icon,
			danger = options.danger,
			keep_menu = options.keep_menu,
			when = |menu| -> options.when(wrap_node(menu)) == true,
		}
	end
	return native.menu_action(label, |menu| -> callback(wrap_node(menu)), wrapped)
end

function astral.ui.composer(formatter)
	return native.composer(formatter)
end

function astral.ui.sheet(spec, handler)
	local id = native.sheet(spec, function(action, value)
		if handler then
			handler(action, value)
		end
	end)
	return {
		id = id,
		update = function(_, next_spec)
			native.sheet_update(id, next_spec)
		end,
		close = function()
			native.sheet_close(id)
		end,
	}
end

astral.ui.sheet_update = nil
astral.ui.sheet_close = nil

local function element(kind, fields, children)
	local item = { type = kind }
	for key, value in fields or {} do
		item[key] = value
	end
	if children then
		item.items = children
	end
	return item
end

local function text_element(kind)
	return function(text, fields)
		local item = element(kind, fields)
		item.text = text
		return item
	end
end

local function container(kind)
	return function(fields, children)
		if children == nil and fields[1] != nil then
			return element(kind, nil, fields)
		end
		return element(kind, fields, children or {})
	end
end

astral.ui.build = {
	heading = text_element("heading"),
	text = text_element("text"),
	code = text_element("code"),
	row = container("row"),
	column = container("column"),
	image = function(url, fields)
		local item = element("image", fields)
		item.url = url
		return item
	end,
	icon = function(name, fields)
		local item = element("icon", fields)
		item.name = name
		return item
	end,
	button = function(label, action, fields)
		local entry = { label = label, action = action }
		for key, value in fields or {} do
			entry[key] = value
		end
		return { type = "buttons", buttons = { entry } }
	end,
	buttons = function(entries, fields)
		local item = element("buttons", fields)
		item.buttons = entries
		return item
	end,
	input = function(action, fields)
		local item = element("input", fields)
		item.action = action
		return item
	end,
	divider = || -> { type = "divider" },
	spacer = |size| -> { type = "spacer", size = size },
	web = function(source, fields)
		local item = element("web", fields)
		if type(source) == "string" and source:sub(1, 8) == "https://" then
			item.url = source
		else
			item.html = source
		end
		return item
	end,
}

local function flattened(items)
	local result = {}
	for _, item in ipairs(items or {}) do
		if type(item) == "table" and item.type == nil and item[1] != nil then
			for _position, nested in ipairs(flattened(item)) do
				result[#result + 1] = nested
			end
		elseif item then
			if type(item) == "table" and item.items then
				item.items = flattened(item.items)
			end
			result[#result + 1] = item
		end
	end
	return result
end

local reading = nil
local Signal = {}
Signal.__index = Signal

function astral.signal(initial)
	return setmetatable({ value = initial, watchers = {} }, Signal)
end

function Signal:get()
	if reading then
		reading[self] = true
	end
	return self.value
end

function Signal:set(value)
	if type(value) != "table" and rawequal(self.value, value) then
		return
	end
	self.value = value
	local watchers = {}
	for watcher in pairs(self.watchers) do
		watchers[#watchers + 1] = watcher
	end
	for _, watcher in ipairs(watchers) do
		watcher(value)
	end
end

function Signal:update(change)
	self:set(change(self.value))
end

function Signal:subscribe(watcher)
	self.watchers[watcher] = true
	return function()
		self.watchers[watcher] = nil
	end
end

local function tracked(work)
	local previous = reading
	reading = {}
	local ok, result = pcall(work)
	local read = reading
	reading = previous
	if not ok then
		error(result, 0)
	end
	return result, read
end

function astral.ui.mount(render, state, actions)
	local view = { state = state or {} }
	local sheet
	local watched = {}
	local closed = false
	local function unwatch()
		for signal, watcher in pairs(watched) do
			signal.watchers[watcher] = nil
		end
		watched = {}
	end
	local function spec()
		local described, read = tracked(|| -> render(view.state, view))
		unwatch()
		for signal in pairs(read) do
			local watcher = function()
				view.update()
			end
			signal.watchers[watcher] = true
			watched[signal] = watcher
		end
		described.items = flattened(described.items)
		described.header = described.header and flattened(described.header)
		described.footer = described.footer and flattened(described.footer)
		return described
	end
	function view.update(changes)
		for key, value in changes or {} do
			view.state[key] = value
		end
		if sheet and not closed then
			sheet:update(spec())
		end
	end
	function view.close()
		if sheet then
			sheet:close()
		end
	end
	sheet = astral.ui.sheet(spec(), function(action, value)
		if action == "closed" then
			closed = true
			unwatch()
		end
		local name, argument = tostring(action):match("^([^:]+):?(.*)$")
		local handler = actions and (actions[action] or actions[name])
		if handler then
			local changes = handler(view.state, value, argument != "" and argument or nil, view)
			if type(changes) == "table" then
				view.update(changes)
			else
				view.update()
			end
		end
	end)
	view.sheet = sheet
	return view
end

function astral.ui.toast(title, message)
	return native.toast(title, message)
end

function astral.ui.web_auth(url, callback_url, callback)
	return native.web_auth(url, callback_url, callback)
end

function astral.ui.cancel_web_auth(request)
	return native.cancel_web_auth(request)
end

local function oauth_encode(text)
	return (tostring(text):gsub("[^%w%-%._~]", |character| -> string.format("%%%02X", character:byte())))
end

local function authorize_query(client_id, scopes, options)
	local query = { $"client_id={client_id}", "response_type=code", "scope=" .. oauth_encode(table.concat(scopes, " ")) }
	for _, key in ipairs({ "redirect_uri", "state", "prompt" }) do
		if type(options[key]) == "string" then
			query[#query + 1] = $"{key}={oauth_encode(options[key])}"
		end
	end
	return table.concat(query, "&")
end

function astral.discord.authorize(client_id, scopes, callback, options)
	options = options or {}
	assert(type(client_id) == "string" and client_id:match("^%d+$"), "astral.discord.authorize: client_id must be a snowflake")
	assert(type(scopes) == "table" and #scopes > 0, "astral.discord.authorize: scopes must list at least one scope")
	assert(type(callback) == "function", "astral.discord.authorize: callback must be a function")
	return astral.discord.request({
		method = "POST",
		path = "/oauth2/authorize?" .. authorize_query(client_id, scopes, options),
		body = { authorize = true, permissions = "0", integration_type = 0 },
	}, function(response)
		local ok, decoded = pcall(astral.json.decode, response.body or "")
		local location = ok and type(decoded) == "table" and decoded.location or nil
		local code = type(location) == "string" and location:match("[?&]code=([^&#]+)") or nil
		if code then
			callback(code, location)
		else
			callback(nil, nil, response.error or $"HTTP {response.status}")
		end
	end)
end

function astral.ui.style_text(styler)
	return native.style_text(function(node)
		local style = styler(wrap_node(node))
		if style == nil then
			return nil
		end
		if type(style) != "table" or astral.Color.is(style) then
			style = { color = style }
		end
		return {
			color = style.color != nil and astral.Color.from(style.color).value or nil,
			image = style.image,
			round = style.round,
			hide_at = style.hide_at,
			after = style.after,
			still = style.still,
		}
	end)
end

function astral.ui.patch(selector, patcher)
	local id, kind = selector, nil
	if type(selector) == "table" then
		id, kind = selector.id, selector.path or selector.type
		if selector.label then
			id = $"label:{tostring(selector.label)}\31"
		elseif selector.text_suffix then
			id = $"text<:{tostring(selector.text_suffix):reverse()}"
		elseif selector.source then
			id = $"source:{tostring(selector.source)}"
		end
		if selector.within then
			id = "within:" .. tostring(selector.within) .. "\29" .. tostring(id or "")
		end
	end
	return native.patch(id, kind, function(node)
		local result = patcher(node)
		if type(result) != "table" then
			return result
		end
		local patch = {}
		for field, value in result do
			if field:find("color$") or field == "background" then
				patch[field] = astral.Color.from(value).value
			elseif field == "gradient" and type(value) == "table" then
				local colors = {}
				for index, color in ipairs(value.colors or {}) do
					colors[index] = astral.Color.from(color).value
				end
				patch.gradient = { angle = value.angle, colors = colors }
			else
				patch[field] = value
			end
		end
		return patch
	end)
end

local function insert_spec(spec)
	if type(spec) != "table" then
		return spec
	end
	local converted = {}
	for field, value in spec do
		if field == "color" and value == "text" then
			converted.color = value
		elseif field == "color" or field == "background" then
			converted[field] = astral.Color.from(value).value
		elseif field == "runs" then
			local runs = {}
			for index, run in ipairs(value) do
				runs[index] = {
					text = run.text,
					color = run.color != nil and astral.Color.from(run.color).value or nil,
					bold = run.bold,
					italic = run.italic,
					underline = run.underline,
				}
			end
			converted[field] = runs
		elseif field == "children" or (type(field) == "number" and type(value) == "table") then
			local items = {}
			for index, child in ipairs(field == "children" and value or { value }) do
				items[index] = insert_spec(child)
			end
			converted[field] = field == "children" and items or items[1]
		else
			converted[field] = value
		end
	end
	return converted
end

function astral.ui.insert(selector, build, on_press)
	local id, kind = selector, nil
	if type(selector) == "table" then
		id, kind = selector.id, selector.path or selector.type
	end
	return native.insert(id, kind, |node| -> insert_spec(build(wrap_node(node))), on_press and function(node, action, value)
		on_press(wrap_node(node), action, value)
	end)
end

function astral.ui.relabel(target, relabeler)
	return native.relabel(target, |node| -> relabeler(wrap_node(node)))
end

local toast_show, toast_update, toast_close = astral.ui.toast_show, astral.ui.toast_update, astral.ui.toast_close
astral.ui.toast_show, astral.ui.toast_update, astral.ui.toast_close = nil, nil, nil
local native_toasts = toast_show != nil

local TOAST_FIELDS = { "title", "content", "icon", "duration", "tinted_icon" }

local function toast_spec(options)
	local spec = {}
	for _, key in ipairs(TOAST_FIELDS) do
		spec[key] = options[key]
	end
	if type(options.progress) == "number" then
		spec.progress = options.progress
	end
	if type(options.buttons) == "table" then
		spec.buttons = {}
		for index, button in ipairs(options.buttons) do
			spec.buttons[index] = { content = tostring(button.content or ""), variant = button.variant }
		end
	end
	return spec
end

local Toast = astral.class("Toast")

function Toast:init(options)
	self.options = options
	self.id = toast_show(toast_spec(options), function(action, value)
		if action == "closed" then
			self.closed = true
			if type(self.options.on_close) == "function" then
				self.options.on_close(self)
			end
			return
		end
		local button = self.options.buttons and self.options.buttons[tonumber(value)]
		if button and type(button.on_press) == "function" then
			button.on_press(self)
		end
	end)
end

function Toast:update(changes)
	if self.closed then
		return
	end
	for key, value in changes do
		self.options[key] = value
	end
	toast_update(self.id, toast_spec(self.options))
end

function Toast:close()
	if not self.closed then
		toast_close(self.id)
	end
end

function Toast:describe()
	return tostring(self.options.title or self.id)
end

astral.toasts = {}

function astral.toasts.show(options)
	if type(options) != "table" then
		error("astral.toasts.show: give a table of toast options", 2)
	end
	if (options.title or "") == "" and (options.content or "") == "" then
		error("astral.toasts.show: a toast needs a title or content", 2)
	end
	return Toast(options)
end

local TOAST_ICONS = {
	success = "res://ic_mana_circle_check",
	info = "res://ic_mana_circle_information",
	warning = "res://ic_mana_warning",
	error = "res://ic_mana_circle_x",
}

for kind, icon in TOAST_ICONS do
	astral.toasts[kind] = function(title, options)
		local shown = {}
		for key, value in options or {} do
			shown[key] = value
		end
		shown.title = title
		shown.icon = shown.icon or icon
		return astral.toasts.show(shown)
	end
end

if native_toasts then
	function astral.ui.toast(title, content)
		return astral.toasts.show({ title = title, content = content })
	end
end

-- astral.objc: the Objective-C bridge for plugins with full app access.
-- Natives hand objects over as { __objc = id }; here they become wrappers
-- with method-call sugar that release their object when Lua collects them.
if astral.objc then
	local raw = astral.objc
	local objc = {}
	local live = setmetatable({}, { __mode = "v" })
	local Object = {}
	local senders = {}

	local function is_handle(value)
		return type(value) == "table" and rawget(value, "__objc") ~= nil and next(value, next(value)) == nil
	end

	local function wrap(value)
		if not is_handle(value) then
			return value
		end
		local id = rawget(value, "__objc")
		local existing = live[id]
		if existing then
			return existing
		end
		local object = setmetatable({ __objc = id }, Object)
		live[id] = object
		return object
	end

	local function wrap_all(...)
		local packed = table.pack(...)
		for index = 1, packed.n do
			packed[index] = wrap(packed[index])
		end
		return table.unpack(packed, 1, packed.n)
	end

	-- `view:setHidden_(true)` sends setHidden:; a double underscore stands
	-- for a real one (`_privateThing__value_` sends _privateThing_value:).
	local function selector_of(key)
		return (key:gsub("__", "\0"):gsub("_", ":"):gsub("\0", "_"))
	end

	local helpers = {}

	function helpers.call(self, selector, ...)
		return wrap(raw.send(self, selector, ...))
	end

	function helpers.ivar(self, name)
		return wrap(raw.get_ivar(self, name))
	end

	function helpers.set_ivar(self, name, value)
		raw.set_ivar(self, name, value)
	end

	function helpers.inspect(self)
		return raw.inspect(self)
	end

	function helpers.responds(self, selector)
		return raw.responds(self, selector)
	end

	function helpers.address(self)
		return raw.inspect(self).address
	end

	function helpers.release(self)
		live[rawget(self, "__objc")] = nil
		raw.release(self)
	end

	function Object.__index(_, key)
		local helper = helpers[key]
		if helper then
			return helper
		end
		if type(key) ~= "string" then
			return nil
		end
		local sender = senders[key]
		if not sender then
			local selector = selector_of(key)
			sender = function(self, ...)
				return wrap(raw.send(self, selector, ...))
			end
			senders[key] = sender
		end
		return sender
	end

	function Object.__newindex()
		error("astral.objc: objects have no Lua fields; send a setter instead, like obj:setAlpha_(0.5)", 2)
	end

	function Object.__tostring(self)
		local info = raw.inspect(self)
		return info.text or info.description
	end

	function Object.__eq(left, right)
		return rawget(left, "__objc") == rawget(right, "__objc")
	end

	function Object.__gc(self)
		local id = rawget(self, "__objc")
		if live[id] == nil then
			pcall(raw.release, { __objc = id })
		end
	end

	local classes = {}
	objc.classes = setmetatable({}, {
		__index = function(_, name)
			local class = classes[name]
			if class == nil then
				class = wrap(raw.class(name))
				classes[name] = class
			end
			return class
		end,
	})

	function objc.class(name)
		return objc.classes[name]
	end

	function objc.send(target, selector, ...)
		return wrap(raw.send(target, selector, ...))
	end

	function objc.string(text)
		return wrap(raw.send("NSString", "stringWithString:", tostring(text)))
	end

	function objc.is_object(value)
		return getmetatable(value) == Object
	end

	function objc.hook(class, selector, handler)
		return raw.hook(class, selector, function(self, _, ...)
			return handler(wrap(self), wrap_all(...))
		end)
	end

	function objc.add_method(class, selector, types, handler)
		return raw.add_method(class, selector, types, function(self, _, ...)
			return handler(wrap(self), wrap_all(...))
		end)
	end

	function objc.original(...)
		return wrap(raw.original(...))
	end

	function objc.block(signature, handler)
		return wrap(raw.block(signature, function(...)
			return handler(wrap_all(...))
		end))
	end

	function objc.subclass(name, superclass)
		return wrap(raw.subclass(name, superclass))
	end

	function objc.from_address(address)
		return wrap(raw.from_address(address))
	end

	function objc.ivar(target, name)
		return wrap(raw.get_ivar(target, name))
	end

	objc.set_ivar = raw.set_ivar
	objc.unhook = raw.unhook
	objc.methods = raw.methods
	objc.ivars = raw.ivars
	objc.inspect = raw.inspect
	objc.responds = raw.responds
	objc.text = raw.text

	function objc.release(object)
		if is_handle(object) or getmetatable(object) == Object then
			live[rawget(object, "__objc")] = nil
			raw.release({ __objc = rawget(object, "__objc") })
		end
	end

	astral.objc = objc
end
