#!/bin/bash
# ============================================================
# DEVdots - Automated Installer with matugen theming
# ============================================================
set -euo pipefail

DOTFILES_DIR="$(cd "$(dirname "$0")" && pwd)"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}"
CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}"
WALL_DIR="${WALLPAPER_DIR:-$HOME/Pictures/Wallpapers}"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
CYAN='\033[0;36m'
NC='\033[0m'

log()  { echo -e "${CYAN}[DEVdots]${NC} $1"; }
ok()   { echo -e "${GREEN}[  ok  ]${NC} $1"; }
warn() { echo -e "${YELLOW}[ warn ]${NC} $1"; }
fail() { echo -e "${RED}[ fail ]${NC} $1"; exit 1; }

detect_distro() {
    # Arch or Arch-based (CachyOS, EndeavourOS, Manjaro, Artix, ...) only.
    if [ -f /etc/arch-release ]; then
        echo "arch"
        return
    fi
    if [ -f /etc/os-release ]; then
        # shellcheck disable=SC1091
        . /etc/os-release
        case " ${ID:-} ${ID_LIKE:-} " in
            *" arch "*|*" archlinux "*) echo "arch"; return ;;
        esac
    fi
    echo "unsupported"
}

install_deps() {
    local distro
    distro=$(detect_distro)
    log "Detected distro: $distro"

    case "$distro" in
        arch)
            log "Installing packages (Arch)..."

            # Stage 1: guaranteed repo packages (core + extra) via pacman
            local repo_pkgs=(
                hyprland waybar swaync rofi kitty cava
                hyprpicker wl-clipboard playerctl pavucontrol
                polkit-kde-agent grim slurp cliphist hyprlock ffmpeg
                btop pulsemixer wf-recorder python
                power-profiles-daemon breeze inotify-tools fish fastfetch
                brightnessctl bluez bluez-utils libnotify networkmanager
                wireplumber pipewire-pulse curl jq imagemagick
                nautilus wofi papirus-icon-theme tesseract
                qt5ct qt6ct matugen
            )
            sudo pacman -S --needed --noconfirm "${repo_pkgs[@]}" || \
                warn "Some repo packages failed - the rest were likely installed"
            ok "Repo packages installed"

            # Stage 2: packages that may be in community or AUR
            # Install individually so a single failure doesn't block the rest
            install_aur_pkg() {
                local pkg=$1
                if command -v paru &>/dev/null; then
                    paru -S --needed --noconfirm "$pkg" 2>&1 || return 1
                elif command -v yay &>/dev/null; then
                    yay -S --needed --noconfirm "$pkg" 2>&1 || return 1
                else
                    return 1
                fi
            }

            for pkg in wlogout bluetui awww impala matugen ripdrag; do
                if command -v "$pkg" &>/dev/null; then
                    continue
                fi
                log "Installing $pkg..."
                if install_aur_pkg "$pkg"; then
                    ok "  $pkg installed"
                elif [ "$pkg" = matugen ] && command -v cargo &>/dev/null; then
                    warn "  $pkg AUR build failed - trying cargo..."
                    cargo install matugen && ok "  matugen installed via cargo" || warn "  matugen install failed"
                elif [ "$pkg" = bluetui ] && command -v cargo &>/dev/null; then
                    warn "  $pkg AUR build failed - trying cargo..."
                    cargo install bluetui && ok "  bluetui installed via cargo" || warn "  bluetui install failed"
                elif [ "$pkg" = impala ] && command -v cargo &>/dev/null; then
                    warn "  $pkg AUR build failed - trying cargo..."
                    cargo install impala && ok "  impala installed via cargo" || warn "  impala install failed"
                elif [ "$pkg" = ripdrag ] && command -v cargo &>/dev/null; then
                    warn "  $pkg AUR build failed - trying cargo..."
                    cargo install ripdrag && ok "  ripdrag installed via cargo" || warn "  ripdrag install failed"
                else
                    warn "  $pkg not installed - install manually if needed"
                fi
            done

            # Try to replace xdg-desktop-portal-hyprland with git version (fixes CPU loop)
            if pacman -Q xdg-desktop-portal-hyprland 2>/dev/null | grep -q "1.4" && \
               ! pacman -Q xdg-desktop-portal-hyprland-git 2>/dev/null; then
                log "Installing xdg-desktop-portal-hyprland-git (fixes CPU loop)..."
                install_aur_pkg xdg-desktop-portal-hyprland-git || \
                    warn "  Could not replace portal - will use autostart workaround instead"
            fi
            ;;
        unsupported)
            fail "DEVdots only supports Arch Linux and Arch-based distributions.
  Detected: $(cat /etc/os-release 2>/dev/null | grep -E '^ID=' | cut -d= -f2 | tr -d '"' || echo unknown)
  For other distributions, install the dependencies manually; see docs/installation.md."
            ;;
    esac
}

install_nerd_font() {
    if fc-list :family 2>/dev/null | grep -qi "JetBrainsMono Nerd Font"; then
        ok "JetBrainsMono Nerd Font already installed"
        return
    fi

    log "Installing JetBrainsMono Nerd Font..."

    if command -v paru &>/dev/null; then
        paru -S --needed --noconfirm ttf-jetbrains-mono-nerd && return
    fi

    if command -v yay &>/dev/null; then
        yay -S --needed --noconfirm ttf-jetbrains-mono-nerd && return
    fi

    warn "No AUR helper found. Install manually: paru -S ttf-jetbrains-mono-nerd"
}

link_config() {
    local src="$1"
    local dest="$2"
    local name="$3"

    [ -e "$src" ] || return

    if [ -e "$dest" ] && [ ! -L "$dest" ]; then
        warn "$name config exists at $dest - backing up to ${dest}.bak"
        mv "$dest" "${dest}.bak"
    fi

    if [ -L "$dest" ] && [ ! -e "$dest" ]; then
        warn "$name symlink at $dest is broken - recreating"
        rm -f "$dest"
        ln -sf "$src" "$dest"
        return
    fi

    if [ -L "$dest" ]; then
        return
    fi

    ln -sf "$src" "$dest"
}

setup_wallpapers() {
    mkdir -p "$WALL_DIR" "$WALL_DIR/live"
    for f in "$DOTFILES_DIR/hypr/wallpapers"/* "$DOTFILES_DIR/Wallpapers"/*; do
        [ -f "$f" ] || continue
        cp -n "$f" "$WALL_DIR/" 2>/dev/null || true
    done

    # Seed default themes with three matching wallpapers each. Replace any
    # set later by dropping your own images into $WALL_DIR/<theme>/; the
    # theme menu picks up directories automatically.
    seed_theme() {
        local theme="$1" src="$2"; shift 2
        mkdir -p "$WALL_DIR/$theme"
        for f in "$@"; do
            [ -f "$DOTFILES_DIR/Wallpapers/$src/$f" ] \
                && cp -n "$DOTFILES_DIR/Wallpapers/$src/$f" "$WALL_DIR/$theme/" 2>/dev/null || true
        done
    }
    seed_theme matugen . leaves25.png leaves11-dark.png leaves-dark.png
    seed_theme monokai monokai monokai-dusk.png monokai-ember.png monokai-pulse.png
    seed_theme monokai-pro monokai-pro \
        monokai-pro-dusk.png monokai-pro-ember.png monokai-pro-pulse.png
    seed_theme monokai-remastered monokai-remastered \
        monokai-remastered-dusk.png monokai-remastered-ember.png monokai-remastered-pulse.png
    seed_theme monokai-dimmed monokai-dimmed \
        monokai-dimmed-dusk.png monokai-dimmed-ember.png monokai-dimmed-pulse.png
    seed_theme catppuccin-mocha catppuccin-mocha \
        catppuccin-mocha-dusk.png catppuccin-mocha-ember.png catppuccin-mocha-pulse.png
    seed_theme matcha matcha matcha-dusk.png matcha-ember.png matcha-pulse.png
    seed_theme dracula dracula dracula-dusk.png dracula-ember.png dracula-pulse.png
    seed_theme nord nord nord-dusk.png nord-ember.png nord-pulse.png
    ok "Wallpapers ready: $WALL_DIR/"
}

setup_bash_aliases() {
    mkdir -p "$CONFIG_DIR/devdots"
    link_config "$DOTFILES_DIR/bash/devdots.bash" "$CONFIG_DIR/devdots/devdots.bash" "bash aliases"

    local bashrc="$HOME/.bashrc"
    touch "$bashrc"
    if ! grep -q 'DEVdots aliases >>>' "$bashrc"; then
        cat >> "$bashrc" <<EOF

# >>> DEVdots aliases >>>
[ -f "$CONFIG_DIR/devdots/devdots.bash" ] && . "$CONFIG_DIR/devdots/devdots.bash"
# <<< DEVdots aliases <<<

# >>> DEVdots PATH >>>
case ":$PATH:" in
    *:"$HOME/.local/bin":*) ;;
    *) export PATH="$HOME/.local/bin:$PATH" ;;
esac
# <<< DEVdots PATH <<<
EOF
        ok "Bash aliases and PATH added to $bashrc"
    else
        ok "Bash aliases already present in $bashrc"
    fi

    # Also ensure ~/.local/bin is in PATH for non-login shells via profile
    local profile="$HOME/.profile"
    touch "$profile"
    if ! grep -q 'DEVdots PATH' "$profile" 2>/dev/null; then
        cat >> "$profile" <<EOF

# >>> DEVdots PATH >>>
case ":$PATH:" in
    *:"$HOME/.local/bin":*) ;;
    *) export PATH="$HOME/.local/bin:$PATH" ;;
esac
# <<< DEVdots PATH <<<
EOF
        ok "DEVdots PATH added to $profile"
    fi
}

setup_cache() {
    mkdir -p "$CACHE_DIR"
}

setup_runcat() {
    local module_dir="$CONFIG_DIR/waybar/modules/runcat-text"
    [ -d "$DOTFILES_DIR/waybar/modules/runcat-text" ] || return

    mkdir -p "$module_dir"
    find "$DOTFILES_DIR/waybar/modules/runcat-text" -maxdepth 1 -type f -exec cp {} "$module_dir/" \;

    local font_dir="${XDG_DATA_HOME:-$HOME/.local/share}/fonts"
    mkdir -p "$font_dir"
    if [ -f "$module_dir/runcat.ttf" ] && ! fc-list :family 2>/dev/null | grep -qi "runcat"; then
        cp "$module_dir/runcat.ttf" "$font_dir/"
        fc-cache -f 2>/dev/null || true
    fi

    if [ ! -f "$module_dir/.venv/bin/python" ] && command -v python &>/dev/null; then
        python -m venv "$module_dir/.venv"
        "$module_dir/.venv/bin/pip" install -q "$module_dir/requirements.txt" 2>/dev/null || \
            "$module_dir/.venv/bin/pip" install -q pyjson5 2>/dev/null || true
    fi
    ok "runcat-text setup complete"
}

cleanup_wallust() {
    log "Cleaning up legacy wallust files and services..."
    systemctl --user stop wallust-cache-daemon.service 2>/dev/null || true
    systemctl --user disable wallust-cache-daemon.service 2>/dev/null || true
    rm -f "${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/wallust-cache-daemon.service"
    rm -rf "$CONFIG_DIR/wallust"
    rm -rf "$CACHE_DIR/wallust"
    rm -rf "$CACHE_DIR/wallust-thumbs"
    rm -rf "$CACHE_DIR/wallust-backup"
    ok "Legacy wallust cleanup complete"
}

install_scripts() {
    local scripts_dir="$CONFIG_DIR/matugen"
    mkdir -p "$scripts_dir/templates"

    for s in reload-theme.sh wallpaper-select.sh theme-selector.sh ocr-select.sh cache-wallpapers.sh matugen-cache-daemon.sh record-fullscreen.sh record-region.sh recording-indicator.sh wifi-fix.sh font-switch.sh shelf-tui.sh; do
        ln -sf "$DOTFILES_DIR/scripts/$s" "$scripts_dir/$s"
    done

    ln -sf "$DOTFILES_DIR/matugen/config.toml" "$scripts_dir/config.toml"

    for t in "$DOTFILES_DIR/matugen/templates"/*; do
        [ -e "$t" ] && ln -sf "$t" "$scripts_dir/templates/"
    done

    mkdir -p "$HOME/.local/bin"
    ln -sf "$DOTFILES_DIR/scripts/hyprlogout" "$HOME/.local/bin/hyprlogout"
    ln -sf "$DOTFILES_DIR/scripts/font-switch.sh" "$HOME/.local/bin/font-switch.sh"
    ln -sf "$DOTFILES_DIR/scripts/fetch-quick-shelf.sh" "$HOME/.local/bin/fetch-quick-shelf"
    ln -sf "$DOTFILES_DIR/scripts/devdots" "$HOME/.local/bin/devdots"
    mkdir -p "$CONFIG_DIR/quick/shelf"
    ln -sf "$DOTFILES_DIR/scripts/fetch-quick-shelf.sh" "$CONFIG_DIR/quick/shelf/fetch-binary.sh"

    ok "Matugen scripts and templates linked"
}

make_executable() {
    for d in "$CONFIG_DIR/waybar/scripts" "$CONFIG_DIR/rofi/scripts" "$CONFIG_DIR/matugen"; do
        for s in "$d"/*.sh "$d"/*.fish; do
            chmod +x "$s" 2>/dev/null || true
        done
    done
    chmod +x "$HOME/.local/bin/hyprlogout" "$HOME/.local/bin/font-switch.sh" "$HOME/.local/bin/fetch-quick-shelf" 2>/dev/null || true
    chmod +x "$DOTFILES_DIR/scripts/fetch-quick-shelf.sh" 2>/dev/null || true
    ok "Scripts made executable"
}

install_waybar_config() {
    mkdir -p "$CONFIG_DIR/waybar/scripts" "$CONFIG_DIR/waybar/colors"
    link_config "$DOTFILES_DIR/waybar/config.jsonc" "$CONFIG_DIR/waybar/config.jsonc" "waybar"
    link_config "$DOTFILES_DIR/waybar/style.css" "$CONFIG_DIR/waybar/style.css" "waybar"
    link_config "$DOTFILES_DIR/waybar/colors/teto.css" "$CONFIG_DIR/waybar/colors/teto.css" "waybar"
    link_config "$DOTFILES_DIR/waybar/scripts/launch.sh" "$CONFIG_DIR/waybar/scripts/launch.sh" "waybar"
    link_config "$DOTFILES_DIR/waybar/scripts/media.sh" "$CONFIG_DIR/waybar/scripts/media.sh" "waybar"
    link_config "$DOTFILES_DIR/waybar/scripts/weather.sh" "$CONFIG_DIR/waybar/scripts/weather.sh" "waybar"
    for s in brightness.sh brightness-adjust.sh notification.sh power-profile.sh power-profile-switch.sh system-power.sh workspaces.sh workspace-click.sh workspace-next.sh workspace-prev.sh tui-wifi.sh tui-bluetooth.sh tui-audio.sh tui-cpu.sh shelf-status.sh; do
        link_config "$DOTFILES_DIR/waybar/scripts/$s" "$CONFIG_DIR/waybar/scripts/$s" "waybar"
    done
    for s in "$DOTFILES_DIR/scripts"/record*.sh; do
        link_config "$s" "$CONFIG_DIR/waybar/scripts/$(basename "$s")" "waybar"
    done
    link_config "$DOTFILES_DIR/scripts/workspace-monitor.sh" "$CONFIG_DIR/waybar/scripts/workspace-monitor.sh" "waybar"
}

install_hypr_config() {
    mkdir -p "$CONFIG_DIR/hypr"
    for f in "$DOTFILES_DIR/hypr"/*.lua; do
        link_config "$f" "$CONFIG_DIR/hypr/$(basename "$f")" "hyprland"
    done
}

install_swaync_config() {
    mkdir -p "$CONFIG_DIR/swaync"
    link_config "$DOTFILES_DIR/swaync/config.json" "$CONFIG_DIR/swaync/config.json" "swaync"
    link_config "$DOTFILES_DIR/swaync/style.css" "$CONFIG_DIR/swaync/style.css" "swaync"
    link_config "$DOTFILES_DIR/swaync/media-swaync.sh" "$CONFIG_DIR/swaync/media-swaync.sh" "swaync"
    link_config "$DOTFILES_DIR/swaync/bt-status.sh" "$CONFIG_DIR/swaync/bt-status.sh" "swaync"
}

install_gtk_config() {
    mkdir -p "$CONFIG_DIR/gtk-3.0" "$CONFIG_DIR/gtk-4.0"
    link_config "$DOTFILES_DIR/gtk/gtk-3.0/settings.ini" "$CONFIG_DIR/gtk-3.0/settings.ini" "gtk3"
    link_config "$DOTFILES_DIR/gtk/gtk-4.0/settings.ini" "$CONFIG_DIR/gtk-4.0/settings.ini" "gtk4"
}

install_qt_config() {
    mkdir -p "$CONFIG_DIR/qt5ct"
    link_config "$DOTFILES_DIR/qt5ct/qt5ct.conf" "$CONFIG_DIR/qt5ct/qt5ct.conf" "qt5ct"
    # qt6ct config is auto-generated by matugen from template
    ok "Dark theme enabled for GTK + Qt apps"
}

install_wlogout_config() {
    mkdir -p "$CONFIG_DIR/wlogout/assets" "$CONFIG_DIR/wlogout/icons" "$CONFIG_DIR/wlogout/actions"
    link_config "$DOTFILES_DIR/wlogout/style.css" "$CONFIG_DIR/wlogout/style.css" "wlogout"
    link_config "$DOTFILES_DIR/wlogout/layout" "$CONFIG_DIR/wlogout/layout" "wlogout"
    for d in assets icons actions; do
        for f in "$DOTFILES_DIR/wlogout/$d"/*; do
            link_config "$f" "$CONFIG_DIR/wlogout/$d/$(basename "$f")" "wlogout"
        done
    done
}

install_rofi_config() {
    mkdir -p "$CONFIG_DIR/rofi/themes" "$CONFIG_DIR/rofi/colors" "$CONFIG_DIR/rofi/launchers" "$CONFIG_DIR/rofi/scripts" "$CONFIG_DIR/rofi/icons"
    link_config "$DOTFILES_DIR/rofi/config.rasi" "$CONFIG_DIR/rofi/config.rasi" "rofi"
    for d in colors themes; do
        for f in "$DOTFILES_DIR/rofi/$d"/*.rasi; do
            link_config "$f" "$CONFIG_DIR/rofi/$d/$(basename "$f")" "rofi"
        done
    done
    for f in "$DOTFILES_DIR/rofi/launchers"/*; do
        [ -f "$f" ] && link_config "$f" "$CONFIG_DIR/rofi/launchers/$(basename "$f")" "rofi"
    done
    link_config "$DOTFILES_DIR/rofi/scripts/script_wallpaper.sh" "$CONFIG_DIR/rofi/scripts/script_wallpaper.sh" "rofi"
    link_config "$DOTFILES_DIR/rofi/scripts/system-power.sh" "$CONFIG_DIR/rofi/scripts/system-power.sh" "rofi"
    link_config "$DOTFILES_DIR/rofi/scripts/clipboard.sh" "$CONFIG_DIR/rofi/scripts/clipboard.sh" "rofi"
    link_config "$DOTFILES_DIR/rofi/scripts/spotlight.sh" "$CONFIG_DIR/rofi/scripts/spotlight.sh" "rofi"
    # Icons
    link_config "$DOTFILES_DIR/icons/lock-outline-sharp.svg" "$CONFIG_DIR/rofi/icons/lock.svg" "rofi"
    link_config "$DOTFILES_DIR/icons/logout-sharp.svg" "$CONFIG_DIR/rofi/icons/logout.svg" "rofi"
    link_config "$DOTFILES_DIR/icons/sleep.svg" "$CONFIG_DIR/rofi/icons/sleep.svg" "rofi"
    link_config "$DOTFILES_DIR/icons/reboot.svg" "$CONFIG_DIR/rofi/icons/reboot.svg" "rofi"
    link_config "$DOTFILES_DIR/icons/shutdown.svg" "$CONFIG_DIR/rofi/icons/shutdown.svg" "rofi"
    link_config "$DOTFILES_DIR/icons/cancel-outline.svg" "$CONFIG_DIR/rofi/icons/cancel.svg" "rofi"
    link_config "$DOTFILES_DIR/icons/static.svg" "$CONFIG_DIR/rofi/icons/static.svg" "rofi"
    link_config "$DOTFILES_DIR/icons/live.svg" "$CONFIG_DIR/rofi/icons/live.svg" "rofi"
}

install_cava_config() {
    mkdir -p "$CONFIG_DIR/cava/themes" "$CONFIG_DIR/cava/shaders"
    link_config "$DOTFILES_DIR/cava/config" "$CONFIG_DIR/cava/config" "cava"
    for f in "$DOTFILES_DIR/cava/shaders"/*; do
        link_config "$f" "$CONFIG_DIR/cava/shaders/$(basename "$f")" "cava"
    done
}

link_dotfiles() {
    log "Linking dotfiles..."
    install_waybar_config
    install_hypr_config
    install_swaync_config
    install_gtk_config
    install_qt_config
    install_wlogout_config
    install_rofi_config
    install_cava_config
    mkdir -p "$CONFIG_DIR/kitty"
    link_config "$DOTFILES_DIR/kitty/kitty.conf" "$CONFIG_DIR/kitty/kitty.conf" "kitty"
    mkdir -p "$CONFIG_DIR/environment.d"
    link_config "$DOTFILES_DIR/environment.d/qt.conf" "$CONFIG_DIR/environment.d/qt.conf" "qt"
    link_config "$DOTFILES_DIR/environment.d/devdots.conf" "$CONFIG_DIR/environment.d/devdots.conf" "devdots"
    mkdir -p "$CONFIG_DIR/fish"
    link_config "$DOTFILES_DIR/fish/config.fish" "$CONFIG_DIR/fish/config.fish" "fish"
    mkdir -p "$CONFIG_DIR/devdots/fish"
    link_config "$DOTFILES_DIR/fish/devdots-banner.txt" "$CONFIG_DIR/devdots/fish/devdots-banner.txt" "devdots fish banner"

    # Ensure ~/.local/bin is in fish PATH
    if [ -f "$CONFIG_DIR/fish/config.fish" ]; then
        if ! grep -q 'fish_add_path.*local/bin' "$CONFIG_DIR/fish/config.fish" 2>/dev/null; then
            echo 'fish_add_path ~/.local/bin' >> "$CONFIG_DIR/fish/config.fish"
            ok "Added ~/.local/bin to fish PATH"
        fi
    fi
    mkdir -p "$CONFIG_DIR/fastfetch"
    link_config "$DOTFILES_DIR/fastfetch/config.jsonc" "$CONFIG_DIR/fastfetch/config.jsonc" "fastfetch"
    link_config "$DOTFILES_DIR/devdots.txt" "$CONFIG_DIR/fastfetch/devdots.txt" "devdots fastfetch banner"
}

fix_paths() {
    log "Fixing hardcoded paths..."
    local files=(
        "$DOTFILES_DIR/rofi/config.rasi"
        "$DOTFILES_DIR/rofi/scripts/script_wallpaper.sh"
        "$DOTFILES_DIR/rofi/launchers/type-6/style-4.rasi"
        "$DOTFILES_DIR/rofi/themes/wallpaper-grid.rasi"
    )
    for file in "${files[@]}"; do
        [ -f "$file" ] && sed -i "s|/home/lucario|$HOME|g; s|/home/bitz|$HOME|g" "$file" 2>/dev/null || true
    done
    ok "Paths fixed"
}

add_keybind() {
    local keybind_file="$CONFIG_DIR/hypr/keybinds.lua"
    [ -f "$keybind_file" ] || return
    grep -q "wallpaper-select" "$keybind_file" 2>/dev/null && return
    echo "" >> "$keybind_file"
    echo "-- Wallpaper selector" >> "$keybind_file"
    echo 'hl.bind("SUPER + SHIFT + W", hl.dsp.exec_cmd("~/.config/matugen/wallpaper-select.sh"))' >> "$keybind_file"
    ok "Keybind added: SUPER+SHIFT+W = wallpaper picker"
}

generate_initial_theme() {
    command -v matugen &>/dev/null || { warn "matugen not installed - skipping theme generation"; return; }

    local initial_wall=""
    local img
    for img in $(find "$WALL_DIR" -maxdepth 1 -type f \( -iname "*.jpg" -o -iname "*.jpeg" -o -iname "*.png" -o -iname "*.webp" \) | sort); do
        if timeout 20 matugen image "$img" --config "$CONFIG_DIR/matugen/config.toml" -q 2>/dev/null; then
            initial_wall="$img"
            break
        fi
    done

    [ -n "$initial_wall" ] || { warn "No suitable wallpaper found - skipping theme generation"; return; }

    log "Generating theme from: $(basename "$initial_wall")"
    echo "$initial_wall" > "$CACHE_DIR/current_wallpaper.txt" 2>/dev/null || true
    ln -sf "$initial_wall" "$CACHE_DIR/current_wallpaper.png" 2>/dev/null || true

    if command -v awww &>/dev/null; then
        pgrep -x awww-daemon > /dev/null 2>&1 || { awww-daemon & sleep 0.5; }
        awww img "$initial_wall" --transition-type grow --transition-duration 1 2>/dev/null || true
    fi

    # Verify key outputs exist
    local key_outputs=("$CONFIG_DIR/waybar/style.css" "$CONFIG_DIR/hypr/colors.lua" "$CONFIG_DIR/swaync/style.css")
    local all_exist=true
    for f in "${key_outputs[@]}"; do
        if [ ! -f "$f" ]; then
            warn "  Missing: $f"
            all_exist=false
        fi
    done

    if [ "$all_exist" = true ]; then
        ok "Theme generated from $(basename "$initial_wall")"
    else
        warn "Theme generation had issues - some output files missing"
        warn "Run manually: matugen image \"$initial_wall\" --config \"$CONFIG_DIR/matugen/config.toml\""
    fi
}

install_systemd_services() {
    log "Installing systemd services..."
    mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
    cp "$DOTFILES_DIR/systemd/user/matugen-cache-daemon.service" \
       "${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/matugen-cache-daemon.service"
    systemctl --user daemon-reload 2>/dev/null || true
    systemctl --user enable --now matugen-cache-daemon.service 2>/dev/null || true
    ok "matugen-cache-daemon service started"

    if command -v bluetoothctl &>/dev/null; then
        sudo rfkill unblock bluetooth 2>/dev/null || true
        sudo systemctl daemon-reload 2>/dev/null || true
        if systemctl list-unit-files bluetooth.service &>/dev/null; then
            sudo systemctl enable --now bluetooth.service || warn "Could not enable bluetooth.service"
            ok "Bluetooth service enabled"
        else
            warn "bluetooth.service unit not found - try reinstalling bluez"
        fi
    fi

    # Enable NetworkManager so WiFi reliably auto-connects on boot
    if systemctl list-unit-files NetworkManager.service &>/dev/null; then
        sudo systemctl enable --now NetworkManager.service 2>/dev/null || \
            warn "Could not enable NetworkManager.service - WiFi may not auto-connect"
    fi
}

CONFIG_TUI_GITHUB_REPO="${CONFIG_TUI_GITHUB_REPO:-DEVdots}"

# Detect the git branch and map it to the appropriate release tag.
# dev      -> config-tui-dev   (latest dev build)
# pre-prod -> config-tui-dev   (staging, same dev channel until separate tag)
# matugenExtended -> config-tui-dev (prod channel, same latest for now)
detect_config_tui_tag() {
	local branch
	branch="$(git -C "$DOTFILES_DIR" rev-parse --abbrev-ref HEAD 2>/dev/null || echo dev)"
	case "$branch" in
		dev)           echo "config-tui-dev" ;;
		pre-prod)      echo "config-tui-dev" ;;
		matugenExtended) echo "config-tui-dev" ;;
		*)             echo "config-tui-dev" ;;
	esac
}


# Detect the QuickShelf release tag for the current branch.
# dev      -> config-tui-dev
# pre-prod -> config-tui-pre-prod
# prod     -> config-tui-prod
# matugenExtended / anything else -> config-tui-dev
detect_quick_shelf_tag() {
    local branch
    branch="$(git -C "$DOTFILES_DIR" rev-parse --abbrev-ref HEAD 2>/dev/null || echo dev)"
    case "$branch" in
        dev)        echo "config-tui-dev" ;;
        pre-prod)   echo "config-tui-pre-prod" ;;
        prod)       echo "config-tui-prod" ;;
        matugenExtended) echo "config-tui-dev" ;;
        *)          echo "config-tui-dev" ;;
    esac
}

# Download the quick-shelf binary from xehhq/quickShelf releases:
#   1. Plain HTTPS/curl (public repo, no auth needed)
#   2. gh CLI fallback if repo is private and gh is authenticated
install_quick_shelf() {
	local tag repo asset
	tag="$(detect_quick_shelf_tag)"

	if command -v quick-shelf &>/dev/null; then
		ok "quick-shelf already installed"
		return 0
	fi

	mkdir -p "$HOME/.local/bin"

	# QuickShelf binary lives in the xehhq/quickShelf repo.
	local repo="xehhq/quickShelf"

	# Candidate (tag, asset) pairs to try. The QuickShelf CI publishes the
	# rolling "quick-shelf-latest" release with asset "quick-shelf-x86_64";
	# versioned channels publish "quick-shelf-x86_64-unknown-linux-gnu".
	local candidates=(
		"$tag|quick-shelf-x86_64-unknown-linux-gnu"
		"quick-shelf-latest|quick-shelf-x86_64-unknown-linux-gnu"
		"quick-shelf-latest|quick-shelf-x86_64"
	)

	local downloaded=0
	for pair in "${candidates[@]}"; do
		local t="${pair%%|*}"
		local a="${pair##*|}"
		log "Downloading quick-shelf from GitHub release $repo/${t} (asset $a)..."
		if try_https_download "$repo" "$t" "$a" "$HOME/.local/bin/quick-shelf"; then
			downloaded=1
			break
		elif command -v gh &>/dev/null && gh release download "${t}" \
				-R "$repo" \
				-p "${a}" \
				-O "$HOME/.local/bin/quick-shelf" 2>/dev/null \
			&& [ -s "$HOME/.local/bin/quick-shelf" ]; then
			downloaded=1
			break
		fi
	done

	if [ "$downloaded" -eq 1 ] && [ -f "$HOME/.local/bin/quick-shelf" ] && [ -s "$HOME/.local/bin/quick-shelf" ]; then
		chmod +x "$HOME/.local/bin/quick-shelf"
		ok "quick-shelf installed to ~/.local/bin/quick-shelf ($repo)"
		return 0
	fi

	warn "Could not download quick-shelf binary from $repo."
	warn "  Tried tags/assets: ${candidates[*]}."
	warn "  Ensure GitHub Actions has published a release for one of these tags."
	warn "  Or build from source: cargo build --release --manifest-path quickShell/Cargo.toml"
	return 0
}
try_https_download() {
	local repo="$1" tag="$2" asset="$3" output="$4"
	local url
	for url in 		"https://github.com/$repo/releases/download/$tag/$asset" 		"https://github.com/$repo/releases/latest/download/$asset"; do
		if command -v curl &>/dev/null; then
			if curl -fL --retry 5 --retry-all-errors --retry-connrefused --connect-timeout 10 --max-time 30 --user-agent "Mozilla/5.0 (X11; Linux x86_64) DEVdots-install/1.0" -o "$output" "$url" 2>/dev/null && [ -s "$output" ]; then
				return 0
			fi
		elif command -v wget &>/dev/null; then
			if wget -q --tries=5 --retry-on-http-error=429,500,502,503,504 --connect-timeout=10 --timeout=30 --user-agent="Mozilla/5.0 (X11; Linux x86_64) DEVdots-install/1.0" -O "$output" "$url" 2>/dev/null && [ -s "$output" ]; then
				return 0
			fi
		fi
	done
	return 1
}

# install_config_screen() builds and installs the QuickShelf-based
# Configuration Screen app as ~/.local/bin/devdots-config-screen.
# It builds from source when cargo is available; otherwise it downloads
# the prebuilt release asset from xehhq/quickShelf.
install_config_screen() {
	local bin="$HOME/.local/bin/devdots-config-screen"
	local repo asset
	asset="devdots-config-screen-x86_64-unknown-linux-gnu"
	repo="xehhq/DEVdots"

	mkdir -p "$HOME/.local/bin"

	# Try building from source first if cargo + quickshelf source are present.
	if command -v cargo &>/dev/null && [ -d "$DOTFILES_DIR/apps/config-screen" ]; then
		log "Building devdots-config-screen from source..."
		if cargo build --release --manifest-path "$DOTFILES_DIR/apps/config-screen/Cargo.toml" 2>/dev/null; then
			cp "$DOTFILES_DIR/apps/config-screen/target/release/config-screen" "$bin" 2>/dev/null || true
			if [ -x "$bin" ] && [ -s "$bin" ]; then
				chmod +x "$bin"
				ok "devdots-config-screen built from source at $bin"
				return 0
			fi
		fi
		warn "Source build failed, falling back to prebuilt binary."
	fi

	# Candidate (tag, asset) pairs. The pre-prod/dev channels publish to
	# config-tui-pre-prod and config-tui-dev; try both for resilience.
	local tag="$(detect_quick_shelf_tag)"
	local candidates=(
		"$tag|$asset"
		"config-tui-dev|$asset"
		"config-tui-pre-prod|$asset"
	)

	local downloaded=0
	for pair in "${candidates[@]}"; do
		local t="${pair%%|*}"
		local a="${pair##*|}"
		log "Downloading devdots-config-screen from GitHub release $repo/${t} (asset $a)..."
		if try_https_download "$repo" "$t" "$a" "$bin"; then
			downloaded=1
			break
		elif command -v gh &>/dev/null && gh release download "${t}" \
				-R "$repo" \
				-p "${a}" \
				-O "$bin" 2>/dev/null \
			&& [ -s "$bin" ]; then
			downloaded=1
			break
		fi
		sleep 1
	done

	if [ "$downloaded" -eq 1 ] && [ -f "$bin" ] && [ -s "$bin" ]; then
		chmod +x "$bin"
		ok "devdots-config-screen installed to $bin ($repo)"
		return 0
	fi

	warn "Could not download devdots-config-screen from $repo."
	warn "  Tried tags/assets: ${candidates[*]}."
	warn "  devdots config will not work without this binary."
	return 0
}

# install_image_shelf() downloads the Image Shelf binary from xehhq/DEVdots releases.
install_image_shelf() {
	local bin="$HOME/.local/bin/devdots-image-shelf"
	local repo asset
	asset="devdots-image-shelf-x86_64-unknown-linux-gnu"
	repo="xehhq/DEVdots"

	mkdir -p "$HOME/.local/bin"

	local tag="$(detect_quick_shelf_tag)"
	local candidates=(
		"$tag|$asset"
		"config-tui-dev|$asset"
		"config-tui-pre-prod|$asset"
	)

	local downloaded=0
	for pair in "${candidates[@]}"; do
		local t="${pair%%|*}"
		local a="${pair##*|}"
		log "Downloading devdots-image-shelf from GitHub release $repo/${t} (asset $a)..."
		if try_https_download "$repo" "$t" "$a" "$bin"; then
			downloaded=1
			break
		elif command -v gh &>/dev/null && gh release download "${t}" \
				-R "$repo" \
				-p "${a}" \
				-O "$bin" 2>/dev/null \
			&& [ -s "$bin" ]; then
			downloaded=1
			break
		fi
		sleep 1
	done

	if [ "$downloaded" -eq 1 ] && [ -f "$bin" ] && [ -s "$bin" ]; then
		chmod +x "$bin"
		ok "devdots-image-shelf installed to $bin ($repo)"
		return 0
	fi

	warn "Could not download devdots-image-shelf from $repo."
	warn "  Tried tags/assets: ${candidates[*]}."
	warn "  Image shelf will not work without this binary."
	return 0
}
install_config_tui() {
	install_quick_shelf "$@"
}


# qs is a customizable container that runs quick-shelf as shelf or config TUI.
# Default mode is "shelf" (toggle popup). Override with QS_MODE env var:
#   export QS_MODE=config   # make 'qs' open the config TUI by default
#   export QS_MODE=shelf    # make 'qs' toggle the shelf by default
install_qs_container() {
	local qs_bin="$HOME/.local/bin/qs"
	local mode="${QS_MODE:-shelf}"
	mkdir -p "$HOME/.local/bin"
cat > "$qs_bin" <<'QSEOF'
#!/bin/bash
# qs - Quick Shelf container for DEVdots
#
# Runs the QuickShelf-based applications distributed via DEVdots releases:
#   devdots-config-screen  (Configuration Screen)
#   devdots-image-shelf    (Image Shelf)
#
# Usage:
#   qs              - Run in default mode (set by QS_MODE, default: shelf)
#   qs config       - Open the QuickShelf Configuration Screen TUI
#   qs shelf        - Open the QuickShelf Image Shelf TUI
#   qs menu         - Show the installed QS app menu
#   qs help         - Show this help
#
# Customize behavior by setting QS_MODE in your shell profile:
#   export QS_MODE=config   # 'qs' opens config TUI by default
#   export QS_MODE=shelf    # make 'qs' open image shelf by default

MODE="${QS_MODE:-shelf}"

case "${1:-$MODE}" in
	config|--config)
		if [ -x "$HOME/.local/bin/devdots-config-screen" ]; then
			exec "$HOME/.local/bin/devdots-config-screen"
		else
			echo "error: devdots-config-screen not installed. Run: dev setup" >&2
			exit 1
		fi
		;;
	shelf|--shelf|toggle|--toggle|"")
		if [ -x "$HOME/.local/bin/devdots-image-shelf" ]; then
			exec "$HOME/.local/bin/devdots-image-shelf"
		else
			echo "error: devdots-image-shelf not installed. Run: dev setup" >&2
			exit 1
		fi
		;;
	tui|--tui)
		if [ -x "$HOME/.local/bin/devdots-image-shelf" ]; then
			exec "$HOME/.local/bin/devdots-image-shelf"
		else
			echo "error: devdots-image-shelf not installed. Run: dev setup" >&2
			exit 1
		fi
		;;
	menu|--menu)
		exec "$HOME/.local/bin/devdots" menu
		;;
	help|--help|-h)
		echo "Usage: qs [shelf|config|menu|tui|help]"
		echo "  shelf   - Open Image Shelf (QuickShelf TUI) (default)"
		echo "  config  - Open Configuration Screen (QuickShelf TUI)"
		echo "  menu    - Show installed QS app menu"
		echo "  tui     - Same as shelf"
		echo ""
		echo "Set QS_MODE environment variable to change default:"
		echo "  export QS_MODE=config   # make 'qs' open config TUI by default"
		echo "  export QS_MODE=shelf    # make 'qs' open image shelf by default"
		exit 0
		;;
	*)
		if [ -x "$HOME/.local/bin/devdots-image-shelf" ]; then
			exec "$HOME/.local/bin/devdots-image-shelf"
		else
			echo "error: devdots-image-shelf not installed. Run: dev setup" >&2
			exit 1
		fi
		;;
esac
QSEOF
	chmod +x "$qs_bin"
	ok "qs container installed to ~/.local/bin/qs (default mode: ${mode})"
}

verify_critical_tools() {
    log "Verifying critical tools..."
    local missing=()
    local tools=(
        "brightnessctl:brightnessctl:for display backlight control"
        "matugen:matugen:for theme generation from wallpapers"
        "swaync:swaync:notification daemon"
        "notify-send:libnotify:for desktop notifications"
        "bluetoothctl:bluez-utils:Bluetooth control"
        "playerctl:playerctl:media player control"
        "rofi:rofi:application launcher and menus"
        "waybar:waybar:status bar"
        "kitty:kitty:terminal emulator"
    )

    for entry in "${tools[@]}"; do
        local bin="${entry%%:*}"
        local pkg="${entry#*:}"; pkg="${pkg%%:*}"
        local desc="${entry##*:}"
        if ! command -v "$bin" &>/dev/null; then
            missing+=("$pkg ($desc)")
        fi
    done

    if command -v bluetui &>/dev/null; then
        ok "  bluetui found - Bluetooth TUI available"
    else
        warn "  bluetui not found - tui-bluetooth.sh will fall back to bluetoothctl"
        warn "    Install: paru -S bluetui (Arch) or cargo install bluetui"
    fi

    if command -v impala &>/dev/null; then
        ok "  impala found - WiFi TUI available"
    else
        warn "  impala not found - tui-wifi.sh will fall back to nmtui"
        warn "    Install: paru -S impala (Arch) or cargo install impala"
    fi

    if [ ${#missing[@]} -gt 0 ]; then
        warn "Missing critical tools:"
        for m in "${missing[@]}"; do
            warn "  - $m"
        done
        warn "Install missing packages manually for full functionality."
    else
        ok "All critical tools present"
    fi
}

verify_swaync_running() {
    log "Verifying notification daemon..."

    if pgrep -x swaync > /dev/null 2>&1; then
        ok "swaync is running"
    else
        warn "swaync is not running. Attempting to start..."
        swaync &>/dev/null &
        sleep 1
        if pgrep -x swaync > /dev/null 2>&1; then
            ok "swaync started successfully"
        else
            warn "Could not start swaync. Notifications will not work."
            warn "After logging into Hyprland, run: swaync &"
            warn "Or add 'swaync' to your Hyprland autostart."
        fi
    fi

    local dbus_running=false
    if command -v busctl &>/dev/null; then
        if busctl list 2>/dev/null | grep -q "org.freedesktop.Notifications"; then
            dbus_running=true
        fi
    elif command -v dbus-send &>/dev/null; then
        if dbus-send --session --dest=org.freedesktop.DBus --type=method_call --print-reply \
            /org/freedesktop/DBus org.freedesktop.DBus.ListNames 2>/dev/null | \
            grep -q "org.freedesktop.Notifications"; then
            dbus_running=true
        fi
    fi

    if [ "$dbus_running" = true ]; then
        ok "Notification D-Bus service is registered"
    else
        warn "No notification daemon registered on D-Bus"
        warn "After swaync starts, run: notify-send test"
    fi
}

verify_theme_outputs() {
    log "Verifying theme output files..."
    local outputs=(
        "waybar/style.css"
        "waybar/config.jsonc"
        "swaync/style.css"
        "hypr/colors.lua"
    )
    local all_ok=true
    for f in "${outputs[@]}"; do
        if [ -f "$CONFIG_DIR/$f" ]; then
            ok "  $f exists"
        else
            warn "  $f missing - theme may not be applied"
            all_ok=false
        fi
    done

    if [ "$all_ok" = false ]; then
        warn "Some theme files are missing. Run: matugen image ~/Pictures/Wallpapers/<image> --config $CONFIG_DIR/matugen/config.toml"
    fi
}

# ═══════════════════════════════════════════════════════════════
# MAIN
# ═══════════════════════════════════════════════════════════════

echo ""
echo -e "${CYAN}╔════════════════════════════════════╗${NC}"
echo -e "${CYAN}║       DEVdots Auto Installer       ║${NC}"
echo -e "${CYAN}╚════════════════════════════════════╝${NC}"
echo ""

SKIP_DEPS=false

while [[ $# -gt 0 ]]; do
    case "$1" in
        --skip-deps)
            SKIP_DEPS=true
            ;;
        --with-deps)
            # Accepted for compatibility; installing deps is the default.
            ;;
        --help|-h)
            echo "Usage: $0 [OPTIONS]"
            echo ""
            echo "  --skip-deps    Skip installation of dependencies"
            echo "  --with-deps    Accepted for compatibility (default)"
            echo "  --help, -h     Show this help"
            exit 0
            ;;
        *)
            warn "Unknown option: $1"
            ;;
    esac
    shift
done

if $SKIP_DEPS; then
    log "Skipping dependency installation (--skip-deps set)"
else
    install_deps
fi

cleanup_wallust
setup_wallpapers
setup_cache
mkdir -p "$HOME/Pictures/Screenshots/Fullscreen" "$HOME/Pictures/Screenshots/Freeform" 2>/dev/null || true
install_nerd_font
install_scripts
setup_bash_aliases
link_dotfiles
make_executable
setup_runcat
fix_paths
add_keybind
generate_initial_theme
install_systemd_services

# Add user to video group for backlight access
if command -v brightnessctl &>/dev/null; then
    if ! groups "$USER" | grep -q video; then
        sudo usermod -aG video "$USER" 2>/dev/null || true
        warn "Added $USER to 'video' group - log out and back in for brightnessctl to work"
    fi
fi

# Set fish as default shell
if command -v fish &>/dev/null; then
    if [ "$(command -v fish)" != "$(getent passwd "$USER" | cut -d: -f7)" ]; then
        log "Setting fish as default shell..."
        chsh -s "$(command -v fish)" "$USER" 2>/dev/null || true
        warn "Changed default shell to fish - log out and back in for it to take effect"
    fi
fi


install_config_screen
install_image_shelf
install_qs_container

# Generate initial devdots.conf so Hyprland doesn't fail on first run
generate_devdots_conf() {
    local conf="$HOME/.config/hypr/devdots.conf"
    if [ -f "$conf" ]; then
        return
    fi
    mkdir -p "$(dirname "$conf")"
    cat > "$conf" <<'EOF'
# Generated by DEVdots config TUI - edit via 'devdots config'
hl.env("DEVDOTS_wallpaper_fill_mode", "fill")
hl.env("DEVDOTS_wallpaper_transition_type", "grow")
hl.env("DEVDOTS_wallpaper_transition_duration", "1")
hl.env("DEVDOTS_animations_enabled", "1")
hl.env("DEVDOTS_animations_speed", "normal")
hl.env("DEVDOTS_animations_window_animations", "1")
hl.env("DEVDOTS_animations_border_animation", "1")
hl.env("DEVDOTS_animations_workspace_animation", "1")
hl.env("DEVDOTS_ui_font_size", "10")
hl.env("DEVDOTS_ui_opacity", "0.90")
hl.env("DEVDOTS_cache_daemon_enabled", "1")
EOF
    echo -e "${GREEN}🔧 Generated initial Hyprland config at $conf${NC}"
}

generate_devdots_conf

# Force dark theme for GTK4 apps (Nautilus, etc.)
if command -v gsettings &>/dev/null; then
    gsettings set org.gnome.desktop.interface color-scheme prefer-dark 2>/dev/null || true
fi

# Prepare Chromium policy directories for BrowserThemeColor enterprise policy
log "Setting up Chromium browser theme policy directories..."
for policy_dir in /etc/brave/policies/managed \
                 /etc/opt/chrome/policies/managed \
                 /etc/chromium/policies/managed \
                 /etc/opt/edge/policies/managed \
                 /etc/vivaldi/policies/managed \
                 /etc/thorium/policies/managed; do
    sudo mkdir -p "$policy_dir" 2>/dev/null || true
    sudo chmod 777 "$policy_dir" 2>/dev/null || true
done
rm -f "$HOME/.local/share/applications/brave-browser.desktop" \
      "$HOME/.local/share/applications/chromium.desktop" \
      "$HOME/.local/share/applications/google-chrome.desktop" 2>/dev/null || true

# Restart xdg-desktop-portal-hyprland to prevent CPU loop (known 1.4.x issue)
if systemctl --user is-active xdg-desktop-portal-hyprland &>/dev/null; then
    systemctl --user restart xdg-desktop-portal-hyprland 2>/dev/null || true
    ok "xdg-desktop-portal-hyprland restarted (fixes CPU loop)"
fi

verify_critical_tools
verify_swaync_running
verify_theme_outputs

# Restart waybar and swaync to pick up new configs
if pgrep -x waybar > /dev/null 2>&1; then
    log "Restarting waybar..."
    pkill -x waybar 2>/dev/null || true
    sleep 0.5
    nohup waybar &>/dev/null &
    disown 2>/dev/null || true
fi
if pgrep -x swaync > /dev/null 2>&1; then
    log "Reloading swaync config..."
    swaync-client -R 2>/dev/null || true
    swaync-client --reload-css 2>/dev/null || true
fi

# Start workspace monitor if Hyprland is running
if pgrep -x Hyprland > /dev/null 2>&1; then
    if ! pgrep -f workspace-monitor > /dev/null 2>&1; then
        "$CONFIG_DIR/waybar/scripts/workspace-monitor.sh" &
    fi
fi

echo ""
echo -e "${GREEN}╔════════════════════════════════════╗${NC}"
echo -e "${GREEN}║       Installation complete!       ║${NC}"
echo -e "${GREEN}╚════════════════════════════════════╝${NC}"
echo ""
echo -e "  ${YELLOW}Usage:${NC}"
echo "    SUPER+SHIFT+W    - Open wallpaper picker"
echo "    SUPER+SHIFT+T    - Open theme selector"
echo ""
echo -e "  ${YELLOW}Or run manually:${NC}"
echo "    ~/.config/matugen/wallpaper-select.sh"
echo "    ~/.config/matugen/theme-selector.sh"
echo ""
echo -e "  ${YELLOW}CLI:${NC}"
echo "    devdots update    Pull and re-apply DEVdots"
echo "    devdots doctor    Check the installation"
echo ""
echo -e "  ${YELLOW}Notes:${NC}"
echo "    • Add wallpapers to $WALL_DIR/"
echo "    • Theme wallpapers live in $WALL_DIR/<theme>/ (default theme: matugen)"
echo "    • Add live wallpapers (.mp4/.webm/.gif) to $WALL_DIR/live/"
echo "    • To manually generate theme: matugen image <wallpaper>"
echo "    • Install mpvpaper for live wallpaper support"
echo ""
