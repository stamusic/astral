---@meta

---An Objective-C object or class seen through `astral.objc`. Any other key
---sends a message: `object:setHidden_(true)` sends `setHidden:`.
---@class astral.objc.Object
local Object = {}
---@param selector string
---@return any
function Object:call(selector, ...) end
---@param name string
---@return any
function Object:ivar(name) end
---@param name string
---@param value any
function Object:set_ivar(name, value) end
---@return { class: string, is_class: boolean, address: integer, description: string, text: string? }
function Object:inspect() end
---@param selector string
---@return boolean
function Object:responds(selector) end
---@return integer
function Object:address() end
function Object:release() end

---The Objective-C bridge, for plugins with full app access on iOS. See docs/full-access.md.
---@class astral.objc
---@field classes table<string, astral.objc.Object>
local objc = {}
---@param name string
---@return astral.objc.Object?
function objc.class(name) end
---@param target astral.objc.Object|string an object, or a class name
---@param selector string
---@return any
function objc.send(target, selector, ...) end
---@param text string
---@return astral.objc.Object
function objc.string(text) end
---@param value any
---@return boolean
function objc.is_object(value) end
---Replaces `selector` on `class` and its subclasses; prefix `+` for a class method.
---@param class astral.objc.Object|string
---@param selector string
---@param handler fun(self: astral.objc.Object, ...): any
---@return boolean
function objc.hook(class, selector, handler) end
---@param class astral.objc.Object|string
---@param selector string
function objc.unhook(class, selector) end
---Adds a method with an Objective-C type encoding such as `"v@:@"`.
---@param class astral.objc.Object|string
---@param selector string
---@param types string
---@param handler fun(self: astral.objc.Object, ...): any
---@return boolean
function objc.add_method(class, selector, types, handler) end
---Inside a hook: runs the method's own implementation, with new arguments if given.
---@return any
function objc.original(...) end
---@param signature string return type then argument types, like `"vB"`
---@param handler fun(...): any
---@return astral.objc.Object
function objc.block(signature, handler) end
---@param name string
---@param superclass astral.objc.Object|string
---@return astral.objc.Object
function objc.subclass(name, superclass) end
---@param address integer
---@return astral.objc.Object?
function objc.from_address(address) end
---@param target astral.objc.Object
---@param name string
---@return any
function objc.ivar(target, name) end
---@param target astral.objc.Object
---@param name string
---@param value any
function objc.set_ivar(target, name, value) end
---@param class astral.objc.Object|string
---@param class_methods? boolean
---@return { name: string, types: string }[]
function objc.methods(class, class_methods) end
---@param class astral.objc.Object|string
---@return { name: string, types: string }[]
function objc.ivars(class) end
---@param target astral.objc.Object
---@return { class: string, is_class: boolean, address: integer, description: string, text: string? }
function objc.inspect(target) end
---@param target astral.objc.Object|string
---@param selector string
---@return boolean
function objc.responds(target, selector) end
---@param target astral.objc.Object
---@return string?
function objc.text(target) end
---@param target astral.objc.Object
function objc.release(target) end

---Present only for plugins with full app access, on iOS.
---@type astral.objc?
astral.objc = nil

---Present only for plugins with full app access: compiles Lua source text.
---@param source string
---@param name? string
---@return function?, string?
function load(source, name) end
