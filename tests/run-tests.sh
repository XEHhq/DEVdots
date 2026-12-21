#!/bin/bash
# DEVdots repo test suite. Runs on any Linux with bash and python3.
# Exercises the install path in a sandboxed HOME with stubbed system
# commands, the theme selector menus, and repo hygiene guards.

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

echo "== theme selector fixture =="
FIXTURE="$(mktemp -d)"
trap 'rm -rf "$FIXTURE"' EXIT
mkdir -p "$FIXTURE/Wallpapers/matugen" "$FIXTURE/Wallpapers/nord" "$FIXTURE/Wallpapers/live"
python3 - <<PY
import pathlib
seed = {
    "matugen": ["a.png", "b.png", "c.png"],
    "nord": ["x.png", "y.png"],
}
for theme, names in seed.items():
    for name in names:
        pathlib.Path("$FIXTURE/Wallpapers", theme, name).write_bytes(b"\x89PNG\r\n\x1a\n")
PY
WALLPAPER_DIR="$FIXTURE/Wallpapers" XDG_CACHE_HOME="$FIXTURE/cache" bash scripts/theme-selector.sh --list-themes > "$FIXTURE/themes.out"
grep -qx "matugen" "$FIXTURE/themes.out" || fail "theme list missing matugen"
grep -qx "nord" "$FIXTURE/themes.out" || fail "theme list missing nord"
! grep -qx "live" "$FIXTURE/themes.out" || fail "live dir listed as a theme"
[ "$(wc -l < "$FIXTURE/themes.out")" -eq 2 ] || fail "theme list should have exactly 2 entries"
WALLPAPER_DIR="$FIXTURE/Wallpapers" XDG_CACHE_HOME="$FIXTURE/cache" bash scripts/theme-selector.sh --list-wallpapers matugen > "$FIXTURE/wp.out"
[ "$(wc -l < "$FIXTURE/wp.out")" -eq 3 ] || fail "matugen theme should list 3 wallpapers"
pass "theme selector menus"

echo "== sandboxed install =="
SANDBOX_REPO="$FIXTURE/checkout"
mkdir -p "$SANDBOX_REPO"
# Copy the working tree, not HEAD, so uncommitted changes are tested.
tar --exclude='./.git' --exclude='./.progress.md' --exclude='./website/node_modules' --exclude='./website/.next' --exclude='./.vercel' -cf - . | tar -xf - -C "$SANDBOX_REPO"
mkdir -p "$FIXTURE/home" "$FIXTURE/bin"
# Stub commands that mutate the host system or need services.
for stub in sudo systemctl; do
    printf '#!/bin/bash\nexit 0\n' > "$FIXTURE/bin/$stub"
    chmod +x "$FIXTURE/bin/$stub"
done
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
cat > "$TEST_APP_ASSET" <<'STUB'
#!/bin/sh
printf '%s\n' "$*"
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
    *"/releases/download/$TEST_APP_TAG/"*.sha256) sha256sum "$TEST_APP_ASSET" > "$output" ;;
    *"/releases/download/$TEST_APP_TAG/"*) cp "$TEST_APP_ASSET" "$output" ;;
    *) exit 1 ;;
esac
EOF
chmod +x "$FIXTURE/bin/curl"
export HOME="$FIXTURE/home"
export XDG_CONFIG_HOME="$HOME/.config"
export XDG_CACHE_HOME="$HOME/.cache"
export XDG_DATA_HOME="$HOME/.local/share"
export PATH="$FIXTURE/bin:$PATH"
( cd "$SANDBOX_REPO" && bash install.sh --skip-deps > "$FIXTURE/install.log" 2>&1 ) || {
    tail -30 "$FIXTURE/install.log" >&2
    fail "install.sh exited nonzero"
}
[ -L "$HOME/.config/hypr/keybinds.lua" ] || fail "hypr config not linked"
[ "$(readlink "$XDG_CONFIG_HOME/fastfetch/devdots.txt")" = "$SANDBOX_REPO/fastfetch/devdots.txt" ] || fail "Fastfetch logo link is wrong"
[ -r "$XDG_CONFIG_HOME/fastfetch/devdots.txt" ] || fail "Fastfetch logo is missing"
[ -r "$XDG_CONFIG_HOME/fastfetch/devdots.png" ] || fail "Fastfetch Kitty logo is missing"
[ "$("$HOME/.local/bin/qs" shelf list --json)" = "list --json" ] || fail "qs did not forward image shelf arguments"
[ "$("$HOME/.local/bin/qs" config get theme)" = "get theme" ] || fail "qs did not forward config arguments"
[ -L "$HOME/.config/matugen/theme-selector.sh" ] || fail "theme-selector.sh not linked into ~/.config/matugen"
[ -L "$HOME/.local/bin/devdots" ] || fail "devdots CLI not linked"
[ -f "$HOME/.config/devdots/devdots.bash" ] || fail "bash aliases not installed"
    grep -q 'DEVdots aliases >>>' "$HOME/.bashrc" || fail "bashrc missing DEVdots managed block"
    grep -q 'SUPER + SHIFT + T' "$HOME/.config/hypr/keybinds.lua" || fail "theme keybind missing from installed config"
    grep -q 'theme-selector.sh' "$HOME/.config/hypr/keybinds.lua" || fail "theme selector not bound"
    [ "$(find "$HOME/Pictures/Wallpapers/matugen" -maxdepth 1 -type f | wc -l)" -eq 3 ] || fail "default matugen theme should have 3 wallpapers"
    for theme in matugen monokai monokai-pro monokai-remastered monokai-dimmed catppuccin-mocha matcha dracula nord; do
        [ "$(find "$HOME/Pictures/Wallpapers/$theme" -maxdepth 1 -type f | wc -l)" -eq 3 ] || fail "$theme theme should have 3 wallpapers"
    done
    grep -q 'Installation complete' "$FIXTURE/install.log" || fail "install did not reach completion banner"
pass "sandboxed install (configs linked, aliases added, theme seeded)"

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
grep -q 'hl.bind("SUPER + SHIFT + T", hl.dsp.exec_cmd("~/.config/matugen/ocr-select.sh"))' hypr/keybinds.lua || fail "SUPER+SHIFT+T not bound to OCR"
grep -q 'hl.bind(SA .. " + T", hl.dsp.exec_cmd("~/.config/matugen/theme-selector.sh"))' hypr/keybinds.lua || fail "SUPER+ALT+T not bound to theme selector"
grep -Fq 'hl.bind(setting("BIND_CONFIG", SA .. " + C"), hl.dsp.exec_cmd("$HOME/.local/bin/devdots config"))' hypr/keybinds.lua || fail "SUPER+ALT+C not bound to config TUI"
grep -q 'eink-ocr' hypr/keybinds.lua && fail "eink-ocr binding still present"
pass "keybinds"

echo ""
echo "All $TESTS_PASSED test groups passed."
