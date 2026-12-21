# DEVdots aliases and pacman helper (Arch Linux only).
# Sourced from ~/.bashrc via the managed block added by install.sh.

# devdots CLI: setup, update, doctor, version, wallpaper
alias devdots-setup='devdots setup'
alias devdots-update='devdots update'
alias devdots-doctor='devdots doctor'
alias devdots-wallpaper='devdots wallpaper'
alias devdots-version='devdots version'

# DEVdots system management and pacman helper, mirrors the fish `dev` function.
dev() {
    if [ $# -eq 0 ]; then
        echo "DEVdots System Helper (Arch Linux only)"
        echo "Usage: dev <command> [arguments...]"
        echo ""
        echo "Package Management (Pacman):"
        echo "  u, update        Update system (sudo pacman -Syu)"
        echo "  s, search        Search packages (pacman -Ss)"
        echo "  i, install       Install package (sudo pacman -S)"
        echo "  r, remove        Remove package + deps (sudo pacman -Rns)"
        echo "  q, query         Package information (pacman -Qi)"
        echo "  l, list          List package files (pacman -Ql)"
        echo "  c, clean         Clean package cache (sudo pacman -Sc)"
        echo "  orphans          Remove orphaned packages"
        echo ""
        echo "AUR Helper (paru / yay):"
        echo "  aur              Launch AUR helper"
        echo "  au               Update system & AUR packages"
        echo "  as               Search AUR & repo packages"
        echo "  ai               Install AUR package"
        echo ""
        echo "System Utilities:"
        echo "  sys, info        System summary (fastfetch)"
        echo "  top              Resource monitor (btop)"
        echo "  log              System logs (journalctl -xe)"
        echo "  services         Active systemd services"
        echo "  reboot           Reboot system"
        echo "  poweroff         Power off system"
        echo ""
        echo "Theme & Matugen Cache:"
        echo "  cache clear      Clear all matugen/theme caches & thumbs"
        echo "  palette regen      Regenerate colors from current wallpaper"
        echo "  palette reload     Reload UI components (waybar, hypr, etc.)"
        echo "  palette precache   Pre-generate color schemes for all wallpapers"
        echo ""
        echo "Setup & Update:"
        echo "  setup            Install DEVdots (devdots setup)"
        echo "  update-dots      Pull and re-apply DEVdots (devdots update)"
        echo "  doctor           Diagnose the DEVdots installation (devdots doctor)"
        return 0
    fi

    local cmd="$1"
    shift

    case "$cmd" in
        u|update) sudo pacman -Syu "$@" ;;
        s|search) pacman -Ss "$@" ;;
        i|install) sudo pacman -S "$@" ;;
        r|remove) sudo pacman -Rns "$@" ;;
        q|query) pacman -Qi "$@" ;;
        l|list) pacman -Ql "$@" ;;
        c|clean) sudo pacman -Sc "$@" ;;
        orphans)
            local orphans
            orphans=$(pacman -Qtdq) || true
            if [ -n "$orphans" ]; then
                # shellcheck disable=SC2086
                sudo pacman -Rns $orphans "$@"
            else
                echo "No orphaned packages found."
            fi
            ;;
        aur)
            if command -v paru > /dev/null; then paru "$@"
            elif command -v yay > /dev/null; then yay "$@"
            else echo "Neither paru nor yay found."; fi
            ;;
        au)
            if command -v paru > /dev/null; then paru -Syu "$@"
            elif command -v yay > /dev/null; then yay -Syu "$@"
            else sudo pacman -Syu "$@"; fi
            ;;
        as)
            if command -v paru > /dev/null; then paru -Ss "$@"
            elif command -v yay > /dev/null; then yay -Ss "$@"
            else pacman -Ss "$@"; fi
            ;;
        ai)
            if command -v paru > /dev/null; then paru -S "$@"
            elif command -v yay > /dev/null; then yay -S "$@"
            else sudo pacman -S "$@"; fi
            ;;
        sys|info) fastfetch "$@" ;;
        top) btop "$@" ;;
        log) journalctl -xe "$@" ;;
        services) systemctl list-units --type=service "$@" ;;
        reboot) systemctl reboot "$@" ;;
        poweroff) systemctl poweroff "$@" ;;
        setup) devdots setup "$@" ;;
        update-dots) devdots update "$@" ;;
        doctor) devdots doctor "$@" ;;
        cache)
            case "${1:-}" in
                clear|clean)
                    rm -rf ~/.cache/matugen ~/.cache/matugen-thumbs ~/.cache/matugen-backup ~/.cache/wallust ~/.cache/wallust-thumbs ~/.cache/wallust-backup
                    echo "Cleared all matugen and theme caches."
                    ;;
                *) echo "Usage: dev cache clear" ;;
            esac
            ;;
        palette)
            case "${1:-}" in
                regen)
                    if [ -f ~/.cache/current_wallpaper.png ]; then
                        matugen image ~/.cache/current_wallpaper.png --config ~/.config/matugen/config.toml && ~/.config/matugen/reload-theme.sh
                        echo "Regenerated colors from current wallpaper."
                    else
                        echo "No current wallpaper found at ~/.cache/current_wallpaper.png"
                    fi
                    ;;
                reload) ~/.config/matugen/reload-theme.sh ;;
                precache) ~/.config/matugen/cache-wallpapers.sh ;;
                *) echo "Usage: dev palette [regen | reload | precache]" ;;
            esac
            ;;
        *)
            echo "Unknown dev command: $cmd"
            echo "Run 'dev' without arguments for usage."
            return 1
            ;;
    esac
}

# Standalone hyphenated aliases
alias dev-u='dev u'
alias dev-s='dev s'
alias dev-i='dev i'
alias dev-r='dev r'
alias dev-q='dev q'
alias dev-l='dev l'
alias dev-c='dev c'
alias dev-orphans='dev orphans'
alias dev-aur='dev aur'
alias dev-au='dev au'
alias dev-as='dev as'
alias dev-ai='dev ai'
alias dev-info='dev sys'
alias dev-top='dev top'
alias dev-log='dev log'
alias dev-services='dev services'
alias dev-update='dev update-dots'
alias dev-setup='dev setup'
alias dev-doctor='dev doctor'
