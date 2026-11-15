# Handoff

Read this top to bottom before touching the tree.

## Repository state

- I moved DEVdots from `bitzzdev/devdots` to `xehhq/DEVdots` by creating the
  new project and pushing all refs with `git clone --bare` and
  `git push --mirror`. A true GitLab transfer (which would keep the old URL as
  a redirect) returned 403 Forbidden for both this project and a fresh probe
  project, so the transfer is blocked on GitLab's side.
- The old project at `bitzzdev/devdots` still exists and holds a duplicate
  copy. I have not deleted or archived it. Deleting it would remove the last
  copy of any project-level settings there, so decide before you act.
- The project is now public, per the user's decision. Treat every file in this
  tree as public. A side benefit: CI can clone `xehhq/DEVdots` anonymously, so
  the read-only GitLab deploy key is no longer strictly required.
- Namespace: group `xehhq` (id 147572972, XEH organization). Project ID: 88967274.
- Production branch: `matugenExtended` (default branch), fast-forwarded to the dev work.
- Pre-production branch: `dev`.
- `main`: untouched initial commit, unused for now.
- Source baseline: `bitzzdev/bitzdots`, branch `matugenExtended` @
  `e17f088eebec15e4125734028040ad3c24786be6` (copied verbatim into the repo,
  then merged into `dev`).
- License: XEH Product License (personal use free; public showcase requires
  credit to XEH; commercial use requires a paid license). The repo carried MIT
  at migration time; I replaced it with the same XEH Product License used by
  the `xehhq/xehhq` project, copied from its `dev` branch.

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
- `.circleci/config.yml` is staged for a standalone CircleCI pipeline
  (self-cloning over SSH), or for GitLab-CI-style runners once connected. The
  clone URL still points at `git@gitlab.com:bitzzdev/devdots.git`; I have not
  rewritten it, so it needs updating to `xehhq/DEVdots` (or switch to anonymous
  clone now that the repo is public).
- GitHub metadata (`.github/`) and the wiki exports (`wiki/`, `wiki-content/`)
  removed; the project lives on GitLab.
- Docs rewritten for DEVdots and Arch-only support.

## Branch model

`dev` is pre-production. `matugenExtended` is production and the default branch.
`matugenExtended` was fast-forwarded to `dev` once locally green. Promote by
fast-forwarding `matugenExtended` to `dev` and pushing. Do not force-push
production. New work lands on `dev`; promote again only after checks pass.

## Verification status

- `bash tests/run-tests.sh` passes locally (9/9 groups) at the promoted commit.
- I re-ran `bash tests/run-tests.sh` after the voice, license, and README
  changes; all 9 test groups passed.
- Installer was verified only in a sandboxed HOME with stubbed commands; no
  Docker or clean-machine verification exists in this environment.
- CircleCI has NOT run against this tree. CircleCI cannot check out a private
  GitLab repository, and create access to the only visible CircleCI org
  (`cicds`) was refused, so no pipeline exists yet. The repo ships a
  self-cloning `.circleci/config.yml` (validated with `circleci config
  validate`) that needs a project with write permission and a read-only
  GitLab deploy key stored as `GITLAB_DEPLOY_KEY`. That constraint relaxes
  now: the repo is public, so CircleCI can clone anonymously once the clone
  URL is updated.
- `matugenExtended` was fast-forwarded to the dev work after the local suite
  passed (2ae1ee1). Promotion was authorized by the user.
- `main` is untouched.

## Promotion procedure (repeat this after each green dev cycle)

```bash
git fetch origin
git merge-base --is-ancestor origin/matugenExtended origin/dev  # must succeed
bash tests/run-tests.sh
git push origin dev:matugenExtended
```

Do not force-push production. If `matugenExtended` ever moves ahead of `dev`,
merge it back into `dev` first, then fast-forward again.

## Open items for the user

- Final theme wallpapers for each theme directory (currently the `matugen`
  default is seeded with three placeholder wallpapers: leaves25.png,
  leaves11-dark.png, leaves-dark.png).
- CircleCI execution: with the repo public, update the clone URL in
  `.circleci/config.yml` to `xehhq/DEVdots` and run the pipeline, or enable
  GitLab CI as the actual gate. The old read-only deploy key approach is no
  longer required.
- Whether and when to archive `bitzdots` and to delete or archive the old
  duplicate `bitzzdev/devdots` project.
- Whether/when to delete or repurpose `main`.
- In-repo clone URLs in README and `docs/` still point at
  `https://gitlab.com/bitzzdev/devdots`; update them to `xehhq/DEVdots` when
  ready.

## Constraints

- Repo is public. Do not commit anything you would not want public.
- Do not make `main` anything production until explicitly decided.
- Prefer merging over rebasing/force-pushing.
