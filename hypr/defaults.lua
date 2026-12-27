local setting = require("settings")

local function app(key, fallback)
    local value = setting(key, fallback)
    if not value:match("^[%w_][%w_.-]*$") then return fallback end
    if value:match("%.desktop$") then return "gtk-launch -- " .. value end
    return value
end

FILE_EXPLORER = app("FILE_MANAGER", "nautilus")
TERMINAL = app("TERMINAL", "kitty")
BROWSER = app("BROWSER", "brave-origin")
