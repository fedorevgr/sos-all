use ajazz_utility::config::DisplayConfig;
use ajazz_utility::device::{HeadlessWriter, KeyboardDevice, SyntheticDiagClient};
use ajazz_utility::diag::InputDiag;
use ajazz_utility::protocol::abi::AJAZZ_MAX_WAITER_PIDS;
use ajazz_utility::protocol::{PutFrameCommand, Rgb565Frame, SyncTimeCommand};
use ajazz_utility::render::{Canvas, PageManager};
use chrono::Local;
use std::hint::black_box;
use std::path::Path;
use std::time::{Duration, Instant};

const WARMUP_ITERS: usize = 50;
const BENCH_ITERS: usize = 2000;
const PNG_UPSCALE_FACTOR: u32 = 4;

fn bench<F: FnMut()>(name: &str, iters: usize, mut f: F) {
    for _ in 0..WARMUP_ITERS {
        f();
    }
    let mut samples = Vec::with_capacity(iters);
    let total_start = Instant::now();
    for _ in 0..iters {
        let t0 = Instant::now();
        f();
        samples.push(t0.elapsed().as_nanos() as f64 / 1000.0);
    }
    let total_us = total_start.elapsed().as_nanos() as f64 / 1000.0;
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = total_us / iters as f64;
    let p50 = samples[iters / 2];
    let p95 = samples[(iters * 95) / 100];
    let min = samples[0];
    let max = samples[iters - 1];
    println!(
        "{name:36} | mean={mean:8.2} us | p50={p50:8.2} us | p95={p95:8.2} us | min={min:8.2} us | max={max:8.2} us"
    );
}

fn export_upscaled_png(frame: &Rgb565Frame, out_path: &Path, scale: u32) {
    let src = frame.to_image();
    let (w, h) = src.dimensions();
    let mut dst = image::RgbImage::new(w * scale, h * scale);
    for y in 0..h {
        for x in 0..w {
            let px = *src.get_pixel(x, y);
            for dy in 0..scale {
                for dx in 0..scale {
                    dst.put_pixel(x * scale + dx, y * scale + dy, px);
                }
            }
        }
    }
    dst.save(out_path).expect("save png");
}

fn main() {
    let mut pids = [0u32; AJAZZ_MAX_WAITER_PIDS];
    for (idx, &pid) in [1420, 1425, 1890, 2104, 2110, 2115].iter().enumerate() {
        pids[idx] = pid;
    }

    let diag1 = InputDiag {
        waiters_count: 6,
        evdev_waiters: 2,
        tty_waiters: 4,
        probe_missed: 0,
        waiter_pids: pids,
        wake_lat_last_us: 52,
        wake_lat_avg_us: 48,
        wake_lat_max_us: 182,
        wake_samples: 64,
        retry_lat_last_us: 30,
        retry_lat_avg_us: 25,
        retry_lat_max_us: 90,
        retry_samples: 41,
        evdev_readers: 2,
        usb_irq_total: 48_200,
        caps_lock: true,
        num_lock: false,
    };

    let mut diag2 = diag1;
    diag2.usb_irq_total += 320;

    let img_dir = Path::new("../rpz/inc/img");
    if img_dir.exists() {
        for page_id in ["waiters", "keyboard"] {
            let cfg = DisplayConfig {
                current_page: page_id.to_string(),
                ..Default::default()
            };
            let mut pm = PageManager::from_config(&cfg).unwrap();
            let _ = pm.render(&diag1);
            let frame = pm
                .render_with_elapsed(&diag2, Duration::from_secs(2))
                .unwrap();
            let out_file = img_dir.join(format!("screen_{page_id}.png"));
            export_upscaled_png(&frame, &out_file, PNG_UPSCALE_FACTOR);
            println!("Exported {}", out_file.display());
        }
    }

    for page_id in ["waiters", "keyboard"] {
        let cfg = DisplayConfig {
            current_page: page_id.to_string(),
            ..Default::default()
        };
        let mut pm = PageManager::from_config(&cfg).unwrap();
        let _ = pm.render(&diag1);
        bench(&format!("render_full_{page_id}"), BENCH_ITERS, || {
            let frame = pm
                .render_with_elapsed(black_box(&diag2), Duration::from_secs(2))
                .unwrap();
            black_box(frame);
        });
    }

    let canvas = Canvas::new();
    bench("quantise_rgb888_to_rgb565_160x96", BENCH_ITERS, || {
        let frame = black_box(&canvas).to_frame();
        black_box(frame);
    });

    let sample_frame = Rgb565Frame::from_pixels(std::iter::repeat([16, 18, 26]));
    bench("encode_put_frame_packet_30728B", BENCH_ITERS, || {
        let cmd = PutFrameCommand::new(black_box(&sample_frame));
        let pkt = cmd.encode();
        black_box(pkt);
    });

    let now = Local::now();
    bench("encode_sync_time_packet_16B", BENCH_ITERS, || {
        let cmd = SyncTimeCommand::new(black_box(now));
        let pkt = cmd.encode();
        black_box(pkt);
    });

    let cfg = DisplayConfig::default();
    let mut pm = PageManager::from_config(&cfg).unwrap();
    let mut dev = KeyboardDevice::new(
        Box::new(SyntheticDiagClient),
        Box::new(HeadlessWriter::new(None)),
    );
    bench("full_tick_render_and_dispatch", BENCH_ITERS, || {
        if let Some(mut cmd) = pm.tick_command() {
            dev.execute(cmd.as_mut()).unwrap();
        }
    });
}
