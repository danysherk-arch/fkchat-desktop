// fkchat-desktop — общая логика для десктопа и Android.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // WebView2 без обработчика отклоняет getUserMedia — из-за этого была
        // ошибка "could not start audio source". Разрешаем микрофон/камеру/экран.
        .on_permission_request(|_, kind| match kind {
            PermissionKind::Microphone | PermissionKind::Camera | PermissionKind::DisplayCapture => {
                PermissionResponse::Allow
            }
            _ => PermissionResponse::Default,
        })
        .run(tauri::generate_context!())
        .expect("error while running fkchat");
}

use tauri::webview::{PermissionKind, PermissionResponse};
