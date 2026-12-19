// Захват системного звука: WASAPI loopback с устройства вывода по умолчанию.
// autoconvert: true — WASAPI сам конвертирует в 48 кГц stereo f32,
// поэтому работает с любым устройством (Bluetooth, VoiceMeeter, VB-Cable, ASIO-миксы).

use anyhow::{Context, Result};
use tokio::sync::mpsc::UnboundedSender;
use wasapi::{
    initialize_mta, AudioClient, Direction, SampleType, StreamMode, WaveFormat,
};

const TARGET_RATE: usize = 48_000;
const CHANNELS: usize = 2;
const CHUNK: usize = 960 * CHANNELS; // 20 мс стерео в i16-сэмплах

pub fn run(tx: UnboundedSender<Vec<i16>>) -> Result<()> {
    unsafe { initialize_mta().ok().context("COM init") };

    let mut client = AudioClient::new_default_device_client(Direction::Render)
        .context("не удалось открыть устройство вывода по умолчанию")?;
    let (default_period, _) = client.get_device_period()?;
    let format = WaveFormat::new(32, 32, SampleType::Float, TARGET_RATE, CHANNELS, None);
    client
        .initialize_client(
            &format,
            Direction::Capture, // loopback: захват с render-эндпоинта
            StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: default_period },
            None,
        )
        .context("initialize_client (loopback)")?;
    let capture_client = client.get_audiocaptureclient()?;
    let handle = client.set_get_eventhandle()?;
    client.start_stream()?;
    println!("[fk-broadcast] loopback-звук: захват идёт");

    let blockalign = format.get_blockalign() as usize;
    let buffer_size = client.get_buffer_size()?;
    let mut byte_buffer = vec![0u8; buffer_size as usize * blockalign * 2];
    let mut pending: Vec<f32> = Vec::with_capacity(CHUNK * 4);

    loop {
        handle.wait_for_event(2000)?;
        loop {
            let (frames, _flags) = capture_client.read_from_device(&mut byte_buffer)?;
            if frames == 0 {
                break;
            }
        let bytes = &byte_buffer[..(frames as usize) * blockalign];
            for chunk in bytes.chunks_exact(4) {
                let sample = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                pending.push(sample);
            }
        }
        // pending: интерлив f32 (L R L R …) @48k stereo -> i16 чанками по CHUNK
        while pending.len() >= CHUNK {
            let frame: Vec<i16> = pending[..CHUNK]
                .iter()
                .map(|s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
                .collect();
            pending.drain(..CHUNK);
            if tx.send(frame).is_err() {
                return Ok(());
            }
        }
        if pending.len() > CHUNK * 30 {
            // рассинхрон/защёлк — сбрасываем лишнее
            pending.drain(..pending.len() - CHUNK * 10);
        }
    }
}
