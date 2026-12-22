#!/usr/bin/env python3
"""Render the host battery indicator for Waybar."""

import json
import os
from pathlib import Path


def read(path):
    try:
        return path.read_text().strip()
    except OSError:
        return ""


def settings(path):
    return dict(line.split("=", 1) for line in read(path).splitlines() if "=" in line)


def mode():
    config = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config")
    values = settings(config / "devdots/settings.env")
    if runtime := os.environ.get("XDG_RUNTIME_DIR"):
        draft = settings(Path(runtime) / "devdots/settings-preview.env")
        pid = draft.get("DEVDOTS_PREVIEW_PID", "")
        if pid.isdecimal() and Path(f"/proc/{pid}/stat").is_file():
            values.update(draft)
    return values.get("DEVDOTS_BATTERY_DISPLAY", os.environ.get("DEVDOTS_BATTERY_DISPLAY", "auto"))


def render(mode, supplies):
    hidden = {"text": "", "tooltip": ""}
    if mode == "off":
        return hidden
    batteries = []
    for supply in sorted(supplies.glob("*")):
        if (read(supply / "type") != "Battery" or read(supply / "present") == "0"
                or read(supply / "scope") == "Device"):
            continue
        capacity = read(supply / "capacity")
        if capacity.isdecimal() and 0 <= int(capacity) <= 100:
            batteries.append((supply.name, int(capacity), read(supply / "status")))
    if not batteries:
        return {"text": "\U000f0091 N/A", "class": "unavailable",
                "tooltip": "No system battery detected"} if mode == "on" else hidden

    percent = round(sum(value for _, value, _ in batteries) / len(batteries))
    charging = any(status == "Charging" for _, _, status in batteries)
    icons = (0xF008E, *range(0xF007A, 0xF0083), 0xF0079)
    icon = chr(0xF0084 if charging else icons[min(10, (percent + 5) // 10)])
    css = "charging" if charging else "critical" if percent <= 10 else "warning" if percent <= 20 else "normal"
    tooltip = "\n".join(f"{name}: {value}% ({status or 'Unknown'})" for name, value, status in batteries)
    return {"text": f"{icon} {percent}%", "class": css, "tooltip": tooltip, "percentage": percent}


if __name__ == "__main__":
    print(json.dumps(render(mode(), Path("/sys/class/power_supply"))))
