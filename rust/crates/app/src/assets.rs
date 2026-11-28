//! Embedded images.
use std::sync::{Arc, OnceLock};

use gpui_kit::{Image, ImageFormat};

static ICON: OnceLock<Arc<Image>> = OnceLock::new();

/// The app icon (`build/icon.png`, shown as `../assets/app.png` in the original).
pub fn app_icon() -> Arc<Image> {
    ICON.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, include_bytes!("../../../../build/icon.png").to_vec()))).clone()
}

pub fn app_icon_png() -> &'static [u8] {
    include_bytes!("../../../../build/icon.png")
}

/// The tray icon: the app icon (Windows shows colour tray icons).
pub fn tray_icon_png() -> &'static [u8] {
    include_bytes!("../../../../build/icon.png")
}
