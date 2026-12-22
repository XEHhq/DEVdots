hl.on("hyprland.start", function()
    hl.exec_cmd("hyprctl setcursor catppuccin-mocha-dark-cursors 24")
    hl.exec_cmd("waybar &")
    hl.exec_cmd("swaync &")
    hl.exec_cmd("polkit-kde-authentication-agent-1")
    hl.exec_cmd("wl-paste --watch cliphist store")

    -- Start wallpaper daemon and restore last wallpaper
    hl.exec_cmd("awww-daemon")
    hl.exec_cmd([[bash -c 'sleep 0.5 && if test -x "$HOME/.local/bin/devdots-config-screen"; then "$HOME/.local/bin/devdots-config-screen" apply-wallpaper; else image="${XDG_CACHE_HOME:-$HOME/.cache}/current_wallpaper.png"; test -f "$image" && python3 "${XDG_CONFIG_HOME:-$HOME/.config}/matugen/apply-wallpaper.py" "$image" auto none 1 center; fi']])

    -- Workspace event monitor for instant waybar updates
    hl.exec_cmd("bash -c '~/.config/waybar/scripts/workspace-monitor.sh &'")

    -- Ensure WiFi is up: wait for NetworkManager, then reconnect if needed.
    -- Prevents the "strikethrough WiFi" waybar icon and impala crashes on boot.
    hl.exec_cmd("bash -c 'sleep 3 && ~/.config/matugen/wifi-fix.sh &'")

    -- Matugen palette cache daemon runs as a systemd user service
    -- (matugen-cache-daemon.service) - no need to start it here

    -- Restart portal to prevent CPU loop (known xdg-desktop-portal-hyprland 1.4.x bug)
    hl.exec_cmd("bash -c 'sleep 3 && systemctl --user restart xdg-desktop-portal-hyprland &>/dev/null'")
end)
