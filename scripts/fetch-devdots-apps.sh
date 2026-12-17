#!/bin/bash
# Install the two tested app builds for this exact DEVdots revision.
set -euo pipefail

repo_dir="$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd)"
repo="XEHhq/DEVdots"
bin_dir="${XDG_BIN_HOME:-$HOME/.local/bin}"
if ! revision="$(git -C "$repo_dir" rev-parse --verify HEAD 2>/dev/null)"; then
    echo "error: unable to identify the DEVdots checkout for the app download" >&2
    exit 1
fi
tag="devdots-apps-$revision"

mkdir -p "$bin_dir"
staging="$(mktemp -d "$bin_dir/.devdots-apps.XXXXXX")"
trap 'rm -rf "$staging"' EXIT

download() {
    local asset="$1"
    if curl -fsSL --retry 2 --connect-timeout 10 --max-time 45 \
        "https://github.com/$repo/releases/download/$tag/$asset" -o "$staging/$asset"; then
        return 0
    fi
    command -v gh >/dev/null 2>&1 &&
        gh release download "$tag" -R "$repo" -p "$asset" -O "$staging/$asset" --clobber
}

for app in devdots-config-screen devdots-image-shelf; do
    asset="$app-x86_64-unknown-linux-gnu"
    if ! download "$asset" || ! download "$asset.sha256"; then
        echo "error: $app build for ${revision:0:12} is unavailable" >&2
        exit 1
    fi
    expected="$(awk 'NR == 1 { print $1 }' "$staging/$asset.sha256")"
    actual="$(sha256sum "$staging/$asset" | cut -d ' ' -f 1)"
    if [ "$expected" != "$actual" ]; then
        echo "error: checksum mismatch for $app" >&2
        exit 1
    fi
    chmod 755 "$staging/$asset"
done

for app in devdots-config-screen devdots-image-shelf; do
    mv -fT "$staging/$app-x86_64-unknown-linux-gnu" "$bin_dir/$app"
done
echo "Installed DEVdots QuickShelf apps for ${revision:0:12}"
