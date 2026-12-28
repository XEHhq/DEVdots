#!/usr/bin/env bash
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
python3 -B "$repo/tests/browser-colors.py"
python3 -B "$repo/tests/wallpaper-fit.py"
python3 -B "$repo/tests/neutral-palette.py"
python3 -B "$repo/tests/finder-tools.py"
python3 -B "$repo/tests/battery.py"
config_bin="$(realpath "${1:?usage: quickshelf-cli.sh CONFIG_BINARY IMAGE_BINARY}")"
image_bin="$(realpath "${2:?usage: quickshelf-cli.sh CONFIG_BINARY IMAGE_BINARY}")"
fixture="$(mktemp -d)"
trap 'rm -rf "$fixture"' EXIT
export HOME="$fixture/home"
export XDG_CONFIG_HOME="$fixture/config"
export XDG_DATA_HOME="$fixture/data"
export XDG_DATA_DIRS="$fixture/system-data"
export DEVDOTS_IMAGE_DIR="$fixture/pictures"
export PATH="$HOME/.local/bin:$PATH"
export SHELF_TEST_LOG="$fixture/actions"
mkdir -p "$HOME/.local/bin" "$XDG_CONFIG_HOME/matugen" "$XDG_DATA_HOME/applications" "$DEVDOTS_IMAGE_DIR" "$HOME/Desktop"
ln -s "$config_bin" "$HOME/.local/bin/devdots-config-screen"
ln -s "$image_bin" "$HOME/.local/bin/devdots-image-shelf"
ln -s "$repo/scripts/shelf-tui.sh" "$XDG_CONFIG_HOME/matugen/shelf-tui.sh"
ln -s "$repo/scripts/devdots" "$HOME/.local/bin/devdots"
ln -s "$repo/scripts/qs" "$HOME/.local/bin/qs"
cat > "$HOME/.local/bin/kitty" <<'STUB'
#!/bin/sh
printf '%s\n' "$@" > "$SHELF_TEST_LOG.kitty"
STUB
chmod +x "$HOME/.local/bin/kitty"
DISPLAY=:fixture devdots shelf
grep -Fxq -- quick-shelf "$SHELF_TEST_LOG.kitty"
grep -Fxq -- "$HOME/.local/bin/devdots-image-shelf" "$SHELF_TEST_LOG.kitty"
WAYLAND_DISPLAY=fixture qs config
grep -Fxq -- devdots-config "$SHELF_TEST_LOG.kitty"
grep -Fxq -- "$HOME/.local/bin/devdots-config-screen" "$SHELF_TEST_LOG.kitty"
[[ "$(DISPLAY=:fixture qs config get editor)" == nano ]]
for panel in wifi bluetooth clipboard clipboard-pinned clipboard-trash audio brightness monitor power power-profile wallpaper spotlight menu; do
    DISPLAY=:fixture devdots system "$panel"
    case "$panel" in
        brightness|power|power-profile|menu)
            grep -Fxq -- system-tui-compact "$SHELF_TEST_LOG.kitty"
            grep -Fxq -- initial_window_width=76c "$SHELF_TEST_LOG.kitty"
            grep -Fxq -- initial_window_height=24c "$SHELF_TEST_LOG.kitty"
            ;;
        *)
            grep -Fxq -- system-tui "$SHELF_TEST_LOG.kitty"
            grep -Fxq -- initial_window_width=96c "$SHELF_TEST_LOG.kitty"
            ;;
    esac
    grep -Fxq -- system "$SHELF_TEST_LOG.kitty"
    grep -Fxq -- "$panel" "$SHELF_TEST_LOG.kitty"
done
DISPLAY=:fixture devdots wallpaper
grep -Fxq -- wallpaper "$SHELF_TEST_LOG.kitty"
DISPLAY=:fixture devdots wallpaper --live
grep -Fxq -- wallpaper-live "$SHELF_TEST_LOG.kitty"
DISPLAY=:fixture bash "$repo/rofi/scripts/clipboard.sh" --delete
grep -Fxq -- clipboard-delete "$SHELF_TEST_LOG.kitty"


export XDG_RUNTIME_DIR="$fixture/runtime"
mkdir -p "$XDG_RUNTIME_DIR"
printf '#!/bin/sh\nexit 0\n' > "$HOME/.local/bin/kitten"
chmod +x "$HOME/.local/bin/kitten"
unset QUICKSHELF_WINDOW_MODE QUICKSHELF_FLEXIBLE
[[ "$(devdots config get launcher_progress_style)" == bar ]]
[[ "$(devdots config get launcher_apps_per_page)" == 24 ]]
[[ "$(devdots config get clipboard_trash_days)" == 30 ]]
devdots config set clipboard_trash_days 0
[[ "$(devdots config get clipboard_trash_days)" == 0 ]]
if devdots config set clipboard_trash_days 3651; then
    echo 'Invalid clipboard retention accepted' >&2
    exit 1
fi

if devdots config set launcher_apps_per_page 0 || devdots config set launcher_progress_style percent; then
    echo 'Invalid launcher setting accepted' >&2
    exit 1
fi
[[ "$(devdots config get launcher_window_mode)" == flexible ]]
DISPLAY=:fixture devdots app-shelf
grep -Fxq -- quickshelf-flexible "$SHELF_TEST_LOG.kitty"
grep -Fxq -- --listen-on "$SHELF_TEST_LOG.kitty"
grep -Fxq -- initial_window_width=76c "$SHELF_TEST_LOG.kitty"
for option in window_padding_width=0 window_margin_width=0 single_window_margin_width=0 window_border_width=0 tab_bar_min_tabs=2; do
    grep -Fxq -- "$option" "$SHELF_TEST_LOG.kitty"
done
devdots config set launcher_window_mode solid
DISPLAY=:fixture devdots app-shelf
grep -Fxq -- quick-shelf "$SHELF_TEST_LOG.kitty"
! grep -Fxq -- --listen-on "$SHELF_TEST_LOG.kitty"
QUICKSHELF_WINDOW_MODE=flexible DISPLAY=:fixture devdots app-shelf
grep -Fxq -- quickshelf-flexible "$SHELF_TEST_LOG.kitty"


# A watcher that exits must stop its partner and leave captured data available.
cat > "$HOME/.local/bin/wl-paste" <<'STUB'
#!/usr/bin/env bash
set -eu
[[ "$1" = --type && "$3" = --watch ]]
if [[ "$2" = image ]]; then
    sleep 20 &
    sleeper=$!
    trap 'kill "$sleeper"; touch "$SHELF_TEST_LOG.watch-stopped"; exit 0' TERM
    printf '%s' 'image fixture' | "${@:4}"
    touch "$SHELF_TEST_LOG.watch-ready"
    wait "$sleeper"
else
    printf '%s' 'text fixture' | "${@:4}"
    for _ in {1..50}; do
        if [[ -f "$SHELF_TEST_LOG.watch-ready" ]]; then exit 0; fi
        sleep .1
    done
    exit 1
fi
STUB
chmod +x "$HOME/.local/bin/wl-paste"
XDG_STATE_HOME="$fixture/state" timeout 10s devdots clipboard-watch
test -f "$SHELF_TEST_LOG.watch-stopped"
python3 - "$fixture/state/devdots/clipboard/history.sqlite3" <<'PYTEST'
import sqlite3
import sys

with sqlite3.connect(sys.argv[1]) as connection:
    clips = set(connection.execute("SELECT kind, payload FROM clips"))
assert clips == {("text", b"text fixture"), ("image", b"image fixture")}, clips
PYTEST
rm "$HOME/.local/bin/wl-paste"

for command in gtk-launch xdg-open; do
    cat > "$HOME/.local/bin/$command" <<'STUB'
#!/bin/sh
printf '%s: %s\n' "${0##*/}" "$1" >> "$SHELF_TEST_LOG"
printf '%s\n' "$@" > "$SHELF_TEST_LOG.argv"
STUB
    chmod +x "$HOME/.local/bin/$command"
done
cat > "$HOME/.local/bin/xdg-user-dir" <<'STUB'
#!/bin/sh
printf '%s/Desktop\n' "$HOME"
STUB
cat > "$XDG_CONFIG_HOME/matugen/reload-theme.sh" <<'STUB'
#!/bin/sh
echo "theme reloaded" >> "$SHELF_TEST_LOG"
STUB
chmod +x "$HOME/.local/bin/xdg-user-dir" "$XDG_CONFIG_HOME/matugen/reload-theme.sh"

ln -s "$repo/scripts/devdots" "$HOME/.local/bin/devdots-editor"
devdots config set editor editor-fixture.desktop
devdots-editor "$HOME/Desktop/a file.txt"
[[ "$(cat "$SHELF_TEST_LOG.argv")" == "$(printf '%s\n' -- editor-fixture.desktop "$HOME/Desktop/a file.txt")" ]]
devdots config set editor nano

[[ "$(devdots menu --list)" == $'config-screen\nimage-shelf\nshelf-tui' ]]
[[ "$(devdots shelf list)" == 'shelf is empty' ]]
[[ "$(devdots config get editor)" == nano ]]
if devdots config themes >/dev/null 2>&1; then exit 1; fi
devdots config set font '日本語 Font' editor vim terminal foot wallpaper '/an image.png'
[[ "$(devdots menu config-screen get editor)" == vim ]]
[[ "$(devdots config get font)" == '日本語 Font' ]]
[[ "$(devdots config get terminal)" == foot ]]
[[ "$(devdots config get editor)" == vim ]]
[[ "$(devdots config get wallpaper)" == '/an image.png' ]]
if devdots config set editor nano invalid-key x; then
    echo 'Invalid config batch succeeded' >&2
    exit 1
fi
[[ "$(devdots config get editor)" == vim ]]
devdots config set editor emacs &
edit_pid=$!
devdots config set terminal kitty &
terminal_pid=$!
wait "$edit_pid" "$terminal_pid"
[[ "$(devdots config get terminal)" == kitty ]]
[[ "$(devdots config get editor)" == emacs ]]

# Read the actual installed Lua declarations and preserve that file when editing chords.
mkdir -p "$XDG_CONFIG_HOME/hypr"
cp "$repo/hypr/keybinds.lua" "$XDG_CONFIG_HOME/hypr/keybinds.lua"
cat >> "$XDG_CONFIG_HOME/hypr/keybinds.lua" <<'LUA'
bind("BIND_EXTRA_7", "Custom test shortcut", "SUPER + F11", hl.dsp.exec_cmd("true"))
LUA
[[ "$(devdots config get bind_workspace_2)" == 'SUPER + 2' ]]
[[ "$(devdots config get bind_extra_7)" == 'SUPER + F11' ]]
before="$(sha256sum "$XDG_CONFIG_HOME/hypr/keybinds.lua")"
devdots config set bind_extra_7 'SUPER + F12' bind_volume_up 'SUPER + F10'
[[ "$(devdots config get bind_extra_7)" == 'SUPER + F12' ]]
[[ "$(devdots config get bind_volume_up)" == 'SUPER + F10' ]]
[[ "$(sha256sum "$XDG_CONFIG_HOME/hypr/keybinds.lua")" == "$before" ]]
grep -Fxq 'DEVDOTS_BIND_EXTRA_7=SUPER + F12' "$XDG_CONFIG_HOME/devdots/settings.env"

make_image() {
    base64 -d > "$1" <<'PNG'
iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRfkAAAAASUVORK5CYII=
PNG
}
a="$fixture/a image.PNG"
b="$fixture/b.png"
scanned="$DEVDOTS_IMAGE_DIR/auto.png"
make_image "$a"
make_image "$b"
make_image "$scanned"
devdots shelf add "$a" "$a" "$b"
devdots shelf select 2
devdots shelf move 2 0
devdots shelf open
grep -Fxq "xdg-open: $b" "$SHELF_TEST_LOG"
devdots shelf inspect | python3 -c 'import json,sys; assert json.load(sys.stdin)["id"] == "b.png"'
devdots shelf remove 1
test -f "$scanned"
devdots menu image-shelf list --json > "$fixture/shelf.json"
python3 - "$fixture/shelf.json" "$b" "$a" <<'PY'
import json, os, pathlib, sys, tomllib
listed = json.loads(pathlib.Path(sys.argv[1]).read_text())
state = pathlib.Path(os.environ["XDG_CONFIG_HOME"], "devdots", "shelf-images.toml")
saved = tomllib.loads(state.read_text())
assert listed["images"] == saved["images"] == sys.argv[2:]
assert listed["selected"] == saved["selected"] == sys.argv[2]
PY
if devdots shelf select 100 || devdots shelf add "$fixture/missing.png"; then
    echo 'Invalid shelf command succeeded' >&2
    exit 1
fi
devdots shelf remove 0
[[ "$(devdots shelf inspect | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')" == 'a image.PNG' ]]

touch "$XDG_DATA_HOME/applications/fake-editor.desktop" "$HOME/Desktop/a file.txt"
[[ "$(devdots app-shelf apps)" == fake-editor.desktop ]]
devdots app-shelf launch fake-editor.desktop
devdots app-shelf quick-app fake-editor
[[ "$(devdots app-shelf files)" == 'a file.txt' ]]
devdots app-shelf open 'a file.txt'
devdots menu shelf-tui reload-theme
[[ $(grep -Fxc 'gtk-launch: fake-editor' "$SHELF_TEST_LOG") -eq 2 ]]
grep -Fxq "xdg-open: $HOME/Desktop/a file.txt" "$SHELF_TEST_LOG"
grep -Fxq 'theme reloaded' "$SHELF_TEST_LOG"

echo 'QuickShelf CLI checks passed'
