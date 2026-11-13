# Development workflow

## Branches

- `main` is the production branch.
- `dev` is the pre-production integration branch.
- Feature and fix branches should be created from `dev`.

## Changes

1. Create a focused branch from `dev`.
2. Make one logical change at a time.
3. Run the repository checks locally.
4. Open a GitLab merge request targeting `dev`.
5. Merge only after review and passing CircleCI checks.
6. Promote `dev` to `main` through a separate GitLab merge request after
   explicit release approval.

## CI

CircleCI runs validation for repository changes. GitLab hosts the repository,
merge requests, issues, and release discussions.

GitHub Actions are not part of the project workflow.