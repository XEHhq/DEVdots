local setting = require("settings")
local animation = require("animation-settings")
local speed = animation.speed
local window_style = animation.opening
local workspace_style = setting("WORKSPACE_ANIMATION", "slidevert")
local animate_windows = animation.animate_windows
local crt = animation.crt_style
local crt_curve = crt == "stepped" and "crtSnap" or "smooth"
local transition_style = crt and "gnomed" or window_style

hl.config({
    animations = {
        enabled = setting("ANIMATIONS", "1") == "1",
    },
})

hl.curve("overshot", { type = "bezier", points = { { 0.13, 0.99 }, { 0.29, 1.1 } } })
hl.curve("smooth",   { type = "bezier", points = { { 0.25, 0.1 },  { 0.25, 1 }  } })
hl.curve("snappy",   { type = "bezier", points = { { 0.2, 0.8 },   { 0.2, 1 }   } })
hl.curve("crtSnap",  { type = "bezier", points = { { 0.97, 0 },   { 0.03, 1 } } })
hl.curve("linear",   { type = "bezier", points = { { 0, 0 },       { 1, 1 }     } })

hl.animation({ leaf = "windows",    enabled = animate_windows, speed = 7 * speed, bezier = "overshot", style = window_style })
hl.animation({ leaf = "windowsIn",  enabled = animate_windows, speed = (crt and 3.3 or 7) * speed, bezier = crt and crt_curve or "overshot", style = transition_style })
hl.animation({ leaf = "windowsOut", enabled = animate_windows, speed = (crt and 3.3 or 5) * speed, bezier = crt and crt_curve or "snappy",   style = transition_style })
hl.animation({ leaf = "windowsMove", enabled = animate_windows, speed = 5 * speed, bezier = "smooth",  style = window_style })
hl.animation({ leaf = "fade",        enabled = false })
hl.animation({ leaf = "fadeSwitch",  enabled = false })
hl.animation({ leaf = "fadeShadow",  enabled = false })
hl.animation({ leaf = "fadeDim",     enabled = false })
hl.animation({ leaf = "border",     enabled = setting("ANIMATE_BORDERS", "1") == "1", speed = 7 * speed, bezier = "overshot" })
hl.animation({ leaf = "workspaces", enabled = setting("ANIMATE_WORKSPACES", "1") == "1", speed = 2 * speed, bezier = "linear", style = workspace_style })
