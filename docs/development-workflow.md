# Development workflow

## Branches

- `matugenExtended` is the production branch and the default branch.
- `dev` is the pre-production integration branch.
- Feature and fix branches should be created from `dev`.

## Changes

1. Create a focused branch from `dev`.
2. Make one logical change at a time.
3. Run the repository checks locally.
4. Open a GitLab merge request targeting `dev`.
5. Merge only after review and passing CircleCI checks.
6. Promote `dev` to `matugenExtended` after CI passes, either by fast-forward
   merge or a merge request. Do not force-push production.

## CI

CircleCI runs validation for repository changes. GitLab hosts the repository,
merge requests, issues, and release discussions.

GitHub Actions are not part of the project workflow.