#!/usr/bin/env python3
"""Set a static wallpaper with a resize strategy for each Hyprland output."""

import argparse
from collections import defaultdict
import json
from pathlib import Path
import subprocess
import sys

RESIZE = {"fill": "crop", "fit": "fit", "stretch": "stretch", "center": "no"}
POSITIONS = {
    "top-left": "0,1", "top": "0.5,1", "top-right": "1,1",
    "left": "0,0.5", "center": "center", "right": "1,0.5",
    "bottom-left": "0,0", "bottom": "0.5,0", "bottom-right": "1,0",
}


def best_resize(image, screen):
    width, height = image
    screen_width, screen_height = screen

    # Display small images at native resolution instead of visibly upscaling.
    if width <= screen_width and height <= screen_height:
        if min(width / screen_width, height / screen_height) <= 0.6:
            return "no"

    scaled_width, scaled_height = width * screen_height, height * screen_width
    retained = min(scaled_width, scaled_height) / max(scaled_width, scaled_height)
    if retained >= 0.97:
        return "stretch"
    if retained >= 0.85:
        return "crop"
    return "fit"


def read_command(args):
    return subprocess.check_output(args, text=True, stderr=subprocess.DEVNULL, timeout=3)


def image_size(image):
    commands = (
        ["magick", "identify", "-ping", "-format", "%w %h", f"{image}[0]"],
        ["identify", "-ping", "-format", "%w %h", f"{image}[0]"],
        ["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
         "stream=width,height", "-of", "csv=p=0:s=x", str(image)],
    )
    for command in commands:
        try:
            width, height = map(int, read_command(command).replace("x", " ").split())
            if width > 0 and height > 0:
                return width, height
        except (OSError, ValueError, subprocess.SubprocessError):
            continue
    return None


def output_sizes():
    try:
        namespaces = json.loads(read_command(["awww", "query", "--json"]))
        outputs = {}
        for output in namespaces.get("", []):
            width = round(output["width"] * output["scale"])
            height = round(output["height"] * output["scale"])
            if width > 0 and height > 0:
                outputs[output["name"]] = (width, height)
        if outputs:
            return outputs
    except (OSError, ValueError, TypeError, AttributeError, KeyError, subprocess.SubprocessError):
        pass

    try:
        monitors = json.loads(read_command(["hyprctl", "-j", "monitors"]))
    except (OSError, ValueError, subprocess.SubprocessError):
        return {}
    if not isinstance(monitors, list):
        return {}

    outputs = {}
    for monitor in monitors:
        if not isinstance(monitor, dict) or monitor.get("disabled") or monitor.get("mirrorOf") not in (None, "", "none"):
            continue
        name = monitor.get("name")
        width, height = monitor.get("width"), monitor.get("height")
        if not isinstance(name, str) or not name or not all(
            isinstance(dimension, int) and dimension > 0 for dimension in (width, height)
        ):
            continue
        if monitor.get("transform", 0) in (1, 3, 5, 7):
            width, height = height, width
        outputs[name] = (width, height)
    return outputs


def auto_outputs(image):
    size = image_size(image)
    if size is None:
        return {"fit": []}
    groups = defaultdict(list)
    for name, screen in output_sizes().items():
        groups[best_resize(size, screen)].append(name)
    return groups or {"fit": []}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("image", type=Path)
    parser.add_argument("mode", choices=["auto", *RESIZE])
    parser.add_argument("transition")
    parser.add_argument("duration")
    parser.add_argument("origin", choices=POSITIONS)
    args = parser.parse_args()
    image = args.image.resolve()
    groups = auto_outputs(image) if args.mode == "auto" else {RESIZE[args.mode]: []}
    for resize, outputs in groups.items():
        command = ["awww", "img", "--resize", resize,
                   "--transition-type", args.transition, "--transition-duration", args.duration,
                   "--transition-pos", POSITIONS[args.origin], "--transition-fps", "60"]
        if outputs:
            command.extend(["--outputs", ",".join(outputs)])
        subprocess.run([*command, "--", str(image)], check=True, timeout=15)


if __name__ == "__main__":
    try:
        main()
    except (OSError, subprocess.SubprocessError) as error:
        sys.exit(f"Could not apply wallpaper: {error}")
