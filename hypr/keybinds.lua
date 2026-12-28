local setting = require("settings")
local popup_close = require("popup-close")

-- Keep each editable bind declaration on one line. The configuration screen
-- reads the ID, label, and default chord from these declarations.
local function bind(id, _, chord, ...)
    hl.bind(setting(id, chord), ...)
end

-- Resize-mode shortcuts share a separate conflict scope in the settings app.
local bind_resize = bind

-- Terminal
bind("BIND_TERMINAL", "Open terminal", "SUPER + T", hl.dsp.exec_cmd(TERMINAL))

-- Close active window
bind("BIND_CLOSE", "Close active window", "SUPER + Q", popup_close.active)

-- File manager (Nautilus)
bind("BIND_FILES", "Open file manager", "SUPER + E", hl.dsp.exec_cmd(FILE_EXPLORER))
bind("BIND_FINDER", "Open XEHfinder", "SUPER + I", hl.dsp.exec_cmd("$HOME/.local/bin/devdots finder"))

-- Fullscreen
bind("BIND_FULLSCREEN", "Toggle fullscreen", "SUPER + F", hl.dsp.window.fullscreen())

-- Browser
bind("BIND_BROWSER", "Open browser", "SUPER + W", hl.dsp.exec_cmd(BROWSER))

-- Lock screen
bind("BIND_LOCK", "Lock screen", "SUPER + L", hl.dsp.exec_cmd("hyprlock"))

-- Mouse: move window
bind("BIND_DRAG", "Move window with mouse", "SUPER + mouse:272", hl.dsp.window.drag(), { mouse = true })

-- Mouse: resize window
bind("BIND_RESIZE_MOUSE", "Resize window with mouse", "SUPER + mouse:273", hl.dsp.window.resize(), { mouse = true })

-- Resize mode (SUPER+CTRL+R)
bind("BIND_RESIZE_MODE", "Enter resize mode", "SUPER + CTRL + R", hl.dsp.submap("resize"))
hl.define_submap("resize", function()
    bind_resize("BIND_RESIZE_RIGHT", "Resize mode · Grow right", "right", hl.dsp.window.resize({ x = 10,  y = 0,    relative = true }), { repeating = true })
    bind_resize("BIND_RESIZE_LEFT", "Resize mode · Shrink left", "left", hl.dsp.window.resize({ x = -10, y = 0,    relative = true }), { repeating = true })
    bind_resize("BIND_RESIZE_UP", "Resize mode · Shrink up", "up", hl.dsp.window.resize({ x = 0,   y = -10,  relative = true }), { repeating = true })
    bind_resize("BIND_RESIZE_DOWN", "Resize mode · Grow down", "down", hl.dsp.window.resize({ x = 0,   y = 10,   relative = true }), { repeating = true })
    bind_resize("BIND_RESIZE_ESCAPE", "Resize mode · Exit", "Escape", hl.dsp.submap("reset"))
    bind_resize("BIND_RESIZE_TOGGLE_EXIT", "Resize mode · Exit shortcut", "SUPER + CTRL + R", hl.dsp.submap("reset"))
    hl.bind("catchall",   hl.dsp.submap("reset"))
end)

-- Workspace 1-9
bind("BIND_WORKSPACE_1", "Focus workspace 1", "SUPER + 1", hl.dsp.focus({ workspace = 1 }))
bind("BIND_MOVE_WORKSPACE_1", "Move to workspace 1", "SUPER + SHIFT + 1", hl.dsp.window.move({ workspace = 1 }))
bind("BIND_WORKSPACE_2", "Focus workspace 2", "SUPER + 2", hl.dsp.focus({ workspace = 2 }))
bind("BIND_MOVE_WORKSPACE_2", "Move to workspace 2", "SUPER + SHIFT + 2", hl.dsp.window.move({ workspace = 2 }))
bind("BIND_WORKSPACE_3", "Focus workspace 3", "SUPER + 3", hl.dsp.focus({ workspace = 3 }))
bind("BIND_MOVE_WORKSPACE_3", "Move to workspace 3", "SUPER + SHIFT + 3", hl.dsp.window.move({ workspace = 3 }))
bind("BIND_WORKSPACE_4", "Focus workspace 4", "SUPER + 4", hl.dsp.focus({ workspace = 4 }))
bind("BIND_MOVE_WORKSPACE_4", "Move to workspace 4", "SUPER + SHIFT + 4", hl.dsp.window.move({ workspace = 4 }))
bind("BIND_WORKSPACE_5", "Focus workspace 5", "SUPER + 5", hl.dsp.focus({ workspace = 5 }))
bind("BIND_MOVE_WORKSPACE_5", "Move to workspace 5", "SUPER + SHIFT + 5", hl.dsp.window.move({ workspace = 5 }))
bind("BIND_WORKSPACE_6", "Focus workspace 6", "SUPER + 6", hl.dsp.focus({ workspace = 6 }))
bind("BIND_MOVE_WORKSPACE_6", "Move to workspace 6", "SUPER + SHIFT + 6", hl.dsp.window.move({ workspace = 6 }))
bind("BIND_WORKSPACE_7", "Focus workspace 7", "SUPER + 7", hl.dsp.focus({ workspace = 7 }))
bind("BIND_MOVE_WORKSPACE_7", "Move to workspace 7", "SUPER + SHIFT + 7", hl.dsp.window.move({ workspace = 7 }))
bind("BIND_WORKSPACE_8", "Focus workspace 8", "SUPER + 8", hl.dsp.focus({ workspace = 8 }))
bind("BIND_MOVE_WORKSPACE_8", "Move to workspace 8", "SUPER + SHIFT + 8", hl.dsp.window.move({ workspace = 8 }))
bind("BIND_WORKSPACE_9", "Focus workspace 9", "SUPER + 9", hl.dsp.focus({ workspace = 9 }))
bind("BIND_MOVE_WORKSPACE_9", "Move to workspace 9", "SUPER + SHIFT + 9", hl.dsp.window.move({ workspace = 9 }))
bind("BIND_WORKSPACE_10", "Focus workspace 10", "SUPER + 0", hl.dsp.focus({ workspace = 10 }))
bind("BIND_MOVE_WORKSPACE_10", "Move to workspace 10", "SUPER + SHIFT + 0", hl.dsp.window.move({ workspace = 10 }))

-- Cycle workspaces with mouse wheel
bind("BIND_NEXT_WS", "Next workspace", "SUPER + mouse_down", hl.dsp.focus({ workspace = "+1" }))
bind("BIND_PREV_WS", "Previous workspace", "SUPER + mouse_up", hl.dsp.focus({ workspace = "-1" }))

-- Move focused window to adjacent workspace with SUPER+ALT+scroll
bind("BIND_MOVE_NEXT_WS", "Move to next workspace", "SUPER + ALT + mouse_down", hl.dsp.window.move({ workspace = "+1" }))
bind("BIND_MOVE_PREV_WS", "Move to previous workspace", "SUPER + ALT + mouse_up", hl.dsp.window.move({ workspace = "-1" }))

-- SUPER+SHIFT+scroll same behavior
bind("BIND_MOVE_NEXT_WS_SHIFT", "Move to next workspace (alternate)", "SUPER + SHIFT + mouse_down", hl.dsp.window.move({ workspace = "+1" }))
bind("BIND_MOVE_PREV_WS_SHIFT", "Move to previous workspace (alternate)", "SUPER + SHIFT + mouse_up", hl.dsp.window.move({ workspace = "-1" }))

-- Selection screenshot: grim + slurp + save to Freeform/
bind("BIND_SCREENSHOT_AREA", "Screenshot selection", "SUPER + SHIFT + S", hl.dsp.exec_cmd("f=~/Pictures/Screenshots/Freeform/screenshot_$(date +%Y-%m-%d_%H-%M-%S).png; grim -g \"$(slurp)\" \"$f\" && wl-copy < \"$f\" && notify-send 'Screenshot' 'Saved & Copied' || notify-send -u critical 'Screenshot' 'Canceled'"))

-- Print screen: full screenshot
bind("BIND_SCREENSHOT_FULL", "Screenshot full screen", "Print", hl.dsp.exec_cmd("f=~/Pictures/Screenshots/Fullscreen/screenshot_$(date +%Y-%m-%d_%H-%M-%S).png; grim \"$f\" && wl-copy < \"$f\" && notify-send 'Screenshot' 'Saved & Copied' || notify-send -u critical 'Screenshot' 'Failed'"))

-- Color picker (copies hex to clipboard)
bind("BIND_COLOR_PICKER", "Pick a color", "SUPER + SHIFT + C", hl.dsp.exec_cmd("hyprpicker -a && notify-send \"Color picked\" \"$(wl-paste)\""))

-- Notifications
bind("BIND_NOTIFICATIONS", "Open notifications", "SUPER + N", hl.dsp.exec_cmd("$HOME/.local/bin/devdots notifications"))

-- QuickShelf app launcher
bind("BIND_LAUNCHER", "Open app launcher", "SUPER + space", hl.dsp.exec_cmd("$HOME/.local/bin/devdots app-shelf"))

-- Spotlight search (apps, commands, files, windows) - on-demand, no daemon
bind("BIND_SPOTLIGHT", "Open Spotlight", "ALT + space", hl.dsp.exec_cmd("$HOME/.local/bin/devdots system spotlight"))

-- Power menu
bind("BIND_POWER", "Open power menu", "SUPER + P", hl.dsp.exec_cmd("$HOME/.local/bin/devdots system power"))

-- Clipboard history
bind("BIND_CLIPBOARD", "Open clipboard history", "SUPER + V", hl.dsp.exec_cmd("$HOME/.local/bin/devdots system clipboard"))
bind("BIND_CLIPBOARD_DELETE", "Move clipboard entry to Trash", "SUPER + SHIFT + V", hl.dsp.exec_cmd("$HOME/.local/bin/devdots system clipboard-delete"))
bind("BIND_CLIPBOARD_WIPE", "Move clipboard history to Trash", "SUPER + ALT + V", hl.dsp.exec_cmd("$HOME/.local/bin/devdots system clipboard-wipe"))

-- Additional useful binds
bind("BIND_EXIT", "Exit Hyprland", "SUPER + CTRL + Q", hl.dsp.exit())
bind("BIND_FLOAT_ALTERNATE", "Toggle floating (alternate)", "SUPER + CTRL + F", hl.dsp.window.float({ action = "toggle" }))
bind("BIND_FLOAT", "Toggle floating", "SUPER + H", hl.dsp.window.float({ action = "toggle" }))
bind("BIND_SHELF", "Open shelf", "SUPER + D", hl.dsp.exec_cmd("$HOME/.local/bin/devdots shelf"))
bind("BIND_WOFI", "Open QuickShelf launcher (alternate)", "SUPER + SHIFT + space", hl.dsp.exec_cmd("$HOME/.local/bin/devdots app-shelf"))
bind("BIND_CHROMIUM", "Open Chromium", "SUPER + C", hl.dsp.exec_cmd("chromium"))

-- Config TUI (wallpaper fill/fit, animations/speed, dynamic theming)
-- Config TUI (wallpaper fill/fit, animations/speed, dynamic theming)
bind("BIND_CONFIG", "Open settings", "SUPER + ALT + C", hl.dsp.exec_cmd("$HOME/.local/bin/devdots config"))

-- QS app menu (select which app to launch)
bind("BIND_MENU", "Open QuickShelf menu", "SUPER + ALT + M", hl.dsp.exec_cmd("$HOME/.local/bin/devdots menu"))

-- Settings UI (config screen)
bind("BIND_CONFIG_ALTERNATE", "Open settings (alternate)", "SUPER + ALT + S", hl.dsp.exec_cmd("$HOME/.local/bin/devdots config"))

-- Image and App Shelf
bind("BIND_IMAGE_SHELF", "Open image shelf", "SUPER + ALT + H", hl.dsp.exec_cmd("$HOME/.local/bin/devdots shelf"))

-- Wallpaper selector
bind("BIND_WALLPAPER", "Pick wallpaper", "SUPER + SHIFT + W", hl.dsp.exec_cmd("~/.config/matugen/wallpaper-select.sh"))

-- Text select from image (OCR)
bind("BIND_OCR", "Select text from image", "SUPER + SHIFT + T", hl.dsp.exec_cmd("~/.config/matugen/ocr-select.sh"))
bind("BIND_STT", "Toggle speech to text", "SUPER + CTRL + T", hl.dsp.exec_cmd("$HOME/.local/bin/devdots stt"))

-- Multimedia keys (laptop keyboard)
bind("BIND_VOLUME_DOWN", "Volume down", "XF86AudioLowerVolume", hl.dsp.exec_cmd("wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-"),      { locked = true, repeating = true })
bind("BIND_VOLUME_UP", "Volume up", "XF86AudioRaiseVolume", hl.dsp.exec_cmd("wpctl set-volume -l 1 @DEFAULT_AUDIO_SINK@ 5%+"), { locked = true, repeating = true })
bind("BIND_VOLUME_MUTE", "Mute audio", "XF86AudioMute", hl.dsp.exec_cmd("wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle"),     { locked = true })
bind("BIND_MIC_MUTE", "Mute microphone", "XF86AudioMicMute", hl.dsp.exec_cmd("wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle"),   { locked = true })
bind("BIND_BRIGHTNESS_DOWN", "Brightness down", "XF86MonBrightnessDown", hl.dsp.exec_cmd("~/.config/waybar/scripts/brightness-adjust.sh down"), { locked = true, repeating = true })
bind("BIND_BRIGHTNESS_UP", "Brightness up", "XF86MonBrightnessUp", hl.dsp.exec_cmd("~/.config/waybar/scripts/brightness-adjust.sh up"),   { locked = true, repeating = true })
bind("BIND_MEDIA_PLAY", "Play or pause", "XF86AudioPlay", hl.dsp.exec_cmd("playerctl play-pause"), { locked = true })
bind("BIND_MEDIA_PAUSE", "Pause media", "XF86AudioPause", hl.dsp.exec_cmd("playerctl play-pause"), { locked = true })
bind("BIND_MEDIA_NEXT", "Next track", "XF86AudioNext", hl.dsp.exec_cmd("playerctl next"),       { locked = true })
bind("BIND_MEDIA_PREV", "Previous track", "XF86AudioPrev", hl.dsp.exec_cmd("playerctl previous"),   { locked = true })

-- Screen recording: SUPER+R / SUPER+SHIFT+R to start, SUPER+S to stop any
bind("BIND_RECORD_FULL", "Record full screen", "SUPER + R", hl.dsp.exec_cmd("~/.config/matugen/record-fullscreen.sh"))
bind("BIND_RECORD_REGION", "Record region", "SUPER + SHIFT + R", hl.dsp.exec_cmd("~/.config/matugen/record-region.sh"))
bind("BIND_RECORD_STOP", "Stop recording", "SUPER + S", hl.dsp.exec_cmd("pkill -x wf-recorder 2>/dev/null && notify-send 'Recording' 'Stopped'"))
