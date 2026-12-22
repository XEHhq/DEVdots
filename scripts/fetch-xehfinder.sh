#!/usr/bin/env bash
set -euo pipefail

directory="$(cd "$(dirname "$(readlink -f "$0")")" && pwd)"
source "$directory/download-release-asset.sh"
bin_dir="${XDG_BIN_HOME:-$HOME/.local/bin}"
asset=xehfinder-x86_64-unknown-linux-gnu
if [[ $(uname -m) != x86_64 ]]; then
    echo "XEHfinder binaries are currently available for Linux x86-64." >&2
    exit 1
fi
mkdir -p "$bin_dir"
staging=$(mktemp -d "$bin_dir/.xehfinder.XXXXXX")
trap 'rm -rf "$staging"' EXIT

if ! download_package xehfinder --channel pre-prod "$staging" --asset "$asset"; then
    revision=$(curl -fsSL --connect-timeout 5 --max-time 10 \
        https://api.github.com/repos/XEHhq/XEHfinder/commits/pre-prod 2>/dev/null |
        python3 -c 'import json,sys; print(json.load(sys.stdin)["sha"])' 2>/dev/null) ||
        revision=$(timeout 10s gh api repos/XEHhq/XEHfinder/commits/pre-prod --jq .sha 2>/dev/null) ||
        revision=
    if [[ ! "$revision" =~ ^[a-f0-9]{40}$ ]] ||
        ! download_release_asset XEHhq/XEHfinder "xehfinder-$revision" "$asset" "$staging/$asset" ||
        ! download_release_asset XEHhq/XEHfinder "xehfinder-$revision" "$asset.sha256" "$staging/$asset.sha256"; then
        echo "Could not download the tested XEHfinder pre-prod build. Check GitHub connectivity and retry." >&2
        exit 1
    fi
    verify_release_asset "$staging/$asset" || { echo "XEHfinder checksum mismatch." >&2; exit 1; }
fi
chmod 755 "$staging/$asset"
mv -fT "$staging/$asset" "$bin_dir/xehfinder"
if ! "$bin_dir/xehfinder" --install-desktop; then
    echo "XEHfinder was installed, but the desktop entry could not be registered." >&2
fi
printf 'Installed XEHfinder at %s\n' "$bin_dir/xehfinder"
