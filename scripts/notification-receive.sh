#!/usr/bin/env bash
# SwayNC owns the notification bus and supplies parsed fields to this hook.
set -euo pipefail
app="${XDG_BIN_HOME:-$HOME/.local/bin}/devdots-config-screen"
[[ -x "$app" && ${SWAYNC_ID:-} =~ ^[0-9]+$ ]] || exit 0
"$app" notification-receive
dnd=$(timeout 2s swaync-client --get-dnd) || exit 0
if [[ "$dnd" == false || ${SWAYNC_URGENCY:-} == *CRITICAL* ]] && command -v kitty >/dev/null; then
    exec flock -n -E 0 "$XDG_RUNTIME_DIR/devdots/notification-popup.lock" kitty --class devdots-notification-popup -o remember_window_size=no \
        -o initial_window_width=52c -o initial_window_height=9c "$app" notification-popup "$SWAYNC_ID"
fi
