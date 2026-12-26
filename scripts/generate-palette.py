#!/usr/bin/env python3
"""Select a neutral Matugen scheme for essentially grayscale wallpapers."""
import json
import os
from pathlib import Path
import shutil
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


def templates(config):
    with Path(config).open("rb") as stream:
        return tomllib.load(stream).get("templates", {})


def output_path(entry):
    return Path(os.path.expandvars(entry["output_path"])).expanduser().absolute()


def staged_path(path, stage):
    return stage / path.relative_to(path.anchor) if stage else path


def write_neutral_browser_color(config, stage=None):
    entry = templates(config).get("chromium_theme")
    if not entry:
        return
    destination = staged_path(output_path(entry), stage)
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


def cached_outputs(stage, config):
    destinations = [output_path(entry) for entry in templates(config).values()]
    files = [(staged_path(path, stage), path) for path in destinations]
    if not files or not all(source.is_file() for source, _ in files):
        raise ValueError("Incomplete wallpaper palette")
    return files


def apply_cache(directory, config):
    files = cached_outputs(directory / "palette", config)
    for source, destination in files:
        if destination.is_file() and source.read_bytes() == destination.read_bytes():
            continue
        destination.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile(dir=destination.parent, delete=False) as stream:
            temporary = Path(stream.name)
        try:
            shutil.copyfile(source, temporary)
            temporary.chmod(0o644)
            temporary.replace(destination)
        finally:
            temporary.unlink(missing_ok=True)


def generate(image, options, config=None, stage=None):
    neutral = is_neutral(image)
    if neutral:
        source = ["color", "hex", "#777777", "--type", "scheme-monochrome"]
    else:
        source = ["image", image]
        if stage or not sys.stdin.isatty():
            source.extend(["--source-color-index", "0"])
    if stage:
        for entry in templates(config).values():
            staged_path(output_path(entry), stage).parent.mkdir(parents=True, exist_ok=True)
        options = [*options, "--prefix", str(stage)]
    result = subprocess.run(["matugen", *source, *options], check=False)
    if result.returncode == 0 and neutral and config:
        write_neutral_browser_color(config, stage)
    return result.returncode


def main(args):
    if args[0] == "--apply-cache":
        directory, config = args[1:]
        apply_cache(Path(directory), config)
        return 0
    image, *options = args
    config = options[options.index("--config") + 1] if "--config" in options else None
    if "--cache-to" not in options:
        return generate(image, options, config)
    index = options.index("--cache-to")
    directory = Path(options[index + 1]).absolute()
    del options[index:index + 2]
    marker = directory / ".done"
    marker.unlink(missing_ok=True)
    with tempfile.TemporaryDirectory(dir=directory) as staging:
        stage = Path(staging) / "palette"
        result = generate(image, options, config, stage)
        if result:
            return result
        cached_outputs(stage, config)
        published = directory / "palette"
        if published.is_dir():
            shutil.rmtree(published)
        stage.replace(published)
        marker.touch()
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except (OSError, ValueError) as error:
        sys.exit(str(error))
