#!/bin/bash
# Notify themed applications that colors changed
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}"

echo ":: Theme files updated..."

# Source environment variables from matugen
if [ -f "$CONFIG_DIR/matugen/env" ]; then
    source "$CONFIG_DIR/matugen/env"
elif [ -f "$CONFIG_DIR/wallust/env" ]; then
    source "$CONFIG_DIR/wallust/env"
fi

# Fix ~ not being expanded by qt6ct in color_scheme_path
if [ -f "$CONFIG_DIR/qt6ct/qt6ct.conf" ]; then
    sed -i "s|^color_scheme_path=~|color_scheme_path=$HOME|" "$CONFIG_DIR/qt6ct/qt6ct.conf" 2>/dev/null || true
fi

# --- SwayNC : reload CSS in-place ---
if pgrep -x swaync > /dev/null; then
    timeout --kill-after=1s 3s swaync-client --reload-css 2>/dev/null || true
    echo "   SwayNC CSS reloaded"
fi

# --- Hyprland border colors: update via keyword (compatible across all versions) ---
if command -v hyprctl &>/dev/null && [ -f "$CONFIG_DIR/hypr/colors.lua" ]; then
    c1=$(grep "color1" "$CONFIG_DIR/hypr/colors.lua" | head -1 | sed "s/.*= \"\(.*\)\",/\1/" || true)
    c4=$(grep "color4" "$CONFIG_DIR/hypr/colors.lua" | head -1 | sed "s/.*= \"\(.*\)\",/\1/" || true)
    c8=$(grep "color8" "$CONFIG_DIR/hypr/colors.lua" | head -1 | sed "s/.*= \"\(.*\)\",/\1/" || true)
    if [ -n "$c1" ] && [ -n "$c4" ]; then
        timeout --kill-after=1s 3s hyprctl keyword general:col.active_border "rgba(${c1}ee) rgba(${c4}ee) 45deg" &>/dev/null || true
    fi
    if [ -n "$c8" ]; then
        timeout --kill-after=1s 3s hyprctl keyword general:col.inactive_border "rgba(${c8}ee)" &>/dev/null || true
    fi
    echo "   Hyprland border colors updated"
fi

# Replacing the policy file notifies Chromium’s live Linux policy watcher.
if [ -r "$CONFIG_DIR/matugen/chromium-theme.json" ]; then
    color=$(python3 - "$CONFIG_DIR/matugen/chromium-theme.json" <<'BROWSER_COLOR'
import json
import re
import sys

with open(sys.argv[1], encoding="utf-8") as stream:
    color = json.load(stream).get("BrowserThemeColor", "")
if isinstance(color, str) and re.fullmatch(r"#[0-9a-fA-F]{6}", color):
    # Monochrome Matugen schemes can emit a light primary container even in dark mode.
    channels = [int(color[index:index + 2], 16) for index in (1, 3, 5)]
    print("#303030" if channels[0] == channels[1] == channels[2] and channels[0] > 0x30 else color)
BROWSER_COLOR
    )
    if [ -n "$color" ]; then
        if sudo -n /usr/local/bin/devdots-browser-color "$color"; then
            echo "   Chromium dark palette published (open browsers refresh automatically)"
        else
            echo "   Could not sync Chromium browser colors. Re-run devdots setup." >&2
        fi
    fi
fi

# Older QuickShelf builds exposed a reload command over IPC. A stale or
# unresponsive shelf must never hold the installer or wallpaper picker open.
if pgrep -x quick-shelf > /dev/null; then
    shelf=$(command -v quick-shelf || true)
    if [ -z "$shelf" ] && [ -x "$HOME/.local/bin/quick-shelf" ]; then
        shelf="$HOME/.local/bin/quick-shelf"
    fi
    if [ -n "$shelf" ] && timeout --kill-after=1s 2s "$shelf" --reload-style >/dev/null 2>&1; then
        echo "   QuickShelf CSS reloaded"
    fi
fi

echo ":: Theme reload complete!"
