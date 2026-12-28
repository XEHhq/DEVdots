"""Check feature installation and the recording toggle with isolated backends."""
import fcntl
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

REPO = Path(__file__).resolve().parents[1]
URL = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin"
SHA = "a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002"
UNIT = "devdots-stt-recording.service"

BACKEND = r"""#!/usr/bin/env python3
import json
import os
from pathlib import Path
import sys
import subprocess
import time
import wave

command = Path(sys.argv[0]).name
args = sys.argv[1:]
root = Path(os.environ["STT_TEST_ROOT"])
active = root / "active"
with (root / "calls").open("a") as log:
    print(json.dumps([command, *args]), file=log)

if command == "sudo":
    assert args == ["pacman", "-S", "--needed", "--", "pipewire-audio"]
elif command == "curl":
    assert args[-1] == os.environ["STT_TEST_URL"]
    Path(args[args.index("--output") + 1]).write_bytes(b"fixture model")
elif command == "sha256sum":
    checksum, filename = sys.stdin.read().strip().split("  ", 1)
    assert checksum == os.environ["STT_TEST_SHA"]
    assert Path(filename).read_bytes() == b"fixture model"
    sys.exit(int("STT_TEST_BAD_DIGEST" in os.environ))
elif command == "systemctl":
    assert args[0] == "--user"
    assert args[-1] == os.environ["STT_TEST_UNIT"]
    assert args[1] == "is-active"
    directory = Path(active.read_text()) if active.exists() else None
    sys.exit(0 if directory and directory.is_dir() and not (directory / "result").exists() else 3)
elif command == "systemd-run":
    assert "--unit=" + os.environ["STT_TEST_UNIT"] in args
    assert "--collect" in args and "--property=UMask=0077" in args
    session = Path(args[-3])
    active.write_text(str(session))
    with (root / "worker.log").open("ab") as log:
        subprocess.Popen(args[-5:], stdin=subprocess.DEVNULL, stdout=log, stderr=log,
                         start_new_session=True, close_fds=True)
elif command == "pw-record":
    assert args[:-1] == ["--rate=16000", "--channels=1", "--format=s16"]
    with wave.open(args[-1], "wb") as wav:
        wav.setparams((1, 2, 16000, 0, "NONE", "not compressed"))
        try:
            while True:
                wav.writeframesraw((b"\x00\x20" * 45 + b"\x00\xe0" * 45) * 24)
                time.sleep(.02)
        except KeyboardInterrupt:
            pass
elif command == "devdots-config-screen":
    assert args == ["get", "stt_corner"]
    print("bottom-left")
elif command == "kitty":
    assert "devdots-stt-bottom-left" in args and "stt-overlay" in args
elif command == "whisper-cli":
    assert "--print-progress" in args
    source = Path(args[args.index("--file") + 1])
    assert source.name == "recording.wav" and (source.parent / "stop").is_file()
    with wave.open(str(source), "rb") as audio:
        assert audio.getframerate() == 16000 and audio.getnframes() > 0
    print("fixture_callback: progress = 10%", file=sys.stderr, flush=True)
    time.sleep(.45)
    assert Path(args[args.index("--model") + 1]) == (
        Path(os.environ["HOME"]) / ".local/share/whisper/ggml-base.en.bin")
    assert args[args.index("--language") + 1] == "en"
    if "STT_TEST_WHISPER_FAILED" in os.environ:
        sys.exit(9)
    prefix = args[args.index("--output-file") + 1]
    text = "   \n" if "STT_TEST_NO_TEXT" in os.environ else "  English dictation.  \n"
    Path(prefix + ".txt").write_text(text)
elif command == "wl-copy":
    assert args == ["--type", "text/plain;charset=utf-8"]
    (root / "clipboard").write_bytes(sys.stdin.buffer.read())
elif command != "notify-send":
    raise AssertionError(command)
"""


def main():
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        home = root / "home"
        runtime = root / "runtime"
        binaries = root / "bin"
        for folder in (home, runtime, binaries):
            folder.mkdir()
        backend = binaries / "backend"
        backend.write_text(BACKEND)
        backend.chmod(0o755)
        for command in ("sudo", "curl", "sha256sum", "systemctl", "systemd-run", "pw-record",
                        "whisper-cli", "wl-copy", "notify-send"):
            (binaries / command).symlink_to(backend)
        (binaries / "devdots").symlink_to(REPO / "scripts/devdots")
        env = dict(os.environ, HOME=str(home), XDG_DATA_HOME=str(root / "other-data"),
                   XDG_RUNTIME_DIR=str(runtime), WAYLAND_DISPLAY="wayland-test", XDG_BIN_HOME=str(binaries),
                   STT_TEST_ROOT=str(root), STT_TEST_SHA=SHA, STT_TEST_URL=URL,
                   STT_TEST_UNIT=UNIT, PATH=f"{binaries}:{os.environ['PATH']}")
        model = home / ".local/share/whisper/ggml-base.en.bin"
        recordings = runtime / "devdots/stt"
        clipboard = root / "clipboard"

        def invoke(*argv, ok=True, **overrides):
            result = subprocess.run(argv, env=dict(env, **overrides), capture_output=True, text=True)
            assert (result.returncode == 0) == ok, result
            return result.stdout + result.stderr

        assert "dev if stt" in invoke("devdots", "stt", ok=False)
        invoke("devdots", "if", "unknown", ok=False)
        invoke("devdots", "if", "stt", ok=False, STT_TEST_BAD_DIGEST="1")
        assert not model.exists() and not list(model.parent.glob(".model.*"))
        install_bin = root / "install-bin"
        install_bin.mkdir()
        for command in ("bash", "python3", "readlink", "dirname", "mkdir", "flock", "mktemp", "mv", "rm"):
            (install_bin / command).symlink_to(shutil.which(command))
        for command in ("devdots", "sudo", "curl", "sha256sum", "whisper-cli", "wl-copy"):
            (install_bin / command).symlink_to(binaries / command)
        invoke("bash", "-c", 'source "$1"; dev if stt', "bash", REPO / "bash/devdots.bash",
               PATH=str(install_bin))
        assert model.read_bytes() == b"fixture model"
        assert not list(model.parent.glob(".model.*"))
        assert "already installed" in invoke("devdots", "if", "stt")
        assert sum(json.loads(line)[0] == "curl" for line in (root / "calls").read_text().splitlines()) == 2
        assert any(json.loads(line)[0] == "sudo" for line in (root / "calls").read_text().splitlines())

        def wait_for(check):
            deadline = time.monotonic() + 8
            while time.monotonic() < deadline:
                try:
                    if check():
                        return
                except (FileNotFoundError, json.JSONDecodeError):
                    pass
                time.sleep(.04)
            raise AssertionError((check, (root / "worker.log").read_text()))

        def session():
            return Path((root / "active").read_text())

        def snapshot():
            return json.loads((session() / "state.json").read_text())

        assert "Wayland" in invoke("devdots", "stt", ok=False, WAYLAND_DISPLAY="")
        assert "Recording." in invoke("devdots", "stt")
        wait_for(lambda: any(snapshot().get("levels", [])))
        assert (session() / "recording.wav").is_file() and not clipboard.exists()
        with (recordings / "toggle.lock").open("r") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            assert "busy" in invoke("devdots", "stt")
            assert not (session() / "stop").exists()

        batch = subprocess.Popen(["devdots", "stt"], env=env,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        try:
            wait_for(lambda: snapshot().get("progress") == 10)
            stdout, stderr = batch.communicate(timeout=8)
            assert batch.returncode == 0 and "copied to the clipboard" in stdout + stderr
        finally:
            if batch.poll() is None:
                batch.kill()
                batch.communicate()

        assert clipboard.read_bytes() == b"English dictation."
        assert not session().exists()

        invoke("devdots", "stt", STT_TEST_NO_TEXT="1")
        wait_for(lambda: any(snapshot().get("levels", [])))
        assert "No speech" in invoke("devdots", "stt")
        assert clipboard.read_bytes() == b"English dictation."
        invoke("devdots", "stt", STT_TEST_WHISPER_FAILED="1")
        wait_for(lambda: any(snapshot().get("levels", [])))
        assert "could not transcribe" in invoke("devdots", "stt", ok=False)
        assert not session().exists()

        for command in ("devdots-config-screen", "kitty"):
            (binaries / command).symlink_to(backend)
        invoke("devdots", "stt", DEVDOTS_STT_MODE="live")
        wait_for(lambda: any(snapshot().get("waveform", [])))
        wait_for(lambda: (session() / "recording.wav").stat().st_size > 16_000 * 2 * 8)
        assert snapshot()["phase"] == "recording"
        assert (session() / "overlay").is_file()
        assert not (session() / "decode.log").exists()
        invoke("devdots", "stt")
        assert clipboard.read_bytes() == b"English dictation."
        assert not session().exists()


if __name__ == "__main__":
    main()
