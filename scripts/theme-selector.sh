#!/bin/bash
# Rofi theme selector: pick a theme, then pick one of its wallpapers.
#
# Themes are directories under $WALLPAPER_DIR (default ~/Pictures/Wallpapers).
# The default theme is "matugen". Each theme directory holds the wallpapers
# for that theme; selecting one regenerates the full color scheme through
# wallpaper-select.sh, so the matugen pipeline stays the single code path.

CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}"
WALL_DIR="${WALLPAPER_DIR:-$HOME/Pictures/Wallpapers}"
CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}"
ROFI_THEME="$CONFIG_DIR/rofi/themes/wallpaper-grid.rasi"
ROFI_POWER="$CONFIG_DIR/rofi/themes/power.rasi"
LIVE_DIR="$WALL_DIR/live"
STATE_FILE="$CACHE_DIR/current_theme.txt"

DEFAULT_THEME="matugen"

alert() {
    local urgency="${2:-normal}"
    local title="$1"
    local msg="$3"
    notify-send -u "$urgency" "$title" "$msg" 2>/dev/null || true
    echo "[theme-selector] $title${msg:+ - $msg}" >&2
}

is_image() {
    case "${1,,}" in
        *.jpg|*.jpeg|*.png|*.webp) return 0 ;;
        *) return 1 ;;
    esac
}

list_themes() {
    # Theme names, one per line. "live" holds videos, not a theme.
    local d
    for d in "$WALL_DIR"/*/; do
        [ -d "$d" ] || continue
        local name
        name="$(basename "$d")"
        [ "$name" = "live" ] && continue
        echo "$name"
    done | LC_ALL=C sort
}

list_wallpapers() {
    local theme_dir="$1"
    find "$theme_dir" -maxdepth 1 -type f \
        \( -iname '*.jpg' -o -iname '*.jpeg' -o -iname '*.png' -o -iname '*.webp' \) | LC_ALL=C sort
}

first_wallpaper() {
    list_wallpapers "$1" | head -n1
}

current_theme() {
    [ -f "$STATE_FILE" ] && cat "$STATE_FILE"
}

set_theme() {
    mkdir -p "$CACHE_DIR"
    echo "$1" > "$STATE_FILE"
}

pick_theme() {
    local themes=()
    mapfile -t themes < <(list_themes)

    if [ ${#themes[@]} -eq 0 ]; then
        alert "No themes found" normal "Add theme directories under $WALL_DIR/<theme>/"
        return 1
    fi

    local selection
    selection=$(
        {
            for t in "${themes[@]}"; do
                local first
                first="$(first_wallpaper "$WALL_DIR/$t")"
                if [ -n "$first" ]; then
                    printf "%s\0icon\x1f%s\n" "$t" "$first"
                else
                    printf "%s\0icon\x1f%s\n" "$t" "$CONFIG_DIR/rofi/icons/static.svg"
                fi
            done
            printf "Custom wallpaper...\0icon\x1f%s\n" "$CONFIG_DIR/rofi/icons/static.svg"
        } | rofi -dmenu -i -p "Theme" -theme "$ROFI_POWER" -show-icons -theme-str 'listview { lines: 6; }'
    )

    case "$selection" in
        "Custom wallpaper...")
            "$CONFIG_DIR/matugen/wallpaper-select.sh"
            return $?
            ;;
        "") return 0 ;;
    esac

    if [ ! -d "$WALL_DIR/$selection" ]; then
        alert "Theme not found" critical "$selection"
        return 1
    fi

    pick_wallpaper "$selection"
}

pick_wallpaper() {
    local theme="$1"
    local theme_dir="$WALL_DIR/$theme"
    local images=()
    mapfile -t images < <(list_wallpapers "$theme_dir")

    if [ ${#images[@]} -eq 0 ]; then
        alert "Theme is empty" normal "Add images to $theme_dir"
        return 1
    fi

    local selection
    selection=$(
        {
            for img in "${images[@]}"; do
                printf "%s\0icon\x1f%s\n" "$(basename "$img")" "$img"
            done
            printf "Custom wallpaper...\0icon\x1f%s\n" "$CONFIG_DIR/rofi/icons/static.svg"
            printf "Back to themes\0icon\x1f%s\n" "$CONFIG_DIR/rofi/icons/cancel.svg"
        } | rofi -dmenu -i -p "$theme" -theme "$ROFI_THEME" -show-icons
    )

    case "$selection" in
        ""|"Back to themes")
            [ "$selection" = "Back to themes" ] && pick_theme
            return 0
            ;;
        "Custom wallpaper...")
            "$CONFIG_DIR/matugen/wallpaper-select.sh"
            if [ $? -eq 0 ]; then
                set_theme "custom"
            fi
            return 0
            ;;
    esac

    local target=""
    local img
    for img in "${images[@]}"; do
        if [ "$(basename "$img")" = "$selection" ]; then
            target="$img"
            break
        fi
    done

    if [ -z "$target" ]; then
        alert "Wallpaper not found" critical "$selection"
        return 1
    fi

    if "$CONFIG_DIR/matugen/wallpaper-select.sh" "$target"; then
        set_theme "$theme"
    fi
}

usage() {
    cat <<EOF
Usage: $0 [options]

  (no args)              Open the theme picker
  --theme <name>         Open the wallpaper picker for <name>
  --list-themes          Print theme names, one per line
  --list-wallpapers <n>  Print wallpaper files in theme <n>
  --current              Print the current theme, if any
  --help                 Show this help

Themes are directories under \$WALLPAPER_DIR (default ~/Pictures/Wallpapers).
The default theme is "$DEFAULT_THEME".
EOF
}

case "${1:-}" in
    "")
        pick_theme
        ;;
    --theme)
        [ -n "${2:-}" ] || { echo "Missing theme name" >&2; exit 1; }
        pick_wallpaper "$2"
        ;;
    --list-themes)
        list_themes
        ;;
    --list-wallpapers)
        [ -n "${2:-}" ] || { echo "Missing theme name" >&2; exit 1; }
        list_wallpapers "$WALL_DIR/$2"
        ;;
    --current)
        current_theme
        ;;
    --help|-h)
        usage
        ;;
    *)
        echo "Unknown option: $1" >&2
        usage >&2
        exit 1
        ;;
esac
