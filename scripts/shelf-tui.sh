#!/usr/bin/env bash
# ============================================================
# DEVdots Shelf TUI - Bash TUI running inside kitty
# Launch apps, quick app grid, view desktop files, reload theme
# ============================================================
set -euo pipefail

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
HOME="${ESC}[H"

# Mouse protocol
MOUSE_ON="${ESC}[?1000h"
MOUSE_OFF="${ESC}[?1000l"

# --- Menu items ---
MENU_ITEMS=(
    "Launch Application|Launch an application from /usr/share/applications|launch"
    "Quick App Grid|Quick app picker (rofi -show drun)|quick_app"
    "View Desktop Files|Browse files on Desktop|desktop_files"
    "Reload Theme|Reload theme from current wallpaper|reload_theme"
    "Quit|Quit the shelf|quit"
)

NUM_ITEMS=${#MENU_ITEMS[@]}
SELECTED=0

get_item_label() {
    local idx="$1"
    echo "${MENU_ITEMS[$idx]}" | cut -d'|' -f2
}

get_item_action() {
    local idx="$1"
    echo "${MENU_ITEMS[$idx]}" | cut -d'|' -f3
}

draw_item() {
    local idx="$1"
    local label
    label="$(get_item_label "$idx")"

    if [ "$idx" -eq "$SELECTED" ]; then
        echo -e "${SEL_BG}${SEL_FG}  > ${label}  ${RST}"
    else
        echo -e "    ${FG}${label}${RST}"
    fi
}

draw_screen() {
    echo -e "${CLEAR}${HOME}"
    echo -e "${ACC}${BOLD}╔════════════════════════════════════════════════╗${RST}"
    echo -e "${ACC}${BOLD}║           Quick Shelf TUI            ║${RST}"
    echo -e "${ACC}${BOLD}╠════════════════════════════════════════════════╣$RST"
    echo -e "${ACC}${BOLD}║$RST $FG$MUT$RST"
    echo -e "${ACC}$BOLD╠════════════════════════════════════════════════╣$RST"
    echo ""

    local i
    for ((i=0; i<NUM_ITEMS; i++)); do
        draw_item "$i"
    done

    echo ""
    echo -e "${ACC}${BOLD}╠════════════════════════════════════════════════╣$RST"
    echo -e "${ACC}$BOLD║$RST $FG Controls:$MUT ↑↓ Navigate  $FG Enter$MUT Select  $FG q$MUT Quit$RST"
    echo -e "${ACC}$BOLD╚════════════════════════════════════════════════╝$RST"
}

handle_mouse() {
    local cb cx cy
    cb=$(printf '%d' "'${1:0:1}")
    cx=$(printf '%d' "'${1:1:1}")
    cy=$(printf '%d' "'${1:2:1}")

    [ "$cb" -ne 35 ] && return

    cx=$((cx - 33))
    cy=$((cy - 33))

    local item_row
    item_row=$((cy - 6))
    if [ "$item_row" -ge 0 ] && [ "$item_row" -lt "$NUM_ITEMS" ]; then
        SELECTED="$item_row"
        local action
        action="$(get_item_action "$SELECTED")"
        execute_shelf_action "$action"
    fi
}

execute_shelf_action() {
    local action="$1"
    case "$action" in
        launch)
            local apps
            apps="$(ls /usr/share/applications/ | sed 's/.desktop$//' | sort)"
            local choice
            choice="$(echo "$apps" | rofi -dmenu -p "Launch app")"
            if [ -n "$choice" ]; then
                gtk-launch "$choice" 2>/dev/null || true
            fi
            ;;
        quick_app)
            rofi -show drun -p "Apps" 2>/dev/null || true
            ;;
        desktop_files)
            local files
            files="$(ls ~/Desktop/ 2>/dev/null | sort)"
            if [ -n "$files" ]; then
                local choice
                choice="$(echo "$files" | rofi -dmenu -p "Desktop files")"
                if [ -n "$choice" ]; then
                    xdg-open "~/Desktop/$choice" 2>/dev/null || true
                fi
            fi
            ;;
        reload_theme)
            if [ -x ~/.config/matugen/reload-theme.sh ]; then
                ~/.config/matugen/reload-theme.sh
                notify-send -a "Quick Shelf" "Theme reloaded" 2>/dev/null || true
            fi
            ;;
        quit)
            exit 0
            ;;
    esac
}

run_tui() {
    echo -e "${HIDE}${MOUSE_ON}"

    while true; do
        draw_screen

        read -rsn1 key 2>/dev/null

        if [ "$key" = $'\e' ]; then
            read -rsn1 key2 2>/dev/null
            if [ "$key2" = '[' ]; then
                read -rsn1 key3 2>/dev/null
                case "$key3" in
                    A) # Up
                        SELECTED=$(( (SELECTED - 1 + NUM_ITEMS) % NUM_ITEMS ))
                        ;;
                    B) # Down
                        SELECTED=$(( (SELECTED + 1) % NUM_ITEMS ))
                        ;;
                    M) # Mouse event
                        read -rsn3 mouse_data 2>/dev/null
                        handle_mouse "$mouse_data"
                        ;;
                esac
            fi
        elif [ "$key" = '' ]; then
            # Enter key
            execute_shelf_action "$(get_item_action "$SELECTED")"
        elif [ "$key" = 'q' ] || [ "$key" = 'Q' ]; then
            break
        fi
    done

    echo -e "${SHOW}${MOUSE_OFF}${RST}${CLEAR}${HOME}"
}

run_tui
