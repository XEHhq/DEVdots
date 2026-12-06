//! DEVdots-specific image shelf using quick-shelf's ImageManager.
//! This module provides the image management for DEVdots with DEVdots-specific paths.

use crate::config::{DevdotsImageItem, DevdotsImageManager};
use std::path::Path;

pub use crate::config::{DevdotsImageItem, DevdotsImageManager};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_supported_image_extensions() {
        assert!(DevdotsImageManager::is_image_path(Path::new("photo.png")));
        assert!(DevdotsImageManager::is_image_path(Path::new("photo.JPG")));
        assert!(DevdotsImageManager::is_image_path(Path::new("image.webp")));
        assert!(DevdotsImageManager::is_image_path(Path::new("vector.svg")));
        assert!(!DevdotsImageManager::is_image_path(Path::new(
            "document.pdf"
        )));
        assert!(!DevdotsImageManager::is_image_path(Path::new("script.sh")));
    }
}
