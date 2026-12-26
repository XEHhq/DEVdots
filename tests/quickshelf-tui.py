"""Exercise both installed terminal UIs and check their state through the CLI."""

import base64
import fcntl
import json
import os
from pathlib import Path
import pty
import re
import select
import socket
import struct
import subprocess
import sys
import tempfile
import termios
import threading
import time


def terminal_text(output):
    return re.sub(rb"\x1b\[[0-?]*[ -/]*[@-~]", b"", output).replace(b" ", b"")


def run_tui(executable, env, actions, args=(), terminal_rows=30):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", terminal_rows, 100, 0, 0))
    process = subprocess.Popen(
        [executable, *args], stdin=slave, stdout=slave, stderr=slave,
        env=env, start_new_session=True,
    )
    os.close(slave)
    try:
        for keys, expected in actions:
            if keys:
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
        run_tui(shelf, env, [
            (b"", b"Dragafileorfolderhere"),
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
        for activate in (b"\r", b"\x1b[<0;2;5M"):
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
                [(b"", requested(15)), (b"Fixture", requested(7)), (b"\x1b", None)],
                args=["--apps"])
        requests = host_log.read_text()
        assert "--match id:42 --unit cells --height 15" in requests, requests
        assert "--match id:42 --unit cells --height 7" in requests, requests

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
            (b"", requested(8)),
            (b"\x1b[6~", b"Resize1"),
            (b"\x1b[5~", b"FixtureEditor"),
            (b"\x1b", None),
        ], args=["--apps"])

        host_log.unlink()
        def save_limit():
            subprocess.run([config, "set", "launcher_apps_per_page", "3"], env=host_env, check=True)
            return True

        run_tui(shelf, host_env, [
            (b"", requested(8)),
            (b"", save_limit),
            (b"", requested(9)),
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
                (b"", requested(limit + 6)),
                (b"\x1b[6~" * page_steps, requested(final_count + 6)),
                (b"\x1b[5~", requested(limit + 6)),
                (b"\x1b", None),
            ], args=["--apps"])
            expected = [limit + 6]
            if final_count != limit:
                expected += [final_count + 6, limit + 6]
            # Fast repeated page keys may resize intermediary pages before the final one.
            requested_sizes = [int(line.rsplit(" ", 1)[-1]) for line in host_log.read_text().splitlines()]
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

        run_tui(config, env, [
            (b"", b"Font"),
            # Browse with the arrows, then edit the highlighted field.
            (b"\x1b[C", b"Defaultbrowser"),
            (b"\x1b[B\r\x7f\x7f\x7f\x7fmicro", b"micro"),
            # Escape returns to tab navigation, allowing Right to switch tabs.
            (b"\x1b", b"Tabs"),
            (b"\x1b[C", b"Wallpaperpath"),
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
            (b"\x1b[D", b"F8"),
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
        run_tui(config, notice_env, [(b"", b"Anotheralert"),
                                    (b"\x1b[<0;10;4M", b"Notificationbody"),
                                    (b"q", None)], args=["notifications"])
        run_tui(config, notice_env, [(b"", b"Notificationbody"),
                                    (b"\x1b[<0;98;1M", None)],
                args=["notification-popup", "42"])
        run_tui(config, notice_env, [(b"", b"Anotheralert")],
                args=["notification-popup", "43"])

        subprocess.run([config, "set", "battery_display", "off",
                        "notification_corner", "bottom-left"], env=env, check=True)
        assert subprocess.check_output([config, "get", "battery_display"], env=env) == b"off\n"
        assert subprocess.check_output([config, "get", "notification_corner"], env=env) == b"bottom-left\n"



if __name__ == "__main__":
    main(*sys.argv[1:])
