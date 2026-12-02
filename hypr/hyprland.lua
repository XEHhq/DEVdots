require("variables")
local ok, err = pcall(dofile, "devdots.conf")
if not ok then
    print("DEVdots: devdots.conf not found - run 'devdots config' to create it")
end
require("defaults")
require("monitors")
require("input")
require("appearance")
require("animations")
require("keybinds")
require("rules")
require("autostart")
