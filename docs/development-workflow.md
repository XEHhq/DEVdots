# Development workflow

## Branches

- `matugenExtended` is the production branch and the default branch.
- `dev` is the pre-production integration branch.
- `pre-prod` is the staging branch CI promotes green `dev` builds to.
- Feature and fix branches should be created from `dev`.

## Changes

1. Create a focused branch from `dev`.
2. Make one logical change at a time.
3. Run the repository checks locally (shell syntax only; Rust build/test run in CI).
4. Open a GitLab merge request targeting `dev`.
5. Merge only after review and passing checks.
6. Push `dev` to GitHub: CI builds, tests, and promotes to `pre-prod`.
7. Promote `pre-prod` → `matugenExtended` (prod) after human approval via the
   `deploy.yml` workflow. Do not force-push production.

## CI

CircleCI runs validation for repository changes. GitLab hosts the repository,
merge requests, issues, and release discussions.

GitHub Actions is the build/test/release gate for the config TUI:

- Push to `dev` on GitHub (`BITZZZDEV/DEVdots`) runs `.github/workflows/ci.yml`,
  which builds + tests the config TUI, runs the repo test suite, auto-promotes
  `dev` → `pre-prod`, and publishes the `devdots-config-tui` binary to GitHub
  Releases.
- Production promotion `pre-prod` → `matugenExtended` (prod) is manual and
  human-gated via `.github/workflows/deploy.yml` (`workflow_dispatch`, requires
  the `promote-to-prod` confirmation and an optional `production` environment
  approval).

GitHub Actions are not part of the waybar/Hyprland dotfiles path; they only
build and release the config TUI tool.
