# Features

Complete overview of everything DEVdots has to offer.

## 1. Automatic Color Theming

The core feature. Every component derives its colors from your current wallpaper.

### How It Works

1. **matugen** extracts a 16-color palette from your wallpaper using the fastresize backend (fast and reliable on low-end hardware)
2. **25 Jinja2 templates** render these colors into config files
3. **reload-theme.sh** notifies all running applications of the change
4. **Palette cache** saves generated colors on first use and restores them on later selections

### Themed Components (20+)

| Component | What Gets Themed |
|-----------|-----------------|
| **Hyprland** | Active/inactive border colors (2-color gradient) |
| **Waybar** | Full CSS (background, text, module colors) + JSONC config |
| **Kitty** | Terminal 16-color palette |
| **QuickShelf** | System panels and notification drawer use the wallpaper palette |
| **SwayNC** | Notification center background, text, accent colors |
| **Cava** | Audio visualizer color scheme |
| **Qt/KDE** | Full color scheme via qt6ct + kdeglobals |
| **GTK** | GTK settings.ini links |
| **Hyprlock** | Lock screen background and styling |
| **Browser** | CSS file for web-based theming |

## 2. Waybar Status Bar

Top-mounted, 26px height status bar with 15 modules:

- **Workspaces** - Batch display (5 at a time, centered on active). Click to focus, scroll to cycle
- **Runcat** - CPU activity animation (Python-based)
- **Media** - Now-playing display with play/pause/next/prev controls
- **Clock** - AM/PM format, calendar tooltip on hover
- **Network** - WiFi/ethernet icons with signal strength, click to open the Wi-Fi panel
- **Bluetooth** - Connection status, click to open the Bluetooth panel
- **Audio** - Volume slider, click to open the sound panel
- **Brightness** - Backlight level with 4-tier icon, scroll to adjust or click for the brightness panel
- **Power Profiles** - Current power profile (balanced/power-saver), click to select
- **CPU** - Usage percentage, click to open the system monitor
- **Memory** - RAM usage, click to open the system monitor
- **Recording** - Flashing indicator when screen recording
- **Notification** - Bell icon with DnD status, click to toggle panel
- **System Tray** - Standard Wayland system tray
- **Power** - Logout/restart/shutdown menu

## 3. Keyboard-Driven Interface

55+ keybindings for mouse-free operation. See [Keybindings](keybindings.md) for the full list.

## 4. QuickShelf System Panels

Click a Waybar module or open the matching panel with `devdots system PANEL`. Add `--inline` to open it in your current terminal.

| Panel | Controls |
| --- | --- |
| `wifi` | Scan by signal strength, inspect connection details, connect, or forget a saved network. WPA Personal passwords are masked. |
| `bluetooth` | Scan for nearby devices and manage pairing. Connected and paired devices appear first. |
| `clipboard` | Search persistent clipboard history, pin clips, and preview images in History, Pinned, or Trash. |
| `audio` | Drag separate output and microphone sliders, mute either, or choose a default device |
| `brightness` | Drag the backlight slider or choose a preset |
| `monitor` | View live CPU and RAM charts, swap, root disk usage, network rates, uptime, and a searchable process list |
| `power-profile` | Select an available power profile |
| `power` | Lock, log out, suspend, restart, or shut down |
| `wallpaper` | Select static or live wallpapers. The picker shows a preview when the terminal is wide enough and FFmpeg can decode the file |
| `spotlight` | Search installed apps and home-directory files or submit the query as a web search |
| `menu` | Open DEVdots apps and system panels from one place |

Wi-Fi separates saved networks from available networks. Bluetooth shows
paired and nearby devices. Each appears once in its list. Click a row or
use the arrow keys to inspect it, and use **Tab** to jump between lists.
**Enter** runs the primary action for the selection. The **Details** pane
contains the relevant buttons for connecting, disconnecting, pairing, or
forgetting. **Delete** removes a saved device or network after confirmation
and **F3** opens the password prompt for a saved Wi-Fi network when available.

**F2** toggles the radio, **F4** scans, and **F5** refreshes. These controls
live in the adapter pane below the device lists. The details pane moves
below the lists in a narrow terminal.

Sound separates volume and mute from device routing. Brightness separates
the backlight slider from presets. Clipboard and Notifications each show
a list, a details pane, and separate controls. The system monitor groups
the live graphs separately from the process table.

For audio and brightness, drag the slider and release to apply the value. With
a slider selected, use **Left** or **Right** for five-point steps and **Home**
or **End** for the endpoints. The brightness slider preserves a visible minimum.

Click the CPU or memory indicator to open the same system monitor. Type a
process name or PID to filter, and click **CPU**, **Memory**, or **PID** to sort.
Use **Left** and **Right** to change the sort order. CPU and memory charts show
recent samples.

### Clipboard history

Open Clipboard with **Super+V**. Click **History**, **Pinned**, or **Trash**, or
use **Tab** and **Shift+Tab** to switch tabs. **F6** also advances to the next
tab. Use **Up** and **Down** to select a clip in any tab. Image previews scale
to fit the details pane and keep their proportions. Type to search. Press **Enter** to copy
a clip, **F2** to add text, **F3** to pin or unpin the selection, and **Delete**
to move a clip to Trash. In Trash, **Enter** restores the selection when you
choose it. **Delete** permanently removes the selection after confirmation.
**F7** empties Trash after confirmation. **Super+Alt+V** moves all history to
Trash after confirmation.

History and pins are stored in the user's state directory and survive restarts.
The watcher accepts entries up to 8 MiB and starts with the next Hyprland
session after an update. Set **GUI → Clipboard trash days** in the Configuration
Screen or run `devdots config set clipboard_trash_days DAYS`. The default is
30 days. Use 0 to keep deleted entries until you empty Trash. The user timer
checks daily and opening Clipboard also expires old Trash.

### Menu sizes

In Settings, use **Tab** and **Shift+Tab** to change sections, **Up** and
**Down** to select an option, and **Enter** to edit it. **Left** and **Right**
change the selected value while editing.

Hyprland uses minimum dimensions for DEVdots floating windows so the panes
and action labels have room when you resize. Power, brightness, power
profiles, and the system menu open in a shorter window. Wi-Fi, Bluetooth,
sound, clipboard, and the monitor open with room for their lists and details.
App Shelf still fits its height to the current page in Flexible mode.

Settings, App Shelf, Image Shelf, and system panels use the same framed
section style. Image Shelf stacks the preview under the collection in
narrow terminals.

Text fields use a border and inherit the background of the surrounding panel.

XEHfinder opens SSH locations with **s** or `xehfinder --ssh user@host`.
Choose **y** at the installer's optional `sshfs` prompt, or run
`./install.sh --with-finder-ssh` to install the dependency without prompting.
SSH connections use your existing OpenSSH configuration and require SFTP on
the server.

## 5. System Services

QuickShelf panels run in floating Kitty windows on the desktop. NetworkManager manages Wi-Fi, BlueZ manages Bluetooth, and PipeWire handles audio. Clipboard captures text and images from Wayland and imports recent cliphist entries. Wi-Fi networks that require enterprise credentials use a saved NetworkManager profile. Bluetooth pairings that require a separate passkey agent depend on BlueZ's pairing support.

## 6. Screenshots & Recording

- **Fullscreen screenshot** - `Print`: saves to `~/Pictures/Screenshots/Fullscreen/` + clipboard
- **Selection screenshot** - `SUPER + SHIFT + S`: select region with slurp, saves to `~/Pictures/Screenshots/Freeform/` + clipboard
- **OCR screenshot** - `SUPER + SHIFT + O`: select region, runs eink-ocr
- **Fullscreen recording** - `SUPER + R`: wf-recorder with audio, saves to `~/Videos/Recordings/Fullscreen/`
- **Region recording** - `SUPER + SHIFT + R`: select region, saves to `~/Videos/Recordings/Region/`

## 7. Notification Center

SwayNC-based notification center with:

- **MPRIS widget** - Now-playing with album art, play/pause/next/prev
- **Volume slider** - Master volume control
- **Backlight slider** - Screen brightness control
- **Quick toggles** - WiFi, Bluetooth, microphone mute, speaker mute
- **Do Not Disturb** mode
- **3-second notification timeout** for minimal intrusiveness

## 8. Wallpaper Management

- **Static wallpapers** via `awww` with animated crossfade transitions
- **Live video wallpapers** via `mpvpaper`
- **Cache daemon** pre-generates color palettes for all wallpapers in the background
- **Grid picker** with thumbnails for instant preview
- **Automatic color extraction** from both static images and video frames

## 9. Low-End Optimizations

- **CPU-efficient scripts** - All waybar polling scripts use minimal intervals where possible; power-profiles uses D-Bus directly (no hang-prone powerprofilesctl)
- **No playerctl leaks** - Media script kills stale `playerctl metadata --follow` processes on startup
- **Efficient workspace polling** - Uses `hyprctl workspaces -j` (lightweight) instead of `hyprctl clients -j`
- **Low-resource idle** - Full stack under 300MB RAM
- **Cache daemon runs at idle priority** - Nice=19, IO scheduling class=idle

## 10. Fish Shell + Fastfetch

- **Fish** with greeting disabled, `~/.cargo/bin` and `~/.local/bin` in PATH
- **Fastfetch** with square pixel-art DEVdots logo in Kitty and a text logo elsewhere, displays system info on terminal start
