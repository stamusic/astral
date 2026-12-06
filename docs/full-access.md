# Full app access and `astral.objc`

Plugins normally see the app through astral's API. A plugin with full app access can also reach the app itself: every Objective-C class Discord and iOS have, with `astral.objc`. That is enough to change how any part of the native app behaves, from a plugin file.

## Turning it on

1. Declare it in `manifest.toml`: `permissions = ["unrestricted"]`.
2. Turn on **Developer mode** in astral's settings.
3. Open the plugin's page and turn on **Allow full app access**.

The plugin restarts with full access. Turning Developer mode off takes it away from every plugin.

Full access can read your Discord token, your messages and anything else the app holds, and can change anything the app does. Only give it to plugins you wrote or trust completely.

## Objects

Objects are Lua values with method-call sugar. An underscore in a key stands for a colon in the selector, and a double underscore for a real underscore:

```lua
local objc = astral.objc
local UIColor = objc.classes.UIColor

local app = objc.classes.UIApplication:sharedApplication()
local window = app:windows():firstObject()
window:setBackgroundColor_(UIColor:systemPinkColor())
window:layer():setCornerRadius_(24)

-- The same call, spelled out:
objc.send(window, "setAlpha:", 0.9)
window:call("setAlpha:", 0.9)
```

Arguments convert by the method's own types: numbers and booleans to scalars, Lua strings to `NSString` (or C strings, or selectors), tables of named fields to structs (`{ x =, y =, width =, height = }` for a `CGRect`, also `CGPoint`, `CGSize`, `UIEdgeInsets`, `NSRange`, `CGAffineTransform` and more), and other tables to `NSArray`/`NSDictionary`. Return values come back the same way; objects come back as objects, so `tostring(object)` gives its `description` (or the text of an `NSString`).

| Call | Does |
| --- | --- |
| `objc.classes.Name`, `objc.class(name)` | A class, or nil. |
| `objc.send(target, selector, ...)` | Sends a message. `target` is an object or a class name. |
| `objc.string(text)` | A new `NSString`. |
| `object:responds(selector)` | Whether it responds. |
| `object:inspect()` | `{ class, is_class, address, description, text }`. |
| `object:ivar(name)`, `object:set_ivar(name, value)` | Read or write an instance variable, including those of Swift classes. |
| `objc.methods(class, class_methods)`, `objc.ivars(class)` | A class's own methods and instance variables, with their type encodings. |
| `objc.from_address(n)` | The object at an address. |
| `objc.release(object)` | Lets the object go now instead of when Lua collects it. |

Every call runs on the main thread; plugin code waiting on one does not block hooks.

## Hooks

`objc.hook(class, selector, handler)` replaces a method for every instance of the class and its subclasses. Prefix the selector with `+` for a class method. The handler gets `self` and the arguments. `objc.original(...)` runs the method's own implementation, with new arguments if you pass any. Return a value to replace the result; return nothing to keep what `original` returned (or zero if you never called it).

```lua
-- Every UILabel shouts.
objc.hook("UILabel", "setText:", function(self, text)
	return objc.original(text and tostring(text):upper() or nil)
end)

-- Nothing can fade out completely.
objc.hook("UIView", "setAlpha:", function(self, alpha)
	objc.original(math.max(alpha, 0.2))
end)

objc.unhook("UILabel", "setText:")
```

A method can only be hooked by one plugin at a time. Hooks come off when the plugin stops.

## New classes, methods and blocks

```lua
-- A target for a button.
local Target = objc.subclass("ConsoleTarget", "NSObject")
objc.add_method(Target, "pressed:", "v@:@", function(self, sender)
	astral.toasts.info("Pressed")
end)
local target = Target:new()
button:addTarget_action_forControlEvents_(target, "pressed:", 64) -- UIControlEventTouchUpInside

-- Blocks, with an Objective-C signature: return type, then arguments.
objc.classes.UIView:animateWithDuration_animations_completion_(0.3,
	objc.block("v", function() view:setAlpha_(0) end),
	objc.block("vB", function(finished) astral.log("done", finished) end))
```

Blocks take up to six integer-like arguments (numbers, booleans, objects, selectors, pointers) and six floating-point ones, and return one of those or nothing. Structs can't cross a block.

## Limits

The bridge is iOS only; on Android `astral.objc` is nil. There is no way to load native code: iOS doesn't allow it in sideloaded apps, so everything goes through the Objective-C runtime. Swift-only types that aren't visible to Objective-C can't be messaged, though their instance variables usually can be read through an Objective-C superclass. Objective-C exceptions from a plugin's own calls become Lua errors.
