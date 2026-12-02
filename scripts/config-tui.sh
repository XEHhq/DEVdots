#!/usr/bin/env bash
# ============================================================
# DEVdots Config TUI - Bash TUI running inside kitty
# Edits settings in $XDG_CONFIG_HOME/devdots/settings.toml
# Writes hyprland variables to $XDG_CONFIG_HOME/hypr/devdots.conf
# ============================================================

SETTINGS="${XDG_CONFIG_HOME:-$HOME/.config}/devdots/settings.toml"
HYPR_CONF="${XDG_CONFIG_HOME:-$HOME/.config}/hypr/devdots.conf"

mkdir -p "$(dirname "$SETTINGS")"
mkdir -p "$(dirname "$HYPR_CONF")"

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

# --- ANSI color palette (DEVdots theme) ---
ESC=$'\e'
BG="${ESC}[48;2;22;13;17m"      # #160d11 - background
FG="${ESC}[38;2;248;228;223m"    # #f8e4df - text
ACC="${ESC}[38;2;212;100;120m"   # #d46478 - accent
MUT="${ESC}[38;2;212;168;162m"   # #d4a8a2 - muted
SEL_BG="${ESC}[48;2;53;24;44m"   # #35182c - selected bg
SEL_FG="${ESC}[38;2;248;228;223m" # #f8e4df - selected fg
RST="${ESC}[0m"
BOLD="${ESC}[1m"
HIDE="${ESC}[?25l"
SHOW="${ESC}[?25h"
CLEAR="${ESC}[2J"
HOME_CURSOR="${ESC}[H"

# Mouse protocol
MOUSE_ON="${ESC}[?1000h"
MOUSE_OFF="${ESC}[?1000l"

# --- Settings state ---
declare -A SETTINGS_MAP

# --- Menu items ---
# Each item: key|label|setting_key|type|option1|option2|...|tooltip
MENU_ITEMS=(
    "wallpaper.fill_mode|Wallpaper fill mode|wallpaper.fill_mode|cycle|fill|fit|stretch|center|tile|How the wallpaper image is scaled to fit the screen"
    "wallpaper.transition_type|Transition type|wallpaper.transition_type|cycle|grow|wipe|fade|Transition effect between wallpapers"
    "wallpaper.transition_duration|Transition duration (sec)|wallpaper.transition_duration|number|1|2|3|4|5|6|7|8|9|10|How long wallpaper transitions take in seconds"
    "animations.enabled|Animations enabled|animations.enabled|bool|true|false|Master switch for all Hyprland animations"
    "animations.speed|Animation speed|animations.speed|cycle|slow|normal|fast|Overall animation speed multiplier"
    "animations.window_animations|Window animations|animations.window_animations|bool|true|false|Enable/disable window open/close/move animations"
    "animations.border_animation|Border animation|animations.border_animation|bool|true|false|Enable/disable border color animation"
    "animations.workspace_animation|Workspace animation|animations.workspace_animation|bool|true|false|Enable/disable workspace switch animation"
    "ui.font_size|UI font size|ui.font_size|number|6|8|10|12|14|16|18|20|22|24|Terminal/UI font size in points"
    "ui.opacity|UI opacity|ui.opacity|number|0.2|0.3|0.4|0.5|0.6|0.7|0.8|0.9|1.0|Terminal/UI opacity (0.2 = very transparent, 1.0 = opaque)"
    "cache_daemon.enabled|Cache daemon enabled|cache_daemon.enabled|bool|true|false|Enable/disable matugen palette pre-generation daemon"
)

NUM_ITEMS=${#MENU_ITEMS[@]}
SELECTED=0
LAST_DRAWN=-1
NEEDS_REDRAW=1

get_item_label() {
    local idx="$1"
    echo "${MENU_ITEMS[$idx]}" | cut -d'|' -f2
}

get_item_setting() {
    local idx="$1"
    echo "${MENU_ITEMS[$idx]}" | cut -d'|' -f3
}

get_item_type() {
    local idx="$1"
    echo "${MENU_ITEMS[$idx]}" | cut -d'|' -f4
}

get_item_options() {
    local idx="$1"
    echo "${MENU_ITEMS[$idx]}" | cut -d'|' -f5-
}

get_item_tooltip() {
    local idx="$1"
    echo "${MENU_ITEMS[$idx]}" | cut -d'|' -f6-
}

get_val() {
    local key="$1"
    grep -E "^${key} = " "$SETTINGS" 2>/dev/null | head -1 | sed -E "s/^${key} = //; s/^\"//; s/\"$//" || echo ""
}

set_val() {
    local key="$1" val="$2"
    sed -i "s/^${key} = .*/${key} = \"${val}\"/" "$SETTINGS"
}

set_bool() {
    local key="$1" val="$2"
    sed -i "s/^${key} = .*/${key} = ${val}/" "$SETTINGS"
}

load_settings() {
    SETTINGS_MAP["wallpaper.fill_mode"]="$(get_val fill_mode)"
    SETTINGS_MAP["wallpaper.transition_type"]="$(get_val transition_type)"
    SETTINGS_MAP["wallpaper.transition_duration"]="$(get_val transition_duration)"
    SETTINGS_MAP["animations.enabled"]="$(get_val animations.enabled)"
    SETTINGS_MAP["animations.speed"]="$(get_val animations.speed)"
    SETTINGS_MAP["animations.window_animations"]="$(get_val animations.window_animations)"
    SETTINGS_MAP["animations.border_animation"]="$(get_val animations.border_animation)"
    SETTINGS_MAP["animations.workspace_animation"]="$(get_val animations.workspace_animation)"
    SETTINGS_MAP["ui.font_size"]="$(get_val ui.font_size)"
    SETTINGS_MAP["ui.opacity"]="$(get_val ui.opacity)"
    SETTINGS_MAP["cache_daemon.enabled"]="$(get_val cache_daemon.enabled)"
}

write_settings_file() {
    for item in "${MENU_ITEMS[@]}"; do
        local key
        skey="$(echo "$item" | cut -d'|' -f3)"
        local itype
        itype="$(echo "$item" | cut -d'|' -f4)"
        local val="${SETTINGS_MAP[$skey]}"
        case "$itype" in
            bool) set_bool "$skey" "$val" ;;
            *)    set_val "$skey" "$val" ;;
        esac
    done
}

write_hypr_conf() {
    local conf_file="$HYPR_CONF"
    mkdir -p "$(dirname "$conf_file")"
    {
        echo "# Generated by DEVdots Config TUI - DO NOT EDIT MANUALLY"
        echo "# Edit via 'devdots config' instead"
        echo ""
        for item in "${MENU_ITEMS[@]}"; do
            local skey
            skey="$(echo "$item" | cut -d'|' -f3)"
            local itype
            itype="$(echo "$item" | cut -d'|' -f4)"
            local val="${SETTINGS_MAP[$skey]}"
            case "$itype" in
                bool)
                    if [ "$val" = "true" ]; then
                        echo "hl.env(\"DEVDOTS_${skey//./_}\", \"1\")"
                    else
                        echo "hl.env(\"DEVDOTS_${skey//./_}\", \"0\")"
                    fi
                    ;;
                *)
                    echo "hl.env(\"DEVDOTS_${skey//./_}\", \"$val\")"
                    ;;
            esac
        done
    } > "$conf_file"
}

apply_settings() {
    write_settings_file
    write_hypr_conf
    hyprctl reload 2>/dev/null || true
}

draw_item() {
    local idx="$1"
    local label
    label="$(get_item_label "$idx")"
    local skey
    skey="$(get_item_setting "$idx")"
    local value
    value="$(get_current_value "$skey")"

    if [ "$idx" -eq "$SELECTED" ]; then
        echo -e "${SEL_BG}${SEL_FG}  > ${label}: ${value}  ${RST}"
    else
        echo -e "    ${FG}${label}:${MUT} ${value}${RST}"
    fi
}

draw_screen() {
    # Only redraw if selection changed or we need a full redraw
    if [ "$SELECTED" -eq "$LAST_DRAWN" ] && [ "$NEEDS_REDRAW" = "0" ]; then
        return
    fi

    echo -e "${CLEAR}${HOME_CURSOR}"
    echo -e "${ACC}${BOLD}╔═══════════════════════════════════════════════╗${RST}"
    echo -e "${ACC}${BOLD}║           DEVdots Config TUI           ║${RST}"
    echo -e "${ACC}${BOLD}╠════════════════════════════════════════════════╣$RST"
    echo -e "${ACC}${BOLD}║${RST} ${FG}${SETTINGS}${RST}"
    echo -e "${ACC}${BOLD}╠════════════════════════════════════════════════╣$RST"
    echo ""

    local i
    for ((i=0; i<NUM_ITEMS; i++)); do
        draw_item "$i"
    done

    echo ""
    echo -e "${ACC}${BOLD}╠═════════════════════════════════════════════════╣$RST"

    # Tooltip line
    local tooltip
    tooltip="$(get_item_tooltip "$SELECTED")"
    echo -e "${ACC}${BOLD}║$RST  ${MUT}▶ ${tooltip}${RST}"
    echo ""

    echo -e "${ACC}$BOLD║$RST ${FG}Controls:${MUT} ↑↓ Navigate  $FG Enter$MUT Select/Change  $FG q$MUT Quit$RST"
    echo -e "$ACC$BOLD╚════════════════════════════════════════════════╝$RST"

    LAST_DRAWN=$SELECTED
    NEEDS_REDRAW=0
}

# --- Mouse handling ---
# Mouse events come as ESC [ M <cb> <cx> <cy>
# cb: 32 = left click release, 35 = left click press

handle_mouse() {
    local cb cx cy
    cb=$(printf '%d' "'${1:0:1}")
    cx=$(printf '%d' "'${1:1:1}")
    cy=$(printf '%d' "'${1:2:1}")

    # Only left click press
    [ "$cb" -ne 35 ] && return

    # Convert to 0-based
    cx=$((cx - 33))
    cy=$((cy - 33))

    # Menu items start at row 6
    local item_row
    item_row=$((cy - 6))
    if [ "$item_row" -ge 0 ] && [ "$item_row" -lt "$NUM_ITEMS" ]; then
        SELECTED="$item_row"
        NEEDS_REDRAW=1
        local skey
        skey="$(get_item_setting "$SELECTED")"
        local itype
        itype="$(get_item_type "$SELECTED")"

        case "$itype" in
            bool)
                local cur
                cur="$(get_current_value "$skey")"
                if [ "$cur" = "true" ]; then
                    set_bool "$skey" "false"
                else
                    set_bool "$skey" "true"
                fi
                save_settings
                write_hypr_conf
                hyprctl reload 2>/dev/null || true
                ;;
            cycle|number)
                local opts
                opts="$(get_item_options "$SELECTED")"
                local -a opt_arr
                read -ra opt_arr <<< "$opts"
                local cur_val
                cur_val="$(get_current_value "$skey")"
                local found=-1
                local j
                for ((j=0; j<${#opt_arr[@]}; j++)); do
                    if [ "${opt_arr[$j]}" = "$cur_val" ]; then
                        found=$j
                        break
                    fi
                done
                if [ "$found" -ge 0 ]; then
                    local next
                    next=$(( (found + 1) % ${#opt_arr[@]} ))
                    set_current_value "$skey" "${opt_arr[$next]}"
                fi
                ;;
        esac
    fi
}

get_item_label() {
    local idx="$1"
    echo "${MENU_ITEMS[$idx]}" | cut -d'|' -f2
}

get_item_setting() {
    local idx="$1"
    echo "${MENU_ITEMS[$idx]}" | cut -d'|' -f3
}

get_item_type() {
    local idx="$1"
    echo "${MENU_ITEMS[$idx]}" | cut -d'|' -f4
}

get_item_options() {
    local idx="$1"
    echo "${MENU_ITEMS[$idx]}" | cut -d'|' -f5-
}

get_item_tooltip() {
    local idx="$1"
    echo "${MENU_ITEMS[$idx]}" | cut -d'|' -f6-
}

get_current_value() {
    local setting_key="$1"
    echo "${SETTINGS_MAP[$setting_key]}"
}

set_current_value() {
    local setting_key="$1" val="$2"
    SETTINGS_MAP["$setting_key"]="$val"
    save_settings
    write_hypr_conf
    hyprctl reload 2>/dev/null || true
}

# --- Main loop ---
run_tui() {
    load_settings

    echo -e "${HIDE}${MOUSE_ON}"

    while true; do
        draw_screen

        # Read input
        read -rsn1 key 2>/dev/null || true

        if [ "$key" = $'\e' ]; then
            read -rsn1 key2 2>/dev/null
            if [ "$key2" = '[' ]; then
                read -rsn1 key3 2>/dev/null
                case "$key3" in
                    A) # Up
                        SELECTED=$(( (SELECTED - 1 + NUM_ITEMS) % NUM_ITEMS ))
                        NEEDS_REDRAW=1
                        ;;
                    B) # Down
                        SELECTED=$(( (SELECTED + 1) % NUM_ITEMS ))
                        NEEDS_REDRAW=1
                        ;;
                    M) # Mouse event
                        read -rsn3 mouse_data 2>/dev/null
                        handle_mouse "$mouse_data"
                        ;;
                esac
            fi
        elif [ "$key" = '' ]; then
            # Enter key
            local skey
            skey="$(get_item_setting "$SELECTED")"
            local itype
            itype="$(get_item_type "$SELECTED")"

            case "$itype" in
                bool)
                    local cur
                    cur="$(get_current_value "$skey")"
                    if [ "$cur" = "true" ]; then
                        set_bool "$skey" "false"
                    else
                        set_bool "$skey" "true"
                    fi
                    save_settings
                    write_hypr_conf
                    hyprctl reload 2>/dev/null || true
                    ;;
                cycle|number)
                    local opts
                    opts="$(get_item_options "$SELECTED")"
                    local -a opt_arr
                    read -ra opt_arr <<< "$opts"
                    local cur_val
                    cur_val="$(get_current_value "$skey")"
                    local found=-1
                    local j
                    for ((j=0; j<${#opt_arr[@]}; j++)); do
                        if [ "${opt_arr[$j]}" = "$cur_val" ]; then
                            found=$j
                            break
                        fi
                    done
                    if [ "$found" -ge 0 ]; then
                        local next
                        next=$(( (found + 1) % ${#opt_arr[@]} ))
                        set_current_value "$skey" "${opt_arr[$next]}"
                    fi
                    ;;
            esac
        elif [ "$key" = 'q' ] || [ "$key" = 'Q' ]; then
            break
        fi
    done

    echo -e "${SHOW}${MOUSE_OFF}${RST}${CLEAR}${HOME_CURSOR}"
    echo -e "${FG}Settings saved.${RST}"
}

run_tui
