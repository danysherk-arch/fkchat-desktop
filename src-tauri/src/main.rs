// fkchat-desktop — thin native wrapper around https://chat.fuckintears.ru/live.html
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running fkchat");
}
