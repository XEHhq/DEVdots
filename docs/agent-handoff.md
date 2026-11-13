# Agent handoff

## Repository state

- Destination: https://gitlab.com/bitzzdev/devdots
- Visibility: private
- Namespace: personal account bitzzdev
- Project ID: 88902409
- Production branch: main
- Pre-production branch: dev
- Main commit: 659f24d908f94b986e9cf05d87050274b2a846de
- Dev commit: cd0416bb62a3da8baf2d0b7f113d925ab708a64d

## Source baseline

- Source: https://gitlab.com/bitzzdev/bitzdots
- Source visibility: public
- Source branch: matugenExtended
- Source commit: e17f088eebec15e4125734028040ad3c24786be6
- Source tree: 248 files across desktop configuration, scripts, docs, and assets.
- The source snapshot has not yet been imported into DEVdots.

## Work completed

- Created the dev branch from the initial main commit.
- Added .circleci/config.yml with shell, Python, JSON, and Matugen TOML checks.
- Added docs/support-policy.md defining Arch Linux as the only officially supported distribution.
- Added docs/architecture.md for the Phase 1 post-install system.
- Added docs/roadmap.md for the planned phases.
- Added docs/development-workflow.md defining dev-first GitLab merge requests and release promotion.

## Import blocker

GitLab rejected cross-project branch initialization because the projects are
not in the same fork network. A cross-project merge request was also rejected
because bitzdots is not a fork of DEVdots.

The preferred migration is a local Git merge from matugenExtended into the
existing dev branch using --allow-unrelated-histories. This preserves the
source commit history and the initial DEVdots branch history without a
force push. Resolve the README.md conflict in favor of the source version,
then push the merge commit to dev.

## Pending work

1. Import matugenExtended into dev and verify the resulting tree and history.
2. Rebrand bitzdots references to DEVdots.
3. Remove multi-distribution automation and make the installer Arch-only.
4. Remove GitHub Actions workflows and other unused GitHub-specific metadata.
5. Validate and refine the CircleCI configuration.
6. Enable the GitLab project in CircleCI and confirm a successful pipeline.
7. Review the dev branch before requesting approval to promote it to main.
8. Do not publish the repository or create the DEV organization until requested.

## Verification

- GitLab confirms main and dev exist.
- GitLab confirms the five initial documentation and CircleCI files exist on dev.
- CircleCI has not run.
- The source snapshot has not been imported.
- No production branch changes have been made.