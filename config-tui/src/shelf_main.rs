//! DEVdots Image Shelf TUI
//!
//! Uses quick-shelf library to provide an image shelf with DEVdots-specific paths.

use devdots_config::config::{DevdotsImageItem, DevdotsImageManager};
use quick_shelf::config::ShelfConfig;
use quick_shelf::ipc::send_command;
use quick_shelf::tui::run_tui;
use std::env;
use std::path::Path;

fn print_help() {
    println!(
        r#"devdots-shelf v{}
DEVdots Image Shelf - Mouse-enabled terminal shelf for images

USAGE:
    devdots-shelf [OPTIONS]

OPTIONS:
    --tui              Run the image shelf TUI directly
    --add-image <PATH> Add an image to the shelf
    --clear-images     Clear all images from the shelf
    --status           Output Waybar-compatible JSON status
    --version, -v      Print version information
    --help, -h         Print this help message
"#,
        env!("CARGO_PKG_VERSION")
    );
}

fn print_status() {
    let images = DevdotsImageManager::load();
    let i_count = images.count();

    let class = if i_count > 0 { "has-items" } else { "empty" };
    let tooltip = format!(
        "DEVdots Image Shelf\n  * Images: {}\n\nLeft-click: Open  Right-click: Remove  Drag: Reorder",
        i_count
    );

    let json = serde_json::json!({
        "text": "󰋩",
        "alt": "image-shelf",
        "tooltip": tooltip,
        "class": class,
        "count": i_count
    });
    println!("{}", json);
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let action = args.get(1).map(|s| s.as_str()).unwrap_or("--tui");

    match action {
        "--help" | "-h" => {
            print_help();
            return;
        }
        "--version" | "-v" => {
            println!("devdots-shelf {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        "--status" => {
            print_status();
            return;
        }
        "--add-image" => {
            if let Some(target) = args.get(2) {
                let path = Path::new(target);
                let mut mgr = DevdotsImageManager::load();
                match mgr.add_from_path(path) {
                    Ok(item) => {
                        let _ = send_command("refresh");
                        println!("Image added to shelf: {}", item.name);
                    }
                    Err(e) => eprintln!("Failed to add image: {}", e),
                }
            } else {
                eprintln!("Error: Missing image path for --add-image");
            }
            return;
        }
        "--clear-images" => {
            let mut images = DevdotsImageManager::load();
            images.clear_all();
            let _ = send_command("refresh");
            println!("Cleared all images from shelf.");
            return;
        }
        "--tui" => {
            if let Err(error) = run_tui() {
                eprintln!("DEVdots Image Shelf TUI failed: {}", error);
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
