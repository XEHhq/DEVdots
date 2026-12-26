# Shared by the wallpaper picker and its cache workers.
THEME_CACHE="$CACHE_DIR/matugen/themes-v4"

palette_cache_dir() {
    local path key
    path=$(realpath -e -- "$1") || return 1
    key=$(printf '%s' "$path" | sha256sum) || return 1
    printf '%s/%s\n' "$THEME_CACHE" "${key%% *}"
}

palette_cache_valid() {
    local directory marker template
    directory=$(palette_cache_dir "$1") || return 1
    marker="$directory/.done"
    [ -f "$marker" ] && [ ! "$1" -nt "$marker" ] || return 1
    for template in "$CONFIG_DIR/matugen/config.toml" "$CONFIG_DIR/matugen/generate-palette.py" "$CONFIG_DIR/matugen/templates/"*; do
        [ ! "$template" -nt "$marker" ] || return 1
    done
}

palette_cache_generate() {
    local directory
    directory=$(palette_cache_dir "$1") || return 1
    mkdir -p "$directory" || return 1
    timeout 30 python3 "$CONFIG_DIR/matugen/generate-palette.py" "${2:-$1}" \
        --config "$CONFIG_DIR/matugen/config.toml" --cache-to "$directory"
}

palette_cache_apply() {
    local directory
    if ! palette_cache_valid "$1"; then
        palette_cache_generate "$@" || return 1
    fi
    directory=$(palette_cache_dir "$1") || return 1
    if ! python3 "$CONFIG_DIR/matugen/generate-palette.py" --apply-cache "$directory" "$CONFIG_DIR/matugen/config.toml"; then
        palette_cache_generate "$@" || return 1
        python3 "$CONFIG_DIR/matugen/generate-palette.py" --apply-cache "$directory" "$CONFIG_DIR/matugen/config.toml"
    fi
}
