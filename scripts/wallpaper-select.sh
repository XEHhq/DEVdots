#!/bin/bash
# Wallpaper and palette backend for the QuickShelf selector.

CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}"
CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}"
source "$(dirname "${BASH_SOURCE[0]}")/palette-cache.sh"
LOG_DIR="$CACHE_DIR/matugen"
LOG_FILE="$LOG_DIR/wallpaper-select.log"

mkdir -p "$CACHE_DIR" "$THEME_CACHE" "$LOG_DIR"

alert() {
    local urgency="${2:-normal}"
    local title="$1"
    local msg="$3"
    echo "[$(date '+%Y-%m-%d %H:%M:%S')] [$urgency] $title${msg:+ - $msg}" >> "$LOG_FILE"
    echo "[wallpaper-select] $title${msg:+ - $msg}" >&2
    notify-send -u "$urgency" "$title" "$msg" 2>/dev/null || true
}

# ── Helper: set static wallpaper ─────────────────────────────────
set_static() (
    exec 9>"$CACHE_DIR/matugen/palette.lock"
    flock -x 9 || exit 1
    local img
    img="$(realpath -e -- "$1")" || exit 1

    if ! command -v matugen &>/dev/null; then
        alert "matugen not installed" critical
        exit 1
    fi

    # Stop any running live wallpaper first (awww can't override mpvpaper)
    pkill mpvpaper 2>/dev/null || true

    if command -v awww &>/dev/null; then
        if ! pgrep -x awww-daemon > /dev/null; then
            awww-daemon 9>&- &>/dev/null &
            sleep 0.5
        fi
        local mode transition duration origin
        local config_screen="${XDG_BIN_HOME:-$HOME/.local/bin}/devdots-config-screen"
        mode="$("$config_screen" get wallpaper_mode 2>/dev/null)" || mode="${DEVDOTS_WALLPAPER_MODE:-auto}"
        transition="$("$config_screen" get wallpaper_transition 2>/dev/null)" || transition="${DEVDOTS_WALLPAPER_TRANSITION:-grow}"
        duration="$("$config_screen" get wallpaper_duration 2>/dev/null)" || duration="${DEVDOTS_WALLPAPER_DURATION:-1}"
        origin="$("$config_screen" get wallpaper_position 2>/dev/null)" || origin="${DEVDOTS_WALLPAPER_POSITION:-center}"
        python3 "$(dirname "${BASH_SOURCE[0]}")/apply-wallpaper.py" \
            "$img" "$mode" "$transition" "$duration" "$origin" || return 1
    fi

    if ! palette_cache_apply "$img"; then
        alert "Theme generation failed" critical "Could not generate colors for this wallpaper"
        return 1
    fi

    printf '%s\n' "$img" > "$CACHE_DIR/current_wallpaper.txt"
    ln -sf "$img" "$CACHE_DIR/current_wallpaper.png"
    "$CONFIG_DIR/matugen/reload-theme.sh" || true

    if [ -x "${XDG_BIN_HOME:-$HOME/.local/bin}/devdots-config-screen" ]; then
        "${XDG_BIN_HOME:-$HOME/.local/bin}/devdots-config-screen" set wallpaper "$img" ||
            alert "Wallpaper settings could not be saved" normal
    fi
    alert "Theme updated" normal "Wallpaper and colors applied"

    # Restart waybar to pick up new config.jsonc and CSS
    if pgrep -x waybar > /dev/null; then
        pkill -x waybar 2>/dev/null || true
        sleep 0.3
        waybar 9>&- &>/dev/null &
    fi
)

# ── Helper: set live wallpaper ───────────────────────────────────
set_live() (
    exec 9>"$CACHE_DIR/matugen/palette.lock"
    flock -x 9 || exit 1
    local video="$1"

    if ! command -v mpvpaper &>/dev/null; then
        alert "mpvpaper not installed" critical "Install mpvpaper for live wallpapers"
        exit 1
    fi

    echo "$video" > "$CACHE_DIR/current_wallpaper.txt"

    pkill mpvpaper 2>/dev/null || true
    mpvpaper --fork -o "loop no-audio" '*' "$video" 9>&- >/dev/null 2>&1 || {
        alert "Live wallpaper could not start" critical "$(basename "$video")"
        return 1
    }

    if [ -x "${XDG_BIN_HOME:-$HOME/.local/bin}/devdots-config-screen" ]; then
        "${XDG_BIN_HOME:-$HOME/.local/bin}/devdots-config-screen" set wallpaper "" || true
    fi

    if command -v ffmpeg &>/dev/null && command -v matugen &>/dev/null; then
        local frame="$CACHE_DIR/live-frame.jpg"
        ffmpeg -i "$video" -vframes 1 "$frame" -y 2>/dev/null || true
        if [ -f "$frame" ]; then
            ln -sf "$frame" "$CACHE_DIR/current_wallpaper.png" 2>/dev/null || true
            if ! palette_cache_apply "$video" "$frame"; then
                alert "Theme generation failed" critical "Could not generate colors for this wallpaper"
                return 1
            fi
            "$CONFIG_DIR/matugen/reload-theme.sh" || true

            alert "Live wallpaper" normal "$(basename "$video")"

            # Restart waybar to pick up new config.jsonc and CSS
            if pgrep -x waybar > /dev/null; then
                pkill -x waybar 2>/dev/null || true
                sleep 0.3
                waybar 9>&- &>/dev/null &
            fi
        fi
    fi
)

refresh_colors() (
    exec 9>"$CACHE_DIR/matugen/palette.lock"
    flock -x 9 || exit 1
    local wallpaper image directory
    IFS= read -r wallpaper < "$CACHE_DIR/current_wallpaper.txt" || return 1
    image="$CACHE_DIR/current_wallpaper.png"
    [ -f "$image" ] || image="$wallpaper"
    directory=$(palette_cache_dir "$wallpaper") || return 1
    palette_cache_generate "$wallpaper" "$image" &&
        python3 "$CONFIG_DIR/matugen/generate-palette.py" --apply-cache "$directory" "$CONFIG_DIR/matugen/config.toml" &&
        "$CONFIG_DIR/matugen/reload-theme.sh"
)

# ── Entry point ──────────────────────────────────────────────────
if [[ ${1:-} == --help || ${1:-} == -h ]]; then
    printf '%s\n' "Usage: devdots wallpaper [PATH | --live | --video PATH | --refresh-colors]" \
        "Pick a wallpaper and regenerate desktop and Chromium browser colors."
elif [ $# -eq 1 ] && [ -f "$1" ]; then
    set_static "$1"
elif [ $# -eq 2 ] && [ "$1" = "--video" ] && [ -f "$2" ]; then
    video="$(realpath -e -- "$2")" || exit 1
    set_live "$video"
elif [ $# -eq 1 ] && [ "$1" = "--live" ]; then
    exec "${XDG_BIN_HOME:-$HOME/.local/bin}/devdots" system wallpaper-live
elif [ $# -eq 1 ] && [ "$1" = "--refresh-colors" ]; then
    refresh_colors
elif [ $# -eq 0 ]; then
    exec "${XDG_BIN_HOME:-$HOME/.local/bin}/devdots" system wallpaper
else
    echo "Wallpaper not found: $1" >&2
    exit 1
fi
