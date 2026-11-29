<div align="center">
  <h1>DEVdots</h1>
  <p><strong>Lean Hyprland dotfiles • Automatic matugen M3 theming • Low-end optimized</strong></p>

  <p>
    <a href="#-features">Features</a> •
    <a href="#-quick-start">Quick Start</a> •
    <a href="docs/getting-started.md">Getting Started</a> •
    <a href="docs/installation.md">Installation</a> •
    <a href="docs/keybindings.md">Keybindings</a> •
    <a href="docs/theming.md">Theming</a> •
    <a href="docs/performance.md">Performance</a> •
    <a href="docs/faq.md">FAQ</a>
  </p>

  <p>
    <img src="https://img.shields.io/badge/hyprland-latest-blue?style=flat-square" alt="Hyprland">
    <img src="https://img.shields.io/badge/arch-supported-1793D1?style=flat-square&logo=archlinux" alt="Arch Linux">
    <img src="https://img.shields.io/badge/license-XEH_Product_License-blue?style=flat-square" alt="License">
  </p>

  <p>
    <a href="https://gitlab.com/bitzzdev/devdots">
      <img src="ss/ss3.png" alt="Screenshot 1" width="45%">
    </a>
    <a href="https://gitlab.com/bitzzdev/devdots">
      <img src="ss/ss2.png" alt="Screenshot 2" width="45%">
    </a>
    <a href="https://gitlab.com/bitzzdev/devdots">
      <img src="ss/ss1.png" alt="Screenshot 3" width="45%">
    </a>
    <a href="https://gitlab.com/bitzzdev/devdots">
      <img src="ss/ss4.png" alt="Screenshot 4" width="45%">
    </a>
  </p>
</div>

---

I built DEVdots as a **lean, automated theming system** for Hyprland on Wayland, tested on **Arch Linux** (including Arch-based systems). Change your wallpaper and every component, including the status bar, terminal, launcher, notifications, logout screen, audio visualizer, and Qt/KDE apps, adapts to match.

I keep it tuned for **low-end hardware** without sacrificing usability. The full stack (Hyprland + waybar + swaync) idles under **300MB RAM**, with aggressive CPU optimizations to keep fans quiet on older machines.

> **Warning:** DEVdots is under active development. Bugs and issues are expected.

## Features

- **Full-stack auto-theming:** One wallpaper change propagates to 20+ components via matugen M3 color extraction (waybar, kitty, rofi, swaync, wlogout, cava, Hyprland borders, Qt/KDE, GTK, and browser CSS).
- **Theme selector:** `SUPER + ALT + T` opens a Rofi menu of named themes. Every theme ships three wallpapers under `~/Pictures/Wallpapers/<theme>/`, and each wallpaper regenerates the full color scheme with matugen.
- **Event-driven cache daemon:** inotify-based background pre-generation keeps wallpaper switching fast.
- **Live wallpaper support:** Static images with animated transitions (`awww`) and video wallpapers (`mpvpaper`) use automatic palette extraction.
- **26 templates:** Every themed component, including launcher, power, wallpaper-grid themes, and eight SVG icons, uses a template.
- **Rofi-powered menus:** The app launcher, clipboard manager (cliphist), power menu, wallpaper picker, WiFi, Bluetooth, audio, system monitor, and Quick Shelf styling are keyboard-navigable.
- **Waybar with 16 modules:** Workspace display, CPU animation, media, Quick Shelf, recording indicator, brightness, power profiles, notifications, and system TUIs.
- **Screen recording:** wf-recorder supports full-screen and region recording with audio and organized output directories.
- **Screenshots with clipboard:** Fullscreen and selection screenshots both save and copy to the clipboard.
- **Fish shell and fastfetch:** The shell stays quiet and fastfetch shows the custom DEVdots logo on startup.
- **Safe theme switching:** Every matugen run creates a backup and restores the previous theme if generation fails.
- **Wallpaper cache daemon:** inotify watches wallpaper directories and pre-generates palettes.
- **Config TUI:** `devdots config` opens a Rust-based smart TUI (mouse + keyboard) to edit wallpaper fill/fit, animations/speed, UI opacity, and more. Settings follow dynamic theming and are shipped as a prebuilt binary from GitHub Releases (never built on your device).
- **Arch-only installer:** Automated setup for Arch Linux and Arch-based systems. Other distributions are not supported by the automated installer.

## Quick Start

DEVdots targets Arch Linux. Run these on the installed system after Arch install finishes, or as part of your archinstall post-install hook:

```bash
git clone https://gitlab.com/bitzzdev/devdots.git ~/.config/devdots
cd ~/.config/devdots
chmod +x install.sh

# Link configs + install all system packages:
./install.sh

# Or link configs only:
./install.sh --skip-deps
```

See the **[Getting Started guide](docs/getting-started.md)** for a full walkthrough and the **[Installation guide](docs/installation.md)** for running DEVdots during an Arch install.

## Keybindings at a Glance

| Key | Action |
|-----|--------|
| `SUPER + T` | Open terminal |
| `SUPER + Q` | Close window |
| `SUPER + Space` | App launcher (rofi) |
| `SUPER + V` | Clipboard history |
| `SUPER + SHIFT + S` | Selection screenshot |
| `Print` | Fullscreen screenshot |
| `SUPER + R` | Toggle screen recording |
| `SUPER + SHIFT + W` | Wallpaper picker |
| `SUPER + SHIFT + T` | Text select from image (OCR) |
| `SUPER + ALT + T` | Theme selector (all components re-color) |
| `SUPER + ALT + C` | Config TUI (wallpaper fill/fit, animations/speed) |
| `SUPER + N` | Toggle notifications |
| `SUPER + P` | Power menu |
| `SUPER + L` | Lock screen |

Full reference: **[docs/keybindings.md](docs/keybindings.md)**

## Documentation

| Guide | Description |
|-------|------------|
| [Getting Started](docs/getting-started.md) | First-time setup, recommended config |
| [Installation](docs/installation.md) | Detailed Arch install, including archinstall |
| [Features](docs/features.md) | Complete feature breakdown |
| [Keybindings](docs/keybindings.md) | All keyboard shortcuts |
| [Waybar Modules](docs/waybar-modules.md) | Every module explained |
| [Theming](docs/theming.md) | How matugen works, templates, themes |
| [Scripts](docs/scripts.md) | All utility scripts documented |
| [Performance](docs/performance.md) | Low-end optimization guide |
| [Customization](docs/customization.md) | Add new components, modify themes |
| [DEVdots Aliases](docs/devdots-aliases.md) | Arch Linux `dev` shortcuts & pacman aliases |
| [FAQ](docs/faq.md) | Common issues and solutions |

## Directory Structure

```
~/.config/
├── hypr/              # Hyprland (Lua config)
│   ├── hyprland.lua   # Entry point
│   ├── keybinds.lua   # 55+ keybinds
│   ├── appearance.lua # Blur, opacity, borders
│   ├── animations.lua # Window animations
│   ├── rules.lua      # 20+ window rules
│   ├── monitors.lua   # Monitor setup
│   ├── input.lua      # Keyboard, mouse, touchpad
│   └── autostart.lua  # Startup applications
├── waybar/            # Status bar
│   ├── config.jsonc   # Module layout (themed, 15 modules)
│   ├── style.css      # Styling (themed)
│   └── scripts/       # 17 custom scripts
├── rofi/              # App launcher & menus
│   ├── themes/        # 27 variants
│   ├── icons/         # 8 themed SVG icons
│   ├── scripts/       # Power, clipboard, wallpaper
│   └── config.rasi    # Main config
├── swaync/            # Notification center
├── wlogout/           # Logout screen
├── kitty/             # Terminal (themed)
├── cava/              # Audio visualizer (themed)
├── matugen/           # Theming engine (26 templates)
├── quick/shelf/        # Generated Quick Shelf palette lives in ~/.config/quick/shelf
├── fish/              # Fish shell config
├── fastfetch/         # System fetch (custom logo)
└── scripts/           # 10 utility scripts
```

Themes live in `~/Pictures/Wallpapers/<theme>/`. The default theme is `matugen`; the installer also seeds the monokai family, `catppuccin-mocha`, `matcha`, `dracula` and `nord`. Add your own theme by creating a directory with three wallpapers; it appears in the `SUPER + ALT + T` menu automatically.

## Performance

DEVdots is engineered for **low-resource environments**:

| Metric | Value |
|--------|-------|
| **Idle RAM (full stack)** | ~250-300MB |
| **Waybar CPU** | ~3.5% idle |
| **Compositor** | Hyprland (~170MB) |
| **Notification daemon** | swaync (~85MB) |
| **Status bar** | waybar (~60MB) |

Optimization strategies are documented in **[Performance](docs/performance.md)**.

## Theming Pipeline

```
Theme / wallpaper image
    ↓ matugen (Material 3 palette extraction)
Material 3 & base16 color schemes
    ↓ 26 templates
Config files for every component (20+ files)
    ↓ reload-theme.sh
All apps pick up new colors instantly
```

## Quick Shelf (qs) Integration

DEVdots integrates [Quick Shelf (`quickShelf`)](https://github.com/bitzzdev/quickShelf), a mouse-enabled terminal shelf and Waybar popup widget by [bitzzdev](https://github.com/bitzzdev):
- **1:1 Default Aspect Ratio**: Centered square floating geometry (`640x640`) matching DEVdots aesthetics.
- **Bento & List Views**: Tile card bento box and vertical list formats, toggled with `v` or `dev shelf view`.
- **Thumbnails & App Logos**: Half-block terminal graphics and Nerd Font badges loaded for both formats.
- **App Shortcuts**: Quick-launch pinned apps or search and add installed applications with `a`.
- **External Drag-and-Drop**: Drag images or app shortcuts directly into external apps (Discord, GIMP, browser) with `x` or middle-click.
- **Waybar Module & Keybinding**: Shows item count with click-to-toggle on the bar or via `SUPER + D`.
- **Shell Command Alias**: Use `qs` or `dev shelf` directly from the shell.

To install or update the precompiled release binary:
```bash
dev shelf update
```
When updated, any running instance is automatically refreshed with a desktop notification.

## Requirements

- **Arch Linux** (or an Arch-based distribution; other distros are not supported by the automated installer)
- **Hyprland** (Wayland compositor)
- **matugen:** Material 3 color palette generator
- **inotify-tools:** Required by the cache daemon
- **Nerd Font:** Provides icons, JetBrainsMono is recommended
- **GTK 3** and **gdk-pixbuf**: for image metadata and clipboard integration

## Environment Variables

- `XDG_CONFIG_HOME`: user configuration directory (defaults to `~/.config`)
- `XDG_DATA_HOME`: user data directory (defaults to `~/.local/share`)
- `XDG_RUNTIME_DIR`: runtime socket directory (defaults to `/run/user/<UID>` or `/tmp`)
- `WALLPAPER_DIR`: directory containing wallpapers and themes (defaults to `~/Pictures/Wallpapers`)

## Supported Distros

Arch Linux and Arch-based distributions. Everything else, including Fedora, Debian/Ubuntu, and NixOS, is out of scope for the automated installer. Installing on another distribution means resolving dependencies yourself, and it is not supported.

## Philosophy

1. **Low-end first:** Every watt and megabyte matters. Scripts are optimized for minimal CPU and RAM, not convenience.
2. **Theme automatically:** One wallpaper change updates everything. No manual color picking.
3. **Safe by default:** Every theme generation creates a backup. A failure won't leave broken configs.
4. **Keyboard-driven:** Everything is within reach of the home row. The mouse is optional.
5. **No bloat:** Every component earns its place. There are no unused default configs or unnecessary dependencies.

## License

XEH Product License. Personal use is free. Public showcase requires credit to XEH, and commercial use requires a paid license. See [LICENSE](LICENSE).
