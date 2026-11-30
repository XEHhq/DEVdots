#!/bin/bash
# ============================================================
# DEVdots Config TUI - Bash TUI running inside kitty
# Edits settings in $XDG_CONFIG_HOME/devdots/settings.toml
# Runs in a 1:1 kitty window with mouse support
# ============================================================
set -euo pipefail

# --- Color palette (DEVdots theme colors) ---
# Background
BG='\e[48;2;22;13;17m'      # #160d11 - dark background
# Foreground
FG='\e[38;2;248;228;223m'    # #f8e4df - light text
# Accent (primary)
ACC='\e[38;2;212;100;120m'   # #d46478 - primary accent
# Muted (secondary text)
MUT='\e[38;2;212;168;162m'   # #d4a8a2 - muted text
# Selected (highlight)
SEL='\e[48;2;53;24;44m\e[38;2;248;228;223m' # #35182c bg, #f8e4df fg
# Reset
RST='\e[0m'
# Bold
BOLD='\e[1m'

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

# Clear screen and draw header
draw_header() {
    clear
    echo -e "${ACC}${BOLD}═══════════════════════════════════════════${RST}"
    echo -e "${ACC}${BOLD}           DEVdots Config TUI${RST}"
    echo -e "${ACC}${BOLD}═══════════════════════════════════════════${RST}"
    echo ""
    echo -e "${FG}Settings file:${MUT} $SETTINGS${RST}"
    echo ""
}

# Main menu
main_menu() {
    local choice
    while true; do
        draw_header
        echo -e "${ACC}${BOLD}Main Menu:${RST}"
        echo ""
        echo -e "  ${SEL}1)${RST} ${FG}Wallpaper fill mode${MUT} ($(get_val fill_mode))${RST}"
        echo -e "  ${SEL}2)${RST} ${FG}Transition type${MUT} ($(get_val transition_type))${RST}"
        echo -e "  ${SEL}3)${RST} ${FG}Transition duration (sec)${MUT} ($(get_val transition_duration))${RST}"
        echo -e "  ${SEL}4)${RST} ${FG}Animations enabled${MUT} ($(get_val animations.enabled))${RST}"
        echo -e "  ${SEL}5)${RST} ${FG}Animation speed${MUT} ($(get_val animations.speed))${RST}"
        echo -e "  ${SEL}6)${RST} ${FG}Window animations${MUT} ($(get_val animations.window_animations))${RST}"
        echo -e "  ${SEL}7)${RST} ${FG}Border animation${MUT} ($(get_val animations.border_animation))${RST}"
        echo -e "  ${SEL}8)${RST} ${FG}Workspace animation${MUT} ($(get_val animations.workspace_animation))${RST}"
        echo -e "  ${SEL}9)${RST} ${FG}UI font size${MUT} ($(get_val ui.font_size))${RST}"
        echo -e "  ${SEL}10)${RST} ${FG}UI opacity${MUT} ($(get_val ui.opacity))${RST}"
        echo -e "  ${SEL}11)${RST} ${FG}Cache daemon enabled${MUT} ($(get_val cache_daemon.enabled))${RST}"
        echo -e "  ${SEL}12)${RST} ${FG}Save & reload theme${RST}"
        echo -e "  ${SEL}13)${RST} ${FG}Edit settings.toml manually${RST}"
        echo -e "  ${SEL}q)${RST} ${FG}Quit${RST}"
        echo ""
        echo -e "${MUT}Use number keys or mouse click on option. Press q to quit.${RST}"
        echo ""
        echo -ne "${ACC}Choice:${RST} "
        read -r choice

        case "$choice" in
            1)
                submenu_wallpaper_fill_mode
                ;;
            2)
                submenu_transition_type
                ;;
            3)
                submenu_transition_duration
                ;;
            4)
                toggle_bool "animations.enabled" "Animations enabled"
                ;;
            5)
                submenu_animation_speed
                ;;
            6)
                toggle_bool "animations.window_animations" "Window animations"
                ;;
            7)
                toggle_bool "animations.border_animation" "Border animation"
                ;;
            8)
                toggle_bool "animations.workspace_animation" "Workspace animation"
                ;;
            9)
                submenu_font_size
                ;;
            10)
                submenu_opacity
                ;;
            11)
                toggle_bool "cache_daemon.enabled" "Cache daemon enabled"
                ;;
            12)
                save_and_reload
                ;;
            13)
                edit_settings_manual
                ;;
            q|Q)
                echo -e "${FG}Goodbye!${RST}"
                exit 0
                ;;
            *)
                echo -e "${ACC}Invalid choice. Press Enter to continue.${RST}"
                read -r
                ;;
        esac
    done
}

# ---- Submenus ----

submenu_wallpaper_fill_mode() {
    while true; do
        draw_header
        echo -e "${ACC}${BOLD}Wallpaper Fill Mode${RST}"
        echo -e "${MUT}Current: $(get_val fill_mode)${RST}"
        echo ""
        echo -e "  ${SEL}1)${RST} fill"
        echo -e "  ${SEL}2)${RST} fit"
        echo -e "  ${SEL}3)${RST} stretch"
        echo -e "  ${SEL}4)${RST} center"
        echo -e "  ${SEL}5)${RST} tile"
        echo -e "  ${SEL}b)${RST} Back"
        echo ""
        echo -ne "${ACC}Choice:${RST} "
        read -r choice
        case "$choice" in
            1) set_val fill_mode "fill" ;;
            2) set_val fill_mode "fit" ;;
            3) set_val fill_mode "stretch" ;;
            4) set_val fill_mode "center" ;;
            5) set_val fill_mode "tile" ;;
            b|B) return ;;
            *) echo -e "${ACC}Invalid choice.${RST}"; sleep 0.5 ;;
        esac
    done
}

submenu_transition_type() {
    while true; do
        draw_header
        echo -e "${ACC}${BOLD}Transition Type${RST}"
        echo -e "${MUT}Current: $(get_val transition_type)${RST}"
        echo ""
        echo -e "  ${SEL}1)${RST} grow"
        echo -e "  ${SEL}2)${RST} wipe"
        echo -e "  ${SEL}3)${RST} fade"
        echo -e "  ${SEL}b)${RST} Back"
        echo ""
        echo -ne "${ACC}Choice:${RST} "
        read -r choice
        case "$choice" in
            1) set_val transition_type "grow" ;;
            2) set_val transition_type "wipe" ;;
            3) set_val transition_type "fade" ;;
            b|B) return ;;
            *) echo -e "${ACC}Invalid choice.${RST}"; sleep 0.5 ;;
        esac
    done
}

submenu_transition_duration() {
    while true; do
        draw_header
        echo -e "${ACC}${BOLD}Transition Duration${RST}"
        echo -e "${MUT}Current: $(get_val transition_duration) sec${RST}"
        echo ""
        echo -e "  ${SEL}1)${RST} 1s"
        echo -e "  ${SEL}2)${RST} 2s"
        echo -e "  ${SEL}3)${RST} 3s"
        echo -e "  ${SEL}4)${RST} 4s"
        echo -e "  ${SEL}5)${RST} 5s"
        echo -e "  ${SEL}b)${RST} Back"
        echo ""
        echo -ne "${ACC}Choice:${RST} "
        read -r choice
        case "$choice" in
            1) set_val transition_duration "1" ;;
            2) set_val transition_duration "2" ;;
            3) set_val transition_duration "3" ;;
            4) set_val transition_duration "4" ;;
            5) set_val transition_duration "5" ;;
            b|B) return ;;
            *) echo -e "${ACC}Invalid choice.${RST}"; sleep 0.5 ;;
        esac
    done
}

submenu_animation_speed() {
    while true; do
        draw_header
        echo -e "${ACC}${BOLD}Animation Speed${RST}"
        echo -e "${MUT}Current: $(get_val animations.speed)${RST}"
        echo ""
        echo -e "  ${SEL}1)${RST} slow"
        echo -e "  ${SEL}2)${RST} normal"
        echo -e "  ${SEL}3)${RST} fast"
        echo -e "  ${SEL}b)${RST} Back"
        echo ""
        echo -ne "${ACC}Choice:${RST} "
        read -r choice
        case "$choice" in
            1) set_val animations.speed "slow" ;;
            2) set_val animations.speed "normal" ;;
            3) set_val animations.speed "fast" ;;
            b|B) return ;;
            *) echo -e "${ACC}Invalid choice.${RST}"; sleep 0.5 ;;
        esac
    done
}

submenu_font_size() {
    while true; do
        draw_header
        echo -e "${ACC}${BOLD}UI Font Size${RST}"
        echo -e "${MUT}Current: $(get_val ui.font_size)${RST}"
        echo ""
        echo -e "  ${SEL}1)${RST} 6pt"
        echo -e "  ${SEL}2)${RST} 8pt"
        echo -e "  ${SEL}3)${RST} 10pt"
        echo -e "  ${SEL}4)${RST} 12pt"
        echo -e "  ${SEL}5)${RST} 14pt"
        echo -e "  ${SEL}6)${RST} 16pt"
        echo -e "  ${SEL}7)${RST} 18pt"
        echo -e "  ${SEL}8)${RST} 20pt"
        echo -e "  ${SEL}b)${RST} Back"
        echo ""
        echo -ne "${ACC}Choice:${RST} "
        read -r choice
        case "$choice" in
            1) sed -i "s/^font_size = .*/font_size = 6/" "$SETTINGS" ;;
            2) sed -i "s/^font_size = .*/font_size = 8/" "$SETTINGS" ;;
            3) sed -i "s/^font_size = .*/font_size = 10/" "$SETTINGS" ;;
            4) sed -i "s/^font_size = .*/font_size = 12/" "$SETTINGS" ;;
            5) sed -i "s/^font_size = .*/font_size = 14/" "$SETTINGS" ;;
            6) sed -i "s/^font_size = .*/font_size = 16/" "$SETTINGS" ;;
            7) sed -i "s/^font_size = .*/font_size = 18/" "$SETTINGS" ;;
            8) sed -i "s/^font_size = .*/font_size = 20/" "$SETTINGS" ;;
            b|B) return ;;
            *) echo -e "${ACC}Invalid choice.${RST}"; sleep 0.5 ;;
        esac
    done
}

submenu_opacity() {
    while true; do
        draw_header
        echo -e "${ACC}${BOLD}UI Opacity${RST}"
        echo -e "${MUT}Current: $(get_val ui.opacity)${RST}"
        echo ""
        echo -e "  ${SEL}1)${RST} 0.2"
        echo -e "  ${SEL}2)${RST} 0.3"
        echo -e "  ${SEL}3)${RST} 0.4"
        echo -e "  ${SEL}4)${RST} 0.5"
        echo -e "  ${SEL}5)${RST} 0.6"
        echo -e "  ${SEL}6)${RST} 0.7"
        echo -e "  ${SEL}7)${RST} 0.8"
        echo -e "  ${SEL}8)${RST} 0.9"
        echo -e "  ${SEL}9)${RST} 1.0"
        echo -e "  ${SEL}b)${RST} Back"
        echo ""
        echo -ne "${ACC}Choice:${RST} "
        read -r choice
        case "$choice" in
            1) sed -i "s/^opacity = .*/opacity = 0.2/" "$SETTINGS" ;;
            2) sed -i "s/^opacity = .*/opacity = 0.3/" "$SETTINGS" ;;
            3) sed -i "s/^opacity = .*/opacity = 0.4/" "$SETTINGS" ;;
            4) sed -i "s/^opacity = .*/opacity = 0.5/" "$SETTINGS" ;;
            5) sed -i "s/^opacity = .*/opacity = 0.6/" "$SETTINGS" ;;
            6) sed -i "s/^opacity = .*/opacity = 0.7/" "$SETTINGS" ;;
            7) sed -i "s/^opacity = .*/opacity = 0.8/" "$SETTINGS" ;;
            8) sed -i "s/^opacity = .*/opacity = 0.9/" "$SETTINGS" ;;
            9) sed -i "s/^opacity = .*/opacity = 1.0/" "$SETTINGS" ;;
            b|B) return ;;
            *) echo -e "${ACC}Invalid choice.${RST}"; sleep 0.5 ;;
        esac
    done
}

toggle_bool() {
    local key="$1" label="$2"
    local cur
    cur=$(get_val "$key")
    if [ "$cur" = "true" ]; then
        set_bool "$key" "false"
    else
        set_bool "$key" "true"
    fi
}

save_and_reload() {
    if [ -x ~/.config/matugen/reload-theme.sh ]; then
        ~/.config/matugen/reload-theme.sh
        notify-send -a "DEVdots" "Theme reloaded from new settings" 2>/dev/null || true
    else
        notify-send -a "DEVdots" "Settings saved. Run reload-theme.sh manually." 2>/dev/null || true
    fi
}

edit_settings_manual() {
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
}

# Run
main_menu
