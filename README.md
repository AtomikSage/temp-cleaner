# Temp Cleaner

Cleans temporary files and Windows caches. Web interface on localhost, pure Python with no dependencies.

## Features
- categories: %TEMP%, C:\Windows\Temp, Prefetch, crash dumps, Windows logs;
- first calculates how much space will be freed; cleans only the checked categories;
- locked files are skipped (nothing will break);
- **auto-shutdown**: close the tab and the process exits after ~15 seconds.

## Run
`Запуск.bat` or double-click `temp_cleaner.py` → http://localhost:5032. System categories require administrator rights.

---

# Temp Cleaner

Очистка временных файлов и кэшей Windows. Веб-интерфейс на localhost, чистый Python без зависимостей.

## Возможности
- категории: %TEMP%, C:\Windows\Temp, Prefetch, дампы крашей, логи Windows;
- сначала считает, сколько освободится, чистит только отмеченные категории;
- заблокированные файлы пропускаются (ничего не сломается);
- **автовыключение**: закрыли вкладку — процесс завершается через ~15 секунд.

## Запуск
`Запуск.bat` или двойной клик по `temp_cleaner.py` → http://localhost:5032. Системные категории требуют прав администратора.