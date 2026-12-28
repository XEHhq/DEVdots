#!/bin/bash
# Optional, local speech-to-text for a Wayland session.
set -euo pipefail
umask 077

model_dir="$HOME/.local/share/whisper"
model="$model_dir/ggml-base.en.bin"
model_url=https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin
model_sha=a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002
unit=devdots-stt-recording.service
script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"

notify() {
    printf '%s\n' "$1" >&2
    if command -v notify-send >/dev/null 2>&1; then
        notify-send --app-name='DEVdots' --icon=audio-input-microphone 'Speech to text' "$1" || true
    fi
}

install_stt() {
    local packages=() package program
    for package in whisper-cpp pipewire-audio wl-clipboard curl python; do
        case "$package" in
            whisper-cpp) program=whisper-cli ;;
            pipewire-audio) program=pw-record ;;
            wl-clipboard) program=wl-copy ;;
            curl) program=curl ;;
            python) program=python3 ;;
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

start_session() {
    local corner mode popup=fallback
    if [[ ! -s "$model" ]] || ! command -v whisper-cli >/dev/null 2>&1 ||
        ! command -v pw-record >/dev/null 2>&1 || ! command -v wl-copy >/dev/null 2>&1 ||
        ! command -v python3 >/dev/null 2>&1; then
        notify 'Install speech-to-text first with dev if stt.'
        return 1
    fi
    if [[ -z "${WAYLAND_DISPLAY:-}" ]]; then
        notify 'Start speech-to-text from your Wayland desktop session.'
        return 1
    fi
    app="${XDG_BIN_HOME:-$HOME/.local/bin}/devdots-config-screen"
    corner=top-right
    mode=batch
    if [[ -x "$app" ]] && corner=$("$app" get stt_corner 2>/dev/null); then
        mode=$("$app" get stt_mode 2>/dev/null) || mode=batch
        if command -v kitty >/dev/null 2>&1; then popup=overlay; fi
    fi
    case "$corner" in
        top-right|top-left|bottom-right|bottom-left) ;;
        *) corner=top-right ;;
    esac
    [[ "$mode" = live ]] || mode=batch

    if [[ -n "$session" ]]; then rm -rf -- "$session"; fi
    session=$(mktemp -d "$runtime/session.XXXXXX")
    printf '%s\n' "${session##*/}" > "$runtime/current"
    if ! systemd-run --user --quiet --collect --unit="$unit" \
        --property=Type=exec --property=UMask=0077 --property=PartOf=graphical-session.target \
        --setenv="PATH=$PATH" --setenv="XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR" \
        "$(command -v python3)" "$script_dir/stt-session.py" "$session" "$model" "$mode" "$popup"; then
        rm -rf -- "$session"
        rm -f -- "$runtime/current"
        notify 'Could not start recording from the microphone.'
        return 1
    fi
    if [[ "$popup" = overlay ]]; then
        touch -- "$session/overlay"
        kitty --class "devdots-stt-$corner" -o remember_window_size=no \
            -o background_opacity=1 -o window_padding_width=0 \
            -o initial_window_width=44c -o initial_window_height=8c \
            "$app" stt-overlay "$session" 9>&- >/dev/null 2>&1 &
    else
        notify 'Recording. Press Super+Ctrl+T again to transcribe.'
    fi
}

finish_session() {
    local result
    if [[ -z "$session" || ! -d "$session" ]]; then
        systemctl --user stop "$unit"
        notify 'The active recording session could not be found.'
        return 1
    fi
    trap 'rm -rf -- "$session"; rm -f -- "$runtime/current"' EXIT
    touch -- "$session/stop"
    if [[ ! -f "$session/overlay" ]]; then notify 'Transcribing locally…'; fi
    while [[ ! -f "$session/result" ]] && systemctl --user is-active --quiet "$unit"; do
        sleep .15
    done
    result=$(cat -- "$session/result" 2>/dev/null) || result=error
    if [[ "$result" = ok ]] && ! wl-copy --type 'text/plain;charset=utf-8' 9>&- < "$session/transcript.txt"; then
        result=clipboard-error
    fi
    case "$result" in
        ok) phase=done; message='Transcription copied to the clipboard.' ;;
        empty) phase=done; message='No speech was transcribed.' ;;
        clipboard-error) phase=error; message='Could not put the transcription on the clipboard.' ;;
        *) phase=error; message='Speech-to-text could not transcribe the recording.' ;;
    esac
    if [[ -f "$session/overlay" ]]; then
        printf '{"phase":"%s","message":"%s"}\n' "$phase" "$message" > "$session/finished"
        mv -fT -- "$session/finished" "$session/state.json"
        sleep 1.4
    else
        notify "$message"
    fi
    [[ "$phase" = done ]]
}

toggle_stt() {
    if [[ -z "${XDG_RUNTIME_DIR:-}" ]]; then
        notify 'Start speech-to-text from your Wayland desktop session.'
        return 1
    fi
    runtime="$XDG_RUNTIME_DIR/devdots/stt"
    mkdir -p -- "$runtime"
    exec 9>"$runtime/toggle.lock"
    if ! flock -n 9; then
        notify 'Speech-to-text is busy.'
        return 0
    fi

    local active
    active=$(cat -- "$runtime/current" 2>/dev/null) || active=
    session=
    if [[ "$active" =~ ^session\.[[:alnum:]]{6}$ ]]; then
        session="$runtime/$active"
    fi
    if systemctl --user is-active --quiet "$unit"; then
        finish_session
    else
        start_session
    fi
}

case "$*" in
    install) install_stt ;;
    toggle) toggle_stt ;;
    *) printf 'Usage: %s install|toggle\n' "${0##*/}" >&2; exit 2 ;;
esac
