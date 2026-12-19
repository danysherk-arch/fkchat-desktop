// fk-broadcast — нативный бродкастер экрана + системного звука в LiveKit.
// Работает мимо браузера: WASAPI loopback (любое устройство вывода, включая
// виртуальные кабели и OBS-цепочки) + DesktopCapturer (Windows Graphics Capture).
//
// Использование:
//   fk-broadcast.exe --session <JWT-сессии fkchat> [--server https://chat.fuckintears.ru]
//                    [--fps 15] [--bitrate 2500000]

#[cfg(windows)]
mod audio_loopback;
#[cfg(windows)]
mod screen_capture;

use anyhow::{bail, Context, Result};
use livekit::prelude::*;
use livekit::webrtc::prelude::VideoResolution;
use livekit::webrtc::audio_frame::AudioFrame;
use livekit::webrtc::audio_source::native::NativeAudioSource;
use livekit::webrtc::audio_source::AudioSourceOptions;
use livekit::options::TrackPublishOptions;
use livekit::options::VideoEncoding;
use livekit::webrtc::prelude::*; // RtcAudioSource, RtcVideoSource, VideoResolution
use livekit::webrtc::video_source::native::NativeVideoSource;

fn main() -> Result<()> {
    let mut server = "https://chat.fuckintears.ru".to_string();
    let mut ws = "wss://chat.fuckintears.ru/livekit".to_string();
    let mut session = String::new();
    let mut fps: u64 = 15;
    let mut bitrate: u64 = 2_500_000;

    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--server" => server = args.next().unwrap_or(server),
            "--ws" => ws = args.next().unwrap_or(ws),
            "--session" => session = args.next().unwrap_or_default(),
            "--fps" => fps = args.next().and_then(|v| v.parse().ok()).unwrap_or(fps),
            "--bitrate" => bitrate = args.next().and_then(|v| v.parse().ok()).unwrap_or(bitrate),
            "--help" | "-h" => {
                println!("fk-broadcast — нативная трансляция экрана+звука в fkchat (LiveKit)\n\n\
                  --session <JWT>   сессия fkchat (обязательно)\n\
                  --server <url>    [по умолчанию https://chat.fuckintears.ru]\n\
                  --ws <url>        [по умолчанию wss://chat.fuckintears.ru/livekit]\n\
                  --fps <n>         [по умолчанию 15]\n\
                  --bitrate <n>     [по умолчанию 2500000]");
                return Ok(());
            }
            other => bail!("неизвестный аргумент: {other} (см. --help)"),
        }
    }
    if session.is_empty() {
        bail!("не указан --session <JWT> (см. --help)");
    }

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(run(server, ws, session, fps, bitrate))
}

async fn run(server: String, ws: String, session: String, fps: u64, bitrate: u64) -> Result<()> {
    println!("[fk-broadcast] получаю токен с {server} …");
    let resp = ureq::post(&format!("{server}/api/livekit/token?bcast=1"))
        .set("Authorization", &format!("Bearer {session}"))
        .send_string("{}")
        .context("запрос токена не удался")?;
    let body: serde_json::Value = serde_json::from_reader(resp.into_reader())?;
    if body["error"].is_string() {
        bail!("сервер: {}", body["error"].as_str().unwrap_or("?"));
    }
    let lk_token = body["token"]
        .as_str()
        .context("в ответе нет LiveKit-токена")?
        .to_string();
    println!("[fk-broadcast] ок, комната: {}", body["room"].as_str().unwrap_or("main"));

    let (room, mut events) = Room::connect(&ws, &lk_token, RoomOptions::default()).await?;
    println!("[fk-broadcast] подключён к LiveKit, публикую треки");

    // --- аудио: системный звук (loopback) ---
    let audio_source = NativeAudioSource::new(AudioSourceOptions::default(), 48_000, 2, 500);
    let audio_track =
        LocalAudioTrack::create_audio_track("screen-audio", RtcAudioSource::Native(audio_source.clone()));
    room.local_participant()
        .publish_track(
            LocalTrack::Audio(audio_track),
            TrackPublishOptions {
                source: TrackSource::ScreenshareAudio,
                ..Default::default()
            },
        )
        .await?;
    println!("[fk-broadcast] аудио-трек опубликован");

    // --- видео: экран (источник создаётся в потоке захвата, когда известны размеры) ---
    let (src_tx, src_rx) = std::sync::mpsc::sync_channel::<(NativeVideoSource, u32, u32)>(1);
    #[cfg(windows)]
    {
        std::thread::Builder::new()
            .name("video-capture".into())
            .spawn(move || {
                if let Err(e) = screen_capture::video_loop(src_tx, fps) {
                    eprintln!("[fk-broadcast] видео-поток упал: {e:#}");
                }
            })?;
        let (audio_tx, mut audio_rx) = tokio::sync::mpsc::unbounded_channel::<Vec<i16>>();
        std::thread::Builder::new()
            .name("audio-loopback".into())
            .spawn(move || {
                if let Err(e) = audio_loopback::run(audio_tx) {
                    eprintln!("[fk-broadcast] аудио-поток упал: {e:#}");
                }
            })?;

        tokio::spawn(async move {
            while let Some(samples) = audio_rx.recv().await {
                let n = samples.len();
                let frame = AudioFrame {
                    data: samples.into(),
                    sample_rate: 48_000,
                    num_channels: 2,
                    samples_per_channel: (n / 2) as u32,
                };
                let _ = audio_source.capture_frame(&frame).await;
            }
        });
    }
    #[cfg(not(windows))]
    {
        let _ = (fps, bitrate, src_tx);
        bail!("нативный захват поддерживается только на Windows");
    }

    let (vs, w, h) = tokio::task::spawn_blocking(move || src_rx.recv())
        .await?
        .context("видео-захват не дал первого кадра")?;
    let video_track = LocalVideoTrack::create_video_track("screen-video", RtcVideoSource::Native(vs));
    room.local_participant()
        .publish_track(
            LocalTrack::Video(video_track),
            TrackPublishOptions {
                source: TrackSource::Screenshare,
                video_encoding: Some(VideoEncoding { max_bitrate: bitrate, max_framerate: fps as f64 }),
                stream: "screen".into(),
                ..Default::default()
            },
        )
        .await?;
    println!("[fk-broadcast] видео {w}x{h} опубликовано — трансляция идёт");

    while let Some(ev) = events.recv().await {
        if matches!(ev, RoomEvent::Disconnected { .. }) {
            println!("[fk-broadcast] отключился");
            break;
        }
    }
    Ok(())
}
