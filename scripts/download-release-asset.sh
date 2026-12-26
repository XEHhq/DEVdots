#!/usr/bin/env bash
# Download an exact release asset into a caller-owned staging directory.
download_release_asset() {
    local repo="$1" tag="$2" asset="$3" output="$4"
    local url="https://github.com/$repo/releases/download/$tag/$asset"
    if curl -fsSL --retry 2 --retry-connrefused --retry-max-time 25 --connect-timeout 5 --max-time 15 -o "$output" "$url" 2>/dev/null &&
        [ -s "$output" ]; then
        return 0
    fi

    rm -f -- "$output"
    local id
    id=$(curl -fsSL --connect-timeout 5 --max-time 10 \
        "https://api.github.com/repos/$repo/releases/tags/$tag" 2>/dev/null |
        python3 -c 'import json, sys; print(next(a["id"] for a in json.load(sys.stdin)["assets"] if a["name"] == sys.argv[1]))' "$asset" 2>/dev/null) || id=
    if [[ "$id" =~ ^[0-9]+$ ]] &&
        curl -fsSL --retry 1 --connect-timeout 5 --max-time 20 \
            -H 'Accept: application/octet-stream' \
            -o "$output" "https://api.github.com/repos/$repo/releases/assets/$id" 2>/dev/null &&
        [ -s "$output" ] &&
        ! head -c 1 "$output" | grep -q '{'; then
        return 0
    fi
    rm -f -- "$output"
    if command -v gh >/dev/null 2>&1 &&
        timeout --kill-after=2s 20s gh release download "$tag" -R "$repo" -p "$asset" -O "$output" >/dev/null 2>&1 &&
        [ -s "$output" ]; then
        return 0
    fi
    rm -f -- "$output"
    printf 'Could not download %s from %s release %s. Check your GitHub connection and retry.\n' "$asset" "$repo" "$tag" >&2
    return 1
}

verify_release_asset() {
    local asset="$1" expected actual
    read -r expected _ < "$asset.sha256" || return 1
    [[ "$expected" =~ ^[[:xdigit:]]{64}$ ]] || return 1
    actual="$(sha256sum "$asset")" || return 1
    [ "${expected,,}" = "${actual%% *}" ]
}

# Pin both the downloader revision and its bytes before running it.
download_package() {
    local product="$1" ref_kind="$2" reference="$3" staging="$4"
    shift 4
    local client="$staging/releases.py"
    local client_revision=6d1474ca327a19c6d736c0671457c21405ed7635
    local client_digest=88fb724a55c92db29509fc1959140ca183198ace5ba078f870581ac05d941b46
    curl -fsSL --connect-timeout 5 --max-time 10 -o "$client" \
        "https://raw.githubusercontent.com/bitzzdev/devTag/$client_revision/releases.py" 2>/dev/null ||
        return 1
    printf '%s  %s\n' "$client_digest" "$client" | sha256sum --check --status || return 1
    timeout --kill-after=2s 45s python3 "$client" fetch --owner xehhq \
        --product "$product" "$ref_kind" "$reference" --directory "$staging" "$@" 2>/dev/null
}
