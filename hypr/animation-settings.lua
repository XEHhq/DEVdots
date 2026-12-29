local setting = require("settings")

local window_style = setting("WINDOW_ANIMATION", "crt-stepped")
local speed = ({ fast = 0.65, normal = 1, slow = 1.5 })[setting("ANIMATION_SPEED", "normal")] or 1
local crt_style = ({ ["crt-stepped"] = "stepped", ["crt-smooth"] = "smooth" })[window_style]
local animate_windows = setting("ANIMATE_WINDOWS", "1") == "1"

local function popup_style()
    if not animate_windows or setting("ANIMATIONS", "1") == "0" then return "off" end
    local override = setting("POPUP_ANIMATION", "inherit")
    if override == "0" or override == "off" then return "off" end
    if override == "1" or override == "stepped" then return "stepped" end
    if override == "smooth" then return "smooth" end
    return crt_style
end

return {
    opening = window_style == "popin" and "popin" or "slide",
    crt_style = crt_style,
    animate_windows = animate_windows,
    speed = speed,
    popup_style = popup_style,
}
