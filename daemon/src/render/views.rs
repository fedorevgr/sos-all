use super::canvas::{Painter, Tone};
use crate::telemetry::Telemetry;

/// One screen layout. The page title is drawn by the renderer; a view draws
/// the body.
///
/// The set of layouts is open, so this one *is* a trait: a new page is a new
/// type plus one line in the registry, nothing else changes.
pub trait View: Send {
    fn draw(&self, p: &mut Painter<'_>, tel: &Telemetry);
}

type ViewFactory = fn() -> Box<dyn View>;

const REGISTRY: &[(&str, ViewFactory)] = &[
    ("dashboard", || Box::new(DashboardView)),
    ("tasks", || Box::new(TasksView)),
    ("memory", || Box::new(MemoryView)),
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
    fn draw(&self, p: &mut Painter<'_>, tel: &Telemetry) {
        let (h, m) = (tel.uptime_secs / 3600, tel.uptime_secs % 3600 / 60);
        p.cell(0, 0, &format!("Up: {h:02}h {m:02}m"), Tone::Primary);
        p.cell(
            0,
            1,
            &format!("Mem: {}/{}M", tel.mem_used_mb(), tel.mem_total_mb()),
            Tone::Primary,
        );
        p.cell(
            0,
            2,
            &format!("Tasks: {} ({}R)", tel.procs_total, tel.procs_running),
            Tone::Primary,
        );
    }
}

pub struct TasksView;

impl View for TasksView {
    fn draw(&self, p: &mut Painter<'_>, tel: &Telemetry) {
        p.cell(0, 0, &format!("Run: {}", tel.procs_running), Tone::Primary);
        p.cell(
            0,
            1,
            &format!("Blk: {}", tel.procs_blocked),
            Tone::Warning.when(tel.procs_blocked > 0),
        );
        p.cell(
            1,
            0,
            &format!("Zmb: {}", tel.procs_zombie),
            Tone::Critical.when(tel.procs_zombie > 0),
        );
        p.cell(1, 1, &format!("Tot: {}", tel.procs_total), Tone::Primary);
    }
}

pub struct MemoryView;

impl View for MemoryView {
    fn draw(&self, p: &mut Painter<'_>, tel: &Telemetry) {
        p.cell(
            0,
            0,
            &format!("Mem {}/{}", tel.mem_used_mb(), tel.mem_total_mb()),
            Tone::Critical.when(tel.mem_used_percent() >= 90),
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
            &format!("Cac {}", tel.mem_cached_kb / 1024),
            Tone::Primary,
        );
        p.cell(
            1,
            2,
            &format!("Buf {}", tel.mem_buffers_kb / 1024),
            Tone::Primary,
        );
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
        assert!(view_for("unknown_widget").is_none());
    }
}
