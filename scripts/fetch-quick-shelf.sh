#!/bin/bash
# ============================================================
# Fetch Precompiled Quick Shelf Binary from GitHub Release
# ============================================================
set -euo pipefail

BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/quick/shelf"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/quick-shelf"
TARGET_NAME="quick-shelf-x86_64-unknown-linux-gnu"
DEST_BIN="$BIN_DIR/quick-shelf"

# Try repos in priority order: xehhq/DEVdots first, then bitzzzdev/DEVdots
REPO_CANDIDATES=(
    "xehhq/quickShelf"
)
TAG="config-tui-dev"

mkdir -p "$BIN_DIR" "$CONFIG_DIR" "$DATA_DIR/images"

echo ":: Fetching Quick Shelf binary from GitHub Releases..."

TEMP_FILE="$(mktemp /tmp/quick-shelf-bin.XXXXXX)"
cleanup() { rm -f "$TEMP_FILE"; }
trap cleanup EXIT

fetch_success=false

# Try downloading the QuickShelf binary from xehhq/quickShelf releases via HTTPS.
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

for repo in "${REPO_CANDIDATES[@]}"; do
    echo "   Trying $repo..."

    # Check if repo exists on GitHub at all (skip non-existent repos quickly).
    if ! curl -sf "https://api.github.com/repos/$repo" >/dev/null 2>&1; then
        echo "   $repo not found on GitHub, skipping."
        continue
    fi

    # Determine if public or private.
    if curl -sf "https://api.github.com/repos/$repo" 2>/dev/null | grep -q '"private":true'; then
        # Private repo: use gh CLI.
        if try_gh "$repo" "$TAG" "$TARGET_NAME"; then
            fetch_success=true
            break
        fi
    else
        # Public repo: try plain HTTPS first.
        if try_https "$repo" "$TAG" "$TARGET_NAME"; then
            fetch_success=true
            break
        fi
    fi
done

if [ "$fetch_success" = true ] && [ -s "$TEMP_FILE" ]; then
    chmod +x "$TEMP_FILE"
    mv "$TEMP_FILE" "$DEST_BIN"
    chmod +x "$DEST_BIN"
    echo "   Quick Shelf binary installed successfully to $DEST_BIN"
    pkill -x quick-shelf 2>/dev/null || true
    if command -v notify-send >/dev/null 2>&1; then
        notify-send -a "Quick Shelf" -i "quick-shelf" "Quick Shelf" "Quick Shelf updated from GitHub Releases" 2>/dev/null || true
    fi
    "$DEST_BIN" --version 2>/dev/null || true
    exit 0
fi

echo "   Could not fetch binary from any configured repo."
echo "   Tried: xehhq/quickShelf"
echo "   Ensure GitHub Actions build workflow has completed."
exit 1
