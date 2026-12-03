use ajazz_utility::app::UtilityApp;
use ajazz_utility::config::Config;
use ajazz_utility::device::{DeviceError, KeyboardDevice, ProcfsTelemetryClient, Writer};
use ajazz_utility::protocol::abi::{
    AJAZZ_USER_PACKET_MAGIC, DISPLAY_FRAME_SIZE, DISPLAY_HEIGHT, DISPLAY_WIDTH,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// In-memory writer to capture packets sent by `KeyboardDevice`.
#[derive(Clone, Default)]
struct CapturingWriter {
    buffer: Arc<Mutex<Vec<u8>>>,
}

impl Writer for CapturingWriter {
    fn write(&mut self, packet: &[u8]) -> Result<(), DeviceError> {
        self.buffer.lock().unwrap().extend_from_slice(packet);
        Ok(())
    }
}

#[test]
fn test_solid_green_background_pipeline() {
    let toml_config = r#"
[device]
path = "/dev/ajazz_display"
headless = true

[time_sync]
on_startup = false
interval_hours = 24

[display]
update_interval_sec = 1
current_page = "dashboard"

[display.theme]
background_rgb = [0, 255, 0]
text_primary_rgb = [0, 255, 0]
accent_rgb = [0, 255, 0]
warning_rgb = [0, 255, 0]
critical_rgb = [0, 255, 0]

[[display.pages]]
id = "dashboard"
name = "System Dashboard"
enabled = true
"#;

    let config: Config = toml::from_str(toml_config).expect("valid TOML config");
    assert_eq!(config.display.theme.background_rgb, [0, 255, 0]);

    let captured_stream = Arc::new(Mutex::new(Vec::new()));
    let writer = CapturingWriter {
        buffer: captured_stream.clone(),
    };

    let keyboard = KeyboardDevice::new(Box::new(ProcfsTelemetryClient), Box::new(writer));

    let mut app = UtilityApp::with_device(config, PathBuf::from("nonexistent.toml"), keyboard)
        .expect("UtilityApp initialization");

    app.dispatch_tick().expect("dispatch tick succeeds");

    let bytes = captured_stream.lock().unwrap().clone();

    const HEADER_LEN: usize = 8;
    const EXPECTED_TOTAL_LEN: usize = HEADER_LEN + DISPLAY_FRAME_SIZE;
    assert_eq!(
        bytes.len(),
        EXPECTED_TOTAL_LEN,
        "Total byte stream length must be exactly 30,728 bytes (8B header + 30,720B frame)"
    );

    let magic = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
    assert_eq!(
        magic, AJAZZ_USER_PACKET_MAGIC,
        "Packet magic must be 0x414A5A50 ('AJZP')"
    );

    let cmd = u16::from_le_bytes(bytes[4..6].try_into().unwrap());
    assert_eq!(cmd, 0x01, "Packet command must be 0x01 (FrameRaw)");

    let payload_len = u16::from_le_bytes(bytes[6..8].try_into().unwrap());
    assert_eq!(
        payload_len as usize, DISPLAY_FRAME_SIZE,
        "Packet payload_len must be 30720"
    );

    // Solid green (0,255,0) is 0x07E0; LE bytes are [0xE0, 0x07].
    let payload = &bytes[HEADER_LEN..];
    assert_eq!(payload.len(), DISPLAY_FRAME_SIZE);

    let num_pixels = (DISPLAY_WIDTH * DISPLAY_HEIGHT) as usize;
    assert_eq!(num_pixels, 15360);

    for (idx, chunk) in payload.chunks_exact(2).enumerate() {
        let pixel_le = u16::from_le_bytes([chunk[0], chunk[1]]);
        assert_eq!(
            pixel_le, 0x07E0,
            "Pixel at index {idx} must be solid green 0x07E0 (bytes [0xE0, 0x07]), got 0x{pixel_le:04X}"
        );
        assert_eq!(
            chunk,
            &[0xE0, 0x07],
            "LE byte sequence must be [0xE0, 0x07]"
        );
    }
}
