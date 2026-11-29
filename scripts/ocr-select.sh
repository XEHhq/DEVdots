#!/bin/bash
# OCR text selection: select a region of the screen, OCR it with tesseract,
# and copy the recognized text to the clipboard.
#
# Bound to SUPER + SHIFT + T in hypr/keybinds.lua.
#
# Requires: grim, slurp, tesseract, wl-clipboard, notify-send
set -euo pipefail

TMP_DIR="${XDG_RUNTIME_DIR:-/tmp}/devdots-ocr"
mkdir -p "$TMP_DIR"
IMAGE="$TMP_DIR/ocr-select-$(date +%s).png"

# Let the user select a region with slurp, capture it with grim.
if ! SELECTION="$(slurp)"; then
    notify-send "OCR" "Region selection cancelled" 2>/dev/null || true
    exit 0
fi

if ! grim -g "$SELECTION" "$IMAGE"; then
    notify-send -u critical "OCR" "Failed to capture region" 2>/dev/null || true
    exit 1
fi

# Run tesseract OCR on the captured image.
TEXT="$(tesseract "$IMAGE" - 2>/dev/null || true)"
rm -f "$IMAGE"

# Strip leading/trailing blank lines.
TEXT="$(printf '%s' "$TEXT" | sed '/^[[:space:]]*$/d' | sed -n '1,200p')"

if [ -z "$TEXT" ]; then
    notify-send "OCR" "No text recognized" 2>/dev/null || true
    exit 0
fi

# Copy recognized text to clipboard.
printf '%s' "$TEXT" | wl-copy
notify-send "OCR" "Text copied to clipboard" 2>/dev/null || true
