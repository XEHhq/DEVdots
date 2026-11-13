# Architecture

DEVdots is an Arch Linux setup and maintenance system built around the
existing Matugen-based desktop configuration.

## Phase 1: post-install setup

Phase 1 runs on an existing Arch Linux installation. It does not partition
disks, install the base operating system, or build a live ISO.

The same setup engine must handle two starting states:

- A minimal Arch installation with the required base system and network access.
- An existing Arch installation where some packages, services, and desktop
  components are already present.

The setup process must detect existing state and avoid unnecessary changes.

## Main components

- Platform detection: verify Arch Linux and report missing prerequisites.
- Hardware detection: identify available resources and select suitable
  package and desktop profiles.
- Package management: install explicitly declared Arch package groups.
- Configuration deployment: back up existing files before linking or copying
  managed configuration.
- Desktop setup: configure Hyprland and the existing desktop components.
- Theme setup: configure Matugen and its templates.
- Shell setup: configure Bash and Fish without shell-specific setup logic
  leaking into the core installer.
- Maintenance: diagnose configuration and service state and provide safe
  update operations.

## CLI direction

The planned entry point is `devdots`:

- `devdots setup`
- `devdots setup --minimal`
- `devdots setup --full`
- `devdots doctor`
- `devdots update`

These commands are the target interface. They are not all implemented yet.

## Design constraints

- Arch Linux is the only automated installation target.
- Re-running setup must be safe.
- Existing user configuration must be backed up before replacement.
- Package groups and service changes must be explicit.
- The installer must not perform disk partitioning.
- Shell adapters must call the same core implementation.