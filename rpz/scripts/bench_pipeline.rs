use ajazz_utility::config::DisplayConfig;
use ajazz_utility::device::{HeadlessWriter, KeyboardDevice, ProcfsTelemetryClient};
use ajazz_utility::protocol::{PutFrameCommand, Rgb565Frame, SyncTimeCommand};
use ajazz_utility::render::{Canvas, PageManager};
use ajazz_utility::telemetry::Telemetry;
use chrono::Local;
use std::hint::black_box;
use std::path::Path;
use std::time::{Duration, Instant};

fn bench<F: FnMut()>(name: &str, iters: usize, mut f: F) {
    for _ in 0..50 {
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
    let tel = Telemetry {
        uptime_secs: 18425,
        procs_total: 312,
        procs_running: 3,
        procs_sleeping: 308,
        procs_blocked: 1,
        procs_zombie: 0,
        threads_total: 940,
        cpu_user: 45210,
        cpu_system: 14890,
        cpu_idle: 320500,
        cpu_iowait: 410,
        mem_total_kb: 16 * 1024 * 1024,
        mem_free_kb: 3 * 1024 * 1024,
        mem_available_kb: 9 * 1024 * 1024,
        mem_buffers_kb: 512 * 1024,
        mem_cached_kb: 5 * 1024 * 1024,
        ctx_voluntary: 1_240_000,
        ctx_involuntary: 84_000,
        pgfault_minor: 4_850_000,
        pgfault_major: 142,
        swap_total_kb: 8 * 1024 * 1024,
        swap_free_kb: 7 * 1024 * 1024,
    };

    let mut tel2 = tel;
    tel2.cpu_user += 180;
    tel2.cpu_system += 60;
    tel2.cpu_idle += 760;
    tel2.ctx_voluntary += 2_840;
    tel2.ctx_involuntary += 240;
    tel2.pgfault_minor += 2_460;
    tel2.pgfault_major += 2;

    let img_dir = Path::new("../rpz/inc/img");
    if img_dir.exists() {
        for page_id in ["dashboard", "tasks", "memory", "sched"] {
            let cfg = DisplayConfig {
                current_page: page_id.to_string(),
                ..Default::default()
            };
            let mut pm = PageManager::from_config(&cfg).unwrap();
            let _ = pm.render(&tel);
            let frame = pm
                .render_with_elapsed(&tel2, Duration::from_secs(2))
                .unwrap();
            let out_file = img_dir.join(format!("screen_{page_id}.png"));
            export_upscaled_png(&frame, &out_file, 4);
            println!("Exported {}", out_file.display());
        }
    }

    let iters = 2000;

    for page_id in ["dashboard", "tasks", "memory", "sched"] {
        let cfg = DisplayConfig {
            current_page: page_id.to_string(),
            ..Default::default()
        };
        let mut pm = PageManager::from_config(&cfg).unwrap();
        let _ = pm.render(&tel);
        bench(&format!("render_full_{page_id}"), iters, || {
            let frame = pm
                .render_with_elapsed(black_box(&tel2), Duration::from_secs(2))
                .unwrap();
            black_box(frame);
        });
    }

    let canvas = Canvas::new();
    bench("quantise_rgb888_to_rgb565_160x96", iters, || {
        let frame = black_box(&canvas).to_frame();
        black_box(frame);
    });

    let sample_frame = Rgb565Frame::from_pixels(std::iter::repeat([16, 18, 26]));
    bench("encode_put_frame_packet_30728B", iters, || {
        let cmd = PutFrameCommand::new(black_box(&sample_frame));
        let pkt = cmd.encode();
        black_box(pkt);
    });

    let now = Local::now();
    bench("encode_sync_time_packet_16B", iters, || {
        let cmd = SyncTimeCommand::new(black_box(now));
        let pkt = cmd.encode();
        black_box(pkt);
    });

    let cfg = DisplayConfig::default();
    let mut pm = PageManager::from_config(&cfg).unwrap();
    let mut dev = KeyboardDevice::new(
        Box::new(ProcfsTelemetryClient),
        Box::new(HeadlessWriter::new(None)),
    );
    bench("full_tick_render_and_dispatch", iters, || {
        if let Some(mut cmd) = pm.tick_command() {
            dev.execute(cmd.as_mut()).unwrap();
        }
    });
}
