#!/usr/bin/env bash
# SwayNC owns the notification bus and supplies parsed fields to this hook.
set -euo pipefail
app="${XDG_BIN_HOME:-$HOME/.local/bin}/devdots-config-screen"
[[ -x "$app" && ${SWAYNC_ID:-} =~ ^[0-9]+$ ]] || exit 0
"$app" notification-receive
dnd=$(timeout 2s swaync-client --get-dnd) || exit 0
urgency=${SWAYNC_URGENCY:-}
if [[ "$dnd" == false || ${urgency^^} == *CRITICAL* ]] && command -v kitty >/dev/null; then
    corner=$("$app" get notification_corner 2>/dev/null) || corner=top-right
    case "$corner" in
        top-left|top-right|bottom-left|bottom-right) ;;
        *) corner=top-right ;;
    esac
    exec flock -n -E 0 "$XDG_RUNTIME_DIR/devdots/notification-popup.lock" kitty --class "devdots-notification-popup-$corner" -o remember_window_size=no \
        -o background_opacity=1 -o window_padding_width=0 -o initial_window_width=44c -o initial_window_height=6c "$app" notification-popup "$SWAYNC_ID"
fi
