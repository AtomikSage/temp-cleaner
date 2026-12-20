# Temp Cleaner

Cleans temporary files and Windows caches. Web interface on localhost.

**Two implementations:** Python (`python/`) and a Rust single-exe with no dependencies (`rust/`, see Releases).

## Features
- categories: %TEMP%, C:\Windows\Temp, Prefetch, crash dumps, Windows logs;
- first calculates how much space will be freed; cleans only the checked categories;
- locked files are skipped (nothing will break);
- **auto-shutdown**: close the tab and the process exits after ~15 seconds;
- the Rust version **requests administrator rights by itself** (UAC prompt at launch) and runs with no console window.

## Run
- **Python**: `Запуск.bat` or double-click `python/temp_cleaner.py` → http://localhost:5032 (pure Python, no dependencies). System categories require administrator rights.
- **Rust**: download `temp_cleaner.exe` from Releases and double-click it — a UAC prompt will appear, then everything happens in the browser → http://localhost:5035.

## Build (Rust)
```powershell
cd rust
cargo build --release --target x86_64-pc-windows-gnu
```

---

# Temp Cleaner

Очистка временных файлов и кэшей Windows. Веб-интерфейс на localhost.

**Две реализации:** Python (`python/`) и Rust — один `.exe` без зависимостей (`rust/`, см. Releases).

## Возможности
- категории: %TEMP%, C:\Windows\Temp, Prefetch, дампы крашей, логи Windows;
- сначала считает, сколько освободится, чистит только отмеченные категории;
- заблокированные файлы пропускаются (ничего не сломается);
- **автовыключение**: закрыли вкладку — процесс завершается через ~15 секунд;
- Rust-версия **сама запрашивает права администратора** (UAC при запуске) и работает без консоли.

## Запуск
- **Python**: `Запуск.bat` или двойной клик по `python/temp_cleaner.py` → http://localhost:5032 (чистый Python, без зависимостей). Системные категории требуют прав администратора.
- **Rust**: скачайте `temp_cleaner.exe` из Releases и запустите — появится запрос UAC, дальше всё в браузере → http://localhost:5035.

## Сборка (Rust)
```powershell
cd rust
cargo build --release --target x86_64-pc-windows-gnu
```
