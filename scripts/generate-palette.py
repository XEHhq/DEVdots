#!/usr/bin/env python3
"""Select a neutral Matugen scheme for essentially grayscale wallpapers."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib


def srgb_to_linear(byte):
    value = byte / 255
    return value / 12.92 if value <= 0.04045 else ((value + 0.055) / 1.055) ** 2.4


LINEAR_SRGB = tuple(map(srgb_to_linear, range(256)))
SAMPLE_PIXELS = 64 * 64
NEUTRAL_CHROMA = 0.025


def has_visible_chroma(red, green, blue):
    # In Oklab, a and b are color axes independent of lightness.
    r, g, b = (LINEAR_SRGB[value] for value in (red, green, blue))
    l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b) ** (1 / 3)
    m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b) ** (1 / 3)
    s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b) ** (1 / 3)
    a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s
    b = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s
    return a * a + b * b > NEUTRAL_CHROMA ** 2


def neutral_pixels(data):
    if len(data) != SAMPLE_PIXELS * 3:
        return False
    pixels = zip(data[::3], data[1::3], data[2::3])
    # Ignore isolated color speckles or compression noise in up to 1% of the image.
    chromatic = 0
    for r, g, b in pixels:
        if (r != g or g != b) and has_visible_chroma(r, g, b):
            chromatic += 1
            if chromatic > SAMPLE_PIXELS // 100:
                return False
    return True


def is_neutral(path):
    try:
        result = subprocess.run(
            ["ffmpeg", "-nostdin", "-v", "error", "-threads", "1", "-i", path,
             "-frames:v", "1", "-vf", "scale=64:64:flags=area", "-pix_fmt", "rgb24",
             "-threads:v", "1", "-f", "rawvideo", "pipe:1"],
            check=True, capture_output=True, timeout=6,
        )
        return neutral_pixels(result.stdout)
    except (OSError, subprocess.SubprocessError):
        return False


def write_neutral_browser_color(config):
    with Path(config).open("rb") as stream:
        entry = tomllib.load(stream).get("templates", {}).get("chromium_theme")
    if not entry:
        return
    destination = Path(os.path.expandvars(entry["output_path"])).expanduser()
    temporary = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", dir=destination.parent, delete=False) as stream:
            temporary = Path(stream.name)
            # Chromium builds contrasting grays for the frame and active tab from this seed.
            json.dump({"BrowserThemeColor": "#282828"}, stream)
            stream.write("\n")
        temporary.replace(destination)
    finally:
        if temporary:
            temporary.unlink(missing_ok=True)


if __name__ == "__main__":
    image, *options = sys.argv[1:]
    if is_neutral(image):
        completed = subprocess.run(
            ["matugen", "color", "hex", "#777777", "--type", "scheme-monochrome", *options],
            check=False,
        )
        if completed.returncode == 0 and "--config" in options:
            write_neutral_browser_color(options[options.index("--config") + 1])
        sys.exit(completed.returncode)

    source = ["image", image]
    if not sys.stdin.isatty():
        source.extend(["--source-color-index", "0"])
    os.execvp("matugen", ["matugen", *source, *options])
