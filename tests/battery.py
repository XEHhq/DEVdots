"""Verify Waybar battery visibility and charging status against fake sysfs."""

import importlib.util
from pathlib import Path
from tempfile import TemporaryDirectory

script = Path(__file__).resolve().parents[1] / "waybar/scripts/battery.py"
spec = importlib.util.spec_from_file_location("battery", script)
battery = importlib.util.module_from_spec(spec)
spec.loader.exec_module(battery)

with TemporaryDirectory() as root:
    supplies = Path(root)
    assert battery.render("auto", supplies)["text"] == ""
    assert "N/A" in battery.render("on", supplies)["text"]
    pack = supplies / "BAT0"
    pack.mkdir()
    for key, value in {"type": "Battery", "scope": "Device", "capacity": "14", "status": "Charging"}.items():
        (pack / key).write_text(value)
    assert battery.render("auto", supplies)["text"] == ""
    (pack / "scope").write_text("System")
    assert battery.render("auto", supplies)["text"].endswith("14%")
    assert battery.render("auto", supplies)["class"] == "charging"
    assert battery.render("off", supplies)["text"] == ""
    (pack / "present").write_text("0")
    assert battery.render("auto", supplies)["text"] == ""
