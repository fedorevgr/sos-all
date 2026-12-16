use crate::diag::InputDiag;

#[cfg(target_os = "linux")]
use crate::protocol::abi::AJAZZ_MAX_WAITER_PIDS;
#[cfg(target_os = "linux")]
use std::collections::HashSet;
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::path::Path;

#[cfg(any(target_os = "linux", test))]
const AJAZZ_VENDOR_TOKEN: &str = "Vendor=05ac";
#[cfg(any(target_os = "linux", test))]
const AJAZZ_PRODUCT_TOKEN: &str = "Product=024f";
#[cfg(any(target_os = "linux", test))]
const HANDLER_KBD_TOKEN: &str = "kbd";
#[cfg(any(target_os = "linux", test))]
const HANDLER_EVENT_PREFIX: &str = "event";
#[cfg(any(target_os = "linux", test))]
const SYSFS_INPUT_SEGMENT: &str = "/input/";

#[cfg(any(target_os = "linux", test))]
const USB_HCD_TOKENS: &[&str] = &["xhci_hcd", "ehci_hcd", "ohci_hcd", "uhci_hcd"];

#[cfg(any(target_os = "linux", test))]
const INPUT_WAIT_CHANNELS: &[&str] = &[
    "evdev_read",
    "n_tty_read",
    "wait_woken",
    "do_sys_poll",
    "do_select",
    "ep_poll",
    "poll_schedule_timeout",
];

#[cfg(target_os = "linux")]
const PROC_ROOT: &str = "/proc";
#[cfg(target_os = "linux")]
const PROC_INPUT_DEVICES: &str = "/proc/bus/input/devices";
#[cfg(target_os = "linux")]
const PROC_INTERRUPTS: &str = "/proc/interrupts";
#[cfg(target_os = "linux")]
const SYS_CLASS_LEDS: &str = "/sys/class/leds";
#[cfg(target_os = "linux")]
const DEV_INPUT_PREFIX: &str = "/dev/input/";
#[cfg(target_os = "linux")]
const DEV_TTY_PREFIX: &str = "/dev/tty";
#[cfg(target_os = "linux")]
const DEV_PTS_PREFIX: &str = "/dev/pts/";
#[cfg(target_os = "linux")]
const LED_CAPSLOCK_SUFFIX: &str = "::capslock";
#[cfg(target_os = "linux")]
const LED_NUMLOCK_SUFFIX: &str = "::numlock";

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct KeyboardInputNodes {
    pub event_names: Vec<String>,
    pub input_names: Vec<String>,
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_keyboard_input_nodes(input_devices: &str) -> KeyboardInputNodes {
    let mut exact = KeyboardInputNodes::default();
    let mut fallback = KeyboardInputNodes::default();

    for block in input_devices.split("\n\n") {
        let mut is_ajazz = false;
        let mut is_kbd = false;
        let mut events = Vec::new();
        let mut input_name = None;

        for line in block.lines() {
            if line.starts_with("I:")
                && line.contains(AJAZZ_VENDOR_TOKEN)
                && line.contains(AJAZZ_PRODUCT_TOKEN)
            {
                is_ajazz = true;
            } else if let Some(rest) = line.strip_prefix("H: Handlers=") {
                for token in rest.split_whitespace() {
                    if token == HANDLER_KBD_TOKEN {
                        is_kbd = true;
                    } else if token.starts_with(HANDLER_EVENT_PREFIX) {
                        events.push(token.to_string());
                    }
                }
            } else if let Some(rest) = line.strip_prefix("S: Sysfs=")
                && let Some((_, tail)) = rest.rsplit_once(SYSFS_INPUT_SEGMENT)
            {
                let name = tail.trim();
                if !name.is_empty() {
                    input_name = Some(name.to_string());
                }
            }
        }

        if !is_kbd || events.is_empty() {
            continue;
        }

        let target = if is_ajazz { &mut exact } else { &mut fallback };
        target.event_names.extend(events);
        if let Some(name) = input_name {
            target.input_names.push(name);
        }
    }

    if !exact.event_names.is_empty() {
        exact
    } else {
        fallback
    }
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_usb_irq_total(interrupts: &str) -> u64 {
    let mut total: u64 = 0;

    for line in interrupts.lines() {
        let lower = line.to_ascii_lowercase();
        if !USB_HCD_TOKENS.iter().any(|token| lower.contains(token)) {
            continue;
        }

        let Some((_, rest)) = line.split_once(':') else {
            continue;
        };

        for field in rest.split_whitespace() {
            match field.parse::<u64>() {
                Ok(count) => total = total.saturating_add(count),
                Err(_) => break,
            }
        }
    }

    total
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn is_keyboard_wait_channel(wchan: &str) -> bool {
    let trimmed = wchan.trim();
    INPUT_WAIT_CHANNELS.contains(&trimmed)
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn is_sleeping_stat(stat: &str) -> bool {
    let Some((_, tail)) = stat.rsplit_once(')') else {
        return false;
    };
    matches!(tail.split_whitespace().next(), Some("S"))
}

#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_led_brightness(text: &str) -> bool {
    text.trim().parse::<u32>().is_ok_and(|value| value > 0)
}

#[cfg(target_os = "linux")]
fn read_led_state(input_names: &[String], suffix: &str) -> bool {
    let Ok(entries) = fs::read_dir(SYS_CLASS_LEDS) else {
        return false;
    };

    let mut fallback = None;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if !name_str.ends_with(suffix) {
            continue;
        }

        let brightness_path = entry.path().join("brightness");
        let Ok(raw) = fs::read_to_string(brightness_path) else {
            continue;
        };
        let state = parse_led_brightness(&raw);

        if input_names
            .iter()
            .any(|prefix| name_str.starts_with(prefix))
        {
            return state;
        }
        if fallback.is_none() {
            fallback = Some(state);
        }
    }

    fallback.unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn inspect_process_fds(proc_dir: &Path, event_paths: &HashSet<String>) -> (bool, bool) {
    let Ok(fd_entries) = fs::read_dir(proc_dir.join("fd")) else {
        return (false, false);
    };

    let mut has_evdev = false;
    let mut has_tty_stdin = false;

    for fd_entry in fd_entries.flatten() {
        let Ok(target) = fs::read_link(fd_entry.path()) else {
            continue;
        };
        let Some(target_str) = target.to_str() else {
            continue;
        };

        if event_paths.contains(target_str) {
            has_evdev = true;
        }
        if fd_entry.file_name() == "0"
            && (target_str.starts_with(DEV_TTY_PREFIX) || target_str.starts_with(DEV_PTS_PREFIX))
        {
            has_tty_stdin = true;
        }
        if has_evdev && has_tty_stdin {
            break;
        }
    }

    (has_evdev, has_tty_stdin)
}

#[cfg(target_os = "linux")]
fn count_evdev_readers(nodes: &KeyboardInputNodes) -> u32 {
    let self_pid = std::process::id();
    let event_paths: HashSet<String> = nodes
        .event_names
        .iter()
        .map(|ev| format!("{DEV_INPUT_PREFIX}{ev}"))
        .collect();
    let Ok(entries) = fs::read_dir(PROC_ROOT) else {
        return 0;
    };

    let mut readers: u32 = 0;
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        if pid == self_pid {
            continue;
        }
        let (has_evdev, _) = inspect_process_fds(&entry.path(), &event_paths);
        if has_evdev {
            readers = readers.saturating_add(1);
        }
    }
    readers
}

#[cfg(target_os = "linux")]
pub(crate) fn overlay_device_indicators(diag: &mut InputDiag) {
    let nodes = fs::read_to_string(PROC_INPUT_DEVICES)
        .map(|text| parse_keyboard_input_nodes(&text))
        .unwrap_or_default();

    diag.evdev_readers = count_evdev_readers(&nodes);

    if let Ok(interrupts) = fs::read_to_string(PROC_INTERRUPTS) {
        diag.usb_irq_total = parse_usb_irq_total(&interrupts);
    }

    diag.caps_lock = read_led_state(&nodes.input_names, LED_CAPSLOCK_SUFFIX);
    diag.num_lock = read_led_state(&nodes.input_names, LED_NUMLOCK_SUFFIX);
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn overlay_device_indicators(_diag: &mut InputDiag) {}

/// Headless fallback when running on Linux without `/dev/ajazz_display`.
#[cfg(target_os = "linux")]
pub(crate) fn fallback_scan_waiters(diag: &mut InputDiag) {
    let nodes = fs::read_to_string(PROC_INPUT_DEVICES)
        .map(|text| parse_keyboard_input_nodes(&text))
        .unwrap_or_default();
    let self_pid = std::process::id();
    let event_paths: HashSet<String> = nodes
        .event_names
        .iter()
        .map(|ev| format!("{DEV_INPUT_PREFIX}{ev}"))
        .collect();
    let Ok(entries) = fs::read_dir(PROC_ROOT) else {
        return;
    };

    let mut pids = Vec::new();
    let mut evdev_cnt: u32 = 0;
    let mut tty_cnt: u32 = 0;

    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        if pid == self_pid {
            continue;
        }
        let proc_dir = entry.path();
        let (has_evdev, has_tty_stdin) = inspect_process_fds(&proc_dir, &event_paths);
        if !has_evdev && !has_tty_stdin {
            continue;
        }
        let stat_ok = fs::read_to_string(proc_dir.join("stat"))
            .map(|s| is_sleeping_stat(&s))
            .unwrap_or(false);
        if !stat_ok {
            continue;
        }
        let waiting = fs::read_to_string(proc_dir.join("wchan"))
            .map(|w| is_keyboard_wait_channel(&w))
            .unwrap_or(false);
        if !waiting {
            continue;
        }

        if has_evdev {
            evdev_cnt = evdev_cnt.saturating_add(1);
        } else {
            tty_cnt = tty_cnt.saturating_add(1);
        }
        pids.push(pid);
    }

    pids.sort_unstable();
    diag.waiters_count = evdev_cnt.saturating_add(tty_cnt);
    diag.evdev_waiters = evdev_cnt;
    diag.tty_waiters = tty_cnt;
    for (slot, pid) in diag.waiter_pids.iter_mut().zip(pids.into_iter().take(AJAZZ_MAX_WAITER_PIDS)) {
        *slot = pid;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_ajazz_keyboard_handlers_over_generic_kbd() {
        let sample = "\
I: Bus=0011 Vendor=0001 Product=0001 Version=ab41
N: Name=\"AT Translated Set 2 keyboard\"
S: Sysfs=/devices/platform/i8042/serio0/input/input0
H: Handlers=sysrq kbd leds event0

I: Bus=0003 Vendor=05ac Product=024f Version=0111
N: Name=\"Ajazz AK832 Pro\"
S: Sysfs=/devices/pci0000:00/0000:00:14.0/usb1/1-4/1-4:1.0/0003:05AC:024F.0001/input/input7
H: Handlers=sysrq kbd leds event9
";
        let nodes = parse_keyboard_input_nodes(sample);
        assert_eq!(nodes.event_names, vec!["event9"]);
        assert_eq!(nodes.input_names, vec!["input7"]);
    }

    #[test]
    fn sums_usb_host_controller_interrupts_across_cpus() {
        let sample = "\
           CPU0       CPU1       CPU2       CPU3
 16:        100        200        300        400  IR-IO-APIC   16-fasteoi   i801_smbus
 28:       1200       3400        500        900  IR-PCI-MSI 327680-edge      xhci_hcd
 29:         10         20         30         40  IR-PCI-MSI 327681-edge      ehci_hcd:usb1
";
        assert_eq!(parse_usb_irq_total(sample), 6100);
    }

    #[test]
    fn recognizes_input_wait_channels_and_sleeping_stat() {
        assert!(is_keyboard_wait_channel("evdev_read\n"));
        assert!(is_keyboard_wait_channel("n_tty_read"));
        assert!(is_keyboard_wait_channel("ep_poll"));
        assert!(!is_keyboard_wait_channel("futex_wait_queue"));

        assert!(is_sleeping_stat("1420 (reader) S 1000 1420 1000 0 -1"));
        assert!(!is_sleeping_stat("1422 (busy) R 1000 1422 1000"));
    }

    #[test]
    fn parses_led_brightness() {
        assert!(parse_led_brightness("1\n"));
        assert!(!parse_led_brightness("0\n"));
        assert!(!parse_led_brightness(""));
    }
}
