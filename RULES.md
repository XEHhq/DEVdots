# Workspace rules

## Code style
- Bash scripts must pass `bash -n` before committing.
- Rust code must pass `cargo fmt --check` and `cargo clippy --all-targets -D warnings`.
- TOML configs must be valid and parseable.

## Tests
- `tests/run-tests.sh` must pass completely before pushing to dev; it includes a sandboxed `install.sh --skip-deps` run and keybind guards (SUPER+ALT+C must bind to `~/.local/bin/devdots config`).
- Run `tests/run-tests.sh` locally before every push; keep watching CI until green.
- `cargo test` must pass for both `apps/config-screen` and `apps/image-shelf`.

## Branch and push
- Commits go to `dev` first; CI auto-promotes `dev -> pre-prod` on green.
- Never push directly to `pre-prod` or `prod` unless CI is green for the exact commit.
- Fix CI failures on `dev` and re-push; do not skip the repo test suite.
- `prod` is not promoted without explicit user approval.

## Installer
- `install_quick_shelf()` fetches the prebuilt `quick-shelf-x86_64-unknown-linux-gnu` binary from `xehhq/quickShelf` GitHub Releases (public → curl/HTTPS, private → gh CLI).
- `install_config_screen()` fetches/builds `devdots-config-screen-x86_64-unknown-linux-gnu` from `xehhq/DEVdots` releases.
- `install_image_shelf()` fetches/builds `devdots-image-shelf-x86_64-unknown-linux-gnu` from `xehhq/DEVdots` releases.
- `ripgdrag` is installed as an AUR package (with cargo fallback) in `install.sh` Stage 2.
- `qs` container at `~/.local/bin/qs` uses `QS_MODE` (default `shelf`; `export QS_MODE=config` opens the config screen).
- `devdots config` launches the QuickShelf config screen via `devdots-config-screen`.

## Configuration
- All defaults exported as environment variables in `environment.d/devdots.conf` (DEVDOTS_TERMINAL, DEVDOTS_WALLPAPER_*, DEVDOTS_ANIMATIONS_*, DEVDOTS_UI_*, DEVDOTS_CACHE_DAEMON_*).
- Settings are configured via env vars, not static config files.

## Keybinds
- `SUPER + ALT + C` (`SA .. " + C"`) binds to `$HOME/.local/bin/devdots config` in `hypr/keybinds.lua`; Hyprland `exec_cmd` does not expand `~`, so `$HOME` is required.
- `SUPER + ALT + M` (`SA .. " + M"`) binds to `$HOME/.local/bin/devdots menu` — shows installed QS app menu (config-screen, image-shelf, shelf-tui, config).
- `SUPER + ALT + S` (`SA .. " + S"`) binds to `$HOME/.local/bin/devdots config` — opens the QuickShelf Configuration Screen.
- `SUPER + ALT + H` (`SA .. " + H"`) binds to `$HOME/.local/bin/devdots shelf` — launches Image Shelf + App Shelf.
- `devdots-config` float rule in `hypr/rules.lua` applies to kitty with class `devdots-config`.

## Banner
- `fastfetch/devdots.txt` is the DEVdots ASCII banner art, linked to `~/.config/fastfetch/devdots.txt` during install.
- fastfetch config `config.jsonc` uses it as the logo source.

## Framework boundary
- QuickShelf is application-agnostic: no DEVdots-specific code in core.
- All DEVdots-specific functionality lives in `DEVdots/` (plugins, themes, assets, app logic).
- Config screen and Image Shelf are separate binaries built on QuickShelf; `qs` is only the container.
