# Getting Started

Quick start guide for first-time DEVdots users.

## Prerequisites

- A working Hyprland installation
- Git
- `~/.config/` directory exists
- Basic familiarity with the terminal

## One-Command Install

```bash
git clone https://gitlab.com/bitzzdev/devdots.git ~/.config/devdots
cd ~/.config/devdots
./install.sh
```

DEVdots is Arch Linux only. The installer refuses to run on other distros.

This will:
1. Verify you are on Arch Linux (unsupported elsewhere)
2. Install all required packages
3. Link all config files to `~/.config/`
4. Install JetBrainsMono Nerd Font
5. Enable the wallpaper cache systemd service
6. Set fish as your default shell
7. Create screenshot directories
8. Generate an initial theme from your first wallpaper

## After Installation

### 1. Log Out and Back In

After running the installer, log out of your current Hyprland session and log back in. The `autostart.lua` script will launch:

- Waybar (status bar)
- SwayNC (notification center)
- Polkit authentication agent
- Cliphist (clipboard history)
- Awww daemon (animated wallpapers)
- Your last wallpaper

### 2. Pick a Theme and Wallpaper

Press `SUPER + SHIFT + T` to open the theme selector. Themes are directories under
`~/Pictures/Wallpapers/<theme>/`, with three wallpapers per theme. The installer seeds the
default `matugen` theme and ready-made palettes: the monokai family,
`catppuccin-mocha`, `matcha`, `dracula` and `nord`. Picking a wallpaper
regenerates the full color scheme automatically.

Press `SUPER + SHIFT + W` to open the wallpaper picker for all wallpapers, or run:

```bash
~/.config/matugen/wallpaper-select.sh
```

Select an image - the theme generates automatically and all components update.

### 3. Learn the Keybindings

Essential shortcuts:

| Key | Action |
|-----|--------|
| `SUPER + T` | Open terminal (kitty) |
| `SUPER + Space` | App launcher (rofi) |
| `ALT + Space` | Spotlight search (files + folders + web) |
| `SUPER + Q` | Close window |
| `SUPER + V` | Clipboard history |
| `SUPER + SHIFT + S` | Selection screenshot |
| `Print` | Fullscreen screenshot |
| `SUPER + N` | Toggle notifications |
| `SUPER + SHIFT + W` | Wallpaper picker |
| `SUPER + SHIFT + T` | Theme selector |

Full list: [Keybindings](keybindings.md)

### 4. Customize

- **Change colors**: Just change the wallpaper. Everything follows
- **Modify templates**: Edit files in `~/.config/matugen/templates/`
- **Add new components**: See [Customization](customization.md)

## First-Time Tweaks

### Power Profiles

If your system supports it, cycle power profiles via the waybar power icon, or:

```bash
~/.config/waybar/scripts/power-profile-switch.sh
```

### Screenshots

- `Print` → saves to `~/Pictures/Screenshots/Fullscreen/` + clipboard
- `SUPER + SHIFT + S` → select region, saves to `~/Pictures/Screenshots/Freeform/` + clipboard

### Screen Recording

- `SUPER + R` → toggle fullscreen recording
- `SUPER + SHIFT + R` → toggle region recording

Saved to `~/Videos/Recordings/Fullscreen/` and `~/Videos/Recordings/Region/`.

## What's Next?

- Read the [Features](features.md) overview
- Explore the [Waybar Modules](waybar-modules.md)
- Learn how [Theming](theming.md) works
- Check [Performance](performance.md) optimization tips
