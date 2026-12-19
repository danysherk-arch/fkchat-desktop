// Захват экрана: libwebrtc DesktopCapturer (Windows Graphics Capture под капотом).
// BGRA-кадры конвертируются в I420 и подаются в NativeVideoSource.
// Размеры известны после первого кадра — источник отдаётся наверх через канал.

use anyhow::{Context, Result};
use livekit::webrtc::prelude::VideoResolution;
use livekit::webrtc::video_frame::{I420Buffer, VideoFrame};
use livekit::webrtc::video_source::native::NativeVideoSource;
use std::sync::mpsc::SyncSender;

pub fn video_loop(src_tx: SyncSender<(NativeVideoSource, u32, u32)>, fps: u64) -> Result<()> {
    unsafe { wasapi::initialize_mta().ok().context("COM init") };

    let mut capturer = livekit::webrtc::desktop_capturer::DesktopCapturer::new(
        livekit::webrtc::desktop_capturer::DesktopCapturerOptions::new(
            livekit::webrtc::desktop_capturer::DesktopCaptureSourceType::Screen,
        ),
    )
    .context("DesktopCapturer не создался")?;

    let (frame_tx, frame_rx) = std::sync::mpsc::channel::<(i32, i32, u32, Vec<u8>)>();
    let tx = frame_tx.clone();
    capturer.start_capture(None, move |result| {
        if let Ok(frame) = result {
            let _ = tx.send((frame.width(), frame.height(), frame.stride(), frame.data().to_vec()));
        }
    });

    let mut source: Option<NativeVideoSource> = None;
    let interval = std::time::Duration::from_millis((1000 / fps.max(1)) as u64);

    loop {
        capturer.capture_frame();
        while let Ok((w, h, stride, data)) = frame_rx.try_recv() {
            if w <= 0 || h <= 0 {
                continue;
            }
            let (w, h) = (w as u32 & !1, h as u32 & !1); // чётные для I420
            if !source.is_some() {
                let src = NativeVideoSource::new(VideoResolution { width: w, height: h }, true);
                src_tx
                    .send((src.clone(), w, h))
                    .context("main-поток не принимает источник")?;
                source = Some(src);
            }
            let source = source.as_ref().unwrap();

            // BGRA -> I420 (libwebrtc «ARGB» == байты B,G,R,A)
            let mut i420 = I420Buffer::new(w, h);
            let (stride_y, stride_u, stride_v) = i420.strides();
            let (y, u, v) = i420.data_mut();
            livekit::webrtc::native::yuv_helper::argb_to_i420(
                &data,
                stride,
                y,
                stride_y,
                u,
                stride_u,
                v,
                stride_v,
                w as i32,
                h as i32,
            );
            let frame = VideoFrame::new(
                livekit::webrtc::video_frame::VideoRotation::VideoRotation0,
                i420,
            );
            source.capture_frame(&frame);
        }
        std::thread::sleep(interval);
    }
}
