// fkchat-desktop — тонкая нативная обёртка вокруг https://chat.fuckintears.ru/live.html
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    fkchat_desktop_lib::run()
}
