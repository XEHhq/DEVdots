#!/bin/bash
# Optional, local speech-to-text for a Wayland session.
set -euo pipefail
umask 077

model_dir="$HOME/.local/share/whisper"
model="$model_dir/ggml-base.en.bin"
model_url=https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin
model_sha=a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002
unit=devdots-stt-recording.service

notify() {
    printf '%s\n' "$1" >&2
    if command -v notify-send >/dev/null 2>&1; then
        notify-send --app-name='DEVdots' --icon=audio-input-microphone 'Speech to text' "$1" || true
    fi
}

install_stt() {
    local packages=() package program
    for package in whisper-cpp pipewire-audio wl-clipboard curl; do
        case "$package" in
            whisper-cpp) program=whisper-cli ;;
            pipewire-audio) program=pw-record ;;
            wl-clipboard) program=wl-copy ;;
            curl) program=curl ;;
        esac
        if ! command -v "$program" >/dev/null 2>&1; then
            packages+=("$package")
        fi
    done
    if (( ${#packages[@]} )); then
        sudo pacman -S --needed -- "${packages[@]}"
    fi

    mkdir -p -- "$model_dir"
    exec 9>"$model_dir/install.lock"
    flock 9
    if [[ -f "$model" ]] &&
        printf '%s  %s\n' "$model_sha" "$model" | sha256sum --check --status; then
        printf 'Speech-to-text is already installed. Use Super+Ctrl+T to start or stop.\n'
        return
    fi

    stage="$(mktemp "$model_dir/.model.XXXXXX")"
    trap 'rm -f -- "$stage"' EXIT
    printf 'Downloading the English Whisper base model (148 MB)...\n'
    if ! curl --fail --silent --show-error --location --retry 2 \
        --connect-timeout 10 --max-time 300 --output "$stage" "$model_url" ||
        ! printf '%s  %s\n' "$model_sha" "$stage" | sha256sum --check --status; then
        printf 'Could not download and verify the Whisper model. Run dev if stt to retry.\n' >&2
        return 1
    fi
    mv -fT -- "$stage" "$model"
    printf 'Speech-to-text installed. Use Super+Ctrl+T to start or stop.\n'
}

toggle_stt() {
    local runtime result
    if [[ -z "${XDG_RUNTIME_DIR:-}" ]]; then
        notify 'Start speech-to-text from your Wayland desktop session.'
        return 1
    fi

    runtime="$XDG_RUNTIME_DIR/devdots/stt"
    mkdir -p -- "$runtime"
    audio="$runtime/recording.wav"
    transcript="$runtime/transcript"
    exec 9>"$runtime/toggle.lock"
    if ! flock -n 9; then
        notify 'Speech-to-text is busy.'
        return 0
    fi

    if ! systemctl --user is-active --quiet "$unit"; then
        if [[ ! -s "$model" ]] || ! command -v whisper-cli >/dev/null 2>&1 ||
            ! command -v pw-record >/dev/null 2>&1 || ! command -v wl-copy >/dev/null 2>&1; then
            notify 'Install speech-to-text first with dev if stt.'
            return 1
        fi
        if [[ -z "${WAYLAND_DISPLAY:-}" ]]; then
            notify 'Start speech-to-text from your Wayland desktop session.'
            return 1
        fi
        rm -f -- "$audio" "$transcript.txt"
        if ! systemd-run --user --quiet --collect --unit="$unit" \
            --property=Type=exec --property=KillSignal=SIGINT --property=TimeoutStopSec=5s \
            --property=UMask=0077 --property=PartOf=graphical-session.target \
            "$(command -v pw-record)" --rate=16000 --channels=1 --format=s16 "$audio"; then
            notify 'Could not start recording from the microphone.'
            return 1
        fi
        notify 'Recording. Press Super+Ctrl+T again to transcribe.'
        return 0
    fi

    if ! systemctl --user stop "$unit"; then
        notify 'Could not stop microphone recording.'
        return 1
    fi
    trap 'rm -f -- "$audio" "$transcript.txt"' EXIT
    if [[ ! -s "$audio" ]]; then
        notify 'No audio was recorded.'
        return 1
    fi

    notify 'Transcribing locally…'
    if ! whisper-cli --no-gpu --model "$model" --language en --file "$audio" \
        --no-prints --no-timestamps --output-txt --output-file "$transcript" >/dev/null ||
        [[ ! -f "$transcript.txt" ]]; then
        notify 'Speech-to-text could not transcribe the recording.'
        return 1
    fi
    result="$(sed 's/^[[:space:]]*//; s/[[:space:]]*$//; /^$/d' "$transcript.txt")"
    if [[ -z "$result" ]]; then
        notify 'No speech was transcribed.'
        return 0
    fi
    if ! printf '%s' "$result" | wl-copy --type 'text/plain;charset=utf-8' 9>&-; then
        notify 'Could not put the transcription on the clipboard.'
        return 1
    fi
    notify 'Transcription copied to the clipboard.'
}

case "$*" in
    install) install_stt ;;
    toggle) toggle_stt ;;
    *) printf 'Usage: %s install|toggle\n' "${0##*/}" >&2; exit 2 ;;
esac
