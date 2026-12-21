local setting = require("settings")

local function app(key, fallback)
    local value = setting(key, fallback)
    if value:match("^[%w_][%w_.-]*$") then return value end
    return fallback
end

FILE_EXPLORER = app("FILE_MANAGER", "nautilus")
TERMINAL = app("TERMINAL", "kitty")

local browser = app("BROWSER", "")
if browser:match("%.desktop$") then
    BROWSER = "gtk-launch " .. browser
else
    BROWSER = app("BROWSER", "brave-origin") .. " --force-dark-mode"
end
