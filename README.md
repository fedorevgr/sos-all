# ajazz_display

Драйвер ОС Linux и пользовательская утилита для встроенного TFT-дисплея ($160 \times 96$, RGB565) и диагностики подсистемы ввода USB-клавиатуры **Ajazz AK832 Pro** (`VID:PID = 05ac:024f`, проводное подключение, 4 USB-интерфейса).

## Архитектура

Система разделена на два компонента:

- **Загружаемый модуль ядра (`module/`)** — привязывается к управляющему USB-интерфейсу `3` (`EP 0x00` Feature Reports), регистрирует монопольное символьное устройство `/dev/ajazz_display` (права `0600`), при открытии перехватывает у `usbhid` интерфейс данных `2` (`EP 0x03` OUT / `EP 0x84` IN) и возвращает его при закрытии. Через `kretprobe` на `n_tty_read()` / `evdev_read()` и точки трассировки `sched_wakeup` / `sched_switch` отслеживает процессы, ожидающие ввод с клавиатуры, и задержки пробуждения.
- **Пользовательская утилита (`utility/`)** — написана на Rust (`ajazz-utility`), считывает 144-байтовый диагностический пакет `struct ajazz_input_diag` из `/dev/ajazz_display`, дополняет его счётчиками USB-прерываний из `/proc/interrupts` и состоянием индикаторов из `/sys/class/leds`, формирует кадры `160x96` RGB565 (`30 720` Б) и синхронизирует встроенные ЧРВ клавиатуры.

## Структура репозитория

```text
Makefile          сборка модуля ядра (make), утилиты (make utility) и проверки (make check)
module/           исходный код загружаемого модуля ядра на C (main.c, display.c, input_diag.c, protocol.h)
module/tests/     интеграционные тесты и бенчмарк задержки пробуждения (bench_kbd_waiters.py)
utility/          пользовательская утилита ajazz-utility на Rust (рендеринг экранов, hot-reload TOML)
research/         скрипты и CSV-данные замеров длительности USB-операций
rpz/              исходники LaTeX и итоговый PDF расчётно-пояснительной записки (rpz/release/report.pdf)
```

## Интерфейс `/dev/ajazz_display`

| Операция | Поведение |
|---|---|
| `open()` | Возвращает `-ENODEV`, если клавиатура не подключена, и `-EBUSY`, если устройство уже открыто. При успехе временно отсоединяет `usbhid` от интерфейса `2`. |
| `read()` | Возвращает упакованную структуру `struct ajazz_input_diag` (`144` байта): счётчики ожидающих процессов (`waiters_count`, `evdev_waiters`, `tty_waiters`, `probe_missed`), отсортированный массив `waiter_pids[16]`, статистику задержек пробуждения (`wake_lat_*`, `wake_samples`) и пустых пробуждений (`retry_lat_*`, `retry_samples`). |
| `write()` | Принимает 8-байтовый заголовок `struct ajazz_user_packet` (`magic = 0x414A5A50`) + полезную нагрузку: `0x01` (`AJAZZ_CMD_FRAME_RAW`, `30 720` Б RGB565 LE) или `0x03` (`AJAZZ_CMD_SET_TIME`, `8` Б `struct ajazz_time_payload`). |
| `release()` | Освобождает интерфейс `2` и возвращает его драйверу `usbhid` через `device_attach()`. |

> Поддерживается только проводное подключение (4 USB-интерфейса). Беспроводной 2.4 ГГц приёмник с тем же `VID:PID` имеет 5 интерфейсов без 4096-байтового выходного отчёта и отклоняется в `ajazz_probe()`.

## Требования

- Linux с установленными заголовочными файлами текущего ядра (`linux-headers`) и `gcc` (для сборки модуля ядра; ядро должно поддерживать `CONFIG_KPROBES` и `CONFIG_TRACEPOINTS`).
- Rust toolchain (`cargo`, edition 2024) — для сборки `ajazz-utility`.
- Python 3 — для интеграционных тестов и бенчмарков (`module/tests/`).
- TeX Live (`latexmk`, `pdflatex`, `bibtex`, класс `bmstu`) — опционально, только для пересборки `rpz/`.

## Инструкция по сборке и запуску

### 1. Сборка и загрузка модуля ядра

```bash
make
sudo insmod build/ajazz_display.ko
```

Проверка инициализации в журнале ядра:

```bash
dmesg | grep ajazz_display
```

Ожидаемый вывод:

```text
ajazz_display 1-4:1.3: ajazz_display: control interface 3 bound; write 30720 bytes to /dev/ajazz_display for a frame
ajazz_display: input_diag ready (tty=1, evdev=1, wakeup_tp=1, switch_tp=1)
ajazz_display: /dev/ajazz_display ready
```

Выгрузка модуля:

```bash
sudo rmmod ajazz_display
```

### 2. Сборка и запуск пользовательской утилиты

```bash
make utility
```

Собранный бинарный файл располагается в `utility/target/release/ajazz-utility`.

Запуск с настройками по умолчанию (устройство `/dev/ajazz_display`, страница `waiters`, обновление раз в секунду):

```bash
sudo ./utility/target/release/ajazz-utility
```

Запуск с явным конфигурационным файлом (поддерживается горячее перечитывание TOML без перезапуска):

```bash
sudo ./utility/target/release/ajazz-utility /etc/ajazz/config.toml
```

Доступные флаги и переменные окружения:

- `<CONFIG>` или `AJAZZ_CONFIG` — путь к TOML-конфигурации (по умолчанию `/etc/ajazz/config.toml`).
- `-1`, `--once` — выполнить один цикл чтения диагностики, отрисовки и отправки кадра и завершить работу.
- `-H`, `--headless` или `AJAZZ_HEADLESS=1` — режим без физического устройства: сохраняет кадр в BMP (`output_image`) вместо записи в `/dev/ajazz_display`.
- `RUST_LOG=debug` — уровень логирования (`env_logger`, по умолчанию `info`).

Пример конфигурации `/etc/ajazz/config.toml`:

```toml
[device]
path = "/dev/ajazz_display"
headless = false
output_image = "output.bmp"

[time_sync]
on_startup = true
interval_hours = 1

[display]
update_interval_sec = 2
# Доступные страницы: "waiters" (список PID и задержки), "keyboard" (TTY/Evdev, IRQ, Caps/Num)
current_page = "waiters"

[display.theme]
background_rgb = [16, 18, 26]
text_primary_rgb = [240, 242, 245]
accent_rgb = [0, 230, 118]
warning_rgb = [255, 179, 0]
critical_rgb = [255, 59, 48]
```

Если после отправки кадра на экране клавиатуры отображаются штатные часы, переключите страницу на самой клавиатуре комбинацией `Fn + Del` (или `Fn + Ins`).

### 3. Тестирование и замеры

Автоматические проверки без подключения клавиатуры (синтаксис Python-тестов и 33 unit-теста Rust):

```bash
make check
```

Интеграционные тесты на загруженном модуле и подключённой клавиатуре:

```bash
sudo python3 module/tests/run.py
# Без интерактивных подтверждений (y/n):
NON_INTERACTIVE=1 sudo python3 module/tests/run.py
```

Замер зависимости задержки пробуждения от числа ожидающих процессов $N$:

```bash
sudo python3 module/tests/bench_kbd_waiters.py --out rpz/scripts/waiter_latency.csv
python3 rpz/scripts/plot_waiter_latency.py rpz/scripts/waiter_latency.csv rpz/inc/img/03_waiter_latency.pdf
```

### 4. Сборка расчётно-пояснительной записки

```bash
cd rpz && make report   # итоговый файл: rpz/release/report.pdf
cd rpz && make task     # задание: rpz/release/task.pdf
```

## Основные результаты замеров

Проверено на стенде Arch Linux (ядро `7.2.3`, AMD Ryzen 8700K, клавиатура Ajazz AK832 Pro, USB 2.0 Full-Speed):

- Выгрузка статического кадра (`30 728` Б, 8 фрагментов по `4096` Б): `1313,96 ± 2,44` мс ($n = 90$).
- Синхронизация встроенных ЧРВ (`16` Б): `262,09 ± 2,48` мс ($n = 90$).
- Задержка пробуждения при числе конкурирующих ожидающих процессов $N \in [1, 80]$:
  - обслуженные читатели (`sched_wakeup` → возврат `n_tty_read`): среднее `2,7–6,1` мкс, пик `≤ 50` мкс;
  - пустые пробуждения (`sched_wakeup` → `sched_switch`): среднее `5,0–7,6` мкс, пик до `99` мкс;
  - пропущенных срабатываний проб: `probe_missed = 0`.
