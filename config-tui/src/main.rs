//! DEVdots config TUI binary entry point.
//!
//! Runs the smart config TUI (mouse + keyboard) for editing DEVdots settings.
//! The core logic lives in the `devdots_config_tui` library.

use devdots_config_tui::run;

fn main() {
    if let Err(err) = run() {
        eprintln!("config-tui error: {}", err);
        std::process::exit(1);
    }
}
