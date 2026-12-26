"""Verify that wallpaper generation is isolated and selection reuses its result."""

import json
import os
from pathlib import Path
import subprocess
import tempfile

repo = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as path:
    root = Path(path)
    config = root / "config"
    matugen = config / "matugen"
    matugen.mkdir(parents=True)
    active = matugen / "chromium-theme.json"
    active.write_text('{"BrowserThemeColor":"#445566"}\n')
    (matugen / "config.toml").write_text(
        f'[config]\n[templates.chromium_theme]\noutput_path = "{active}"\n'
    )
    (matugen / "generate-palette.py").symlink_to(repo / "scripts/generate-palette.py")
    (matugen / "reload-theme.sh").write_text("#!/bin/sh\nexit 0\n")
    (matugen / "reload-theme.sh").chmod(0o755)
    bin_dir = root / "bin"
    bin_dir.mkdir()

    def executable(name, body):
        path = bin_dir / name
        path.write_text(body)
        path.chmod(0o755)

    executable("matugen", """#!/usr/bin/env python3
import json, os, sys, tomllib
from pathlib import Path
args = sys.argv[1:]
with Path(args[args.index("--config") + 1]).open("rb") as stream:
    output = Path(tomllib.load(stream)["templates"]["chromium_theme"]["output_path"])
stage = Path(args[args.index("--prefix") + 1])
destination = stage / output.relative_to("/")
color = Path(args[1]).read_text()
destination.write_text(json.dumps({"BrowserThemeColor": color}))
with Path(os.environ["GEN_LOG"]).open("a") as stream:
    print(color, file=stream)
""")
    executable("ffmpeg", "#!/bin/sh\nexit 1\n")
    executable("awww", "#!/bin/sh\nexit 0\n")
    executable("pgrep", '#!/bin/sh\n[ "$2" = awww-daemon ]\n')
    executable("pkill", "#!/bin/sh\nexit 0\n")
    executable("notify-send", "#!/bin/sh\nexit 0\n")
    log = root / "generations"
    env = dict(os.environ, HOME=str(root), XDG_CONFIG_HOME=str(config),
               XDG_CACHE_HOME=str(root / "cache"), XDG_BIN_HOME=str(bin_dir),
               PATH=f"{bin_dir}:{os.environ['PATH']}", GEN_LOG=str(log))
    for name, color in [("first", "#723431"), ("second", "#20604d")]:
        wallpaper = root / name / "wall.png"
        wallpaper.parent.mkdir()
        wallpaper.write_text(color)

    first = root / "first/wall.png"
    second = root / "second/wall.png"
    stage = root / "stage"
    stage.mkdir()
    subprocess.run(["python3", repo / "scripts/generate-palette.py", first,
                    "--config", matugen / "config.toml", "--cache-to", stage], env=env, check=True)
    assert json.loads(active.read_text())["BrowserThemeColor"] == "#445566"

    for wallpaper in [first, second, first]:
        subprocess.run(["bash", repo / "scripts/wallpaper-select.sh", wallpaper], env=env, check=True)
        assert json.loads(active.read_text())["BrowserThemeColor"] == wallpaper.read_text()
    assert log.read_text().splitlines() == ["#723431", "#723431", "#20604d"]
    assert (root / "cache/current_wallpaper.txt").read_text().strip() == str(first)
