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

# Try repos in order: xehhq/DEVdots first, then bitzzzdev/DEVdots.
REPO_CANDIDATES=(
    "xehhq/DEVdots"
    "bitzzzdev/DEVdots"
)
TAG="config-tui-dev"

mkdir -p "$BIN_DIR" "$CONFIG_DIR" "$DATA_DIR/images"

echo ":: Fetching Quick Shelf binary from GitHub Releases..."

# Detect whether a GitHub repo is public or private.
# Uses the unauthenticated GitHub API; falls back to "public" on error.
is_private() {
    local repo="$1"
    if curl -sf "https://api.github.com/repos/$repo" 2>/dev/null | grep -q '"private":true'; then
        echo "true"
    else
        echo "false"
    fi
}

# Try HTTPS download from a specific repo/tag/asset name.
try_https() {
    local repo="$1" tag="$2" asset="$3"
    local urls=(
        "https://github.com/$repo/releases/download/$tag/$asset"
        "https://github.com/$repo/releases/latest/download/$asset"
    )
    local url
    for url in "${urls[@]}"; do
        if curl -fL --retry 2 --connect-timeout 10 "$url" -o "$TEMP_FILE" 2>/dev/null && [ -s "$TEMP_FILE" ]; then
            return 0
        fi
    done
    return 1
}

# Try gh CLI download from a specific repo/tag/asset name.
try_gh() {
    local repo="$1" tag="$2" asset="$3"
    if command -v gh >/dev/null 2>&1; then
        if gh release download "$tag" \
                -R "$repo" \
                -p "$asset" \
                -O "$TEMP_FILE" 2>/dev/null && [ -s "$TEMP_FILE" ]; then
            return 0
        fi
    fi
    return 1
}

TEMP_FILE="$(mktemp /tmp/quick-shelf-bin.XXXXXX)"
cleanup() {
    rm -f "$TEMP_FILE"
}
trap cleanup EXIT

fetch_success=false

for repo in "${REPO_CANDIDATES[@]}"; do
    local_visibility="$(is_private "$repo")"
    if [ "$local_visibility" = "private" ]; then
        # Private repo: use gh CLI (requires authentication).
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
    # Basic binary sanity check
    if file "$TEMP_FILE" | grep -qi "ELF.*executable"; then
        mv "$TEMP_FILE" "$DEST_BIN"
        chmod +x "$DEST_BIN"
        echo "   Quick Shelf binary installed successfully to $DEST_BIN"
        pkill -x quick-shelf 2>/dev/null || true
        if command -v notify-send >/dev/null 2>&1; then
            notify-send -a "Quick Shelf" -i "quick-shelf" "Quick Shelf" "quickShelf updated from GitHub Releases" 2>/dev/null || true
        fi
        "$DEST_BIN" --version 2>/dev/null || true
        exit 0
    else
        echo "   Warning: Downloaded file is not an ELF binary."
    fi
fi

echo "   Could not fetch binary from any configured repo."
echo "   Tried: ${REPO_CANDIDATES[*]}"
echo "   Ensure GitHub Actions build workflow has completed."
exit 1
