-- Per-user overrides are data. Never source the file as Lua or shell code.
local config = os.getenv("XDG_CONFIG_HOME") or (os.getenv("HOME") .. "/.config")
local runtime = os.getenv("XDG_RUNTIME_DIR")

local function read(path)
    local values = {}
    local file = io.open(path, "r")
    if file then
        for line in file:lines() do
            local key, value = line:match("^(DEVDOTS_[A-Z0-9_]+)=(.*)$")
            if key then values[key] = value end
        end
        file:close()
    end
    return values
end

local saved = read(config .. "/devdots/settings.env")
local preview = runtime and read(runtime .. "/devdots/settings-preview.env") or {}
local pid = preview.DEVDOTS_PREVIEW_PID
if pid and pid:match("^%d+$") then
    local process = io.open("/proc/" .. pid .. "/stat", "r")
    if process then process:close() else preview = {} end
else
    preview = {}
end

return function(key, fallback)
    local name = "DEVDOTS_" .. key
    return preview[name] or saved[name] or os.getenv(name) or fallback
end
