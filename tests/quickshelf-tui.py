"""Exercise both installed terminal UIs and check their state through the CLI."""

import base64
import fcntl
import json
import os
from pathlib import Path
import pty
import re
import select
import signal
import socket
import sqlite3
import struct
import subprocess
import sys
import tempfile
import termios
import threading
import time


def terminal_text(output):
    return re.sub(rb"\x1b\[[0-?]*[ -/]*[@-~]", b"", output).replace(b" ", b"")


def run_tui(executable, env, actions, args=(), terminal_rows=30, terminal_columns=100):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", terminal_rows, terminal_columns, 0, 0))
    process = subprocess.Popen(
        [executable, *args], stdin=slave, stdout=slave, stderr=slave,
        env=env, start_new_session=True,
    )
    os.close(slave)
    try:
        for keys, expected in actions:
            if callable(keys):
                keys()
            elif isinstance(keys, tuple):
                fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack("HHHH", *keys))
                process.send_signal(signal.SIGWINCH)
            elif keys:
                os.write(master, keys)
            if expected is None:
                break
            output = bytearray()
            deadline = time.monotonic() + 8
            def ready():
                if callable(expected):
                    return expected()
                markers = expected if isinstance(expected, tuple) else (expected,)
                return all(marker in terminal_text(output) for marker in markers)

            while not ready() and time.monotonic() < deadline:
                if select.select([master], [], [], 0.2)[0]:
                    output.extend(os.read(master, 8192))
            assert ready(), (expected, terminal_text(output)[:1500])
        assert process.wait(timeout=8) == 0
        return process.pid
    finally:
        if process.poll() is None:
            process.kill()
            process.wait()
        os.close(master)


def check_popup_close(config, root, env):
    runtime = root / "popup-runtime"
    socket_dir = runtime / "hypr" / "fixture"
    socket_dir.mkdir(parents=True)
    replies = []

    with socket.socket(socket.AF_UNIX) as listener:
        listener.bind(str(socket_dir / ".socket.sock"))
        listener.listen()
        listener.settimeout(6)

        def respond():
            try:
                client, _ = listener.accept()
                with client:
                    replies.append(client.recv(256))
                    client.sendall(b"144")
            except socket.timeout:
                pass

        worker = threading.Thread(target=respond)
        worker.start()
        try:
            popup_env = dict(env, XDG_RUNTIME_DIR=str(runtime), HYPRLAND_INSTANCE_SIGNATURE="fixture",
                             KITTY_PID="4321")
            run_tui(config, popup_env, [(b"", b"Notifications"), (b"q", None)],
                    args=["notifications"])
        finally:
            worker.join()
    assert replies == [b"/repl require('popup-close').for_pid(4321)"], replies


def check_launch_progress(config, shelf, root, env):
    runtime = root / "launch-runtime"
    socket_dir = runtime / "hypr" / "fixture"
    socket_dir.mkdir(parents=True)
    clients = [{"address": "0x1", "class": "other"}]
    ready_client = {"address": "0x2", "class": "FixtureClass"}
    requests = []
    mapped = threading.Event()
    stop = threading.Event()

    with socket.socket(socket.AF_UNIX) as listener:
        listener.bind(str(socket_dir / ".socket.sock"))
        listener.listen()
        listener.settimeout(.1)

        def serve():
            while not stop.is_set():
                try:
                    conn, _ = listener.accept()
                except socket.timeout:
                    continue
                with conn:
                    request = conn.recv(100)
                    requests.append(request)
                    data = clients + ([ready_client] if mapped.is_set() else [])
                    active = ready_client if mapped.is_set() else clients[0]
                    conn.sendall(json.dumps(data if request == b"j/clients" else active).encode())

        worker = threading.Thread(target=serve)
        worker.start()
        try:
            watch_env = dict(env, XDG_RUNTIME_DIR=str(runtime), HYPRLAND_INSTANCE_SIGNATURE="fixture")
            assert subprocess.check_output([config, "get", "launcher_progress"], env=watch_env) == b"1\n"

            def map_after_waiting():
                if requests.count(b"j/clients") < 3:
                    return False
                mapped.set()
                return True

            run_tui(shelf, watch_env, [
                (b"", b"FixtureEditor"),
                (b"\r", ("▰".encode(), b"OpeningFixtureEditor")),
                (b"", map_after_waiting),
                (b"", None),
            ], args=["--apps"])
            assert requests.count(b"j/clients") >= 4

            # A running single-instance app can reuse its existing window.
            mapped.clear()
            requests.clear()
            clients.append(ready_client)
            subprocess.run([config, "set", "launcher_progress_style", "spinner"], env=watch_env, check=True)
            run_tui(shelf, watch_env, [
                (b"", b"FixtureEditor"),
                (b"\r", ("⠋".encode(), b"OpeningFixtureEditor")),
                (b"", map_after_waiting),
                (b"", None),
            ], args=["--apps"])
            assert requests.count(b"j/activewindow") >= 3

            mapped.clear()
            requests.clear()
            subprocess.run([config, "set", "launcher_progress", "0"], env=watch_env, check=True)
            run_tui(shelf, watch_env, [(b"", b"FixtureEditor"), (b"\r", None)], args=["--apps"])
            assert not requests, "Disabled progress opened the compositor socket"
            subprocess.run([config, "set", "launcher_progress", "1"], env=watch_env, check=True)
        finally:
            stop.set()
            worker.join()


def check_system_panels(config, root, env):
    fixture = root / "system-panels"
    binaries = fixture / "bin"
    binaries.mkdir(parents=True)
    actions = fixture / "actions"
    payload = fixture / "copied"
    wallpapers = fixture / "wallpapers"
    (wallpapers / "live").mkdir(parents=True)
    (wallpapers / "fixture still.png").touch()
    (wallpapers / "live/fixture video.mp4").touch()
    backend = binaries / "fixture"
    backend.write_text(r"""#!/usr/bin/env python3
import json
import os
import sys
from pathlib import Path

name = Path(sys.argv[0]).name
args = sys.argv[1:]
root = Path(os.environ["SYSTEM_FIXTURE"])
with (root / "actions").open("a") as log:
    print(json.dumps([name, *args]), file=log)

if name == "nmcli":
    if args == ["radio", "wifi"]:
        print("enabled")
    elif args[-2:] == ["connection", "show"]:
        print("fixture-uuid:802-11-wireless")
    elif args[-2:] == ["uuid", "fixture-uuid"]:
        print("Cafe: secure")
    elif "IN-USE,SSID,SIGNAL,SECURITY" in args:
        print(r":Cafe\: secure:78:WPA2" + "\n:Open hotspot:45:")
    elif "--ask" in args:
        assert sys.stdin.buffer.read() == b"fixture pass\n"
        (root / "password-accepted").touch()
elif name == "bluetoothctl":
    if args == ["show"]:
        print("Controller 01:02\n\tAlias: Fixture adapter\n\tPowered: yes\n\tDiscoverable: no")
    elif args in (["devices"], ["devices", "Paired"]):
        print("Device 11:22:33:44:55:66 Fixture Headphones")
        if args == ["devices"]:
            print("Device AA:BB:CC:DD:EE:FF Nearby Speaker")
    elif args == ["info", "11:22:33:44:55:66"]:
        print("Device 11:22:33:44:55:66\n\tIcon: audio-headset\n\tBattery Percentage: 0x4e (78)")
elif name == "cliphist":
    if args == ["list"]:
        print("12\tFirst copy\n34\tBinary clip")
    elif args == ["decode"]:
        entry = sys.stdin.buffer.read()
        if entry == b"34\tBinary clip\n":
            sys.stdout.buffer.write(b"\x89PNG\0fixture")
        else:
            assert entry == b"12\tFirst copy\n"
            sys.stdout.buffer.write(b"First copy")
elif name == "wl-copy":
    (root / "copied").write_bytes(sys.stdin.buffer.read())
elif name == "pactl":
    if args[0].endswith("-volume"):
        print("Volume: mono: 35000 /  50% / -10.00 dB")
    elif args[0].endswith("-mute"):
        if args[0].startswith("set-"):
            marker = root / f"mute-{args[1]}"
            if marker.exists():
                marker.unlink()
            else:
                marker.touch()
        elif (root / f"mute-{args[1]}").exists():
            print("Mute: yes")
        else:
            print("Mute: no")
    elif args[0].startswith("get-default-"):
        print("fixture-default")
    elif args[:3] == ["-f", "json", "list"]:
        print(json.dumps([{"name": "fixture-alt", "description": "Studio Headset"}]))
elif name == "brightnessctl":
    if "-m" in args:
        print("fixture,backlight,50,50%,100")
elif name == "powerprofilesctl" and args == ["list"]:
    print("  performance:\n* balanced:\n  power-saver:")
elif name == "ps":
    print(" 321 90.0 1024 cpu-task\n 123 20.0 8192 MEMORY-GOBBLER")
elif name == "ffmpeg":
    if "pipe:0" in args:
        assert args[args.index("-protocol_whitelist") + 1] == "pipe"
        if sys.stdin.buffer.read() != b"\x89PNG\0fixture":
            sys.exit(1)
    width, height = map(int, args[args.index("-vf") + 1].rsplit("pad=", 1)[1].split(":")[:2])
    sys.stdout.buffer.write(bytes([120, 100, 80]) * width * height)
""")
    backend.chmod(0o755)
    for command in ("nmcli", "bluetoothctl", "cliphist", "wl-copy", "pactl", "brightnessctl",
                    "powerprofilesctl", "systemctl", "devdots", "gio", "xdg-open", "ffmpeg", "ps"):
        (binaries / command).symlink_to(backend)
    fixture_env = dict(env, PATH=f"{binaries}:{env['PATH']}", XDG_BIN_HOME=str(binaries),
                       SYSTEM_FIXTURE=str(fixture), WALLPAPER_DIR=str(wallpapers),
                       XDG_STATE_HOME=str(fixture / "state"))

    def called(*argv):
        return lambda: actions.exists() and json.dumps(list(argv)) in actions.read_text().splitlines()

    def panel(name, events):
        return run_tui(config, fixture_env, events, args=["system", name])

    close = (b"\x1b", None)
    panel("wifi", [
        (b"", (b"Wi-Fiadapter", b"Savednetworks", b"Availablenetworks", b"Cafe:secure", b"Openhotspot", b"Details")),
        (b"\x1bOS", called("nmcli", "device", "wifi", "list", "--rescan", "yes")),
        (b"", b"Done"),
        close,
    ])
    scan = json.dumps(["nmcli", "device", "wifi", "list", "--rescan", "yes"])
    prior_scans = actions.read_text().splitlines().count(scan)
    panel("wifi", [
        (b"", (b"TurnWi-Fioff", b"Openhotspot")),
        (b"does not exist", b"Nomatches"),
        # Scan stays clickable in the adapter pane while filtering.
        (b"\x1b[<0;40;23M", lambda: actions.read_text().splitlines().count(scan) > prior_scans),
        (b"", b"Done"),
        (b"\x7f" * len("does not exist") + b"Open hotspot\r",
         called("nmcli", "--wait", "18", "device", "wifi", "connect", "Open hotspot")),
        close,
    ])
    panel("wifi", [
        (b"", (b"Cafe:secure", b"[Password]")),
        (b"\x1bOR", b"PasswordforCafe:secure"),
        (b"fixture pass\r", lambda: (fixture / "password-accepted").exists()),
        close,
    ])
    assert "fixture pass" not in actions.read_text()

    panel("bluetooth", [
        (b"", (b"Paireddevices", b"Nearbydevices", b"FixtureHeadphones", b"NearbySpeaker", b"Bluetoothadapter", b"Battery78%")),
        (b"\x1b[<0;5;9M\x1b[<0;67;19M", called("bluetoothctl", "--timeout", "15", "connect", "11:22:33:44:55:66")),
        close,
    ])
    panel("bluetooth", [
        (b"", (b"FixtureHeadphones", b"NearbySpeaker")),
        (b"\t\r", b"ConfirmPairNearbySpeaker?"),
        (b"\x1b", b"Nearbydevices"),
        close,
    ])
    assert not called("bluetoothctl", "--agent", "NoInputNoOutput", "--timeout", "25",
                      "pair", "AA:BB:CC:DD:EE:FF")()
    run_tui(config, fixture_env, [
        (b"", (b"Paireddevices", b"Nearbydevices", b"FixtureHeadphones", b"Details")),
        (b"no fixture", b"Nomatches"),
        close,
    ], args=["system", "bluetooth"], terminal_rows=28, terminal_columns=55)
    database = fixture / "state/devdots/clipboard/history.sqlite3"

    def clip_state(text, *, pinned=None, trashed=None, absent=False):
        def ready():
            with sqlite3.connect(database) as connection:
                row = connection.execute("SELECT pinned, deleted FROM clips WHERE payload = ?",
                                         (text,)).fetchone()
            if absent:
                return row is None
            return (row is not None and (pinned is None or bool(row[0]) == pinned)
                    and (trashed is None or (row[1] is not None) == trashed))
        return ready

    pixels = "▀".encode()
    panel("clipboard", [
        (b"", (b"Clipboarditems", b"Clipdetails", b"Clipboardcontrols", pixels)),
        (b"\x1b[B", b"Firstcopy"),
        (b"\x1b[<0;9;8M", pixels),
        (b"\r", None),
    ])
    assert payload.read_bytes() == b"\x89PNG\0fixture"
    copied_image = b"\x89PNG\0fixture"
    panel("clipboard", [
        (b"", (b"Clipdetails", pixels)),
        (b"\x1bOR", clip_state(copied_image, pinned=True)),
        (b"\t", (b"Pinnedclips", pixels)),
        ((28, 55, 440, 560), (b"Pinnedclips", pixels)),
        (b"\x1b[3~", clip_state(copied_image, trashed=True)),
        (b"\t", (b"Deletedclips", pixels)),
        (b"\r", clip_state(copied_image, trashed=False)),
        (b"\x1b[Z", (b"Pinnedclips", pixels)),
        (b"\x1bOR", clip_state(copied_image, pinned=False)),
        close,
    ])
    preview_filters = [
        argv[argv.index("-vf") + 1]
        for line in actions.read_text().splitlines()
        if (argv := json.loads(line))[0] == "ffmpeg" and "pipe:0" in argv
    ]
    preview_sizes = {tuple(scale.rsplit("pad=", 1)[1].split(":")[:2]) for scale in preview_filters}
    assert len(preview_sizes) >= 2, preview_sizes
    assert any("dar/0.8" in scale for scale in preview_filters), preview_filters
    damaged_env = dict(fixture_env, XDG_STATE_HOME=str(fixture / "damaged-state"))
    subprocess.run([config, "clipboard-capture", "image"], env=damaged_env,
                   input=b"damaged image", check=True)
    run_tui(config, damaged_env, [(b"", b"unavailable"), close], args=["system", "clipboard"])
    subprocess.run([config, "clipboard-capture", "text"], env=fixture_env,
                   input=b"Captured across sessions", check=True)
    subprocess.run([config, "clipboard-capture", "text"],
                   env=dict(fixture_env, CLIPBOARD_STATE="sensitive"), input=b"Skip this", check=True)
    assert clip_state(b"Skip this", absent=True)()

    panel("clipboard", [
        (b"", b"Capturedacrosssessions"),
        (b"\x1bOQ", b"Addtext"),
        (b"Keep this clip\r", clip_state(b"Keep this clip")),
        close,
    ])
    panel("clipboard", [
        (b"", b"Keepthisclip"),
        (b"Keep this\x1bOR", clip_state(b"Keep this clip", pinned=True)),
        close,
    ])
    panel("clipboard-pinned", [
        (b"", b"Keepthisclip"),
        (b"\x1b[3~", clip_state(b"Keep this clip", pinned=True, trashed=True)),
        close,
    ])
    panel("clipboard-trash", [
        (b"", b"Keepthisclip"),
        (b"\r", clip_state(b"Keep this clip", pinned=True, trashed=False)),
        close,
    ])
    panel("clipboard-pinned", [
        (b"", b"Keepthisclip"),
        (b"\x1b[3~", clip_state(b"Keep this clip", trashed=True)),
        close,
    ])
    panel("clipboard-trash", [
        (b"", b"Keepthisclip"),
        (b"\x1b[3~", b"permanentlydelete"),
        (b"\r", clip_state(b"Keep this clip", absent=True)),
        close,
    ])

    panel("clipboard-delete", [
        (b"", b"Firstcopy"),
        (b"First copy\r", b"ConfirmMovetoTrashFirstcopy?"),
        (b"\r", clip_state(b"First copy", trashed=True)),
        close,
    ])
    with sqlite3.connect(database) as connection:
        connection.execute("UPDATE clips SET deleted = 10 WHERE payload = ?", (b"First copy",))
    subprocess.run([config, "set", "clipboard_trash_days", "0"], env=fixture_env, check=True)
    subprocess.run([config, "clipboard-cleanup"], env=fixture_env, check=True)
    assert clip_state(b"First copy", trashed=True)()
    subprocess.run([config, "set", "clipboard_trash_days", "1"], env=fixture_env, check=True)
    subprocess.run([config, "clipboard-cleanup"], env=fixture_env, check=True)
    assert clip_state(b"First copy", absent=True)()
    panel("clipboard", [
        (b"", b"Capturedacrosssessions"),
        (b"\t", b"Nopinneditems"),
        (b"\t", b"Trashisempty"),
        (b"\x1b[Z", b"Nopinneditems"),
        (b"\x1b[<0;12;5M", b"Capturedacrosssessions"),
        (b"\x1b[<0;85;5M", b"Trashisempty"),
        close,
    ])

    panel("audio", [
        (b"", (b"Volumeandmute", b"Audiodevices", b"UseOutput",
               b"MuteOutput]", b"MuteInput]")),
        (b"\x1bOQ", lambda: (fixture / "mute-@DEFAULT_SINK@").exists()),
        close,
    ])
    panel("audio", [
        (b"", b"UnmuteOutput]"),
        (b"\x1b[<0;8;27M", b"Done"),
        (b"\x1b[<0;7;14M", called("pactl", "set-default-sink", "fixture-alt")), close,
    ])
    assert not (fixture / "mute-@DEFAULT_SINK@").exists()
    panel("audio", [
        (b"", b"Outputvolume"),
        (b"\x1b[<0;47;8M\x1b[<32;88;8M", b"100"),
        (b"\x1b[<0;88;8m", called("pactl", "set-sink-volume", "@DEFAULT_SINK@", "100%")),
        close,
    ])
    panel("brightness", [
        (b"", (b"Backlightlevel", b"Brightnesspresets", b"Maximum")),
        (b"\x1b[<0;88;8M\x1b[<32;45;8M\x1b[<0;45;8m",
         called("brightnessctl", "-c", "backlight", "--min-value=1", "set", "1%")),
        close,
    ])
    panel("brightness", [
        (b"", (b"Backlightlevel", b"Brightnesspresets", b"Maximum")),
        (b"\x1b[C", called("brightnessctl", "-c", "backlight", "--min-value=1", "set", "55%")),
        close,
    ])
    panel("monitor", [
        (b"", (b"CPUload", b"Memory", b"Swap", b"Disk", b"Network", b"Processes", b"MEMORY-GOBBLER")),
        (b"\x1b[C", b"MEMORY-GOBBLER"),
        (b"123", b"123"),
        close,
    ])
    panel("power-profile", [(b"", b"balanced"), (b"\r", called("powerprofilesctl", "set", "performance")), close])
    panel("power", [(b"", b"Shutdown"), (b"\x1b[<0;40;12M", b"ConfirmShutdown?"),
                    (b"\r", called("systemctl", "poweroff")), close])
    panel("wallpaper", [(b"", b"fixturestill.png"), (b"still", "▀".encode()),
                        (b"\r", called("devdots", "wallpaper", str(wallpapers / "fixture still.png"))), close])
    panel("wallpaper-live", [(b"", b"fixturevideo.mp4"), (b"video\r",
                             called("devdots", "wallpaper", "--video", str(wallpapers / "live/fixture video.mp4"))), close])
    panel("spotlight", [(b"", b"Searchtheweb"), (b"space & query\r", None)])
    deadline = time.monotonic() + 3
    web = called("xdg-open", "https://www.google.com/search?q=space%20%26%20query")
    while not web() and time.monotonic() < deadline:
        time.sleep(.05)
    assert web()

    panel("menu", [(b"", b"DEVdotscontrols"), (b"\x1b[<0;7;12M", b"Openhotspot"),
                   (b"\x1b", b"DEVdotscontrols"), close])


def check_application_picker(config, root, env):
    fixture = root / "app-picker"
    desktop = fixture / "data/applications"
    bin_dir = fixture / "bin"
    desktop.mkdir(parents=True)
    bin_dir.mkdir()
    for name, title, metadata in [
        ("browser-fixture", "Browser Fixture", "MimeType=x-scheme-handler/https;"),
        ("terminal-fixture", "Terminal Fixture", "Categories=TerminalEmulator;"),
        ("editor-fixture", "Editor Fixture", "MimeType=text/plain;"),
        ("files-fixture", "Files Fixture", "MimeType=inode/directory;"),
        ("other-fixture", "Other Fixture", "Categories=AudioVideo;"),
        ("hidden-fixture", "Hidden Fixture", "Hidden=true"),
    ]:
        (desktop / f"{name}.desktop").write_text(
            f"[Desktop Entry]\nType=Application\nName={title}\nExec=true\n{metadata}\n")
    for command in ("xdg-settings", "xdg-mime"):
        stub = bin_dir / command
        stub.write_text('#!/bin/sh\nprintf "%s %s\n" "${0##*/}" "$*" >> "$APP_ACTION_LOG"\n')
        stub.chmod(0o755)
    log = fixture / "app-actions"
    fixture_env = dict(env, XDG_CONFIG_HOME=str(fixture / "config"),
                       XDG_DATA_HOME=str(fixture / "data"), XDG_DATA_DIRS=str(fixture / "system"),
                       PATH=f"{bin_dir}:{env['PATH']}", DISPLAY=":fixture", APP_ACTION_LOG=str(log))
    run_tui(config, fixture_env, [
        (b"", b"Font"),
        (b"\t", (b"Defaultbrowser", b"[Chooseapp")),
        (b"\r", (b"Chooseterminal", b"terminal-fixture.desktop")),
        (b"Terminal Fixture\r", b"Unsavedchanges"),
        (b"\x1b[B\r", (b"Chooseeditor", b"editor-fixture.desktop")),
        (b"Editor Fixture\r", b"Unsavedchanges"),
        (b"\x1b[B\r", (b"Choosedefaultbrowser", b"browser-fixture.desktop")),
        (b"\x1bOQ", b"other-fixture.desktop"),
        (b"\x1b", b"Defaultbrowser"),
        (b"\rBrowser Fixture\r", b"Unsavedchanges"),
        (b"\x1b[B\r", (b"Choosefilemanager", b"files-fixture.desktop")),
        # First app row in the picker. Click selects it without launching it.
        (b"\x1b[<0;7;6M", b"Unsavedchanges"),
        (b"\x13", b"saved"),
        (b"\x1b", None),
    ])
    for key, value in [("terminal", "terminal-fixture"), ("editor", "editor-fixture"),
                       ("browser", "browser-fixture"), ("file_manager", "files-fixture")]:
        assert subprocess.check_output([config, "get", key], env=fixture_env) == f"{value}.desktop\n".encode()
    assert log.read_text().splitlines() == [
        "xdg-settings set default-web-browser browser-fixture.desktop",
        "xdg-mime default files-fixture.desktop inode/directory",
    ]


def main(config, shelf):
    config = Path(config).resolve()
    shelf = Path(shelf).resolve()
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        env = dict(
            os.environ,
            HOME=directory,
            XDG_CONFIG_HOME=str(root / "config"),
            XDG_DATA_HOME=str(root / "data"),
            DEVDOTS_IMAGE_DIR=str(root / "empty"),
            TERM="xterm-256color",
        )
        env.pop("KITTY_WINDOW_ID", None)
        env.pop("KITTY_LISTEN_ON", None)
        env.pop("HYPRLAND_INSTANCE_SIGNATURE", None)
        image = root / "an image.png"
        image.touch()
        shelf_panes = (b"Collection", b"Preview", b"Controls", b"[EntertoOpen]", b"[DtoRemove]", b"[EsctoClose]")
        run_tui(shelf, env, [
            (b"", shelf_panes),
            (b"\x1b[<0;45;21M", None),
        ], terminal_rows=24, terminal_columns=55)
        run_tui(shelf, env, [
            (b"", (*shelf_panes, b"Dragafileorfolderhere")),
            (b"\x1b[200~" + image.as_uri().encode() + b"\x1b[201~", b"animage.png"),
            (b"q", None),
        ])
        listed = subprocess.check_output([shelf, "list", "--json"], env=env)
        assert json.loads(listed)["images"] == [str(image)]

        folder = root / "Folder with spaces"
        folder.mkdir()
        note = root / "notes.txt"
        note.write_text("test")
        subprocess.run([shelf, "add", folder, note], env=env, check=True)
        entries = subprocess.check_output([shelf, "list", "--json"], env=env)
        assert json.loads(entries)["items"] == [str(image), str(folder), str(note)]
        appdir = root / "data/applications"
        appdir.mkdir(parents=True)
        (appdir / "fixture.desktop").write_text(
            "[Desktop Entry]\nType=Application\nName=Fixture Editor\nIcon=fixture\nExec=true\n")
        icons = root / "data/icons/hicolor/256x256/apps"
        icons.mkdir(parents=True)
        (icons / "fixture.png").write_bytes(base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAAAAAC4HznGAAAADElEQVR4nGP4zwCGAA/4A/3M8+FlAAAAAElFTkSuQmCC"))
        system_data = root / "system"
        system_data.mkdir()
        run_tui(shelf, dict(env, XDG_DATA_DIRS=str(system_data)),
                [(b"", "▀".encode()), (b"zzzz", b"Nomatchingapplications"), (b"\x1b", None)],
                args=["--apps"])

        local_bin = root / ".local/bin"
        local_bin.mkdir(parents=True)
        marker = root / "launched"
        target = local_bin / "devdots-launch-fixture"
        target.write_text(
            '#!/bin/sh\nps -o sid= -p "$$" > "$LAUNCH_MARKER"\n'
            'sleep .2\nprintf "survived\\n" >> "$LAUNCH_MARKER"\n'
        )
        target.chmod(0o755)
        (appdir / "fixture.desktop").write_text(
            "[Desktop Entry]\nType=Application\nName=Fixture Editor\n"
            "Icon=fixture\nStartupWMClass=FixtureClass\nExec=devdots-launch-fixture\n")
        launch_env = dict(env, XDG_DATA_DIRS=str(system_data), LAUNCH_MARKER=str(marker))
        launch_env.pop("XDG_BIN_HOME", None)
        for activate in (b"\r", b"\x1b[<0;7;7M"):
            session = run_tui(shelf, launch_env,
                              [(b"", b"FixtureEditor"), (activate, None)], args=["--apps"])
            deadline = time.monotonic() + 3
            while time.monotonic() < deadline:
                if marker.exists() and "survived" in marker.read_text():
                    break
                time.sleep(.05)
            launched_session, survived = marker.read_text().split()
            assert int(launched_session) != session and survived == "survived"
            marker.unlink()

        check_launch_progress(config, shelf, root, launch_env)
        check_system_panels(config, root, launch_env)
        check_application_picker(config, root, launch_env)

        (appdir / "missing.desktop").write_text(
            "[Desktop Entry]\nType=Application\nName=Broken Fixture\n"
            "Exec=/nonexistent/devdots-fixture\n")
        run_tui(shelf, launch_env, [(b"", b"BrokenFixture"), (b"\r", b"gio:"),
                                   (b"\x1b", None)], args=["--apps"])
        (appdir / "missing.desktop").unlink()

        for index in range(8):
            (appdir / f"resize-{index}.desktop").write_text(
                f"[Desktop Entry]\nType=Application\nName=Resize {index}\nExec=true\n")
        host_bin = root / "host-bin"
        host_bin.mkdir()
        host_log = root / "window-requests"
        kitten = host_bin / "kitten"
        kitten.write_text('#!/bin/sh\nprintf "%s\\n" "$*" >> "$WINDOW_REQUESTS"\n')
        kitten.chmod(0o755)
        host_env = dict(env, XDG_DATA_DIRS=str(system_data),
                        PATH=f"{host_bin}:{env['PATH']}", WINDOW_REQUESTS=str(host_log),
                        QUICKSHELF_FLEXIBLE="true", QUICKSHELF_RESIZE_SOCKET="unix:/fixture/control",
                        KITTY_WINDOW_ID="42")
        def requested(height):
            return lambda: host_log.exists() and host_log.read_text().endswith(f"--height {height}\n")

        run_tui(shelf, host_env,
                [(b"", requested(19)), (b"Fixture", requested(11)), (b"\x1b", None)],
                args=["--apps"])
        requests = host_log.read_text()
        assert "--match id:42 --unit cells --height 19" in requests, requests
        assert "--match id:42 --unit cells --height 11" in requests, requests
        assert "--width" not in requests, requests

        host_log.unlink()
        run_tui(shelf, dict(host_env, QUICKSHELF_WINDOW_MODE="solid"),
                [(b"", b"FixtureEditor"), (b"zzzz", b"Nomatchingapplications"), (b"\x1b", None)],
                args=["--apps"])
        assert not host_log.exists(), "Solid mode sent a resize request"

        # Edit the number directly in the config screen, then open the real launcher.
        run_tui(config, host_env, [
            (b"", b"Font"),
            (b"\x1b[A", b"Appsperlauncherpage"),
            (b"\r2\x13", b"Configurationsaved"),
            (b"\x1b", b"Close"),
            (b"\x1b", None),
        ])
        assert subprocess.check_output([config, "get", "launcher_apps_per_page"], env=host_env) == b"2\n"
        run_tui(shelf, host_env, [
            (b"", (b"Page1/5", b"Resize0")),
            (b"", requested(12)),
            (b"\x1b[6~", b"Resize1"),
            (b"\x1b[5~", b"FixtureEditor"),
            (b"\x1b", None),
        ], args=["--apps"])

        host_log.unlink()
        def save_limit():
            subprocess.run([config, "set", "launcher_apps_per_page", "3"], env=host_env, check=True)
            return True

        run_tui(shelf, host_env, [
            (b"", requested(12)),
            (b"", save_limit),
            (b"", requested(13)),
            (b"\x1b", None),
        ], args=["--apps"])

        for number in range(16):
            (appdir / f"extra-{number}.desktop").write_text(
                f"[Desktop Entry]\nType=Application\nName=ZZ Extra {number:02}\nExec=true\n")
        total = 25
        for limit in range(1, 25):
            host_log.unlink(missing_ok=True)
            subprocess.run([config, "set", "launcher_apps_per_page", str(limit)], env=host_env, check=True)
            page_steps = (total - 1) // limit
            final_count = total - page_steps * limit
            run_tui(shelf, host_env, [
                (b"", requested(limit + 10)),
                (b"\x1b[6~" * page_steps, requested(final_count + 10)),
                (b"\x1b[5~", requested(limit + 10)),
                (b"\x1b", None),
            ], args=["--apps"])
            expected = [limit + 10]
            if final_count != limit:
                expected += [final_count + 10, limit + 10]
            # Fast repeated page keys may resize intermediary pages before the final one.
            requests = host_log.read_text()
            assert "--width" not in requests, requests
            requested_sizes = [int(line.rsplit(" ", 1)[-1]) for line in requests.splitlines()]
            assert requested_sizes == expected, (limit, requested_sizes)

        for number, suffix in [(3, "Page end"), (4, "Next page start")]:
            (appdir / f"resize-{number}.desktop").write_text(
                f"[Desktop Entry]\nType=Application\nName=Resize {number} {suffix}\nExec=true\n")
        subprocess.run([config, "set", "launcher_apps_per_page", "5"], env=host_env, check=True)
        run_tui(shelf, host_env, [
            (b"", b"Page1/5"),
            (b"\x1b[B" * 4, b"Pageend"),
            (b"\x1b[6~", b"Nextpagestart"),
            (b"\x1b", None),
        ], args=["--apps"], terminal_rows=9)

        for index in range(3):
            (appdir / f"search-fixture-{index}.desktop").write_text(
                f"[Desktop Entry]\nType=Application\nName=Filtered tool {index}\nExec=true\n")
        host_log.unlink(missing_ok=True)
        run_tui(shelf, host_env, [
            (b"", requested(15)),
            (b"Filtered tool", requested(13)),
            (b" 0", requested(11)),
            (b"\x7f\x7f", requested(13)),
            (b"\x1b", None),
        ], args=["--apps"])
        assert "--width" not in host_log.read_text()


        run_tui(config, env, [
            (b"", b"Font"),
            # Switch tabs, then use the vertical arrows to choose a field.
            (b"\t", b"Defaultbrowser"),
            (b"\x1b[B\r", b"Chooseeditor"),
            (b"\x1bOR", b"DesktopIDorexecutablecommand"),
            (b"\x7f\x7f\x7f\x7fmicro\r", b"micro"),
            (b"\t", b"Wallpaperpath"),
            (b"\x13\x1b", None),
        ])
        assert subprocess.check_output([config, "get", "editor"], env=env) == b"micro\n"

        settings = root / "config/devdots/settings.env"
        saved = settings.read_bytes()
        runtime = root / "runtime"
        runtime.mkdir()
        fixture_bin = root / "bin"
        fixture_bin.mkdir()
        log = root / "preview.log"
        hyprctl = fixture_bin / "hyprctl"
        hyprctl.write_text('#!/bin/sh\nprintf "%s\\n" "$*" >> "$PREVIEW_LOG"\n')
        hyprctl.chmod(0o755)
        preview_env = dict(
            env,
            XDG_RUNTIME_DIR=str(runtime),
            HYPRLAND_INSTANCE_SIGNATURE="fixture",
            PREVIEW_LOG=str(log),
            PATH=f"{fixture_bin}:{env['PATH']}",
        )
        run_tui(config, preview_env, [
            (b"", b"Font"),
            (b"\x1bOS", b"Workspacestyle"),
            (b"\r\x1b[C", b"Unsavedchanges"),
            (b"\x1a\r\x1b[C", b"Unsavedchanges"),
            (b"\x1b", b"Tabs"),
            (b"\x1b", b"discard"),
            (b"\x1b", None),
        ])
        assert settings.read_bytes() == saved
        assert not (runtime / "devdots/settings-preview.env").exists()
        assert log.read_text().splitlines() == ["reload"] * 4

        hypr = root / "config/hypr"
        hypr.mkdir()
        declarations = hypr / "keybinds.lua"
        source = 'bind("BIND_LOCAL_1", "Custom shortcut", "F8", hl.dsp.exec_cmd("true"))\n'
        declarations.write_text(source)
        run_tui(config, env, [
            (b"", b"Font"),
            (b"\x1b[Z", b"F8"),
            (b" ", b"Press"),
            (b"\x1b[20~", b"Unsavedchanges"),
            (b"\x13", b"gurationsaved"),
            (b"\x1b", b"Tabs"),
            (b"\x1b", None),
        ])
        assert declarations.read_text() == source
        assert subprocess.check_output([config, "get", "bind_local_1"], env=env) == b"F9\n"

        notice_env = dict(env, XDG_RUNTIME_DIR=str(runtime), SWAYNC_ID="42",
                          SWAYNC_APP_NAME="Test App", SWAYNC_SUMMARY="First message",
                          SWAYNC_BODY="Notification body")
        subprocess.run([config, "notification-receive"], env=notice_env, check=True)
        second = dict(notice_env, SWAYNC_ID="43", SWAYNC_SUMMARY="Second message",
                      SWAYNC_BODY="Another alert", SWAYNC_URGENCY="Critical")
        subprocess.run([config, "notification-receive"], env=second, check=True)
        run_tui(config, notice_env, [(b"", (b"Anotheralert", b"History", b"Details", b"Controls")),
                                    (b"\x1b[<0;10;5M", b"Notificationbody"),
                                    (b"q", None)], args=["notifications"])
        run_tui(config, notice_env, [(b"", b"Notificationbody"),
                                    (b"\x1b[<0;98;1M", None)],
                args=["notification-popup", "42"])
        run_tui(config, notice_env, [(b"", b"Anotheralert")],
                args=["notification-popup", "43"])

        check_popup_close(config, root, env)

        subprocess.run([config, "set", "battery_display", "off",
                        "notification_corner", "bottom-left"], env=env, check=True)
        assert subprocess.check_output([config, "get", "battery_display"], env=env) == b"off\n"
        assert subprocess.check_output([config, "get", "notification_corner"], env=env) == b"bottom-left\n"
        assert subprocess.check_output([config, "get", "stt_visualizer"], env=env) == b"waveform\n"
        assert subprocess.check_output([config, "get", "popup_animation"], env=env) == b"inherit\n"
        assert subprocess.check_output([config, "get", "window_animation"], env=env) == b"crt-stepped\n"
        subprocess.run([config, "set", "stt_corner", "bottom-right", "popup_animation", "off",
                        "window_animation", "crt-smooth"],
                       env=env, check=True)
        assert subprocess.check_output([config, "get", "stt_corner"], env=env) == b"bottom-right\n"
        assert subprocess.check_output([config, "get", "popup_animation"], env=env) == b"off\n"
        assert subprocess.check_output([config, "get", "window_animation"], env=env) == b"crt-smooth\n"
        popup_env = dict(env, DEVDOTS_POPUP_ANIMATION="0",
                         XDG_CONFIG_HOME=str(root / "legacy-popup"))
        assert subprocess.check_output([config, "get", "popup_animation"], env=popup_env) == b"off\n"
        subprocess.run([config, "set", "popup_animation", "smooth"], env=env, check=True)
        assert subprocess.check_output([config, "get", "popup_animation"], env=env) == b"smooth\n"
        assert subprocess.run([config, "get", "stt_mode"], env=env, capture_output=True).returncode != 0
        session = root / "stt-preview"
        session.mkdir()

        def dictation_snapshot(phase, **values):
            temporary = session / "state.next"
            temporary.write_text(json.dumps(dict(phase=phase, **values)))
            temporary.replace(session / "state.json")

        def end_dictation():
            (session / "state.json").unlink()
            session.rmdir()

        dictation_snapshot("recording", waveform=[.8, -.8] * 24)
        run_tui(config, env, [
            (b"", (b"Dictation", b"Recording", b"\xe2\xa0")),
            (lambda: dictation_snapshot("transcribing"), b"Preparingaudio"),
            (lambda: dictation_snapshot("transcribing", progress=10), b"10%"),
            (lambda: dictation_snapshot("done", message="Copied to clipboard."), b"100%"),
            (end_dictation, None),
        ], args=["stt-overlay", str(session)], terminal_rows=8, terminal_columns=44)
        subprocess.run([config, "set", "stt_visualizer", "bars"], env=env, check=True)
        session.mkdir()
        dictation_snapshot("recording", elapsed=3, levels=[25, 50, 75, 100] * 5)
        run_tui(config, env, [
            (b"", (b"Recording", "█".encode())),
            (end_dictation, None),
        ], args=["stt-overlay", str(session)], terminal_rows=8, terminal_columns=44)



if __name__ == "__main__":
    main(*sys.argv[1:])
