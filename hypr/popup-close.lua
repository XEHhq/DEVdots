-- Close only DEVdots desktop popups. Their opening styles live in rules.lua.
local setting = require("settings")
local M = {}
local closing = {}

local function side(class)
    if class == "devdots-notifications" then return 1 end
    if class == "devdots-config" or class == "quick-shelf" or class == "quickshelf-flexible"
        or class == "system-tui" or class == "system-tui-compact" then
        return 1
    end
    for _, prefix in ipairs({ "devdots-notification-popup-", "devdots-stt-" }) do
        for _, vertical in ipairs({ "top", "bottom" }) do
            if class == prefix .. vertical .. "-left" then return -1 end
            if class == prefix .. vertical .. "-right" then return 1 end
        end
    end
end

local function mode()
    if setting("ANIMATIONS", "1") == "0" or setting("ANIMATE_WINDOWS", "1") == "0" then
        return "off"
    end
    local style = setting("POPUP_ANIMATION", "stepped")
    if style == "0" or style == "off" then return "off" end
    return style == "smooth" and "smooth" or "stepped"
end

local function set_prop(window, prop, value)
    hl.dispatch(hl.dsp.window.set_prop({ window = window, prop = prop, value = value }))
end

local function close(window)
    hl.dispatch(hl.dsp.window.close({ window = window }))
end

-- Resize around a fixed center, pause on the scan line, then slide and fade it.
-- Hyprland's native window movement is disabled only once dismissal starts.
local function animate(window, close_at_end)
    if not window or not window.mapped or not window.floating or window.fullscreen ~= 0 then return 0 end
    local direction = side(window.class)
    local style = mode()
    if not direction or style == "off" then return 0 end

    local address = window.address
    if closing[address] then return closing[address].duration end

    local width, height = window.size.x, window.size.y
    local x, y = window.at.x, window.at.y
    local line = math.min(height, 4)
    local distance = math.min(250, math.max(64, width * 0.48))
    local smooth = style == "smooth"
    local collapse, hold, slide = smooth and 10 or 4, smooth and 2 or 1, smooth and 8 or 4
    local speed = ({ fast = 0.65, normal = 1, slow = 1.5 })[setting("ANIMATION_SPEED", "normal")] or 1
    local interval = math.floor((smooth and 16 or 36) * speed + 0.5)
    local steps, frame = collapse + hold + slide, 0
    local animation = { duration = interval * steps }
    closing[address] = animation

    set_prop(window, "no_anim", "1")
    set_prop(window, "min_size", "1 1")
    set_prop(window, "border_size", "0")
    set_prop(window, "rounding", "0")
    set_prop(window, "no_shadow", "1")

    local function advance()
        if closing[address] ~= animation or not window.mapped then return end
        frame = frame + 1
        if frame <= collapse then
            local fraction = frame / collapse
            if smooth then fraction = fraction * fraction * (3 - 2 * fraction) end
            local next_height = math.floor(height + (line - height) * fraction + 0.5)
            hl.dispatch(hl.dsp.window.resize({ window = window, x = width, y = next_height, relative = false }))
            hl.dispatch(hl.dsp.window.move({ window = window, x = x, y = y + (height - next_height) / 2, relative = false }))
        elseif frame > collapse + hold then
            local fraction = (frame - collapse - hold) / slide
            local offset = distance * fraction * fraction * direction
            hl.dispatch(hl.dsp.window.move({ window = window, x = x + offset, y = y + (height - line) / 2, relative = false }))
            local alpha = tostring(1 - fraction)
            set_prop(window, "opacity", alpha)
            set_prop(window, "opacity_inactive", alpha)
        end
        if frame < steps then
            hl.timer(advance, { timeout = interval, type = "oneshot" })
        elseif close_at_end then
            close(window)
        end
    end
    hl.timer(advance, { timeout = interval, type = "oneshot" })

    return animation.duration
end

function M.active()
    local window = hl.get_active_window()
    if window and animate(window, true) == 0 then close(window) end
end

-- Called by the TUI before it restores the terminal. Select by Kitty's
-- process ID, without touching other windows if Kitty shares that process.
function M.for_pid(pid)
    local target
    for _, window in ipairs(hl.get_windows()) do
        if window.mapped and window.pid == pid then
            if target then return 0 end
            target = window
        end
    end
    return animate(target, false)
end

hl.on("window.close", function(window)
    if not side(window.class) then return end
    if closing[window.address] then
        closing[window.address] = nil
    elseif mode() == "off" then
        set_prop(window, "no_anim", "1")
    else
        -- External termination skips the app's close hook. Collapse the last
        -- frame using Hyprland's native close animation in that case.
        set_prop(window, "animation", "gnomed")
    end
end)

return M
