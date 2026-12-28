"""Record and decode private dictation sessions without taking over the desktop."""
import json
import math
from pathlib import Path
import re
import signal
import struct
import subprocess
import sys
import time
import wave

RATE = 16000
FRAME = 1024
CHUNK = RATE * 2 * 8
FREQUENCIES = [90 * (5400 / 90) ** (index / 19) for index in range(20)]
COEFFICIENTS = [2 * math.cos(2 * math.pi * hz / RATE) for hz in FREQUENCIES]
WINDOW = [0.5 - 0.5 * math.cos(2 * math.pi * index / (FRAME - 1)) for index in range(FRAME)]
PROGRESS = re.compile(rb"progress\s*=\s*(\d{1,3})%")


def write_atomic(path, value):
    temporary = path.with_suffix(".next")
    temporary.write_text(value, encoding="utf-8")
    temporary.replace(path)


def wav_data_offset(path):
    # PipeWire writes a WAV file whose declared length is finalized on stop.
    # Locate the data chunk once, then sample bytes that already exist on disk.
    with path.open("rb") as audio:
        header = audio.read(12)
        if not (header[:4] == b"RIFF" and header[8:] == b"WAVE"):
            return None
        while audio.tell() < 65536:
            chunk = audio.read(8)
            if len(chunk) != 8:
                return None
            name, size = struct.unpack("<4sI", chunk)
            if name == b"data":
                return audio.tell()
            audio.seek(size + (size & 1), 1)
    return None


def pcm_bytes(audio, start, count):
    with audio.open("rb") as stream:
        stream.seek(start)
        return stream.read(count)


def visualizer(payload):
    samples = [sample / 32768 for (sample,) in struct.iter_unpack("<h", payload)]
    if not samples:
        return [], []
    waveform = []
    for index in range(48):
        group = samples[index * len(samples) // 48:(index + 1) * len(samples) // 48]
        waveform.append(round(max(group, key=abs, default=0), 3))
    if len(samples) != FRAME:
        return [0] * len(COEFFICIENTS), waveform
    tapered = [sample * window for sample, window in zip(samples, WINDOW)]
    levels = []
    for coefficient in COEFFICIENTS:
        previous = older = 0.0
        for sample in tapered:
            previous, older = sample + coefficient * previous - older, previous
        power = max(0, previous**2 + older**2 - coefficient * previous * older)
        db = 20 * math.log10(max(1e-6, math.sqrt(power) * 4 / FRAME))
        levels.append(min(100, max(0, round((db + 60) * (100 / 60)))))
    return levels, waveform


class Decoder:
    def __init__(self, session, model, source, end):
        self.end = end
        self.text = session / "decoded.txt"
        self.log = session / "decode.log"
        self.text.unlink(missing_ok=True)
        with self.log.open("wb") as output:
            self.process = subprocess.Popen(
                ["whisper-cli", "--no-gpu", "--model", model, "--language", "en",
                 "--file", source, "--no-prints", "--no-timestamps", "--print-progress",
                 "--output-txt", "--output-file", str(self.text.with_suffix(""))],
                stdout=subprocess.DEVNULL, stderr=output,
            )

    def progress(self):
        size = self.log.stat().st_size
        marks = PROGRESS.findall(pcm_bytes(self.log, max(0, size - 4096), 4096))
        return min(99, int(marks[-1])) if marks else None

    def result(self):
        if self.process.returncode != 0:
            raise RuntimeError("Whisper could not transcribe the recording.")
        return " ".join(self.text.read_text(encoding="utf-8").split())


def end_process(process, sig):
    if process and process.poll() is None:
        process.send_signal(sig)
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def transcribe(session, model, mode, has_overlay):
    audio = session / "recording.wav"
    segment = session / "segment.wav"
    stop = session / "stop"
    text_parts = []
    recorder = decoder = offset = None
    processed = total = 0
    started = time.monotonic()

    def state(phase, **fields):
        write_atomic(session / "state.json", json.dumps(dict(
            phase=phase, elapsed=int(time.monotonic() - started), **fields
        )))

    def decode(start, end):
        source = audio
        if mode == "live":
            with wave.open(str(segment), "wb") as target:
                target.setparams((1, 2, RATE, 0, "NONE", "not compressed"))
                target.writeframes(pcm_bytes(audio, offset + start, end - start))
            source = segment
        return Decoder(session, model, source, end)

    try:
        state("starting")
        recorder = subprocess.Popen(
            ["pw-record", "--rate=16000", "--channels=1", "--format=s16", audio]
        )
        while not stop.exists():
            if recorder.poll() is not None:
                raise RuntimeError("Microphone recording stopped unexpectedly.")
            if audio.exists():
                if offset is None:
                    offset = wav_data_offset(audio)
                if offset is not None:
                    total = max(0, (audio.stat().st_size - offset) // 2 * 2)
            if decoder is not None and decoder.process.poll() is not None:
                text_parts.append(decoder.result())
                processed = decoder.end
                decoder = None
            if mode == "live" and decoder is None and total - processed >= CHUNK:
                decoder = decode(processed, processed + CHUNK)
            levels, waveform = visualizer(
                pcm_bytes(audio, offset + max(0, total - 2 * FRAME), min(total, 2 * FRAME))
                if offset is not None else b""
            )
            preview = text_parts[-1][-72:] if text_parts else ""
            state("recording", levels=levels, waveform=waveform, message=preview)
            time.sleep(0.09)

        end_process(recorder, signal.SIGINT)
        if audio.exists() and offset is None:
            offset = wav_data_offset(audio)
        total = max(0, (audio.stat().st_size - offset) // 2 * 2) if offset is not None else 0
        state("transcribing")
        while decoder is not None or processed < total:
            if decoder is None:
                decoder = decode(processed, total)
            while decoder.process.poll() is None:
                fraction = decoder.progress()
                if fraction is not None:
                    fraction = min(99, (processed * 100 + (decoder.end - processed) * fraction) // max(total, 1))
                state("transcribing", progress=fraction)
                time.sleep(0.09)
            text_parts.append(decoder.result())
            processed = decoder.end
            decoder = None

        result = " ".join(part for part in text_parts if part)
        if result:
            write_atomic(session / "transcript.txt", result)
        state("transcribing", progress=100)
        write_atomic(session / "result", "ok" if result else "empty")
    except (OSError, RuntimeError, ValueError) as error:
        message = str(error)
        state("error", message=message)
        print(message, file=sys.stderr)
        if not stop.exists() and not has_overlay:
            try:
                subprocess.run(
                    ["notify-send", "--app-name=DEVdots", "Speech to text", message],
                    check=False,
                )
            except FileNotFoundError:
                pass
        write_atomic(session / "result", "error")
    finally:
        end_process(recorder, signal.SIGINT)
        if decoder:
            end_process(decoder.process, signal.SIGTERM)
        for path in (audio, segment, session / "decoded.txt", session / "decode.log"):
            path.unlink(missing_ok=True)


def cancel(signum, frame):
    raise InterruptedError("Dictation session ended.")


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, cancel)
    transcribe(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], sys.argv[4] == "overlay")
