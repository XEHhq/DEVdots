# Changelog

## [Unreleased]

### Added
- Config TUI: Quick Shelf (`devdots config`, mouse + keyboard) in config mode
  for editing wallpaper fill/fit, animations/speed, UI opacity, and more.
  Settings follow dynamic theming and ship as a prebuilt binary from GitHub
  Releases; the installer downloads it instead of building locally.
- Quick Shelf (`quick-shelf`) vendored into `config-tui/` as both a terminal
  shelf and a rofi-like config menu, built and tested in GitHub Actions CI.
- GitHub Actions CI: builds + tests the config TUI on `dev`, auto-promotes to
  `pre-prod` on green, and releases the binary to GitHub Releases. Production
  (`matugenExtended`) is promoted after manual human approval via `deploy.yml`.
- `config/settings.toml`: documented default schema for all config TUI settings.
- `devdots config` CLI subcommand that launches the config TUI.
- New keybinds: `SUPER + ALT + C` opens the config TUI; `SUPER + SHIFT + T`
  runs OCR text selection from an image region; `SUPER + ALT + T` opens the
  theme selector (moved from `SUPER + SHIFT + T`).
- New `scripts/ocr-select.sh`: select a screen region, OCR it with tesseract,
  and copy the recognized text to the clipboard.
- `install.sh`: adds `tesseract` package dependency and links `ocr-select.sh`.

### Added
- README warning: DEVdots is under active development and bugs and issues are expected.

### Changed
- Replaced the MIT license with the XEH Product License used by the XEH organization. Personal use stays free; public showcase requires credit to XEH; commercial use requires a paid license. See `LICENSE`.
- Repository moved from `bitzzdev/devdots` to `xehhq/DEVdots` on GitLab, and I made the project public. All branches and tags were mirrored; the old project still holds a duplicate copy.

### Added
- Theme selector on `SUPER + SHIFT + T`: a two-level Rofi menu (themes, then that theme's wallpapers)
  backed by directories under `~/Pictures/Wallpapers/<theme>/`. The installer seeds the default
  `matugen` theme with three wallpapers. Custom wallpaper entries route to the existing picker.
- Added monokai theme with three wallpapers, plus the monokai family
  (`monokai-pro`, `monokai-remastered`, `monokai-dimmed`), and four more
  palettes (`catppuccin-mocha`, `matcha`, `dracula`, `nord`), all seeded by the installer.
- `devdots` CLI with `setup`, `update`, `doctor`, `version` and `theme` subcommands, linked into
  `~/.local/bin/devdots` by the installer. `devdots theme` opens the theme selector.
- Bash parity for the `dev` helper and DEVdots aliases (`bash/devdots.bash`), with the same
  `dev setup`, `dev update-dots` and `dev doctor` commands as the fish shell version.
- `tests/run-tests.sh`: automated checks (bash syntax, Python syntax, JSON/TOML validation,
  theme-selector fixtures, sandboxed install, rebrand guards, Arch-only guard).
- CircleCI configuration that runs `tests/run-tests.sh`.
- Arch-only installer: detects Arch Linux via `/etc/os-release`, refuses to run elsewhere, links
  the `devdots` CLI and bash aliases, seeds the default theme, and reports clear errors.

### Changed
- Rebranded the project from bitzdots/DEVos to DEVdots (`devdots` for paths). All docs, scripts,
  configs and URLs updated; the project now lives at `https://gitlab.com/xehhq/DEVdots`.
- `SUPER + SHIFT + T` now opens the theme selector. OCR moved to `SUPER + SHIFT + O`
  (`eink-ocr` unchanged). The wallpaper picker stays on `SUPER + SHIFT + W`.
- The default branch is `matugenExtended` (production). Development happens on `dev` and is
  promoted to `matugenExtended` after CI passes.
- Documentation rewritten for DEVdots: Arch-only installation, theme system, keybindings, FAQ.
- Quick Shelf integration documentation kept from the matugenExtended branch.

### Removed
- GitHub-specific files (`.github/` workflows, templates, funding) since the project is on GitLab.
- `wiki/` and `wiki-content/` (duplicated GitHub wiki exports).
- Support for Fedora, Debian/Ubuntu and NixOS in the automated installer (manual use remains
  possible but is unsupported).

### Added (Quick Shelf, pre-existing Unreleased entries)
- Added `qs` shell alias and `dev shelf ratio` and `dev shelf view` commands.
- Added 1:1 default floating window geometry (`640x640`) for Quick Shelf in Hyprland rules.
- Added automatic process restart and desktop update notification in `fetch-quick-shelf.sh`.
- Added a Matugen template that generates the Quick Shelf palette at
  `~/.config/quick/shelf/colors.css`.
- Added Quick Shelf to the theme reload sequence when it is running.
- Quick Shelf terminal integration: App shortcut storage and image drop shelf
  with instant thumbnail preview and two-way drag-and-drop.
- Precompiled binary fetcher script `scripts/fetch-quick-shelf.sh` for
  installing release binaries without compiling locally.
- DEVos shelf commands for fetching, updating, checking, toggling, and
  starting the terminal shelf.
- Interactive Waybar module for Quick Shelf item counts and toggle actions.
- Hyprland floating window rule and `SUPER + D` toggle binding.
- Terminal shelf fallback status for systems before the binary is fetched.
- CircleCI validation for configuration scripts and shell syntax.

### Changed
- Documented that Quick Shelf consumes the current Matugen palette directly
  and can be riced independently through its isolated config directory.
- Documented Quick Shelf in the theming pipeline and repository layout.
- Standardized documentation and documented XDG and wallpaper environment
  variables.
- Updated `install.sh` with Quick Shelf script links and executable permissions.
- Moved Quick Shelf configuration and generated theme files to
  `~/.config/quick/shelf/`.
- Made the shelf a terminal UI launched through the existing Waybar and
  Hyprland bindings.
