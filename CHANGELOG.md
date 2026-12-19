# Changes

## 1.0.3

- Install for your Windows account and choose shortcuts in Start, on the desktop or both. The portable ZIP and npm launcher are still available.
- If a combined Markdown file is too large or cannot be saved, the message stays on screen. You can still save the documents separately.
- Updated PDF text extraction and removed the unmaintained `ttf-parser` dependency.
- The release tools now support Authenticode signing. The installer and app in 1.0.3 are unsigned.

### По-русски

- Установите программу для своей учётной записи Windows. Выберите ярлыки в меню «Пуск», на рабочем столе или в обоих местах. Можно по-прежнему использовать ZIP или npm.
- Если общий файл Markdown слишком большой или его не удалось записать, причина остаётся на экране. Документы можно сохранить по отдельности.
- Обновили обработку текста PDF и убрали библиотеку `ttf-parser`, которую перестали поддерживать.
- При подготовке выпуска теперь можно подписать программу и установщик через Authenticode. Версия 1.0.3 выходит без цифровой подписи.

## 1.0.2

- The highlighted button shows how many Markdown files are ready to save. Check the destination below it or click the folder to change it before writing.
- Select the error count to visit each affected file. If an individual document fails to save, the message stays above its preview.
- The startup instructions cover local and global npm installs, desktop shortcuts and the Start menu.

### По-русски

- На выделенной кнопке видно, сколько файлов Markdown можно сохранить. Под ней указана папка. Нажмите на неё, чтобы выбрать другую до записи.
- По счётчику ошибок можно перейти к каждому проблемному файлу. Если не удалось сохранить отдельный документ, объяснение останется над текстом.
- В инструкциях появился запуск после локальной и глобальной установки через npm, а также создание ярлыков на рабочем столе и в меню «Пуск».

## 1.0.1

- The npm archive now has a single [README](README.md). English comes first, with the [Russian guide](README.md#русский) below. The package description and keywords identify the supported document formats.
- The guide shows the Windows app, how to install by package name, how to open the ZIP and how to check a conversion against a sample. For npm 12, install the downloaded archive locally if installing by URL fails.
- The release checks reject competing README files and verify the language order. Document conversion is unchanged.

### Изменения в 1.0.1

- В архиве npm остался один [README](README.md). Сначала идёт английское описание, затем [русское](README.md#русский). В описание пакета и ключевые слова добавлены названия форматов.
- В инструкции есть снимки окна, установка по имени пакета, запуск из ZIP и учебный пример. Для npm 12 описана установка из скачанного архива на случай ошибки при установке по ссылке.
- При сборке проверяются количество файлов README и порядок языков. Логика преобразования документов осталась прежней.

## 1.0.0

First public Windows x64 release of MD Converters Desktop, developed from the Listok prototype.

- Convert files from the desktop, paste a note or open a sample lesson. The [format list](README.md#supported-inputs) covers 28 file extensions.
- Edit Markdown beside its preview. Save documents separately or combine the queue into one numbered Markdown file. Existing file names get a numeric suffix.
- English is the default when no language preference is saved. Select **RU** to switch to Russian. The app remembers the language, theme and metadata choice. Older Listok preferences still work.
- Review conversion errors, retry files after a correction and read the built-in guide with F1.
- Choose the portable ZIP or the separate `md-converters-rust` npm launcher. Both include the same executable, license texts and a CycloneDX component inventory. Version 1.0.0 is unsigned.

See [known limits](docs/guide.md#limits), including text-only PDF conversion, preview size and export limits.

### Изменения в 1.0.0

Первый публичный выпуск MD Converters Desktop для Windows x64 на основе прототипа «Листок».

- Поддерживаются файлы с [28 расширениями](README.ru.md#поддерживаемые-форматы), текст из буфера обмена и учебный пример.
- Markdown можно редактировать рядом с предпросмотром. Результаты сохраняются отдельно или в общем файле с нумерацией. При совпадении имён программа добавляет номер.
- Если язык ещё не выбран, программа откроется на английском. Кнопка **RU** включает русский. Настройки языка, темы и метаданных сохраняются. Прежние настройки «Листка» совместимы.
- После исправления файла можно повторить преобразование. Справка открывается по F1.
- В ZIP и npm-пакете `md-converters-rust` один и тот же EXE, тексты лицензий и перечень компонентов CycloneDX. Исполняемый файл версии 1.0.0 без цифровой подписи.

[Ограничения](docs/guide.ru.md#ограничения) и [проверка результата](docs/guide.ru.md#что-проверить-в-результате)
