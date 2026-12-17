# ajazz-utility

Пользовательская утилита на Rust для работы с символьным устройством `/dev/ajazz_display` загружаемого модуля ядра `ajazz_display`.

## Функции

- Чтение 144-байтового пакета диагностики подсистемы ввода `struct ajazz_input_diag` через `read()`.
- Чтение счётчиков прерываний USB (`/proc/interrupts`) и состояния индикаторов клавиатуры (`/sys/class/leds`).
- Растеризация экранов `160x96` и квантование в RGB565 LE (`30 720` Б):
  - `waiters` — число ожидающих процессов, средняя/максимальная задержка пробуждения и отсортированный список `PID`;
  - `keyboard` — число ожидающих в `TTY`/`evdev`, задержка пробуждения, частота IRQ USB, состояние `Caps Lock` и `Num Lock`.
- Передача кадров (`AJAZZ_CMD_FRAME_RAW`) и синхронизация встроенных ЧРВ (`AJAZZ_CMD_SET_TIME`) через `write()`.
- Автоматическое перечитывание TOML-конфигурации без перезапуска.

## Сборка и запуск

```bash
cargo build --release
sudo ./target/release/ajazz-utility /etc/ajazz/config.toml
```

Проверка без физического устройства (рендерит один кадр в `output.bmp`):

```bash
cargo run -- --headless --once
```

Запуск unit-тестов:

```bash
cargo test
```
