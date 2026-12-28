# DEVdots Aliases and CLI

Quick reference for the **DEVdots** system helper and the `devdots` command line. Works in `fish` and, since the DEVdots installer also drops in a `bash` equivalent, in `bash` too.

## Overview

The `dev` helper provides concise shortcuts for package management, AUR operations, and system administration on Arch Linux. The `devdots` command handles repository setup, updates, diagnostics, and the wallpaper picker.

> [!NOTE]
> These aliases are loaded exclusively on Arch Linux and Arch-based systems (checked via `/etc/arch-release` and `/etc/os-release`).

---

## Package Management (Pacman)

| Command | Alias | Full Command | Description |
| :--- | :--- | :--- | :--- |
| `dev u` | `dev-u` | `sudo pacman -Syu` | Perform full system upgrade |
| `dev s <term>` | `dev-s <term>` | `pacman -Ss <term>` | Search for packages in official repos |
| `dev i <pkg>` | `dev-i <pkg>` | `sudo pacman -S <pkg>` | Install a package from official repos |
| `dev r <pkg>` | `dev-r <pkg>` | `sudo pacman -Rns <pkg>` | Remove a package and its unneeded dependencies |
| `dev q <pkg>` | `dev-q <pkg>` | `pacman -Qi <pkg>` | View detailed package information |
| `dev l <pkg>` | `dev-l <pkg>` | `pacman -Ql <pkg>` | List all files installed by a package |
| `dev c` | `dev-c` | `sudo pacman -Sc` | Clean uninstalled packages from cache |
| `dev orphans` | `dev-orphans` | `sudo pacman -Rns (pacman -Qtdq)` | Remove all orphaned/unused packages |

---

## AUR Helper Shortcuts (paru / yay)

Auto-detects whether `paru` or `yay` is installed on your system.

| Command | Alias | Equivalent Command | Description |
| :--- | :--- | :--- | :--- |
| `dev aur` | `dev-aur` | `paru` / `yay` | Launch AUR helper interactively |
| `dev au` | `dev-au` | `paru -Syu` / `yay -Syu` | Upgrade repo and AUR packages |
| `dev as <term>` | `dev-as <term>` | `paru -Ss <term>` / `yay -Ss <term>` | Search both official repos and AUR |
| `dev ai <pkg>` | `dev-ai <pkg>` | `paru -S <pkg>` / `yay -S <pkg>` | Install package from repo or AUR |

---

## System Utilities

| Command | Alias | Full Command | Description |
| :--- | :--- | :--- | :--- |
| `dev sys` | `dev-info` | `devdots fastfetch` | Display system details and the wallpaper-colored banner |
| `dev top` | `dev-top` | `devdots system monitor --inline` | Open the QuickShelf resource monitor |
| `dev if stt` | - | `devdots if stt` | Install offline English speech-to-text |
| `dev stt` | - | `devdots stt` | Start recording, or stop and copy the transcription |
| `dev log` | `dev-log` | `journalctl -xe` | View recent system logs with explanation |
| `dev services` | `dev-services` | `systemctl list-units --type=service` | List active systemd services |
| `dev reboot` | - | `systemctl reboot` | Restart the computer |
| `dev poweroff` | - | `systemctl poweroff` | Power off the computer |

---

## Theme & Cache Management

| Command | Description |
| :--- | :--- |
| `dev palette regen` | Regenerate Material You (M3) color scheme from the active wallpaper |
| `dev palette reload` | Reload UI components (Waybar, Hyprland borders, SwayNC, Kitty) |
| `dev cache clear` | Clear matugen generated color palettes, wallpaper thumbnails, and cache |
| `dev cache status` | View disk usage and entry count of theme caches and thumbnails |

---

## Font Management

| Command | Description |
| :--- | :--- |
| `dev font switch [paper\|jetbrains]` | Switch system font to Paper Mono or JetBrainsMono Nerd Font |
| `dev font toggle` | Toggle between Paper Mono and JetBrainsMono Nerd Font |

---

## Usage Examples

```fish
# Update all system packages
dev u

# Search for a package
dev s firefox

# Install a package
dev i neovim

# Search AUR packages
dev as hyprland

# View system information
dev sys
```

---

## `devdots` command line

The installer links `devdots` into `~/.local/bin`. It works against the
repository checkout it was run from.

| Command | Description |
| :--- | :--- |
| `devdots setup [--skip-deps]` | Install or re-apply DEVdots (packages included unless `--skip-deps`) |
| `devdots update` | `git pull --ff-only` on the dev branch, then re-apply with `--skip-deps` |
| `devdots doctor` | Check tools, symlinks, and Matugen templates; nonzero exit on failure |
| `devdots version` | Print the checked-out commit and branch |
| `devdots wallpaper [PATH]` | Browse wallpapers or apply an image and regenerate colors |

## Setup and update shortcuts

The `dev` helper exposes the same actions for convenience:

| Command | Description |
| :--- | :--- |
| `dev setup` | `devdots setup` |
| `dev update-dots` | `devdots update` |
| `dev doctor` | `devdots doctor` |

Standalone aliases in both shells: `devdots-setup`, `devdots-update`, `devdots-doctor`, `devdots-wallpaper`, `devdots-version`.

## Bash

`bash/devdots.bash` mirrors the fish helper for Bash users. `install.sh` installs it to `~/.config/devdots/devdots.bash` and appends a managed block to `~/.bashrc`:

```bash
[ -f ~/.config/devdots/devdots.bash ] && . ~/.config/devdots/devdots.bash
```

The Bash helper accepts the same subcommands as the fish one (`dev u`, `dev s`, `dev i`, `dev r`, `dev q`, `dev l`, `dev c`, `dev orphans`, `dev aur`, `dev au`, `dev as`, `dev ai`, `dev sys`, `dev top`, `dev log`, `dev services`, `dev setup`, `dev update-dots`, `dev doctor`, `dev cache clear`, `dev palette regen|reload`).

## During Arch install

The same helper and CLI work during installation. See the "Running During Arch Install" section of [installation.md](installation.md).

## QuickShelf commands

Run these commands in a terminal or a script. Run `devdots shelf`, `devdots config`, or `devdots app-shelf` without a subcommand to open the corresponding UI in a Kitty window on the desktop. Append `--inline` to open it in the current terminal.

| Task | Command |
| :--- | :--- |
| List installed menus | `devdots menu --list` |
| Add images | `devdots shelf add ~/Pictures/sample.png ~/Pictures/example.jpg` |
| Read image paths and selection as JSON | `devdots shelf list --json` |
| Select or inspect an image | `devdots shelf select 0` or `devdots shelf inspect [INDEX]` |
| Reorder or remove entries | `devdots shelf move 1 0` or `devdots shelf remove 0` |
| Open an image in its default viewer | `devdots shelf open [INDEX]` |
| Read settings | `devdots config list` or `devdots config get wallpaper_mode` |
| Save several settings together | `devdots config set font "JetBrainsMono Nerd Font" editor nano` |
| List or launch applications | `devdots app-shelf apps` or `devdots app-shelf launch org.example.App.desktop` |
| List or open desktop files | `devdots app-shelf files` or `devdots app-shelf open "a file.txt"` |
| Reload the desktop theme | `devdots app-shelf reload-theme` |

Image indices start at zero. Removing a shelf entry leaves the image file on disk. Set `DEVDOTS_IMAGE_DIR` to use a different Pictures directory. The image shelf and configuration screen share their saved state with the CLI under `${XDG_CONFIG_HOME:-$HOME/.config}/devdots`. In the config screen, use Ctrl+S to save staged edits.

The installed `qs shelf` and `qs config` wrappers accept the same subcommands. Use `devdots menu image-shelf list` to select a menu and run its command directly.

## Configuration screen

Open `devdots config`. Use Tab and Shift+Tab to switch sections, and Up and
Down to highlight fields. Enter activates editing. In edit mode, Left and
Right cycle fixed choices or move the text cursor, and Up and Down still
move between fields. Enter previews a typed value and Esc exits editing.
Clicking a field starts editing it. F1–F5 and mouse clicks can also select
sections.

Open **Defaults** and choose **Terminal**, **Editor**, **File manager**, or
**Default browser**. Click **Choose app** or press **Enter** to open the
installed-app picker. Type to search, then click an app or select it with the
arrow keys and Enter. **F2** switches between matching apps and all installed
apps. **F3** lets you enter a desktop ID or supported executable manually.

Select **Save** or press **Ctrl+S** to keep the choices. In a graphical
session, saving a desktop entry for the browser or file manager registers it
with the desktop. Use `devdots edit FILE` or the configured shell editor to
open files with the selected editor.

Animations, wallpaper, and Hyprland settings can preview before saving.
Press Enter to preview a typed value once it is complete. Wallpaper preview
requires a previous static wallpaper to restore. Some preferences, such as the
stored font name, do not reload the desktop.

Ctrl+Z or **Undo** reverses the last edit. Ctrl+S or **Save** keeps the changes.
If you leave with unsaved edits, the screen warns you first. Press Esc again
to discard and restore the saved settings.

Wallpaper fit defaults to Auto. See [Wallpaper and browser colors](theming.md#wallpaper-and-browser-colors) for how it picks a mode per monitor.

Overrides live in `${XDG_CONFIG_HOME:-$HOME/.config}/devdots/settings.env`.
Hyprland reads that file on reload alongside the tracked Lua defaults. The
wallpaper selector reads the same position, resize, and transition values.
Existing `config-screen.toml` values migrate on the first save.

The Keybinds tab reads named declarations from the installed
`hypr/keybinds.lua`. All shipped keyboard and mouse shortcuts are available,
including workspace numbers, media keys, and resize-mode keys. The resize
submap's `catchall` is an automatic fallback, so it has no shortcut to edit.
Shortcut edits are stored as environment overrides, for example
`DEVDOTS_BIND_WORKSPACE_1=ALT + 1`. To make a new Lua shortcut editable, declare
it with `bind("BIND_MY_ACTION", "My action", "SUPER + F12", dispatcher)` on
one line, or use `bind_resize` inside the resize submap.

Highlight a shortcut and press Space, then press the new chord. Enter twice
also starts capture. Escape cancels capture, and Ctrl+S saves. Manual text
editing remains available with Enter once. Super requires an enhanced
terminal such as Kitty. If Hyprland already intercepts a chord, enter it
manually.

## Notifications

Super+N, the Waybar notification button, or `devdots notifications` opens the
QuickShelf drawer on the right. Use the arrow keys, mouse wheel, or click a
notification to read it. The footer buttons dismiss a notification, clear the
list, or close the drawer. The keyboard shortcuts are D, C, and Esc.

SwayNC handles delivery and Do Not Disturb. QuickShelf displays compact Kitty
toasts that close after five seconds or when their close button is clicked.
Change **GUI → Notification popup corner** and save to move new toasts. Each
toast slides from the side of its selected corner when animations are enabled.
Application action buttons remain available through
`swaync-client --toggle-panel`.

### Battery indicator

In **GUI → Battery indicator**, **Auto** shows battery percentage whenever a
system battery is present. **On** keeps the indicator visible, showing N/A if
there is no battery. **Off** hides it. The bar updates automatically and uses
battery icons from JetBrainsMono Nerd Font.


### XEHfinder

Press **Super+I** or run `devdots finder` to open XEHfinder. **Super+E**
continues to open the configured desktop file manager, which defaults to
Nautilus. When Nautilus is installed, DEVdots sets it as the default for
opening folders.

DEVdots installs the tested Finder build from the public pre-production
package, with the matching GitHub release as a fallback. No account is
required.

### Application launcher sizing

Open the launcher with **Super+Space**. By default it uses **Flexible** mode
in Kitty. The width stays fixed, and the height follows the app list on the
current page. QuickShelf reserves space for the title, search and footer,
with padding inside the border and a margin around the window edges. Choose
**Solid** under **GUI → Launcher window mode** in
the Configuration Screen for a fixed-size window, or run
`devdots config set launcher_window_mode solid`. Changes take effect the next
time the launcher opens.

For a one-time override, use `QUICKSHELF_WINDOW_MODE=flexible devdots app-shelf`
or set the mode to `solid`. Inline sessions and terminals without a QuickShelf
resize host keep their regular size.

### Application launch progress

App Shelf shows an animated **Opening** progress bar by default. It moves
while the app starts because desktop applications do not report a percentage.
Under **GUI → Launch progress style**, choose **Bar** or **Spinner**. It closes once
Hyprland maps the matching app window or activates a matching existing one.
For launches without a matching window, the wait ends after 10 seconds.
On desktops without Hyprland window tracking, the indicator ends when the
desktop launcher accepts the request.

Turn it off under **GUI → Show launch progress**, or run
`devdots config set launcher_progress 0`. The change applies the next time
App Shelf opens.


In **GUI → Apps per launcher page**, press **Enter**, type a number from 1 to 24, then press **Ctrl+S**. You can also use Left and Right to adjust it, or run
`devdots config set launcher_apps_per_page 10`. Use **Page Up** and **Page
Down** to move between pages. Flexible mode fits the number of apps on the current page,
including a short final page or a shorter set of search results. For example, a
five-app limit and three matches displays a three-row list. If the window cannot
grow to fit, use **Up**
and **Down** to scroll within the page. Page Up and Page Down still follow
the configured limit. An open launcher picks up the saved page limit automatically.
