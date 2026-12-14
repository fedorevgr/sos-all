use super::canvas::{Painter, Tone};
use crate::telemetry::{Telemetry, TelemetryRates};

const CPU_WARN_PCT: u64 = 60;
const CPU_CRIT_PCT: u64 = 85;
const SYS_WARN_PCT: u64 = 30;
const MEM_CRIT_PCT: u64 = 90;
const INVOLUNTARY_CSW_WARN_PER_SEC: u64 = 1000;
const KBD_WAITERS_WARN: u32 = 4;
const RATE_KILO: u64 = 1000;
const RATE_MEGA: u64 = 1_000_000;

fn format_rate(per_sec: u64) -> String {
    if per_sec < RATE_KILO {
        format!("{per_sec}/s")
    } else if per_sec < RATE_MEGA {
        let whole = per_sec / RATE_KILO;
        let tenths = (per_sec % RATE_KILO) / 100;
        format!("{whole}.{tenths}k/s")
    } else {
        let whole = per_sec / RATE_MEGA;
        let tenths = (per_sec % RATE_MEGA) / 100_000;
        format!("{whole}.{tenths}M/s")
    }
}

fn cpu_tone(busy_pct: u64) -> Tone {
    if busy_pct >= CPU_CRIT_PCT {
        Tone::Critical
    } else if busy_pct >= CPU_WARN_PCT {
        Tone::Warning
    } else {
        Tone::Primary
    }
}

/// One screen layout. The page title is drawn by the renderer; a view draws
/// the body.
///
/// The set of layouts is open, so this one *is* a trait: a new page is a new
/// type plus one line in the registry, nothing else changes.
pub trait View: Send {
    fn draw(&self, p: &mut Painter<'_>, tel: &Telemetry, rates: &TelemetryRates);
}

type ViewFactory = fn() -> Box<dyn View>;

const REGISTRY: &[(&str, ViewFactory)] = &[
    ("dashboard", || Box::new(DashboardView)),
    ("tasks", || Box::new(TasksView)),
    ("memory", || Box::new(MemoryView)),
    ("sched", || Box::new(SchedView)),
    ("keyboard", || Box::new(KeyboardView)),
];

/// Finds and instantiates the layout for the given page ID.
/// Returns `None` if the page ID is unknown.
pub fn view_for(page_id: &str) -> Option<Box<dyn View>> {
    REGISTRY
        .iter()
        .find(|(id, _)| *id == page_id)
        .map(|(_, factory)| factory())
}

pub struct DashboardView;

impl View for DashboardView {
    fn draw(&self, p: &mut Painter<'_>, tel: &Telemetry, rates: &TelemetryRates) {
        let (h, m) = (tel.uptime_secs / 3600, tel.uptime_secs % 3600 / 60);
        p.cell(
            0,
            0,
            &format!("CPU U{}% K{}%", rates.cpu_user_pct, rates.cpu_sys_pct),
            cpu_tone(rates.cpu_busy_pct),
        );
        p.cell(
            0,
            1,
            &format!("Mem: {}/{}M", tel.mem_used_mb(), tel.mem_total_mb()),
            Tone::Critical.when(tel.mem_used_percent() >= MEM_CRIT_PCT),
        );
        p.cell(0, 2, &format!("Up: {h:02}h {m:02}m"), Tone::Primary);
    }
}

pub struct TasksView;

impl View for TasksView {
    fn draw(&self, p: &mut Painter<'_>, tel: &Telemetry, _rates: &TelemetryRates) {
        p.cell(0, 0, &format!("Run: {}", tel.procs_running), Tone::Primary);
        p.cell(
            1,
            0,
            &format!("Slp: {}", tel.procs_sleeping),
            Tone::Primary,
        );
        p.cell(
            0,
            1,
            &format!("Blk: {}", tel.procs_blocked),
            Tone::Warning.when(tel.procs_blocked > 0),
        );
        p.cell(
            1,
            1,
            &format!("Zmb: {}", tel.procs_zombie),
            Tone::Critical.when(tel.procs_zombie > 0),
        );
        p.cell(0, 2, &format!("Prc: {}", tel.procs_total), Tone::Primary);
        p.cell(1, 2, &format!("Thr: {}", tel.threads_total), Tone::Primary);
    }
}

pub struct MemoryView;

impl View for MemoryView {
    fn draw(&self, p: &mut Painter<'_>, tel: &Telemetry, rates: &TelemetryRates) {
        p.cell(
            0,
            0,
            &format!("Mem {}/{}", tel.mem_used_mb(), tel.mem_total_mb()),
            Tone::Critical.when(tel.mem_used_percent() >= MEM_CRIT_PCT),
        );
        p.cell(
            0,
            1,
            &format!("Swp {}/{}", tel.swap_used_mb(), tel.swap_total_mb()),
            Tone::Warning.when(tel.swap_used_mb() > 0),
        );
        p.cell(
            0,
            2,
            &format!("Min {}", format_rate(rates.pgfault_minor_per_sec)),
            Tone::Primary,
        );
        p.cell(
            1,
            2,
            &format!("Maj {}", format_rate(rates.pgfault_major_per_sec)),
            Tone::Warning.when(rates.pgfault_major_per_sec > 0),
        );
    }
}

pub struct SchedView;

impl View for SchedView {
    fn draw(&self, p: &mut Painter<'_>, _tel: &Telemetry, rates: &TelemetryRates) {
        p.cell(
            0,
            0,
            &format!("Usr: {}%", rates.cpu_user_pct),
            cpu_tone(rates.cpu_busy_pct),
        );
        p.cell(
            1,
            0,
            &format!("Sys: {}%", rates.cpu_sys_pct),
            Tone::Warning.when(rates.cpu_sys_pct >= SYS_WARN_PCT),
        );
        p.cell(
            0,
            1,
            &format!("Vcw: {}", format_rate(rates.ctx_voluntary_per_sec)),
            Tone::Primary,
        );
        p.cell(
            0,
            2,
            &format!("Icw: {}", format_rate(rates.ctx_involuntary_per_sec)),
            Tone::Warning.when(rates.ctx_involuntary_per_sec >= INVOLUNTARY_CSW_WARN_PER_SEC),
        );
    }
}

pub struct KeyboardView;

impl View for KeyboardView {
    fn draw(&self, p: &mut Painter<'_>, tel: &Telemetry, rates: &TelemetryRates) {
        let pid_label = if tel.kbd_waiter_pid > 0 {
            format!("PID: {}", tel.kbd_waiter_pid)
        } else {
            "PID: -".to_string()
        };
        let caps_state = if tel.kbd_caps_lock { "ON" } else { "OFF" };
        let num_state = if tel.kbd_num_lock { "ON" } else { "OFF" };

        p.cell(
            0,
            0,
            &format!("Wait: {}", tel.kbd_waiters),
            Tone::Warning.when(tel.kbd_waiters >= KBD_WAITERS_WARN),
        );
        p.cell(1, 0, &pid_label, Tone::Primary);
        p.cell(0, 1, &format!("EvRd: {}", tel.kbd_evdev_readers), Tone::Primary);
        p.cell(
            1,
            1,
            &format!("IRQ: {}", format_rate(rates.usb_irq_per_sec)),
            Tone::Primary,
        );
        p.cell(
            0,
            2,
            &format!("Caps: {caps_state}"),
            Tone::Warning.when(tel.kbd_caps_lock),
        );
        p.cell(1, 2, &format!("Num: {num_state}"), Tone::Primary);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_view_for_known_and_unknown() {
        assert!(view_for("dashboard").is_some());
        assert!(view_for("tasks").is_some());
        assert!(view_for("memory").is_some());
        assert!(view_for("sched").is_some());
        assert!(view_for("keyboard").is_some());
        assert!(view_for("unknown_widget").is_none());
    }

    #[test]
    fn test_format_rate_scales() {
        assert_eq!(format_rate(0), "0/s");
        assert_eq!(format_rate(420), "420/s");
        assert_eq!(format_rate(1_450), "1.4k/s");
        assert_eq!(format_rate(2_350_000), "2.3M/s");
    }
}
