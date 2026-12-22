"""Check the optional Finder package installation without invoking pacman."""
import errno
import os
from pathlib import Path
import pty
import select
import subprocess
import tempfile
import time


with tempfile.TemporaryDirectory() as directory:
    wrapper = Path(directory) / "finder-options.sh"
    installer = Path(__file__).resolve().parents[1] / "install.sh"
    wrapper.write_text(
        installer.read_text().split("\n# MAIN\n", 1)[0]
        + '\nsudo() { printf "Install: %s\\n" "$*"; }\n'
        + 'install_finder_tools "$1"\n'
    )
    transaction = b"Install: pacman -S --needed --noconfirm imagemagick poppler"
    for choice, expected in (("ask", False), ("no", False), ("yes", True)):
        result = subprocess.run(["bash", wrapper, choice], stdin=subprocess.DEVNULL,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, check=True)
        assert (transaction in result.stdout) == expected, result.stdout
        assert b"conversion tools (" not in result.stdout

    for reply, expected in ((b"\n", False), (b"n\n", False), (b"yes\n", True)):
        master, slave = pty.openpty()
        process = subprocess.Popen(["bash", wrapper, "ask"], stdin=slave, stdout=slave, stderr=slave)
        os.close(slave)
        try:
            output = bytearray()
            deadline = time.monotonic() + 5
            while b"[y/N]" not in output and time.monotonic() < deadline:
                if select.select([master], [], [], 0.2)[0]:
                    output += os.read(master, 4096)
            assert b"[y/N]" in output, output
            os.write(master, reply)
            assert process.wait(timeout=5) == 0
            while select.select([master], [], [], 0)[0]:
                try:
                    output += os.read(master, 4096)
                except OSError as error:
                    if error.errno != errno.EIO:
                        raise
                    break
            assert (transaction in output) == expected, output
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
            os.close(master)
