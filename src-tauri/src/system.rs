//! Native window material (Windows 11 Mica, Windows 10 Acrylic).

use std::sync::OnceLock;

static MATERIAL: OnceLock<&'static str> = OnceLock::new();

#[allow(unused_variables)]
pub fn apply_material(window: &tauri::WebviewWindow) {
    #[cfg(windows)]
    {
        use window_vibrancy::{apply_acrylic, apply_mica};
        let m = if apply_mica(window, None).is_ok() {
            "mica"
        } else if apply_acrylic(window, Some((24, 26, 32, 140))).is_ok() {
            "acrylic"
        } else {
            "none"
        };
        let _ = MATERIAL.set(m);
    }
    #[cfg(not(windows))]
    {
        let _ = MATERIAL.set("none");
    }
}

/// Which native material is behind the webview: "mica", "acrylic" or "none".
/// The UI uses an opaque background when it is "none".
#[tauri::command]
pub fn window_material() -> &'static str {
    MATERIAL.get().copied().unwrap_or("none")
}
