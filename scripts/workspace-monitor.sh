#!/bin/bash
exec python3 -u -c "
import socket, os, sys, subprocess, errno

hypr_dir = os.environ.get('HYPRLAND_INSTANCE_SIGNATURE')
runtime_dir = os.environ.get('XDG_RUNTIME_DIR')
if not hypr_dir or not runtime_dir:
    sys.exit(1)

sock_path = f'{runtime_dir}/hypr/{hypr_dir}/.socket2.sock'
sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
sock.connect(sock_path)

events = {'workspace', 'focusedmon', 'movewindow', 'openwindow', 'closewindow'}
display_events = {'monitoradded', 'monitoraddedv2', 'monitorremoved'}
buffer = b''

while True:
    try:
        data = sock.recv(4096)
        if not data:
            break
        lines = (buffer + data).split(bytes([10]))
        buffer = lines.pop()
        changes = {line.split(b'>>', 1)[0].decode(errors='replace') for line in lines}
        if changes & events:
            subprocess.run(['pkill', '-RTMIN+1', '-x', 'waybar'], capture_output=True)
        if changes & display_events and subprocess.run(
            ['pgrep', '-x', 'mpvpaper'], capture_output=True
        ).returncode != 0:
            bin_dir = os.environ.get('XDG_BIN_HOME') or os.path.expanduser('~/.local/bin')
            app = os.path.join(bin_dir, 'devdots-config-screen')
            if os.access(app, os.X_OK):
                subprocess.run(['timeout', '40s', app, 'apply-wallpaper'], capture_output=True)
    except socket.timeout:
        continue
    except OSError as e:
        if e.errno != errno.EINTR:
            break
"
