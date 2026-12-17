#!/bin/bash
# Keep the status command headless.
if count="$("$HOME/.local/bin/devdots" shelf list --json 2>/dev/null | jq -er '.images | length')"; then
    jq -cn --arg count "$count" '{text: $count, tooltip: "Image Shelf \($count) images"}'
else
    printf '%s\n' '{"text":"","tooltip":"Image Shelf unavailable"}'
fi
