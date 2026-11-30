#!/bin/bash
# ============================================================
# DEVdots Config TUI - rofi-based settings menu
# Edits settings in $XDG_CONFIG_HOME/devdots/settings.toml
# ============================================================
set -euo pipefail

SETTINGS="${XDG_CONFIG_HOME:-$HOME/.config}/devdots/settings.toml"

mkdir -p "$(dirname "$SETTINGS")"

# Initialize settings if not exist
if [ ! -f "$SETTINGS" ]; then
    cat > "$SETTINGS" <<'EOF'
[wallpaper]
fill_mode = "fill"
transition_type = "grow"
transition_duration = 1

[animations]
enabled = true
speed = "normal"
window_animations = true
border_animation = true
workspace_animation = true

[ui]
font_size = 10
opacity = 0.90

[cache_daemon]
enabled = true
EOF
fi

# Helper: get current value from settings.toml
get_val() {
    local key="$1"
    grep -E "^${key} = " "$SETTINGS" 2>/dev/null | head -1 | sed -E "s/^${key} = //; s/^\"//; s/\"$//"
}

# Helper: set value in settings.toml
set_val() {
    local key="$1" val="$2"
    sed -i "s/^${key} = .*/${key} = \"${val}\"/" "$SETTINGS"
}

# Helper: set boolean value
set_bool() {
    local key="$1" val="$2"
    sed -i "s/^${key} = .*/${key} = ${val}/" "$SETTINGS"
}

main_menu() {
    local choice
    choice=$(printf "Wallpaper fill mode\nTransition type\nTransition duration (sec)\nAnimations enabled\nAnimation speed\nWindow animations\nBorder animation\nWorkspace animation\nUI font size\nUI opacity\nCache daemon enabled\nSave & reload theme\nEdit settings.toml manually\nQuit" | rofi -dmenu -p "DEVdots Config")

    case "$choice" in
        "Wallpaper fill mode")
            local val
            val=$(printf "fill\nfit\nstretch\ncenter\ntile" | rofi -dmenu -p "Fill mode ($(get_val fill_mode))")
            [ -n "$val" ] && set_val fill_mode "$val"
            main_menu
            ;;
        "Transition type")
            local val
            val=$(printf "grow\nwipe\nfade" | rofi -dmenu -p "Transition ($(get_val transition_type))")
            [ -n "$val" ] && set_val transition_type "$val"
            main_menu
            ;;
        "Transition duration (sec)")
            local val
            val=$(printf "1\n2\n3\n4\n5\n6\n7\n8\n9\n10" | rofi -dmenu -p "Duration ($(get_val transition_duration))")
            [ -n "$val" ] && set_val transition_duration "$val"
            main_menu
            ;;
        "Animations enabled")
            local val
            val=$(printf "true\nfalse" | rofi -dmenu -p "Enabled ($(get_val animations.enabled))")
            [ -n "$val" ] && set_bool animations.enabled "$val"
            main_menu
            ;;
        "Animation speed")
            local val
            val=$(printf "slow\nnormal\nfast" | rofi -dmenu -p "Speed ($(get_val animations.speed))")
            [ -n "$val" ] && set_val animations.speed "$val"
            main_menu
            ;;
        "Window animations")
            local val
            val=$(printf "true\nfalse" | rofi -dmenu -p "Window ($(get_val animations.window_animations))")
            [ -n "$val" ] && set_bool animations.window_animations "$val"
            main_menu
            ;;
        "Border animation")
            local val
            val=$(printf "true\nfalse" | rofi -dmenu -p "Border ($(get_val animations.border_animation))")
            [ -n "$val" ] && set_bool animations.border_animation "$val"
            main_menu
            ;;
        "Workspace animation")
            local val
            val=$(printf "true\nfalse" | rofi -dmenu -p "Workspace ($(get_val animations.workspace_animation))")
            [ -n "$val" ] && set_bool animations.workspace_animation "$val"
            main_menu
            ;;
        "UI font size")
            local val
            val=$(printf "6\n8\n10\n12\n14\n16\n18\n20\n22\n24" | rofi -dmenu -p "Font size ($(get_val ui.font_size))")
            [ -n "$val" ] && sed -i "s/^font_size = .*/font_size = ${val}/" "$SETTINGS"
            main_menu
            ;;
        "UI opacity")
            local val
            val=$(printf "0.2\n0.3\n0.4\n0.5\n0.6\n0.7\n0.8\n0.9\n1.0" | rofi -dmenu -p "Opacity ($(get_val ui.opacity))")
            [ -n "$val" ] && sed -i "s/^opacity = .*/opacity = ${val}/" "$SETTINGS"
            main_menu
            ;;
        "Cache daemon enabled")
            local val
            val=$(printf "true\nfalse" | rofi -dmenu -p "Cache daemon ($(get_val cache_daemon.enabled))")
            [ -n "$val" ] && set_bool cache_daemon.enabled "$val"
            main_menu
            ;;
        "Save & reload theme")
            if [ -x ~/.config/matugen/reload-theme.sh ]; then
                ~/.config/matugen/reload-theme.sh
                notify-send -a "DEVdots" "Theme reloaded from new settings" 2>/dev/null || true
            else
                notify-send -a "DEVdots" "Settings saved. Run reload-theme.sh manually." 2>/dev/null || true
            fi
            main_menu
            ;;
        "Edit settings.toml manually")
            if command -v kitty >/dev/null 2>&1; then
                kitty -e vim "$SETTINGS" 2>/dev/null ||
                kitty -e nano "$SETTINGS" 2>/dev/null ||
                kitty -e vi "$SETTINGS" 2>/dev/null
            elif command -v nano >/dev/null 2>&1; then
                nano "$SETTINGS"
            elif command -v vim >/dev/null 2>&1; then
                vim "$SETTINGS"
            else
                vi "$SETTINGS"
            fi
            main_menu
            ;;
        "Quit"|"")
            exit 0
            ;;
    esac
}

main_menu
