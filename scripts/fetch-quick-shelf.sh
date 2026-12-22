#!/usr/bin/env bash
# Install the standalone QuickShelf runtime from its own repository.
set -euo pipefail

source "$(dirname "$(readlink -f "$0")")/download-release-asset.sh"
repo="XEHhq/quickShelf"
tag="quick-shelf-latest"
asset="quick-shelf-x86_64"
bin_dir="${XDG_BIN_HOME:-$HOME/.local/bin}"

mkdir -p "$bin_dir"
staging="$(mktemp -d "$bin_dir/.quick-shelf.XXXXXX")"
trap 'rm -rf "$staging"' EXIT

package_asset="quick-shelf-x86_64-unknown-linux-gnu"
source_name="GitHub Packages (ghcr.io/xehhq/quickshelf-dist)"
if download_package quickshelf --channel dev "$staging" --asset "$package_asset"; then
    asset="$package_asset"
else
    source_name="$repo GitHub Releases"
    download_release_asset "$repo" "$tag" "$asset" "$staging/$asset"
    download_release_asset "$repo" "$tag" "$asset.sha256" "$staging/$asset.sha256"
    if ! verify_release_asset "$staging/$asset"; then
        echo "error: checksum mismatch for QuickShelf" >&2
        exit 1
    fi
fi
chmod 755 "$staging/$asset"
mv -fT "$staging/$asset" "$bin_dir/quick-shelf"
printf 'Installed QuickShelf from %s at %s\n' "$source_name" "$bin_dir/quick-shelf"
