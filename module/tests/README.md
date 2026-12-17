# Тесты и бенчмарк модуля `ajazz_display`

Набор интеграционных тестов на базе `unittest` и бенчмарк задержки пробуждения для символьного устройства `/dev/ajazz_display`.

## Сценарии

| Файл | Назначение | Проверка |
|---|---|---|
| `test_sync_time.py` | Отправка команды `AJAZZ_CMD_SET_TIME` (`0x03`) с `struct ajazz_time_payload` (`8` Б) для синхронизации ЧРВ | Интерактивно `(y/n)` |
| `test_put_frame.py` | Отправка тестового кадра `AJAZZ_CMD_FRAME_RAW` (`0x01`, `160x96` RGB565, `30 720` Б) из `assets/` | Интерактивно `(y/n)` |
| `test_input_diag.py` | Проверка `read()` (`144` Б `struct ajazz_input_diag`): регистрация `PID` ожидающего читателя PTY и фиксация задержки пробуждения | Автоматически |
| `bench_kbd_waiters.py` | Замер задержки пробуждения обслуженных и голодающих читателей при росте числа ожидающих процессов $N$ | Выгрузка в CSV |

## Запуск

Все тесты:

```bash
sudo python3 module/tests/run.py
NON_INTERACTIVE=1 sudo python3 module/tests/run.py
```

Отдельные тесты и бенчмарк:

```bash
sudo python3 module/tests/test_input_diag.py
sudo python3 module/tests/test_put_frame.py
sudo python3 module/tests/test_sync_time.py
sudo python3 module/tests/bench_kbd_waiters.py --out rpz/scripts/waiter_latency.csv
```
