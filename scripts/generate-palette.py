#!/usr/bin/env python3
"""Select a neutral Matugen scheme for essentially grayscale wallpapers."""
import os
import subprocess
import sys


def neutral_pixels(data):
    pixels = zip(data[::3], data[1::3], data[2::3])
    chromatic = sum(max(pixel) - min(pixel) > 12 for pixel in pixels)
    return len(data) == 64 * 64 * 3 and chromatic <= 40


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


if __name__ == "__main__":
    image, *options = sys.argv[1:]
    if is_neutral(image):
        source = ["color", "hex", "#777777", "--type", "scheme-monochrome"]
    else:
        source = ["image", image]
        if not sys.stdin.isatty():
            source.extend(["--source-color-index", "0"])
    os.execvp("matugen", ["matugen", *source, *options])
