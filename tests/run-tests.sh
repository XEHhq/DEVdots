#!/bin/bash
# DEVdots repo test suite. Runs on any Linux with bash and python3.
# Exercises the install path in a sandboxed HOME with stubbed system
# commands, wallpaper and browser color checks, and repo hygiene guards.

set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_DIR"

TESTS_PASSED=0
pass() { echo "ok:   $1"; TESTS_PASSED=$((TESTS_PASSED + 1)); }
fail() { echo "FAIL: $1" >&2; exit 1; }

echo "== bash syntax =="
while IFS= read -r -d '' f; do
    bash -n "$f" || fail "bash syntax: $f"
done < <(find . -type f -name '*.sh' -not -path './.git/*' -not -path '*/node_modules/*' -print0; find . -type f \( -name 'devdots' -o -name 'hyprlogout' \) -path './scripts/*' -print0)
bash -n install.sh
bash -n bash/devdots.bash
pass "bash syntax"

echo "== python syntax =="
python3 - <<'PY' || fail "python syntax"
import ast
from pathlib import Path
count = 0
for path in Path('.').rglob('*.py'):
    if '.git' in path.parts or 'node_modules' in path.parts or '.next' in path.parts:
        continue
    ast.parse(path.read_text(encoding='utf-8'))
    count += 1
print(f'validated {count} python files')
PY
pass "python syntax"

echo "== JSON files =="
python3 - <<'PY' || fail "JSON validation"
import json, sys
from pathlib import Path
count = 0
for path in Path('.').rglob('*.json'):
    if '.git' in path.parts or 'node_modules' in path.parts or '.next' in path.parts:
        continue
    with path.open(encoding='utf-8') as stream:
        json.load(stream)
    count += 1
print(f'validated {count} JSON files')
PY
pass "JSON files"

echo "== matugen config.toml =="
python3 - <<'PY' || fail "TOML validation"
import tomllib
with open('matugen/config.toml', 'rb') as stream:
    tomllib.load(stream)
print('validated matugen/config.toml')
PY
pass "TOML"

echo "== wallpaper and browser colors =="
FIXTURE="$(mktemp -d)"
trap 'rm -rf "$FIXTURE"' EXIT
bash scripts/wallpaper-select.sh --help | grep -Fq 'devdots wallpaper'
python3 -B tests/browser-colors.py
python3 -B tests/wallpaper-fit.py
python3 -B tests/neutral-palette.py
python3 -B tests/palette-cache.py
python3 -B tests/finder-tools.py
python3 -B tests/battery.py
pass "wallpaper and browser colors"

echo "== optional speech-to-text =="
python3 -B tests/stt.py
pass "speech-to-text install, recording toggle, and clipboard"

echo "== Fastfetch accent =="
mkdir -p "$FIXTURE/fetch-bin" "$FIXTURE/fetch-config/fastfetch" "$FIXTURE/fetch-config/matugen"
touch "$FIXTURE/fetch-config/fastfetch/config.jsonc"
printf '%s\n' 'export MATUGEN_PRIMARY="112233"' > "$FIXTURE/fetch-config/matugen/env"
printf '#!/bin/sh\nprintf "%%s\\n" "$@"\n' > "$FIXTURE/fetch-bin/fastfetch"
chmod +x "$FIXTURE/fetch-bin/fastfetch"
XDG_CONFIG_HOME="$FIXTURE/fetch-config" PATH="$FIXTURE/fetch-bin:$PATH" bash scripts/fastfetch-themed.sh > "$FIXTURE/fastfetch.out"
grep -Fxq -- '38;2;17;34;51' "$FIXTURE/fastfetch.out" || fail "Fastfetch did not pick up the wallpaper accent"
pass "Fastfetch accent"

echo "== palette reload timeout =="
mkdir -p "$FIXTURE/reload-bin" "$FIXTURE/reload-home/matugen"
printf '%s\n' '{"BrowserThemeColor":"#d4d4d4"}' > "$FIXTURE/reload-home/matugen/chromium-theme.json"
printf '#!/bin/sh\nprintf "%%s\\n" "$3"\n' > "$FIXTURE/reload-bin/sudo"
printf '#!/bin/sh\n[ "$2" = quick-shelf ]\n' > "$FIXTURE/reload-bin/pgrep"
printf '#!/bin/sh\nexec sleep 20\n' > "$FIXTURE/reload-bin/quick-shelf"
chmod +x "$FIXTURE/reload-bin/"*
HOME="$FIXTURE/reload-home" XDG_CONFIG_HOME="$FIXTURE/reload-home" \
    PATH="$FIXTURE/reload-bin:$PATH" timeout 8s bash scripts/reload-theme.sh > "$FIXTURE/reload.out"
grep -Fq 'Theme reload complete!' "$FIXTURE/reload.out" || fail "palette reload stalled"
! grep -Fq 'QuickShelf CSS reloaded' "$FIXTURE/reload.out" || fail "reported timed-out reload as successful"
grep -Fxq '#282828' "$FIXTURE/reload.out" || fail "Chromium did not receive a dark neutral accent"
pass "palette reload timeout"

echo "== sandboxed install =="
SANDBOX_REPO="$FIXTURE/checkout"
mkdir -p "$SANDBOX_REPO"
# Copy the working tree, not HEAD, so uncommitted changes are tested.
tar --exclude='./.git' --exclude='./.progress.md' --exclude='./website/node_modules' --exclude='./website/.next' --exclude='./.vercel' --exclude='./apps/*/target' -cf - . | tar -xf - -C "$SANDBOX_REPO"
mkdir -p "$FIXTURE/home" "$FIXTURE/bin"
# Stub commands that mutate the host system or need services.
for stub in sudo systemctl; do
    printf '#!/bin/bash\nexit 0\n' > "$FIXTURE/bin/$stub"
    chmod +x "$FIXTURE/bin/$stub"
done
export TEST_SYSTEMCTL_LOG="$FIXTURE/systemctl.log"
cat > "$FIXTURE/bin/systemctl" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >> "$TEST_SYSTEMCTL_LOG"
exit 0
EOF
chmod +x "$FIXTURE/bin/systemctl"
cat > "$FIXTURE/bin/fc-list" <<'EOF'
#!/bin/bash
echo 'JetBrainsMono Nerd Font 10:style=Regular'
EOF
chmod +x "$FIXTURE/bin/fc-list"
# Simulate a published revision and its two checked binaries.
git -C "$SANDBOX_REPO" init -q
git -C "$SANDBOX_REPO" -c user.name=fixture -c user.email=fixture@example.invalid commit --allow-empty -qm fixture
export TEST_APP_TAG="devdots-apps-$(git -C "$SANDBOX_REPO" rev-parse HEAD)"
export TEST_APP_ASSET="$FIXTURE/app"
export TEST_FINDER_SHA="$(git -C "$SANDBOX_REPO" rev-parse HEAD)"
cat > "$FIXTURE/bin/gh" <<'EOF'
#!/bin/sh
[ "$1" = api ] && [ "$2" = repos/XEHhq/XEHfinder/commits/pre-prod ] || exit 1
printf '%s\n' "$TEST_FINDER_SHA"
EOF
chmod +x "$FIXTURE/bin/gh"
cat > "$TEST_APP_ASSET" <<'STUB'
#!/bin/sh
if [ "$*" = 'get file_manager' ]; then
    printf '%s\n' "${TEST_FILE_MANAGER:-nautilus}"
else
    printf '%s\n' "$*"
fi
STUB
cat > "$FIXTURE/bin/curl" <<'EOF'
#!/bin/bash
url=
output=
while [ "$#" -gt 0 ]; do
    case "$1" in
        https://*) url="$1" ;;
        -o) output="$2"; shift ;;
    esac
    shift
done
case "$url" in
    https://api.github.com/repos/XEHhq/XEHfinder/commits/pre-prod)
        printf '{"sha":"%s"}\n' "$TEST_FINDER_SHA" ;;
    *"/releases/download/$TEST_APP_TAG/"*.sha256|*"/releases/download/xehfinder-$TEST_FINDER_SHA/"*.sha256)
        if [ "${TEST_BAD_CHECKSUM:-0}" = 1 ]; then
            printf "%064d  fixture\n" 0 > "$output"
        else
            sha256sum "$TEST_APP_ASSET" > "$output"
        fi ;;
    *"/releases/download/$TEST_APP_TAG/"*|*"/releases/download/xehfinder-$TEST_FINDER_SHA/"*) cp "$TEST_APP_ASSET" "$output" ;;
    *) exit 1 ;;
esac
EOF
chmod +x "$FIXTURE/bin/curl"
printf '#!/bin/sh\nexit 0\n' > "$FIXTURE/bin/nautilus"
cat > "$FIXTURE/bin/xdg-mime" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" > "$XDG_CONFIG_HOME/folder-default"
EOF
chmod +x "$FIXTURE/bin/nautilus" "$FIXTURE/bin/xdg-mime"
export HOME="$FIXTURE/home"
export XDG_CONFIG_HOME="$HOME/.config"
export XDG_CACHE_HOME="$HOME/.cache"
export XDG_DATA_HOME="$HOME/.local/share"
export PATH="$FIXTURE/bin:$PATH"
( cd "$SANDBOX_REPO" && bash install.sh --skip-deps > "$FIXTURE/install.log" 2>&1 ) || {
    tail -30 "$FIXTURE/install.log" >&2
    fail "install.sh exited nonzero"
}
grep -Fxq -- '--user disable --now matugen-cache-daemon.service' "$TEST_SYSTEMCTL_LOG" ||
    fail "legacy palette daemon was not retired"
[ -L "$HOME/.config/hypr/keybinds.lua" ] || fail "hypr config not linked"
[ "$(readlink "$XDG_CONFIG_HOME/fastfetch/devdots.txt")" = "$SANDBOX_REPO/fastfetch/devdots.txt" ] || fail "Fastfetch logo link is wrong"
[ -r "$XDG_CONFIG_HOME/fastfetch/devdots.txt" ] || fail "Fastfetch logo is missing"
[ -r "$XDG_CONFIG_HOME/fastfetch/devdots.png" ] || fail "Fastfetch Kitty logo is missing"
[ "$("$HOME/.local/bin/qs" shelf list --json)" = "list --json" ] || fail "qs did not forward image shelf arguments"
[ "$("$HOME/.local/bin/qs" config get editor)" = "get editor" ] || fail "qs did not forward config arguments"
[ ! -L "$HOME/.config/matugen/theme-selector.sh" ] || fail "obsolete theme selector installed"
[ -r "$HOME/Pictures/Wallpapers/nord-dusk.png" ] || fail "former theme artwork missing from wallpaper picker"
[ -L "$HOME/.local/bin/devdots" ] || fail "devdots CLI not linked"
if [[ $(uname -m) == x86_64 ]]; then
    [ "$("$HOME/.local/bin/devdots" finder --inline --version)" = "--version" ] ||
        fail "default Finder installation or launch failed"
fi
grep -Fxq 'default org.gnome.Nautilus.desktop inode/directory' "$XDG_CONFIG_HOME/folder-default" ||
    fail "Nautilus folder association was not set"
[ -L "$HOME/.local/bin/devdots-editor" ] || fail "editor launcher not installed"
( cd "$SANDBOX_REPO" && TEST_FILE_MANAGER=fixture-files.desktop bash install.sh --skip-deps > "$FIXTURE/update.log" 2>&1 ) ||
    fail "sandboxed update failed"
grep -Fxq 'default fixture-files.desktop inode/directory' "$XDG_CONFIG_HOME/folder-default" ||
    fail "update did not preserve the configured file manager"
grep -Fq '"SUPER + I", hl.dsp.exec_cmd("$HOME/.local/bin/devdots finder")' hypr/keybinds.lua ||
    fail "Finder shortcut is missing"
[ -f "$HOME/.config/devdots/devdots.bash" ] || fail "bash aliases not installed"
    grep -q 'DEVdots aliases >>>' "$HOME/.bashrc" || fail "bashrc missing DEVdots managed block"
    grep -q 'Installation complete' "$FIXTURE/install.log" || fail "install did not reach completion banner"
pass "sandboxed install (configs linked, aliases added, wallpapers seeded)"

echo "== app download timeout fallback =="
mkdir -p "$FIXTURE/download-fallback"
printf '#!/bin/sh\necho "curl: (28) Connection timeout" >&2\nexit 28\n' > "$FIXTURE/download-fallback/curl"
cat > "$FIXTURE/download-fallback/gh" <<'EOF'
#!/bin/bash
while [ "$#" -gt 0 ]; do
    case "$1" in
        -R) [ "$2" = XEHhq/DEVdots ] || exit 1; shift ;;
        -O) output="$2"; shift ;;
    esac
    shift
done
if [[ "$output" == *.sha256 ]]; then
    sha256sum "$TEST_APP_ASSET" > "$output"
else
    cp "$TEST_APP_ASSET" "$output"
fi
EOF
chmod +x "$FIXTURE/download-fallback/"*
PATH="$FIXTURE/download-fallback:$PATH" bash "$SANDBOX_REPO/scripts/fetch-devdots-apps.sh" > "$FIXTURE/fallback.log" 2>&1 ||
    fail "gh did not recover a curl timeout"
grep -Fq "Installed DEVdots Config Screen and Image Shelf from XEHhq/DEVdots GitHub Releases" "$FIXTURE/fallback.log" ||
    fail "fallback source was not reported"
! grep -Fq "curl: (28)" "$FIXTURE/fallback.log" || fail "recovered curl timeout was reported"
pass "app download timeout fallback"

echo "== app download checksum failure =="
cp "$HOME/.local/bin/devdots-config-screen" "$FIXTURE/config.before"
cp "$HOME/.local/bin/devdots-image-shelf" "$FIXTURE/shelf.before"
if TEST_BAD_CHECKSUM=1 bash "$SANDBOX_REPO/scripts/fetch-devdots-apps.sh" > "$FIXTURE/fetch.log" 2>&1; then
    fail "download accepted a bad checksum"
fi
grep -Fq "checksum mismatch" "$FIXTURE/fetch.log" || fail "checksum error was not reported"
cmp "$FIXTURE/config.before" "$HOME/.local/bin/devdots-config-screen" || fail "existing config screen replaced"
cmp "$FIXTURE/shelf.before" "$HOME/.local/bin/devdots-image-shelf" || fail "existing image shelf replaced"
pass "app download preserves installed binaries"

echo "== repo hygiene guards =="
# CHANGELOG.md and docs/agent-handoff.md document the migration history and may
# mention the old project name. This test file contains the guard pattern, so
# it is excluded too. Everything else must be rebranded.
if git grep -i 'bitzdots' -- . ':!.progress.md' ':!CHANGELOG.md' ':!docs/agent-handoff.md' ':!tests/run-tests.sh' ':!config-tui/' > /dev/null; then
    git grep -n -i 'bitzdots' -- . ':!.progress.md' ':!CHANGELOG.md' ':!docs/agent-handoff.md' ':!tests/run-tests.sh' ':!config-tui/' >&2
    fail "found lingering bitzdots references"
fi
pass "no bitzdots references"
grep -qE 'fedora|debian_version|nixos' install.sh && fail "install.sh still references a non-Arch distro"
pass "Arch-only installer"
grep -q 'bind("BIND_OCR", "Select text from image", "SUPER + SHIFT + T", hl.dsp.exec_cmd("~/.config/matugen/ocr-select.sh"))' hypr/keybinds.lua || fail "SUPER+SHIFT+T not bound to OCR"
grep -Fq 'bind("BIND_STT", "Toggle speech to text", "SUPER + CTRL + T", hl.dsp.exec_cmd("$HOME/.local/bin/devdots stt"))' hypr/keybinds.lua || fail "SUPER+CTRL+T not bound to speech-to-text"
grep -Fq 'bind("BIND_CONFIG", "Open settings", "SUPER + ALT + C", hl.dsp.exec_cmd("$HOME/.local/bin/devdots config"))' hypr/keybinds.lua || fail "SUPER+ALT+C not bound to config TUI"
grep -q 'eink-ocr' hypr/keybinds.lua && fail "eink-ocr binding still present"
pass "keybinds"

echo ""
echo "All $TESTS_PASSED test groups passed."
