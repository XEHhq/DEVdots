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
DD_REPO="xehhq/DEVdots"

TAG="config-tui-dev"

CONFIG_SCREEN_BIN="devdots-config-screen-x86_64-unknown-linux-gnu"
IMAGE_SHELF_BIN="devdots-image-shelf-x86_64-unknown-linux-gnu"

mkdir -p "$BIN_DIR" "$CONFIG_DIR" "$DATA_DIR/images"

echo ":: Fetching QuickShelf and DEVdots binaries from GitHub Releases..."

TEMP_FILE="$(mktemp /tmp/quick-shelf-bin.XXXXXX)"
cleanup() { rm -f "$TEMP_FILE"; }
trap cleanup EXIT

fetch_success=false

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
        "$DEST_BIN" --version 2>/dev/null || true
        fetch_success=true
    else
        echo "   Could not fetch quick-shelf from $QS_REPO."
    fi
fi

# 2. Fetch config-screen binary from xehhq/DEVdots
CONFIG_SCREEN_DEST="$BIN_DIR/devdots-config-screen"
echo "   Trying $DD_REPO for devdots-config-screen..."

if ! curl -sf "https://api.github.com/repos/$DD_REPO" >/dev/null 2>&1; then
    echo "   $DD_REPO not found on GitHub, skipping."
else
    if try_https "$DD_REPO" "$TAG" "$CONFIG_SCREEN_BIN" || try_gh "$DD_REPO" "$TAG" "$CONFIG_SCREEN_BIN"; then
        chmod +x "$TEMP_FILE"
        mv "$TEMP_FILE" "$CONFIG_SCREEN_DEST"
        chmod +x "$CONFIG_SCREEN_DEST"
        echo "   devdots-config-screen installed successfully to $CONFIG_SCREEN_DEST"
    else
        echo "   Could not fetch devdots-config-screen from $DD_REPO."
    fi
fi

# 3. Fetch image-shelf binary from xehhq/DEVdots
IMAGE_SHELF_DEST="$BIN_DIR/devdots-image-shelf"
echo "   Trying $DD_REPO for devdots-image-shelf..."

if ! curl -sf "https://api.github.com/repos/$DD_REPO" >/dev/null 2>&1; then
    echo "   $DD_REPO not found on GitHub, skipping."
else
    if try_https "$DD_REPO" "$TAG" "$IMAGE_SHELF_BIN" || try_gh "$DD_REPO" "$TAG" "$IMAGE_SHELF_BIN"; then
        chmod +x "$TEMP_FILE"
        mv "$TEMP_FILE" "$IMAGE_SHELF_DEST"
        chmod +x "$IMAGE_SHELF_DEST"
        echo "   devdots-image-shelf installed successfully to $IMAGE_SHELF_DEST"
    else
        echo "   Could not fetch devdots-image-shelf from $DD_REPO."
    fi
fi

if [ "$fetch_success" = true ]; then
    echo "   Core binaries installed. Run 'dev setup' to complete installation."
    exit 0
fi

echo "   Could not fetch binaries from any configured repo."
echo "   Tried: $QS_REPO, $DD_REPO"
echo "   Ensure GitHub Actions build workflows have completed."
exit 1
