"""Exercise both installed terminal UIs and check their state through the CLI."""

import fcntl
import json
import os
from pathlib import Path
import pty
import re
import select
import struct
import subprocess
import sys
import tempfile
import termios
import time


def terminal_text(output):
    return re.sub(rb"\x1b\[[0-?]*[ -/]*[@-~]", b"", output).replace(b" ", b"")


def run_tui(executable, env, actions):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 100, 0, 0))
    process = subprocess.Popen(
        [executable], stdin=slave, stdout=slave, stderr=slave, env=env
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
            while expected not in terminal_text(output) and time.monotonic() < deadline:
                if select.select([master], [], [], 0.2)[0]:
                    output.extend(os.read(master, 8192))
            assert expected in terminal_text(output), (expected, terminal_text(output)[:1500])
        assert process.wait(timeout=8) == 0
    finally:
        if process.poll() is None:
            process.kill()
            process.wait()
        os.close(master)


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
        image = root / "an image.png"
        image.touch()
        run_tui(shelf, env, [
            (b"", b"Draganimagehere"),
            (b"\x1b[200~" + image.as_uri().encode() + b"\x1b[201~", b"animage.png"),
            (b"q", None),
        ])
        listed = subprocess.check_output([shelf, "list", "--json"], env=env)
        assert json.loads(listed)["images"] == [str(image)]
        run_tui(config, env, [
            (b"", b"DEVdotsConfiguration"),
            (b"2", b"tokyonight"),
            (b"j\r", b"Selectedtokyonight"),
            (b"\x13", b"ionsaved"),
            (b"q", None),
        ])
        assert subprocess.check_output([config, "get", "theme"], env=env) == b"tokyonight\n"


if __name__ == "__main__":
    main(*sys.argv[1:])
