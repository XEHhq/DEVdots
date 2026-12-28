local setting = require("settings")

-- Hyprland's gnomed style slides both horizontal edges into the window's
-- center line. Let the compositor animate the last frame on any close path.
hl.window_rule({
    name = "devdots-popup-animation",
    match = {
        class = "^(devdots-notifications|devdots-notification-popup-(top|bottom)-(left|right)|devdots-stt-(top|bottom)-(left|right)|system-tui(-compact)?|devdots-config|quick-shelf|quickshelf-flexible)$",
    },
    animation = "gnomed",
    no_anim = setting("POPUP_ANIMATION", "1") == "0",
})

hl.window_rule({
    name  = "pip-float",
    match = { title = "^Picture-in-Picture$" },
    float = true,
})

hl.window_rule({
    name  = "pip-pin",
    match = { title = "^Picture-in-Picture$" },
    pin   = true,
})

hl.window_rule({
    name  = "float-pavucontrol",
    match = { class = "^pavucontrol$" },
    float = true,
})

hl.window_rule({
    name  = "float-blueberry",
    match = { class = "^blueberry$" },
    float = true,
})

hl.window_rule({
    name  = "float-nm-connection-editor",
    match = { class = "^nm-connection-editor$" },
    float = true,
})

hl.window_rule({
    name  = "float-gtk-file-chooser",
    match = { class = "^GtkFileChooserDialog$" },
    float = true,
})

hl.window_rule({
    name  = "float-xdg-portal",
    match = { class = "^xdg-desktop-portal-gtk$" },
    float = true,
})

hl.window_rule({
    name  = "float-open-file",
    match = { title = "^Open File$" },
    float = true,
})

hl.window_rule({
    name  = "float-save-as",
    match = { title = "^Save As$" },
    float = true,
})

hl.window_rule({
    name  = "float-library",
    match = { title = "^Library$" },
    float = true,
})

hl.window_rule({
    name  = "float-file-progress",
    match = { title = "^File Operation Progress$" },
    float = true,
})

hl.window_rule({
    name  = "float-rofi",
    match = { class = "^[Rr]ofi$" },
    float = true,
    center = true,
})

hl.window_rule({
    name  = "float-firefox",
    match = { class = "^firefox$" },
    float = true,
    pin   = true,
})

hl.window_rule({
    name  = "float-brave",
    match = { class = "^Brave-browser$" },
    float = true,
    pin   = true,
})

hl.window_rule({
    name        = "firefox-noborder",
    match       = { class = "^firefox$", title = "^firefox$" },
    border_size = 0,
})

hl.window_rule({
    name    = "float-system-tui",
    match   = { class = "^system-tui$" },
    float   = true,
    center  = true,
    size    = { 800, 600 },
    min_size = { 640, 420 },
})

hl.window_rule({
    name     = "float-system-tui-compact",
    match    = { class = "^system-tui-compact$" },
    float    = true,
    center   = true,
    size     = { 680, 420 },
    min_size = { 520, 350 },
})

hl.window_rule({
    name   = "float-quick-shelf",
    match  = { class = "^quick-shelf$" },
    float  = true,
    center = true,
    size   = { 820, 520 },
    min_size = { 600, 380 },
})

hl.window_rule({
    name   = "float-config-tui",
    match  = { class = "^devdots-config$" },
    float  = true,
    center = true,
    size   = { 800, 500 },
    min_size = { 600, 400 },
})

hl.window_rule({
    name           = "suppress-maximize",
    match          = { class = ".*" },
    suppress_event = "maximize",
})

hl.window_rule({
    name   = "all-opacity",
    match  = { class = ".*" },
    opacity = "0.95 override 0.85 override",
})

hl.window_rule({
    name = "quickshelf-notification-drawer",
    match = { class = "^devdots-notifications$" },
    float = true,
    pin = true,
    decorate = false,
    border_size = 0,
    rounding = 12,
    opacity = "1 override 1 override",
    size = { 420, "monitor_h - 58" },
    min_size = { 360, 300 },
    max_size = { "monitor_w - 24", "monitor_h - 58" },
    move = { "monitor_w - window_w - 12", "44" },
})

for _, vertical in ipairs({ "top", "bottom" }) do
    for _, side in ipairs({ "left", "right" }) do
        local corner = vertical .. "-" .. side
        hl.window_rule({
            name = "quickshelf-notification-popup-" .. corner,
            match = { class = "^devdots-notification-popup-" .. corner .. "$" },
            float = true,
            pin = true,
            no_initial_focus = true,
            no_follow_mouse = true,
            decorate = false,
            border_size = 0,
            rounding = 0,
            opacity = "1 override 1 override",
            size = { 374, 108 },
            max_size = { "monitor_w - 24", "monitor_h - 24" },
            move = {
                side == "right" and "monitor_w - window_w - 12" or "12",
                vertical == "bottom" and "monitor_h - window_h - 14" or "44",
            },
        })
        hl.window_rule({
            name = "quickshelf-stt-" .. corner,
            match = { class = "^devdots-stt-" .. corner .. "$" },
            float = true,
            pin = true,
            no_initial_focus = true,
            no_follow_mouse = true,
            decorate = false,
            border_size = 0,
            rounding = 0,
            opacity = "1 override 1 override",
            size = { 404, 154 },
            max_size = { "monitor_w - 24", "monitor_h - 24" },
            move = {
                side == "right" and "monitor_w - window_w - 12" or "12",
                vertical == "bottom" and "monitor_h - window_h - 14" or "44",
            },
        })
    end
end


hl.window_rule({
    name = "quickshelf-flexible",
    match = { class = "^quickshelf-flexible$" },
    float = true,
    center = true,
    min_size = { 480, 120 },
})
