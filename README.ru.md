# MD Converters Desktop для Windows

[English](README.md#english) · **[Полное описание на русском](README.md#русский)** · [Руководство](docs/guide.ru.md)

Перетащите документ в окно, проверьте Markdown рядом с предварительным просмотром и сохраните результат. Для работы с файлами подключение к интернету не требуется.

**[Установить для Windows 11 x64](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.3/md-converters-rust-1.0.3-setup-x64.exe)** · **[Скачать ZIP для Windows 11 x64](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.3/md-converters-rust-1.0.3-windows-x64.zip)** · [Проверить загрузку](docs/guide.ru.md#проверка-загрузки) · [Установить через npm](README.md#установка-за-две-команды)

Установщик и программа без цифровой подписи. Сверьте контрольную сумму перед запуском. Откройте установщик, выберите русский язык и нажмите **Далее**. Отметьте нужные ярлыки для рабочего стола и меню «Пуск». Нажмите **Далее**, **Установить** и **Завершить**. В следующий раз запустите программу с помощью ярлыка.

Для запуска без установки распакуйте ZIP и откройте `md-converters-rust.exe`. Окно использует [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/#download). Нажмите **RU**, затем **Открыть пример**. Клавиша **F1** открывает справку.

**Уже выполнили `npm i md-converters-rust`?** Откройте папку проекта в Проводнике и дважды щёлкните по `node_modules\md-converters-rust\native\md-converters-rust.exe`. Для запуска из PowerShell в той же папке выполните команду.

```powershell
.\node_modules\.bin\md-converters-rust.cmd
```

При локальной установке программа запуска находится в папке `node_modules\.bin` проекта. Если этой папки нет в `PATH`, PowerShell не найдёт команду по короткому имени. Для запуска по имени из любой папки [установите пакет глобально](README.md#установка-за-две-команды).

[Как создать ярлыки на рабочем столе и в меню «Пуск»](docs/guide.ru.md#как-запустить-программу)

![Редактор Markdown и предварительный просмотр](docs/screenshots/workspace-ru.png)

## Поддерживаемые форматы

[Список 28 расширений](README.md#поддерживаемые-форматы) включает PDF с текстовым слоем, Word, Excel, PowerPoint, HTML, книги, письма и архивы. [Что проверить в результате](docs/guide.ru.md#что-проверить-в-результате) · [Ограничения](docs/guide.ru.md#ограничения)
