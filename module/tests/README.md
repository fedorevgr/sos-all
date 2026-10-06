# ajazz_display Kernel Module Tests

Test suite for `/dev/ajazz_display` driver using Python's standard `unittest` framework.

## Test Scenarios

| ID | Scenario | Test Case | Description | Verification |
|---|---|---|---|---|
| **TC-01** | **SyncTime** | `test_sync_time.py` | Sends `AjazzUserPacket` (`cmd = 0x03`) with `AjazzTimePayload` (8 bytes). Verifies RTC hardware time synchronization. | Interactive `(y/n)` |
| **TC-02** | **PutFrame** | `test_put_frame.py` | Sends `AjazzUserPacket` (`cmd = 0x01`) with 128×128 RGB565 frame (32 KB) from `assets/pattern_128x128.rgb565`. Verifies TFT panel display geometry. | Interactive `(y/n)` |

## Directory Structure

* `base.py` — Base test class `BaseDeviceTest(unittest.TestCase)` providing packet framing, device I/O helpers, and interactive confirmation prompt.
* `test_sync_time.py` — Test case for TC-01 (SyncTime).
* `test_put_frame.py` — Test case for TC-02 (PutFrame).
* `run.py` — Test suite runner using `unittest.TestLoader().discover()`.
* `assets/` — Reference test images and raw binary buffers:
  * `reference/pattern_128x128.bmp` — Visual BMP reference for 128×128 test pattern (1px border, diagonal, colored corners).
  * `pattern_128x128.rgb565` — Binary RGB565 buffer (32,768 bytes) sent by `test_put_frame.py`.
  * `reference/pattern_160x96.bmp` — Visual BMP reference for 160×96 test pattern with padding.
  * `pattern_160x96.rgb565` — Binary RGB565 buffer for panel geometry testing.

## Running Tests

### Run all tests:
```bash
sudo python3 module/tests/run.py
```

### Run individual tests:
```bash
sudo python3 module/tests/test_sync_time.py
sudo python3 module/tests/test_put_frame.py
```

### Non-interactive execution:
To skip operator prompts (e.g. in automated test pipelines):
```bash
NON_INTERACTIVE=1 sudo python3 module/tests/run.py
```
