// fkchat-desktop — тонкая нативная обёртка вокруг https://chat.fuckintears.ru/live.html
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::webview::{PermissionKind, PermissionResponse};

fn main() {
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
