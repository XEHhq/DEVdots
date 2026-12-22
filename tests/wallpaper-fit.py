"""Exercise auto resize, rotation, and fallback without a desktop session."""
import importlib.util
import json
from pathlib import Path
from unittest.mock import patch

script = Path(__file__).resolve().parents[1] / "scripts/apply-wallpaper.py"
spec = importlib.util.spec_from_file_location("wallpaper", script)
wallpaper = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wallpaper)

assert wallpaper.best_resize((640, 480), (1920, 1080)) == "no"
assert wallpaper.best_resize((3840, 2160), (1920, 1080)) == "stretch"
assert wallpaper.best_resize((3840, 2400), (1920, 1080)) == "crop"
assert wallpaper.best_resize((3840, 2160), (1080, 1920)) == "fit"

monitors = [
    {"name": "DP-1", "width": 1920, "height": 1080, "transform": 0},
    {"name": "DP-2", "width": 1920, "height": 1080, "transform": 1},
    {"name": "HDMI-A-1", "width": 1920, "height": 1080, "transform": 0},
]
with patch.object(wallpaper, "read_command", side_effect=["3840 2160", "unsupported", json.dumps(monitors)]):
    assert wallpaper.auto_outputs(Path("wallpaper.png")) == {
        "stretch": ["DP-1", "HDMI-A-1"],
        "fit": ["DP-2"],
    }
awww = {"": [{"name": "scaled", "width": 1280, "height": 720, "scale": 1.5}]}
with patch.object(wallpaper, "read_command", side_effect=["3840 2160", json.dumps(awww)]):
    assert wallpaper.auto_outputs(Path("wallpaper.png")) == {"stretch": ["scaled"]}
with patch.object(wallpaper, "read_command", side_effect=[FileNotFoundError, "640 480"]):
    assert wallpaper.image_size(Path("wallpaper.png")) == (640, 480)

with patch.object(wallpaper, "read_command", side_effect=[FileNotFoundError, FileNotFoundError, "640x480"]) as command:
    assert wallpaper.image_size(Path("wallpaper.png")) == (640, 480)
    assert command.call_args.args[0][0] == "ffprobe"

with patch.object(wallpaper, "read_command", side_effect=FileNotFoundError):
    assert wallpaper.auto_outputs(Path("wallpaper.png")) == {"fit": []}

with patch.object(wallpaper.sys, "argv", ["apply-wallpaper.py", "wallpaper.png",
                                         "center", "grow", "1", "center"]), \
     patch.object(wallpaper, "auto_outputs") as auto, \
     patch.object(wallpaper.subprocess, "run") as run:
    wallpaper.main()
    auto.assert_not_called()
    assert run.call_args.args[0][0:4] == ["awww", "img", "--resize", "no"]
