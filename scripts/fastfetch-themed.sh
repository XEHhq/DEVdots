#!/bin/bash
# Render the stock Fastfetch banner with the current wallpaper accent.
set -euo pipefail

config_dir="${XDG_CONFIG_HOME:-$HOME/.config}"
fetch_config="$config_dir/fastfetch/config.jsonc"
[ -r "$fetch_config" ] || exec fastfetch "$@"

accent=
if [ -r "$config_dir/matugen/env" ]; then
    accent=$(sed -nE 's/^export MATUGEN_PRIMARY="([[:xdigit:]]{6})"$/\1/p' "$config_dir/matugen/env")
fi
options=(--config "$fetch_config")
if [[ "$accent" =~ ^[[:xdigit:]]{6}$ ]]; then
    red=$((16#${accent:0:2}))
    green=$((16#${accent:2:2}))
    blue=$((16#${accent:4:2}))
    options+=(--logo-color-1 "38;2;$red;$green;$blue")
fi

if [ -n "${KITTY_WINDOW_ID:-}" ] && [ -z "${TMUX:-}" ] && [ -t 1 ]; then
    logo="$config_dir/fastfetch/devdots.png"
    if [ -r "$logo" ] && [[ "$accent" =~ ^[[:xdigit:]]{6}$ ]] && command -v ffmpeg >/dev/null; then
        directory="${XDG_CACHE_HOME:-$HOME/.cache}/devdots/fastfetch"
        themed="$directory/$accent.png"
        if mkdir -p "$directory" && { [ ! -s "$themed" ] || [ "$logo" -nt "$themed" ]; }; then
            if temporary=$(mktemp "$directory/logo.XXXXXX.png"); then
                if timeout 3 ffmpeg -nostdin -loglevel error -y -i "$logo" \
                    -vf "format=rgba,lutrgb=r=$red:g=$green:b=$blue" -threads:v 1 -frames:v 1 "$temporary"; then
                    mv -fT -- "$temporary" "$themed"
                else
                    rm -f -- "$temporary"
                fi
            fi
        fi
        if [ -s "$themed" ]; then
            logo="$themed"
        fi
    fi
    if [ -r "$logo" ]; then
        options+=(--pipe false --logo "$logo" --logo-type kitty-direct --logo-width 20)
    fi
fi

exec fastfetch "${options[@]}" "$@"
