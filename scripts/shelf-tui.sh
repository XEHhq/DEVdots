#!/bin/bash
# ============================================================
# DEVdots Shelf TUI - rofi-based app launcher popup
# Acts as a simple shelf: launch apps, add shortcuts, view items
# ============================================================
set -euo pipefail

ROFI="rofi -dmenu -p"

shelf_menu() {
    local choice
    choice=$(printf "Launch Application\nQuick App Grid\nView Desktop Files\nReload Theme\nQuit" | rofi -dmenu -p "Quick Shelf")

    case "$choice" in
        "Launch Application")
            local app
            app=$(ls /usr/share/applications/ | sed 's/.desktop$//' | sort | rofi -dmenu -p "Launch app")
            [ -n "$app" ] && gtk-launch "$app" 2>/dev/null || true
            shelf_menu
            ;;
        "Quick App Grid")
            # Show a grid-like app picker using rofi -show drun
            rofi -show drun -p "Apps" 2>/dev/null || true
            shelf_menu
            ;;
        "View Desktop Files")
            local f
            f=$(ls ~/Desktop/ 2>/dev/null | rofi -dmenu -p "Desktop files")
            [ -n "$f" ] && xdg-open "~/Desktop/$f" 2>/dev/null || true
            shelf_menu
            ;;
        "Reload Theme")
            if [ -x ~/.config/matugen/reload-theme.sh ]; then
                ~/.config/matugen/reload-theme.sh
                notify-send -a "Quick Shelf" "Theme reloaded" 2>/dev/null || true
            fi
            shelf_menu
            ;;
        "Quit"|"")
            exit 0
            ;;
    esac
}

shelf_menu
