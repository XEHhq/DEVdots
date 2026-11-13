# Agent handoff

DEVdots onboarding for the next contributor or agent. Read this top to bottom
before touching the tree.

## Repository state

- Destination: https://gitlab.com/bitzzdev/devdots
- Visibility: private
- Namespace: personal account `bitzzdev`
- Project ID: 88902409
- Production branch: `matugenExtended` (default branch)
- Pre-production branch: `dev`
- `main`: untouched initial commit, unused for now.
- Source baseline: `bitzzdev/bitzdots`, branch `matugenExtended` @
  `e17f088eebec15e4125734028040ad3c24786be6` (copied verbatim into this repo,
  then merged into `dev`).
- License: MIT, copyright 2026 bitzzdev.

## What this tree is

Hyprland dotfiles + installer for Arch Linux only, with a matugen-driven
theming pipeline. Published externally as DEVdots; internally all paths use
the lowercase `devdots` name. See `README.md` for the user-facing overview and
`docs/architecture.md` for the system design.

## What landed on `dev`

- Full rebrand bitzdots/DEVos to DEVdots/devdots (code, configs, docs, URLs).
  A rebrand guard test fails the build if `bitzdots` reappears.
- Arch-only installer: checks `/etc/os-release`, refuses other distros, links
  the `devdots` CLI and bash aliases, seeds the `matugen` theme.
- New `SUPER + SHIFT + T` theme selector (`scripts/theme-selector.sh`) backed by
  directories under `~/Pictures/Wallpapers/<theme>/`, default theme `matugen`.
  OCR moved to `SUPER + SHIFT + O`.
- New `devdots` CLI (`setup`, `update`, `doctor`, `version`, `theme`) linked to
  `~/.local/bin/devdots`, plus bash parity for the fish `dev` helper and
  DEVdots aliases (`bash/devdots.bash`).
- `tests/run-tests.sh`: bash-based test suite (syntax, JSON/TOML, theme
  selector fixtures, sandboxed install, rebrand and Arch-only guards).
- `.circleci/config.yml` runs the test suite.
- GitHub metadata (`.github/`) and the wiki exports (`wiki/`, `wiki-content/`)
  removed; the project lives on GitLab.
- Docs rewritten for DEVdots and Arch-only support.

## Branch model

`dev` is pre-production. `matugenExtended` is production and the default branch.
After `dev` is green on CI, promote by fast-forwarding `matugenExtended` to
`dev` and pushing. Do not force-push production.

## Verification status

- `bash tests/run-tests.sh` passes locally (see CI config).
- Installer was verified only in a sandboxed HOME with stubbed commands; no
  Docker or clean-machine verification exists in this environment.
- CircleCI project for this repo: pending. If CircleCI still has not been
  connected to GitLab, run the suite locally and say so explicitly.
- `matugenExtended` has not yet been promoted from `dev`.

## Open items for the user

- Final theme wallpapers for each theme directory (currently the `matugen`
  default is seeded with three placeholder wallpapers: leaves25.png,
  leaves11-dark.png, leaves-dark.png).
- Whether to delete or repurpose `main`.
- Whether/when to create the DEVokay org, archive `bitzdots`, and go public.
- CircleCI <-> GitLab wiring for this project (the CircleCI CLI cannot create
  VCS-connected GitLab projects; a standalone pipeline or manual local runs
  are the current options).

## Constraints

- Repo is private. Do **not** publish, create the DEVokay org, archive
  `bitzdots`, or change visibility until explicitly asked.
- Do not make `main` anything production until explicitly decided.
- Prefer merging over rebasing/force-pushing.
