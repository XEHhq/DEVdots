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
CURSOR_HOME="${ESC}[H"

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
    echo -e "${CLEAR}${CURSOR_HOME}"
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

list_apps() {
    local data_dir
    local data_dirs=()
    IFS=: read -r -a data_dirs <<< "${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
    for data_dir in "${XDG_DATA_HOME:-$HOME/.local/share}" "${data_dirs[@]}"; do
        if [ -d "$data_dir/applications" ]; then
            find "$data_dir/applications" -maxdepth 1 -name '*.desktop' -printf '%f\n'
        fi
    done | LC_ALL=C sort -u
}

launch_app() {
    local desktop_id="$1"
    case "$desktop_id" in
        -*|*/*|"") echo "error: expected a desktop entry ID" >&2; return 1 ;;
    esac
    gtk-launch "${desktop_id%.desktop}"
}

desktop_dir() {
    local directory
    directory="$(xdg-user-dir DESKTOP 2>/dev/null)" || directory=
    printf '%s\n' "${directory:-$HOME/Desktop}"
}

list_files() {
    local directory
    directory="$(desktop_dir)"
    if [ -d "$directory" ]; then
        find "$directory" -mindepth 1 -maxdepth 1 -printf '%f\n' | LC_ALL=C sort
    fi
}

open_file() {
    case "$1" in
        */*|.|..|"") echo "error: expected a Desktop filename" >&2; return 1 ;;
    esac
    local path
    path="$(desktop_dir)/$1"
    if [ ! -e "$path" ]; then
        echo "error: file not found: $path" >&2
        return 1
    fi
    xdg-open "$path"
}

reload_theme() {
    "${XDG_CONFIG_HOME:-$HOME/.config}/matugen/reload-theme.sh"
}

execute_shelf_action() {
    local action="$1" choice
    case "$action" in
        launch)
            choice="$(list_apps | rofi -dmenu -p 'Launch app')" || return 0
            [ -z "$choice" ] || launch_app "$choice"
            ;;
        quick_app)
            rofi -show drun -p 'Apps' || return 0
            ;;
        desktop_files)
            choice="$(list_files | rofi -dmenu -p 'Desktop files')" || return 0
            [ -z "$choice" ] || open_file "$choice"
            ;;
        reload_theme)
            reload_theme
            notify-send -a "Quick Shelf" "Theme reloaded" 2>/dev/null || true
            ;;
        quit)
            exit 0
            ;;
    esac
}

run_cli() {
    case "$1:$#" in
        apps:1) list_apps ;;
        launch:2|quick-app:2) launch_app "$2" ;;
        files:1) list_files ;;
        open:2) open_file "$2" ;;
        reload-theme:1) reload_theme ;;
        --help:1|-h:1)
            echo "Usage: devdots app-shelf [apps | launch APP | quick-app APP | files | open FILE | reload-theme]"
            ;;
        *) echo "error: invalid arguments. Run devdots app-shelf --help" >&2; return 2 ;;
    esac
}

run_tui() {
    trap 'echo -e "${SHOW}${MOUSE_OFF}${RST}${CLEAR}${CURSOR_HOME}"' EXIT
    echo -e "${HIDE}${MOUSE_ON}"

    while true; do
        draw_screen

        read -rsn1 key 2>/dev/null || break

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

}

if [ "$#" -eq 0 ]; then
    run_tui
else
    run_cli "$@"
fi
