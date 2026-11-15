# Contributing

Thanks for wanting to contribute to DEVdots.

DEVdots lives on GitLab: https://gitlab.com/bitzzdev/devdots

## How to Contribute

1. **Fork** the repo (or push to a branch on the main repo if you have access)
2. **Create a branch** (`git checkout -b feature/my-change`)
3. **Make your changes**
4. **Test** them on your own setup, and run `bash tests/run-tests.sh`
5. **Commit** (`git commit -m "description of change"`)
6. **Push** and open a **Merge Request** on GitLab

All automated checks run via CircleCI and `tests/run-tests.sh`. MRs should land green.

## Guidelines

- Keep the **low-end focus**: every addition should be optional or lightweight
- **Document your changes**: update relevant docs if adding features
- **Follow the style**: match existing code patterns and conventions
- **No bloat**: if a feature adds significant overhead, make it opt-in
- **Arch Linux only**: the automated path supports Arch and Arch-based distros

## Reporting Issues

Open an issue on the GitLab project. Include your distro, Hyprland version, and relevant logs.

## Feature Requests

Open an issue describing the use case and why it fits DEVdots.

## Code of Conduct

Be respectful. This is a hobby project; keep it fun.
