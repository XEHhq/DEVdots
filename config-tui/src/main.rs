//! DEVdots Configuration TUI
//!
//! A rofi-like terminal menu for editing DEVdots settings (wallpaper fill/fit,
//! animations/speed, UI opacity, cache daemon). Settings are persisted to
//! `$XDG_CONFIG_HOME/devdots/settings.toml` and follow dynamic theming from
//! the matugen palette.

use devdots_config::config_mode::run_config_mode;
use std::env;

fn print_help() {
    println!(
        r#"devdots-config v{}
DEVdots Configuration TUI

USAGE:
    devdots-config [OPTIONS]

OPTIONS:
    --config, --tui    Run the DEVdots configuration TUI
    --version, -v      Print version information
    --help, -h         Print this help message
"#,
        env!("CARGO_PKG_VERSION")
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let action = args.get(1).map(|s| s.as_str()).unwrap_or("--config");

    match action {
        "--help" | "-h" => {
            print_help();
            return;
        }
        "--version" | "-v" => {
            println!("devdots-config {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        "--config" | "--tui" => {
            if let Err(error) = run_config_mode() {
                eprintln!("DEVdots config TUI failed: {}", error);
                std::process::exit(1);
            }
        }
        other => {
            eprintln!("Unknown option: {}", other);
            print_help();
            std::process::exit(1);
        }
    }
}
