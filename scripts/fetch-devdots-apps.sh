#!/bin/bash
# Install the two tested app builds for this exact DEVdots revision.
set -euo pipefail

repo_dir="$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd)"
repo="XEHhq/DEVdots"
source "$repo_dir/scripts/download-release-asset.sh"
bin_dir="${XDG_BIN_HOME:-$HOME/.local/bin}"
if ! revision="$(git -C "$repo_dir" rev-parse --verify HEAD 2>/dev/null)"; then
    echo "error: unable to identify the DEVdots checkout for the app download" >&2
    exit 1
fi
tag="devdots-apps-$revision"

mkdir -p "$bin_dir"
staging="$(mktemp -d "$bin_dir/.devdots-apps.XXXXXX")"
trap 'rm -rf "$staging"' EXIT

apps=(devdots-config-screen devdots-image-shelf)
source_name="GitHub Packages (ghcr.io/xehhq/devdots-dist)"
if ! download_package devdots --revision "$revision" "$staging" \
    --asset "${apps[0]}-x86_64-unknown-linux-gnu" \
    --asset "${apps[1]}-x86_64-unknown-linux-gnu"; then
    source_name="$repo GitHub Releases"
    for app in "${apps[@]}"; do
        asset="$app-x86_64-unknown-linux-gnu"
        download_release_asset "$repo" "$tag" "$asset" "$staging/$asset"
        download_release_asset "$repo" "$tag" "$asset.sha256" "$staging/$asset.sha256"
        if ! verify_release_asset "$staging/$asset"; then
            echo "error: checksum mismatch for $app" >&2
            exit 1
        fi
    done
fi

for app in "${apps[@]}"; do
    chmod 755 "$staging/$app-x86_64-unknown-linux-gnu"
    mv -fT "$staging/$app-x86_64-unknown-linux-gnu" "$bin_dir/$app"
done
echo "Installed DEVdots Config Screen and Image Shelf from $source_name for ${revision:0:12}"
