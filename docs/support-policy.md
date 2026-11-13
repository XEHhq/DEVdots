# Platform support

DEVdots targets Arch Linux.

## Official support

- Arch Linux is the only officially supported distribution.
- Arch-based distributions are not tested or supported as separate targets.
- Other Linux distributions are unsupported.

## Manual installation

Users on Arch-based distributions may attempt a manual installation. They are
responsible for resolving package names, service differences, repository
availability, and local system configuration.

DEVdots will not add distribution-specific package managers or automated
compatibility handling for derivatives. Manual installation does not imply
official support.

The automated setup entry point must verify that the host is Arch Linux and
stop with a clear message when the distribution is unsupported. It must not
silently run Arch package commands on another distribution.