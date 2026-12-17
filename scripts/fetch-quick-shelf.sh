#!/bin/bash
# ============================================================
# Fetch Precompiled Binaries from GitHub Releases
# ============================================================
set -euo pipefail

BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/quick/shelf"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/quick-shelf"
TARGET_NAME="quick-shelf-x86_64-unknown-linux-gnu"
DEST_BIN="$BIN_DIR/quick-shelf"

# QuickShelf binary from xehhq/quickShelf
QS_REPO="xehhq/quickShelf"
# DEVdots app binaries from xehhq/DEVdots

TAG="config-tui-dev"


mkdir -p "$BIN_DIR" "$CONFIG_DIR" "$DATA_DIR/images"

echo ":: Fetching QuickShelf and DEVdots binaries from GitHub Releases..."

TEMP_FILE="$(mktemp /tmp/quick-shelf-bin.XXXXXX)"
cleanup() { rm -f "$TEMP_FILE"; }
trap cleanup EXIT

# Try downloading a specific repo/tag/asset via HTTPS.
# Returns 0 if a valid ELF binary was downloaded.
try_https() {
    local repo="$1" tag="$2" asset="$3"
    local url
    for url in \
        "https://github.com/$repo/releases/download/$tag/$asset" \
        "https://github.com/$repo/releases/latest/download/$asset"; do
        if curl -fL --retry 2 --connect-timeout 10 \
               -o "$TEMP_FILE" "$url" 2>/dev/null; then
            # Accept only if it's a real ELF binary (not a 404 HTML page).
            if [ -s "$TEMP_FILE" ] && file "$TEMP_FILE" 2>/dev/null | grep -qi "ELF.*executable"; then
                return 0
            fi
        fi
    done
    return 1
}

# Try gh CLI download (for private repos).
try_gh() {
    local repo="$1" tag="$2" asset="$3"
    if command -v gh >/dev/null 2>&1; then
        if gh release download "$tag" \
                -R "$repo" \
                -p "$asset" \
                -O "$TEMP_FILE" 2>/dev/null \
           && [ -s "$TEMP_FILE" ]; then
            return 0
        fi
    fi
    return 1
}

# 1. Fetch QuickShelf binary from xehhq/quickShelf
echo "   Trying $QS_REPO for quick-shelf..."

if ! curl -sf "https://api.github.com/repos/$QS_REPO" >/dev/null 2>&1; then
    echo "   $QS_REPO not found on GitHub, skipping."
else
    if try_https "$QS_REPO" "$TAG" "$TARGET_NAME" || try_gh "$QS_REPO" "$TAG" "$TARGET_NAME"; then
        chmod +x "$TEMP_FILE"
        mv "$TEMP_FILE" "$DEST_BIN"
        chmod +x "$DEST_BIN"
        echo "   Quick Shelf binary installed successfully to $DEST_BIN"
    else
        echo "   Could not fetch quick-shelf from $QS_REPO."
    fi
fi

# The DEVdots apps have a separate build for each dotfiles revision.
"$(dirname "$(readlink -f "$0")")/fetch-devdots-apps.sh"
