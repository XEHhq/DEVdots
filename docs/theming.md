# Theming

How the automatic color theming pipeline works in devdots.

## Overview

```
Wallpaper image
    ↓ matugen (caching enabled, palette preferred by saturation)
16-color palette (background, foreground, 8 accent colors, 8 terminal colors)
    ↓ 28 matugen templates
Config files for every component
    ↓ reload-theme.sh
All running apps pick up new colors
```

## The Pipeline in Detail

### 1. Color Extraction

**matugen** analyzes your wallpaper image to extract a 16-color palette. It prefers high-saturation colors and keeps contrast in mind:

| Index | Usage |
|-------|-------|
| `background` / `color0` | Base backgrounds |
| `foreground` / `color15` | Primary text |
| `color1`-`color9` | Accent colors (active borders, highlights) |
| `color8`-`color15` | Terminal ANSI colors |

Contrast checking is enabled. matugen ensures text remains readable.

### 2. Template Rendering

28 matugen templates in `matugen/templates/` use matugen color variables:

```jinja2
{{background}}       → #1a1218
{{foreground}}       → #f2dde4
{{color1}}           → #f4a0b8
{{color0}}           → #1a1218
{{color8}}           → #3d2838
```

Templates render into component config files:

```toml
# config.toml snippet (input_path -> output_path)
[templates.waybar]
input_path = "~/.config/matugen/templates/waybar.css"
output_path = "~/.config/waybar/style.css"

[templates.kitty]
input_path = "~/.config/matugen/templates/kitty-colors.conf"
output_path = "~/.config/kitty/colors.conf"
```

### 3. Cache Daemon

The `matugen-cache-daemon.service` runs at low priority (Nice=19) and:

1. **Watches** `~/Pictures/Wallpapers/` and `~/Pictures/Wallpapers/live/` via `inotifywait`
2. **Debounces** file changes (waits for stability)
3. **Pre-generates** color palettes for every wallpaper in the background
4. **Skips** problematic images with a 24-hour cooldown to avoid repeating failures
5. **Uses file locking** to prevent concurrent runs

When you select a wallpaper from the picker, the theme applies without waiting for matugen to run.

### 4. Theme Reload

When a wallpaper is changed, `reload-theme.sh`:

1. Runs matugen to generate new configs from templates
2. Reloads swaync CSS (notifies swaync to re-read style.css)
3. Reloads Quick Shelf if it is running
4. Updates Hyprland border colors from `colors.lua`
5. Restarts waybar so all module colors refresh

Quick Shelf (`qs` / `quickShelf`, hosted at https://github.com/bitzzdev/quickShelf)
reads the generated palette from `~/.config/quick/shelf/colors.css`. Its TUI accepts
the same hex, `rgb(...)`, and `rgba(...)` values used by the rest of the generated theme.
When DEVdots is active, no second Quick Shelf palette or theme configuration is required.
Users can switch between Bento and List layouts with `dev shelf view`, adjust the 1:1 aspect
ratio with `dev shelf ratio`, or customize `~/.config/quick/shelf/config.json`.

See the [Quick Shelf ricing guide](https://github.com/bitzzdev/quickShelf/blob/main/docs/ricing.md)
for layout, bento geometry, section ordering, and dotfiles linking examples.

## Wallpaper and browser colors

Open the wallpaper picker with `SUPER + SHIFT + W` or `devdots wallpaper`.
Add images under `~/Pictures/Wallpapers/`, including subdirectories. Videos in
`live/` appear in the live wallpaper picker.

On each wallpaper palette reload, DEVdots publishes Matugen’s dark
primary-container color through `BrowserThemeColor` in the Linux managed policy
directories for Chromium, Chrome, Brave, Edge, Vivaldi, Thorium, and Opera.
For monochrome wallpapers, a light gray seed is replaced with charcoal to
keep the browser accent dark.
The installer authorizes your account to invoke a root-owned helper that
accepts only a hex color. It does not grant write access to policy directories.

Browser releases and packaging must support the policy and use a covered path.
Open browsers that support dynamic policy refresh pick up the new accent
automatically after Chromium’s brief file-watch delay. The browser derives its
frame and New Tab colors from the dark seed. For diagnostics, check
`BrowserThemeColor` at `chrome://policy` or `brave://policy`. Websites retain
their own styling.

### Static wallpaper fit

**Auto** is the default for new configurations. It evaluates each Hyprland
monitor separately using the wallpaper daemon’s output geometry, including
fractional scaling and portrait rotation. Images with one dimension at
60% of the screen or less are centered at native resolution when they fit.
Auto stretches near-matching ratios (within 3%), fills when the crop retains at
least 85% of the image, and otherwise fits the entire image. With no screen or
image geometry it uses Fit. Saved choices for Fill, Fit, Stretch, and Center
take precedence. Adding or removing a monitor reapplies the static wallpaper
with the current mode.

## Backup/Restore Safety

Before every theme generation, the system:

1. **Backs up** all current generated config files to a timestamped directory
2. **Runs matugen** to generate new configs
3. **On failure**: restores the previous backup, logs the error
4. **On success**: keeps the backup for manual rollback

This means a bad wallpaper or a failed matugen run never breaks your theme.

## Template Reference

All 28 templates in `matugen/templates/`:

| Template | Target | Purpose |
|---|---|---|
| `waybar.css` | `waybar/style.css` | Bar CSS |
| `waybar-config.jsonc` | `waybar/config.jsonc` | Bar module layout |
| `swaync.css` | `swaync/style.css` | Notification CSS |
| `wlogout.css` | `wlogout/style.css` | Logout screen CSS |
| `hypr-colors.lua` | `hypr/colors.lua` | Border colors |
| `kitty-colors.conf` | `kitty/colors.conf` | Terminal colors |
| `cava-colors` | `cava/themes/generated` | Audio visualizer |
| `rofi-colors.rasi` | `rofi/theme-generated.rasi` | Launcher theme |
| `quick-shelf.css` | `quick/shelf/colors.css` | Quick Shelf terminal palette |
| `matugen-env` | `matugen/env` | Color env vars |
| `browser-colors.css` | `matugen/browser-colors.css` | Browser CSS |
| `chromium-theme.json` | `matugen/chromium-theme.json` | Chromium theme |
| `hyprlock.conf` | `hypr/hyprlock.conf` | Lock screen |
| `kdeglobals` | `kdeglobals` | KDE colors |
| `qt6ct.conf` | `qt6ct/qt6ct.conf` | Qt6 theme |
| `devdots.colors` | `~/.local/share/color-schemes/devdots.colors` | KDE scheme |
| `launcher.rasi` | `rofi/themes/launcher.rasi` | Launcher theme |
| `clipboard.rasi` | `rofi/themes/clipboard.rasi` | Clipboard theme |
| `power.rasi` | `rofi/themes/power.rasi` | Power menu theme |
| `wallpaper-grid.rasi` | `rofi/themes/wallpaper-grid.rasi` | Wallpaper picker |
| `lock.svg` | `rofi/icons/lock.svg` | Lock icon |
| `logout.svg` | `rofi/icons/logout.svg` | Logout icon |
| `reboot.svg` | `rofi/icons/reboot.svg` | Reboot icon |
| `shutdown.svg` | `rofi/icons/shutdown.svg` | Shutdown icon |
| `sleep.svg` | `rofi/icons/sleep.svg` | Sleep icon |
| `cancel.svg` | `rofi/icons/cancel.svg` | Cancel icon |
| `static.svg` | `rofi/icons/static.svg` | Static wallpaper icon |
| `live.svg` | `rofi/icons/live.svg` | Live wallpaper icon |

## Adding a New Themed Component

See [Customization](customization.md) for the step-by-step guide.

## Manual Theme Regeneration

```bash
# Regenerate from current wallpaper
matugen image ~/.cache/current_wallpaper.png --config ~/.config/matugen/config.toml

# Regenerate from a specific image
matugen image ~/Pictures/Wallpapers/image.jpg --config ~/.config/matugen/config.toml

# Apply the new theme
~/.config/matugen/reload-theme.sh
```

Nearly grayscale wallpapers use Matugen's monochrome scheme. This keeps the
generated accent colors neutral, including the Chromium policy color.
