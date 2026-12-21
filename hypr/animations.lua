local setting = require("settings")
local speed = ({ fast = 0.65, normal = 1, slow = 1.5 })[setting("ANIMATION_SPEED", "normal")] or 1
local window_style = setting("WINDOW_ANIMATION", "slide")
local workspace_style = setting("WORKSPACE_ANIMATION", "slidevert")
local animate_windows = setting("ANIMATE_WINDOWS", "1") == "1"

hl.config({
    animations = {
        enabled = setting("ANIMATIONS", "1") == "1",
    },
})

hl.curve("overshot", { type = "bezier", points = { { 0.13, 0.99 }, { 0.29, 1.1 } } })
hl.curve("smooth",   { type = "bezier", points = { { 0.25, 0.1 },  { 0.25, 1 }  } })
hl.curve("snappy",   { type = "bezier", points = { { 0.2, 0.8 },   { 0.2, 1 }   } })
hl.curve("linear",   { type = "bezier", points = { { 0, 0 },       { 1, 1 }     } })

hl.animation({ leaf = "windows",    enabled = animate_windows, speed = 7 * speed, bezier = "overshot", style = window_style })
hl.animation({ leaf = "windowsOut", enabled = animate_windows, speed = 5 * speed, bezier = "snappy",   style = window_style })
hl.animation({ leaf = "windowsMove", enabled = animate_windows, speed = 5 * speed, bezier = "smooth",  style = window_style })
hl.animation({ leaf = "fade",        enabled = false })
hl.animation({ leaf = "fadeSwitch",  enabled = false })
hl.animation({ leaf = "fadeShadow",  enabled = false })
hl.animation({ leaf = "fadeDim",     enabled = false })
hl.animation({ leaf = "border",     enabled = setting("ANIMATE_BORDERS", "1") == "1", speed = 7 * speed, bezier = "overshot" })
hl.animation({ leaf = "workspaces", enabled = setting("ANIMATE_WORKSPACES", "1") == "1", speed = 2 * speed, bezier = "linear", style = workspace_style })
