//! DEVdots-specific image shelf using quick-shelf's ImageManager.
//! This module provides the image management for DEVdots with DEVdots-specific paths.

#[cfg(test)]
mod tests {
    use crate::config::DevdotsImageManager;
    use std::path::Path;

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
