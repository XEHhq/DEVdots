#!/usr/bin/env bash
# Headless compatibility commands for DEVdots App Shelf.
set -euo pipefail

list_apps() {
    local data_dir
    local data_dirs=()
    IFS=: read -r -a data_dirs <<< "${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
    for data_dir in "${XDG_DATA_HOME:-$HOME/.local/share}" "${data_dirs[@]}"; do
        if [ -d "$data_dir/applications" ]; then
            find "$data_dir/applications" -maxdepth 1 -name '*.desktop' -printf '%f\n'
        fi
    done | LC_ALL=C sort -u
}

launch_app() {
    local desktop_id="$1"
    case "$desktop_id" in
        -*|*/*|"") echo "error: expected a desktop entry ID" >&2; return 1 ;;
    esac
    gtk-launch "${desktop_id%.desktop}"
}

desktop_dir() {
    local directory
    directory="$(xdg-user-dir DESKTOP 2>/dev/null)" || directory=
    printf '%s\n' "${directory:-$HOME/Desktop}"
}

list_files() {
    local directory
    directory="$(desktop_dir)"
    if [ -d "$directory" ]; then
        find "$directory" -mindepth 1 -maxdepth 1 -printf '%f\n' | LC_ALL=C sort
    fi
}

open_file() {
    case "$1" in
        */*|.|..|"") echo "error: expected a Desktop filename" >&2; return 1 ;;
    esac
    local path
    path="$(desktop_dir)/$1"
    if [ ! -e "$path" ]; then
        echo "error: file not found: $path" >&2
        return 1
    fi
    xdg-open "$path"
}

reload_theme() {
    "${XDG_CONFIG_HOME:-$HOME/.config}/matugen/reload-theme.sh"
}

run_cli() {
    case "$1:$#" in
        apps:1) list_apps ;;
        launch:2|quick-app:2) launch_app "$2" ;;
        files:1) list_files ;;
        open:2) open_file "$2" ;;
        reload-theme:1) reload_theme ;;
        --help:1|-h:1)
            echo "Usage: devdots app-shelf [apps | launch APP | quick-app APP | files | open FILE | reload-theme]"
            ;;
        *) echo "error: invalid arguments. Run devdots app-shelf --help" >&2; return 2 ;;
    esac
}

if [ "$#" -eq 0 ]; then
    exec "${XDG_BIN_HOME:-$HOME/.local/bin}/devdots" app-shelf
fi
run_cli "$@"
