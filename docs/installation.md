# Installation

DEVdots supports **Arch Linux and Arch-based distributions only**. The automated installer refuses to run anywhere else. Other distributions are not supported; installing there means adapting the package list yourself and is out of scope.

## Automated Install (Recommended)

```bash
git clone https://gitlab.com/bitzzdev/devdots.git ~/.config/devdots
cd ~/.config/devdots
chmod +x install.sh

# Configs + system packages (recommended on a fresh install):
./install.sh

# Configs only (you already have all dependencies):
./install.sh --skip-deps
```

The installer detects Arch by looking at `/etc/os-release` (ID and ID_LIKE containing `arch`). On anything else it exits with an error. On Arch-based systems it uses pacman and, for AUR-only packages, paru or yay when present.

### Optional XEHfinder conversion tools

Running `./install.sh` in a terminal asks whether to install ImageMagick and
Poppler for XEHfinder before the package transactions.
The default answer is No. For unattended installs, use `--with-finder-tools`
to install them or `--without-finder-tools` to skip the question.
`--skip-deps` skips the optional packages as well.

XEHfinder is installed either way. The optional packages provide image
conversion, compression, and PDF tools such as merge, split, and text export. An existing installation can
add them with `sudo pacman -S --needed imagemagick poppler`.

### Optional XEHfinder SSH access

The installer also asks whether to install `sshfs`. Choose **y** to enable
SSH browsing in XEHfinder. For unattended setups, use `--with-finder-ssh`
to install it or `--without-finder-ssh` to skip the prompt. The default
answer is No, and `--skip-deps` skips `sshfs` too.

### Optional speech-to-text

Run `dev if stt` or `devdots if stt` to install Whisper and download its
English base model (148 MB) from Hugging Face to
`~/.local/share/whisper/ggml-base.en.bin`. The command verifies the download
and reuses a valid model already at that path.
Press **Super+Ctrl+T** to start recording from the default microphone and again
to stop and transcribe. Paste the result from your clipboard. Transcription
runs locally after the model download.

The dictation popup defaults to a waveform. Under **GUI** in DEVdots Settings,
choose its corner or switch to spectrum bars. When you stop recording, the
visualizer becomes a progress bar driven by Whisper. The popup closes after
showing the clipboard result.

In DEVdots Settings, **Animations → Window style** defaults to **crt-stepped**.
Choose **crt-smooth** for a smoother collapse or select **slide** or **popin**.
Both CRT styles keep the slide-in and collapse regular windows toward their
horizontal center line on close. DEVdots popups add a pause and slide-away
after the collapse. By default they follow the window style. Use
**Popup close override** to choose a different CRT variant for popups or turn
off popup dismissal animations while keeping their opening slides.

## Running During Arch Install

DEVdots is designed for the same one-shot flow whether the system is bare or already configured. The two supported entry points:

**1. arch-chroot from the live ISO (scripted installs)**

After archinstall finishes and you get a chroot or a fresh boot:

```bash
# Inside the installed system (first boot recommended):
git clone https://gitlab.com/bitzzdev/devdots.git ~/.config/devdots
~/.config/devdots/install.sh
```

Running inside `arch-chroot` works for the file linking and wallpaper setup. Package installation needs pacman's transaction database from the installed system, and user services only start after the first real boot. Running on first boot is the recommended path.

**2. archinstall custom script (advanced)**

archinstall lets you run code against the target system after the base install. Point it at a small Python script that clones this repository into the user's home and runs `install.sh` inside the chroot. The exact hook depends on your archinstall version, so consult `archinstall --help` on your ISO. The installer is safe to re-run, so running it again on first boot is always a clean fix-up.

## Manual Install

### 1. Install Packages

```bash
# Official repos
sudo pacman -S hyprland waybar swaync kitty cava \
  awww hyprpicker wl-clipboard playerctl libpulse \
  polkit-kde-agent grim slurp cliphist hyprlock ffmpeg wf-recorder \
  fastfetch fish \
  power-profiles-daemon brightnessctl bluez bluez-utils libnotify \
  networkmanager wireplumber pipewire-pulse curl jq nautilus \
  papirus-icon-theme rust qt5ct qt6ct breeze python

# matugen is in the official repos on current Arch;
# if your system predates that, build it with: cargo install matugen
# Additional packages if they are unavailable in your configured repos
paru -S awww ripdrag ttf-jetbrains-mono-nerd
```

### 2. Link Configuration Files

Running `./install.sh` does this for you. The manual steps mirror what it does:

```bash
DOTFILES_DIR="$HOME/.config/devdots"
CONFIG_DIR="$HOME/.config"

# Hyprland
for f in "$DOTFILES_DIR/hypr"/*.lua; do
  ln -sf "$f" "$CONFIG_DIR/hypr/$(basename "$f")"
done

# Waybar
mkdir -p "$CONFIG_DIR/waybar/scripts" "$CONFIG_DIR/waybar/colors"
ln -sf "$DOTFILES_DIR/waybar/config.jsonc" "$CONFIG_DIR/waybar/config.jsonc"
ln -sf "$DOTFILES_DIR/waybar/style.css" "$CONFIG_DIR/waybar/style.css"
ln -sf "$DOTFILES_DIR/waybar/colors/teto.css" "$CONFIG_DIR/waybar/colors/teto.css"
for s in "$DOTFILES_DIR/waybar/scripts"/*.sh; do
  ln -sf "$s" "$CONFIG_DIR/waybar/scripts/$(basename "$s")"
done

# Rofi
mkdir -p "$CONFIG_DIR/rofi/themes" "$CONFIG_DIR/rofi/colors" "$CONFIG_DIR/rofi/scripts" "$CONFIG_DIR/rofi/icons"
ln -sf "$DOTFILES_DIR/rofi/config.rasi" "$CONFIG_DIR/rofi/config.rasi"
for d in themes colors scripts launchers icons; do
  mkdir -p "$CONFIG_DIR/rofi/$d"
  for f in "$DOTFILES_DIR/rofi/$d"/*; do
    [ -f "$f" ] && ln -sf "$f" "$CONFIG_DIR/rofi/$d/$(basename "$f")"
  done
done

# SwayNC
mkdir -p "$CONFIG_DIR/swaync"
ln -sf "$DOTFILES_DIR/swaync/config.json" "$CONFIG_DIR/swaync/config.json"
ln -sf "$DOTFILES_DIR/swaync/style.css" "$CONFIG_DIR/swaync/style.css"

# Kitty
mkdir -p "$CONFIG_DIR/kitty"
ln -sf "$DOTFILES_DIR/kitty/kitty.conf" "$CONFIG_DIR/kitty/kitty.conf"

# Cava
mkdir -p "$CONFIG_DIR/cava/themes" "$CONFIG_DIR/cava/shaders"
ln -sf "$DOTFILES_DIR/cava/config" "$CONFIG_DIR/cava/config"
for f in "$DOTFILES_DIR/cava/shaders"/*; do
  ln -sf "$f" "$CONFIG_DIR/cava/shaders/$(basename "$f")"
done

# Wlogout
mkdir -p "$CONFIG_DIR/wlogout/assets" "$CONFIG_DIR/wlogout/icons" "$CONFIG_DIR/wlogout/actions"
ln -sf "$DOTFILES_DIR/wlogout/style.css" "$CONFIG_DIR/wlogout/style.css"
ln -sf "$DOTFILES_DIR/wlogout/layout" "$CONFIG_DIR/wlogout/layout"

# Matugen
mkdir -p "$CONFIG_DIR/matugen/templates"
ln -sf "$DOTFILES_DIR/matugen/config.toml" "$CONFIG_DIR/matugen/config.toml"
for t in "$DOTFILES_DIR/matugen/templates"/*; do
  ln -sf "$t" "$CONFIG_DIR/matugen/templates/"
done
for s in reload-theme.sh wallpaper-select.sh generate-palette.py palette-cache.sh record-fullscreen.sh record-region.sh recording-indicator.sh; do
  ln -sf "$DOTFILES_DIR/scripts/$s" "$CONFIG_DIR/matugen/$s"
done

# GTK
mkdir -p "$CONFIG_DIR/gtk-3.0" "$CONFIG_DIR/gtk-4.0"
ln -sf "$DOTFILES_DIR/gtk/gtk-3.0/settings.ini" "$CONFIG_DIR/gtk-3.0/settings.ini"
ln -sf "$DOTFILES_DIR/gtk/gtk-4.0/settings.ini" "$CONFIG_DIR/gtk-4.0/settings.ini"

# Qt dark theme
mkdir -p "$CONFIG_DIR/qt5ct"
ln -sf "$DOTFILES_DIR/qt5ct/qt5ct.conf" "$CONFIG_DIR/qt5ct/qt5ct.conf"
# qt6ct config is auto-generated by matugen from the template
mkdir -p "$CONFIG_DIR/environment.d"
ln -sf "$DOTFILES_DIR/environment.d/qt.conf" "$CONFIG_DIR/environment.d/qt.conf"

# Fish
mkdir -p "$CONFIG_DIR/fish"
ln -sf "$DOTFILES_DIR/fish/config.fish" "$CONFIG_DIR/fish/config.fish"

# Bash aliases (used by devdots, parity with the fish helper)
mkdir -p "$CONFIG_DIR/devdots"
ln -sf "$DOTFILES_DIR/bash/devdots.bash" "$CONFIG_DIR/devdots/devdots.bash"
# Then add to ~/.bashrc:
#   [ -f ~/.config/devdots/devdots.bash ] && . ~/.config/devdots/devdots.bash

# Fastfetch
mkdir -p "$CONFIG_DIR/fastfetch"
ln -sf "$DOTFILES_DIR/fastfetch/config.jsonc" "$CONFIG_DIR/fastfetch/config.jsonc"
ln -sf "$DOTFILES_DIR/fastfetch/devdots.txt" "$CONFIG_DIR/fastfetch/devdots.txt"
```

### 3. Systemd Service

```bash
mkdir -p "$CONFIG_DIR/systemd/user"
systemctl --user disable --now matugen-cache-daemon.service 2>/dev/null || true
```

### 4. Generate Initial Theme

```bash
matugen image ~/Pictures/Wallpapers/your-wallpaper.jpg --config ~/.config/matugen/config.toml
```

### 5. Set Fish as Default Shell (Optional)

```bash
chsh -s $(which fish)
```

Log out and back in for the change to take effect.

## Post-Installation Checklist

- [ ] Waybar is visible at the top of the screen
- [ ] Pressing `SUPER + T` opens kitty
- [ ] Pressing `SUPER + Space` opens rofi launcher
- [ ] Pressing `SUPER + SHIFT + W` opens the wallpaper picker
- [ ] `Print` saves a screenshot
- [ ] Changing the wallpaper or theme updates all colors
- [ ] Notifications appear and the control center opens with `SUPER + N`
- [ ] All apps default to dark theme (GTK, Qt, kitty, etc.)
- [ ] `devdots doctor` reports all checks passed

## Wallpapers and colors

Add images to `~/Pictures/Wallpapers/` and open the picker with
`SUPER + SHIFT + W` or `devdots wallpaper`. The installer also configures
wallpaper accent updates for supported Chromium-based browsers.
See [Theming](theming.md) for browser policy details.

## Troubleshooting

See the [FAQ](faq.md) for common issues.
