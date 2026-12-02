# Workspace rules

## Code style
- Bash scripts must pass `bash -n` before committing (install.sh had a missing `}` that broke CI).
- Rust code must pass `cargo fmt --check` and `cargo clippy --release -D warnings`.

## Tests
- `tests/run-tests.sh` must pass completely before pushing to dev; it includes a sandboxed `install.sh --skip-deps` run and keybind guards (SUPER+ALT+C must bind to `~/.local/bin/devdots config`).
- Run `tests/run-tests.sh` locally before every push; keep watching CI until green.

## Branch and push
- Commits go to `dev` first; CI auto-promotes `dev → pre-prod` on green.
- Never push directly to `pre-prod` or `matugenExtended` unless CI is green for the exact commit.
- Fix CI failures on `dev` and re-push; do not skip the repo test suite.

## Installer
- `install_quick_shelf()` fetches the prebuilt `quick-shelf-x86_64-unknown-linux-gnu` binary from GitHub Releases (public → curl/HTTPS, private → gh CLI), tag resolved by `detect_config_tui_tag()` (`dev`/`pre-prod`/`matugenExtended` → `config-tui-dev`).
- `qs` container at `~/.local/bin/qs` uses `QS_MODE` (default `shelf`; `export QS_MODE=config` opens the config TUI).
- `dev dots config` launches the config TUI; when not attached to a terminal it opens in `kitty --class devdots-config`.

## Config TUI keybind
- `SUPER + ALT + C` (`SA .. " + C"`) binds to `~/.local/bin/devdots config` in `hypr/keybinds.lua`; `cmd_config()` launches `config-tui.sh` in kitty when stdin is not a terminal so the `devdots-config` float rule in `hypr/rules.lua` still applies.
