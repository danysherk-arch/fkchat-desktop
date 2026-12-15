# fkchat-desktop

Tauri 2 desktop client for fkchat (связь.факинтирс) — a branded native window
wrapping https://chat.fuckintears.ru/live.html. WebView2 on Windows; the web
client handles auth, LiveKit voice and screen share itself (Edge WebView2
supports getDisplayMedia with system audio).

- identifier: `ru.fuckintears.fkchat`
- window: 1280x800 (min 800x600), background `#0a0505`
- no backend IPC; releases via GitHub Actions (windows-latest, NSIS + portable exe)
