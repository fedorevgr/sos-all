use super::canvas::{Painter, Tone};
use crate::diag::{InputDiag, InputDiagRates};

const WAITERS_WARN_COUNT: u32 = 4;
const WAKE_LAT_WARN_US: u64 = 150;
const WAKE_LAT_CRIT_US: u64 = 500;
const RATE_KILO: u64 = 1000;
const RATE_MEGA: u64 = 1_000_000;
const US_PER_MS: u64 = 1000;

const LIST_SUMMARY_Y: i32 = 24;
const LIST_X_WAIT: i32 = 6;
const LIST_X_AVG: i32 = 44;
const LIST_X_MAX: i32 = 100;
const LIST_COL_LEFT_X: i32 = 6;
const LIST_COL_RIGHT_X: i32 = 84;
const LIST_START_Y: i32 = 40;
const LIST_ROW_STEP: i32 = 14;
const LIST_ROWS_PER_COL: usize = 4;
const LIST_MAX_SLOTS: usize = LIST_ROWS_PER_COL * 2;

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

fn format_latency_us(us: u64) -> String {
    if us < US_PER_MS {
        format!("{us}us")
    } else {
        let whole = us / US_PER_MS;
        let tenths = (us % US_PER_MS) / 100;
        format!("{whole}.{tenths}ms")
    }
}

fn latency_tone(us: u64) -> Tone {
    if us >= WAKE_LAT_CRIT_US {
        Tone::Critical
    } else if us >= WAKE_LAT_WARN_US {
        Tone::Warning
    } else {
        Tone::Primary
    }
}

pub trait View: Send {
    fn draw(&self, p: &mut Painter<'_>, diag: &InputDiag, rates: &InputDiagRates);
}

type ViewFactory = fn() -> Box<dyn View>;

const REGISTRY: &[(&str, ViewFactory)] = &[
    ("waiters", || Box::new(WaitersView)),
    ("keyboard", || Box::new(KeyboardView)),
];

pub fn view_for(page_id: &str) -> Option<Box<dyn View>> {
    REGISTRY
        .iter()
        .find(|(id, _)| *id == page_id)
        .map(|(_, factory)| factory())
}

pub struct WaitersView;

impl View for WaitersView {
    fn draw(&self, p: &mut Painter<'_>, diag: &InputDiag, _rates: &InputDiagRates) {
        p.compact_text(
            LIST_X_WAIT,
            LIST_SUMMARY_Y,
            &format!("W:{}", diag.waiters_count),
            Tone::Warning.when(diag.waiters_count >= WAITERS_WARN_COUNT),
        );
        p.compact_text(
            LIST_X_AVG,
            LIST_SUMMARY_Y,
            &format!("A:{}", format_latency_us(diag.wake_lat_avg_us)),
            latency_tone(diag.wake_lat_avg_us),
        );
        p.compact_text(
            LIST_X_MAX,
            LIST_SUMMARY_Y,
            &format!("M:{}", format_latency_us(diag.wake_lat_max_us)),
            latency_tone(diag.wake_lat_max_us),
        );

        let pids: Vec<u32> = diag.active_pids().collect();
        if pids.is_empty() {
            p.compact_text(LIST_COL_LEFT_X, LIST_START_Y, "No waiters", Tone::Primary);
            return;
        }

        let total = diag.waiters_count as usize;
        let has_overflow = total > LIST_MAX_SLOTS;
        let shown_pids = if has_overflow {
            LIST_MAX_SLOTS - 1
        } else {
            pids.len().min(LIST_MAX_SLOTS)
        };

        for (idx, &pid) in pids.iter().take(shown_pids).enumerate() {
            let x = if idx < LIST_ROWS_PER_COL {
                LIST_COL_LEFT_X
            } else {
                LIST_COL_RIGHT_X
            };
            let y = LIST_START_Y + ((idx % LIST_ROWS_PER_COL) as i32) * LIST_ROW_STEP;
            let num = idx + 1;
            p.compact_text(x, y, &format!("{num}. {pid}"), Tone::Primary);
        }

        if has_overflow {
            let remaining = total.saturating_sub(shown_pids);
            let y = LIST_START_Y + ((LIST_ROWS_PER_COL - 1) as i32) * LIST_ROW_STEP;
            p.compact_text(
                LIST_COL_RIGHT_X,
                y,
                &format!("+{remaining} more"),
                Tone::Warning,
            );
        }
    }
}

pub struct KeyboardView;

impl View for KeyboardView {
    fn draw(&self, p: &mut Painter<'_>, diag: &InputDiag, rates: &InputDiagRates) {
        let caps_state = if diag.caps_lock { "ON" } else { "OFF" };
        let num_state = if diag.num_lock { "ON" } else { "OFF" };

        p.cell(
            0,
            0,
            &format!("TTY: {}", diag.tty_waiters),
            Tone::Warning.when(diag.tty_waiters >= WAITERS_WARN_COUNT),
        );
        p.cell(1, 0, &format!("Evd: {}", diag.evdev_waiters), Tone::Primary);
        p.cell(
            0,
            1,
            &format!("Lat: {}", format_latency_us(diag.wake_lat_avg_us)),
            latency_tone(diag.wake_lat_avg_us),
        );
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
            Tone::Warning.when(diag.caps_lock),
        );
        p.cell(1, 2, &format!("Num: {num_state}"), Tone::Primary);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_view_for_known_and_unknown() {
        assert!(view_for("waiters").is_some());
        assert!(view_for("keyboard").is_some());
        assert!(view_for("dashboard").is_none());
        assert!(view_for("unknown_widget").is_none());
    }

    #[test]
    fn test_format_rate_and_latency_scales() {
        assert_eq!(format_rate(0), "0/s");
        assert_eq!(format_rate(420), "420/s");
        assert_eq!(format_rate(1_450), "1.4k/s");
        assert_eq!(format_rate(2_350_000), "2.3M/s");

        assert_eq!(format_latency_us(48), "48us");
        assert_eq!(format_latency_us(1_250), "1.2ms");
    }
}
