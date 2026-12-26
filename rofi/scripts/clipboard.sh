#!/usr/bin/env bash
case "${1:-}" in
    --delete) panel=clipboard-delete ;;
    --wipe) panel=clipboard-wipe ;;
    *) panel=clipboard ;;
esac
exec "${XDG_BIN_HOME:-$HOME/.local/bin}/devdots" system "$panel"
