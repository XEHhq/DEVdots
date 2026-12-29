-- Exercise the real Hyprland rules and the timer-driven close sequence.
package.path = "hypr/?.lua;" .. package.path
local rules, events, timers, actions, windows, preferences = {}, {}, {}, {}, {}, {}
local active
local animations, curves = {}, {}

local function capture(method)
    return function(args) return { method = method, args = args } end
end

hl = {
    window_rule = function(rule) rules[rule.name] = rule end,
    config = function() end,
    animation = function(anim) animations[anim.leaf] = anim end,
    curve = function(name, curve) curves[name] = curve end,
    on = function(event, handler) events[event] = handler end,
    timer = function(handler, options)
        assert(options.type == "oneshot" and options.timeout > 0)
        timers[#timers + 1] = handler
    end,
    get_active_window = function() return active end,
    get_windows = function() return windows end,
    dispatch = function(action) actions[#actions + 1] = action end,
    dsp = { window = {
        move = capture("move"), resize = capture("resize"),
        close = capture("close"), set_prop = capture("property"),
    } },
}
package.loaded.settings = function(key, default)
    return preferences[key] or default
end
local function reload()
    package.loaded["animation-settings"] = nil
    package.loaded["popup-close"] = nil
    dofile("hypr/animations.lua")
    rules = {}
    dofile("hypr/rules.lua")
    return require("popup-close")
end
local close = reload()
assert(animations.windowsIn.style == "gnomed" and animations.windowsIn.bezier == "crtSnap")
assert(animations.windowsOut.style == "gnomed" and animations.windowsOut.bezier == "crtSnap")
assert(curves.crtSnap.points[1][1] > curves.crtSnap.points[2][1])
assert(animations.workspaces.style == "slidevert")

local function run_timers()
    local frames = 0
    while #timers > 0 do
        table.remove(timers, 1)()
        frames = frames + 1
        assert(frames <= 20)
    end
    return frames
end

local function reset(class)
    actions, timers = {}, {}
    active = {
        class = class, address = "0x1", pid = 42, mapped = true, floating = true, fullscreen = 0,
        size = { x = 400, y = 100 }, at = { x = 250, y = 80 },
    }
    windows = { active }
end

local function count(method)
    local total = 0
    for _, action in ipairs(actions) do
        if action.method == method then total = total + 1 end
    end
    return total
end

for _, option in ipairs({ "stepped", "smooth", "off", "0", "1" }) do
    preferences.POPUP_ANIMATION = option
    dofile("hypr/rules.lua")
    for _, side in ipairs({ "left", "right" }) do
        for _, vertical in ipairs({ "top", "bottom" }) do
            for _, prefix in ipairs({ "quickshelf-notification-popup-", "quickshelf-stt-" }) do
                local rule = assert(rules[prefix .. vertical .. "-" .. side])
                assert(rule.animation == "slide " .. side and rule.no_anim == nil)
            end
        end
    end
    assert(rules["quickshelf-notification-drawer"].animation == "slide right")
    assert(rules["devdots-menu-slide"].animation == "slide")
end

for _, option in ipairs({ "stepped", "smooth" }) do
    preferences.POPUP_ANIMATION = option
    reset("devdots-notification-popup-top-left")
    close.active()
    assert(count("close") == 0)
    local frames = run_timers()
    local collapse_frames = option == "stepped" and 4 or 10
    assert(frames == (option == "stepped" and 9 or 20))
    assert(count("resize") == collapse_frames and count("close") == 1)
    local final_height, previous_height = 100, 100
    for _, action in ipairs(actions) do
        local args = action.args
        if action.method == "resize" then
            assert(args.x == 400 and args.y <= previous_height and args.y >= 4)
            final_height, previous_height = args.y, args.y
        elseif action.method == "move" then
            assert(args.y == 80 + (100 - final_height) / 2)
            assert(args.x == 250 or (final_height == 4 and args.x < 250))
        end
    end
    assert(final_height == 4)
    events["window.close"](active)
end

-- Both CRT styles expand and collapse windows around the center line.
for _, variant in ipairs({ "stepped", "smooth" }) do
    preferences.WINDOW_ANIMATION = "crt-" .. variant
    preferences.POPUP_ANIMATION = "inherit"
    close = reload()
    for _, leaf in ipairs({ "windowsIn", "windowsOut" }) do
        assert(animations[leaf].style == "gnomed")
        assert(animations[leaf].bezier == (variant == "smooth" and "smooth" or "crtSnap"))
    end
    assert(animations.windowsMove.style == "slide")

    reset("devdots-notification-popup-bottom-right")
    close.active()
    assert(run_timers() == (variant == "smooth" and 20 or 9))
    events["window.close"](active)

    reset("ordinary-app")
    active.floating = false
    close.active()
    events["window.close"](active)
    assert(#actions == 1 and count("close") == 1 and #timers == 0)
end

for _, native in ipairs({ "slide", "popin" }) do
    preferences.WINDOW_ANIMATION = native
    close = reload()
    assert(animations.windowsIn.style == native and animations.windowsOut.style == native)
    assert(rules["devdots-menu-slide"] == nil)
    reset("devdots-notifications")
    close.active()
    events["window.close"](active)
    assert(#actions == 1 and count("close") == 1 and #timers == 0)
end

preferences.WINDOW_ANIMATION = "crt-stepped"
close = reload()
reset("devdots-stt-bottom-right")
local duration = close.for_pid(42)
assert(duration > 0 and close.for_pid(42) == duration)
run_timers()
assert(count("close") == 0)
assert(actions[#actions - 2].args.x > 250)
events["window.close"](active)

reset("devdots-notifications")
preferences.POPUP_ANIMATION = "0"
assert(close.for_pid(42) == 0)
close.active()
assert(#timers == 0 and #actions == 1 and count("close") == 1)
events["window.close"](active)
assert(actions[#actions].args.prop == "no_anim")

reset("kitty")
preferences.POPUP_ANIMATION = "stepped"
assert(close.for_pid(42) == 0)
close.active()
events["window.close"](active)
assert(#actions == 1 and count("close") == 1)

reset("system-tui")
windows[2] = active
assert(close.for_pid(42) == 0 and #actions == 0)

preferences.ANIMATE_WINDOWS = "0"
close = reload()
assert(animations.windowsIn.enabled == false and animations.windowsOut.enabled == false)
reset("system-tui")
close.active()
assert(run_timers() == 0)
