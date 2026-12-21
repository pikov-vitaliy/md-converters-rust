# md-converters-rust · PDF, Word, Excel and PowerPoint to Markdown for Windows

**English** · [Русский](#русский)

[![npm version](https://img.shields.io/npm/v/md-converters-rust.svg)](https://www.npmjs.com/package/md-converters-rust)
[![Windows build](https://github.com/pikov-vitaliy/md-converters-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/pikov-vitaliy/md-converters-rust/actions/workflows/ci.yml)
[![License MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/LICENSE)

## English

**MD Converters Desktop** converts documents to Markdown on your PC. Review the text beside a live preview, then save one `.md` per document or combine a folder into one file.

**[Install 1.0.4 for Windows 11 x64](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.4/md-converters-rust-1.0.4-setup-x64.exe)** · **[Portable ZIP](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.4/md-converters-rust-1.0.4-windows-x64.zip)** · [Install with npm](#install-in-two-commands) · [User guide](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/guide.md) · [Release files and checksums](https://github.com/pikov-vitaliy/md-converters-rust/releases/tag/v1.0.4)

**Start from the desktop or Start menu.** Open `md-converters-rust-1.0.4-setup-x64.exe`. Choose your language and select **Next**. Choose your shortcuts, then select **Next**, **Install** and **Finish**. Next time, open **MD Converters Desktop** from your shortcut. Setup installs for your account without administrator rights. Both the installer and the app are unsigned. [Check the download](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/guide.md#verify-a-download) before running it.

**Prefer the ZIP?** Extract the whole archive and double-click `md-converters-rust.exe`.

**Already ran `npm i md-converters-rust`?** Open your project in File Explorer and double-click `node_modules\md-converters-rust\native\md-converters-rust.exe`. To launch from PowerShell in that same folder, run

```powershell
.\node_modules\.bin\md-converters-rust.cmd
```

A local install puts the launcher in the project’s `node_modules\.bin` folder. PowerShell cannot find it by name alone unless that folder is on `PATH`. For a command you can use from any folder, [install globally](#install-in-two-commands).

Use the result in Obsidian, check it into Git or give an AI assistant a reference document. Conversion runs locally. You can try it offline with the built-in lesson plan.

To change the shortcuts, run Setup again. To uninstall, find **MD Converters Desktop** in Windows **Settings**, under **Apps** and **Installed apps**.

## Run the portable app

You can copy the extracted folder to another Windows 11 x64 PC. You don't need Rust, Node.js, Python or Microsoft Office for the portable app.

The window uses [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download). If Windows reports it missing, install the Evergreen Runtime. The executable is unsigned. [Verify your download](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/guide.md#verify-a-download) against the [release checksums](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.4/SHA256SUMS.txt).

## Install in two commands

If you use npm, open PowerShell on Windows 11 x64 with [64-bit Node.js 22 or later](https://nodejs.org/).

```powershell
npm.cmd install --global md-converters-rust
md-converters-rust.cmd
```

The second command opens the desktop app. Check the version in the lower-right corner. If npm still offers an earlier version, use the ZIP above for 1.0.4. The [npm package](https://www.npmjs.com/package/md-converters-rust) includes the executable. It has no install scripts, runtime npm dependencies or first-run download of the app.

If PowerShell cannot find `md-converters-rust.cmd` after the **global** install, open a new PowerShell window. If the command is still missing, run `npm.cmd prefix -g` and open `md-converters-rust.cmd` in the folder it prints. [Create desktop and Start menu shortcuts](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/guide.md#start-the-app).

To open a file or folder directly, pass its path. Quote paths that contain spaces.

```powershell
md-converters-rust.cmd ".\Course notes" ".\Report.pdf"
```

For terminal conversion or a browser window, see [md-converters](https://github.com/pikov-vitaliy/md-converters). You can install both packages on the same PC. They use different command names.

![MD Converters Desktop with three documents in the queue, a Markdown editor and a preview of the lesson plan](https://raw.githubusercontent.com/pikov-vitaliy/md-converters-rust/main/docs/screenshots/workspace-en.png)

## Try a conversion

### Convert a folder

Choose **Add folder**, wait for the queue to finish and check **Save to**. Use **Change** to put all results in one folder. Otherwise each file goes next to its original.

- The highlighted button shows how many files are still to save. If 34 of 38 PDFs are ready, **Save 34 .md files** creates one file per ready document. The other four stay in the queue.
- Select **Errors: 4** or press **F8** to see what happened to each file. If conversion failed, fix the source and choose **Retry**. With the same folder and settings, you can save just the new result.
- If a file failed to save, the converted text stays in the app. Follow the message above the preview and save again. If you choose a different folder, check the button count first. You can save the earlier results there too.

### Try one document

1. Choose **Try an example**. Press **Ctrl+3** for **Split**. The Markdown is on the left and the rendered document is on the right.
2. Change the first line to `# My first document`. Watch the heading change in the preview.
3. Press **Ctrl+Shift+S** and save a copy. For a file you dropped in, **Save .md** writes next to the original by default. If `Report.md` exists, the app creates `Report (2).md`.

The [sample HTML](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/examples/practice.html) produces this [Markdown](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/practice.md). The table below shows the result before editing.

```markdown
## Lesson plan

| Activity     | Task               | Time   |
| ------------ | ------------------ | ------ |
| Introduction | Open a document    | 5 min  |
| Practice     | Edit the heading   | 15 min |
| Review       | Compare both views | 10 min |
```

Press **F1** for help. English is the default. **RU** switches to Russian and **EN** switches back. The app remembers your choice, including preferences saved under the app’s earlier name, Listok. Changing the language leaves open documents and edits intact.

![Markdown and the rendered lesson plan side by side in the dark theme](https://raw.githubusercontent.com/pikov-vitaliy/md-converters-rust/main/docs/screenshots/dark-en.png)

## Supported inputs

The app recognizes 28 file extensions. **Paste text** also accepts a note or existing Markdown.

| File type | Extensions |
| --- | --- |
| Documents and presentations | PDF, DOCX, ODT, PPTX |
| Spreadsheets and tables | XLSX, XLSM, XLS, XLSB, ODS, CSV, TSV |
| Saved web pages and books | HTML, HTM, XHTML, EPUB |
| Text, data and notebooks | TXT, MD, MARKDOWN, JSON, IPYNB, XML, RSS, ATOM |
| Email | EML, MSG |
| Archives | ZIP, TAR, 7Z |

**PDF to Markdown** requires selectable text. Run OCR on scans first. Check columns and tables in the preview. The app reads saved spreadsheet values without recalculating formulas. It skips nested archives, images, email attachments, comments, and Word headers and footers. It does not run macros or fetch web pages by URL.

## Combine documents for an AI assistant

Drop a folder containing a report, slides and notes into the window. The app reads supported files at the top level. Review each conversion, then choose **Combine into one…**. Each section starts with a number and the source file name. The export follows queue order and includes your edits.

At least two documents must be ready. If a file fails, correct it and choose **Retry**, or remove it from the queue. Combining leaves unsaved edits marked on the individual documents.

If the combined file exceeds 6 MiB, including headings, the explanation stays at the top of the document pane. Save separate files or combine smaller groups. If Windows cannot write the file, try a different name or a writable folder.

The queue holds up to 100 items and 96 MiB of converted text. Each input can be up to 48 MiB. A single export, including headings and metadata, can be up to 6 MiB. See [format notes and limits](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/guide.md#limits).

## Local data and privacy

No AI account or API key is required. The app does not upload documents to an AI service. Preview blocks external images and document links. Review saved text, links and file names before sharing. Windows clipboard history and synced folders follow your system settings.

Save any work before closing. The queue lasts for the current session. Preferences live in `%LOCALAPPDATA%\Listok\settings.json`. WebView2 uses the `View` subfolder. Earlier Listok builds share this location.

## Troubleshooting and removal

- **An excerpt appears in the editor.** Results over 160,000 UTF-8 bytes open as read-only excerpts. Saving and copying use the full text.
- **npm 12 reports `EALLOWREMOTE` for a URL.** Install by name above, or download the [1.0.4 package](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.4/md-converters-rust-1.0.4.tgz) without unpacking it. Compare its SHA-256 with [SHA256SUMS.txt](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.4/SHA256SUMS.txt). In the download folder, run `npm.cmd install --global --ignore-scripts ".\md-converters-rust-1.0.4.tgz"`.
- **Update or remove.** Close the window. Run the install command again to get the current npm release, or run `npm.cmd uninstall --global md-converters-rust`. For a portable copy, keep your saved documents and remove the extracted app files.

## Author and project

**Vitaly Pikov** is the author and maintainer. **OpenAI Codex** is the co-author. The Windows application is written in Rust and uses Vitaly Pikov’s original MD Converters icon and logo.

[Build and test](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/development.md) · [Release process](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/releasing.md) · [Contributing](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/CONTRIBUTING.md) · [Report a security issue](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/SECURITY.md) · [Changes](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/CHANGELOG.md)

[MIT license](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/LICENSE) · [Third-party notices](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/THIRD-PARTY-NOTICES.md) · [CycloneDX software bill of materials](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.4/sbom.cdx.json)

---

## Русский

[English](#english) · **Русский**

**MD Converters Desktop** преобразует документы в Markdown на вашем компьютере. Сравните текст с предварительным просмотром и сохраните каждый документ в свой `.md` или соберите всю папку в один файл.

**[Установить 1.0.4 для Windows 11 x64](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.4/md-converters-rust-1.0.4-setup-x64.exe)** · **[ZIP без установки](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.4/md-converters-rust-1.0.4-windows-x64.zip)** · [Установка через npm](#установка-за-две-команды) · [Руководство](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/guide.ru.md) · [Файлы выпуска и контрольные суммы](https://github.com/pikov-vitaliy/md-converters-rust/releases/tag/v1.0.4)

**Запуск с рабочего стола или из меню «Пуск».** Откройте `md-converters-rust-1.0.4-setup-x64.exe`, выберите русский язык и нажмите **Далее**. Отметьте нужные ярлыки. Нажмите **Далее**, **Установить** и **Завершить**. В следующий раз откройте **MD Converters Desktop** с помощью выбранного ярлыка. Права администратора не нужны. Установщик и программа без цифровой подписи. Перед запуском [сверьте контрольную сумму](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/guide.ru.md#проверка-загрузки).

**Если выбрали ZIP**, распакуйте весь архив и дважды щёлкните по `md-converters-rust.exe`.

**Уже выполнили `npm i md-converters-rust`?** Откройте папку проекта в Проводнике и дважды щёлкните по `node_modules\md-converters-rust\native\md-converters-rust.exe`. Для запуска из PowerShell в той же папке выполните команду.

```powershell
.\node_modules\.bin\md-converters-rust.cmd
```

При локальной установке программа запуска находится в папке `node_modules\.bin` проекта. Если этой папки нет в `PATH`, PowerShell не найдёт команду по короткому имени. Для запуска по имени из любой папки [установите пакет глобально](#установка-за-две-команды).

Готовый текст можно открыть в Obsidian, добавить в Git или передать ИИ вместе с вопросом по материалам. Встроенный план занятия поможет попробовать программу без подключения к сети.

Чтобы изменить набор ярлыков, запустите установщик ещё раз. Для удаления откройте в параметрах Windows раздел **Приложения**, затем **Установленные приложения** и найдите **MD Converters Desktop**.

## Запуск из ZIP

Распакованную папку можно перенести на другой компьютер с Windows 11 x64. Устанавливать Rust, Node.js, Python или Microsoft Office для этой версии не нужно.

Для окна нужна среда [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download). Если Windows сообщает, что её нет, установите Evergreen Runtime. У EXE нет цифровой подписи. [Сверьте контрольную сумму](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/guide.ru.md#проверка-загрузки) с [файлом из выпуска](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.4/SHA256SUMS.txt).

## Установка за две команды

Для установки через npm откройте PowerShell в Windows 11 x64 с [64-разрядным Node.js 22 или новее](https://nodejs.org/).

```powershell
npm.cmd install --global md-converters-rust
md-converters-rust.cmd
```

Вторая команда открывает окно программы. Номер версии виден справа внизу. Если в npm пока доступна предыдущая версия, скачайте ZIP с версией 1.0.4 по ссылке выше. В [пакет npm](https://www.npmjs.com/package/md-converters-rust) уже входит EXE. Скриптов установки и зависимостей npm нет. При первом запуске скачивать программу заново не потребуется.

Если после **глобальной** установки PowerShell не находит `md-converters-rust.cmd`, откройте новое окно PowerShell. Если ошибка повторится, выполните `npm.cmd prefix -g` и откройте `md-converters-rust.cmd` в указанной папке. [Ярлыки на рабочем столе и в меню «Пуск»](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/guide.ru.md#как-запустить-программу).

Можно сразу указать путь к папке или файлу. Заключите пути с пробелами в кавычки.

```powershell
md-converters-rust.cmd ".\Материалы курса" ".\Отчёт.pdf"
```

Для конвертации из командной строки или в окне браузера есть [md-converters](https://github.com/pikov-vitaliy/md-converters). Оба пакета можно установить на одном компьютере. У них разные команды запуска.

![В окне MD Converters Desktop три документа в очереди, редактор Markdown и предварительный просмотр плана занятия](https://raw.githubusercontent.com/pikov-vitaliy/md-converters-rust/main/docs/screenshots/workspace-ru.png)

## Как попробовать программу

### Папка с документами

Нажмите **Добавить папку**, дождитесь окончания обработки и посмотрите, что указано в разделе **Куда сохранить**. Чтобы собрать результаты в одной папке, нажмите **Изменить**. По умолчанию каждый файл появится рядом с исходным документом.

- На выделенной кнопке видно, сколько файлов осталось сохранить. Если из 38 PDF готовы 34, кнопка **Сохранить 34 файла .md** создаст отдельный файл для каждого готового документа. Остальные четыре останутся в списке.
- Нажмите **Ошибок: 4** или **F8**, чтобы по очереди увидеть причины ошибок. Если программа не смогла преобразовать документ, исправьте исходный файл и нажмите **Повторить**. Если папка и настройки остались прежними, можно сохранить только новый результат.
- Если файл не удалось записать, готовый текст останется в программе. Посмотрите пояснение над текстом, устраните причину и снова нажмите кнопку сохранения. При смене папки проверьте число на кнопке. В новую папку можно записать и предыдущие результаты.

### Встроенный пример

1. Нажмите **RU**, затем **Открыть пример**. Нажмите **Ctrl+3**, чтобы включить режим **Рядом**. Слева появится Markdown, справа предварительный просмотр.
2. Замените первую строку на `# Мой первый документ`. Посмотрите, как изменился заголовок справа.
3. Нажмите **Ctrl+Shift+S** и сохраните копию. Для файла, который вы перетащили в окно, кнопка **Сохранить .md** по умолчанию создаёт файл рядом с исходником. Если `Отчёт.md` уже есть, программа создаст `Отчёт (2).md`.

Таблица из [учебного примера HTML](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/examples/practice.ru.html) после преобразования в [Markdown](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/practice.ru.md).

```markdown
## План занятия

| Этап       | Действие                 | Время  |
| ---------- | ------------------------ | ------ |
| Знакомство | Открыть файл             | 5 мин  |
| Практика   | Изменить заголовок       | 15 мин |
| Разбор     | Сравнить два вида текста | 10 мин |
```

**F1** открывает справку. По умолчанию выбран английский язык. Кнопки **RU** и **EN** переключают язык. Программа запоминает выбор, в том числе сделанный в «Листке». При смене языка текст открытых документов и ваши правки останутся без изменений.

![Редактор Markdown и предварительный просмотр плана занятия в тёмной теме](https://raw.githubusercontent.com/pikov-vitaliy/md-converters-rust/main/docs/screenshots/dark-ru.png)

## Поддерживаемые форматы

Программа распознаёт 28 расширений. Кнопка **Вставить текст** позволяет добавить заметку или готовую разметку Markdown.

| Тип файла | Расширения |
| --- | --- |
| Документы и презентации | PDF, DOCX, ODT, PPTX |
| Таблицы | XLSX, XLSM, XLS, XLSB, ODS, CSV, TSV |
| Сохранённые веб-страницы и книги | HTML, HTM, XHTML, EPUB |
| Текст, данные и блокноты | TXT, MD, MARKDOWN, JSON, IPYNB, XML, RSS, ATOM |
| Почта | EML, MSG |
| Архивы | ZIP, TAR, 7Z |

**Для PDF нужен текстовый слой.** Сначала распознайте текст на сканах. Проверьте колонки и таблицы в предварительном просмотре. Из электронных таблиц программа берёт сохранённые значения без пересчёта формул. Она пропускает вложенные архивы, изображения, вложения писем, примечания и колонтитулы Word, не запускает макросы и не скачивает страницы по ссылкам.

## Как собрать материалы для ИИ

Перетащите папку с отчётом, слайдами и заметками в окно. Программа возьмёт поддерживаемые файлы верхнего уровня. Проверьте результат для каждого документа и нажмите **В один файл…**. Разделы идут в порядке очереди. В начале каждого раздела будут номер и имя исходного файла. В общий файл попадут и ваши правки.

Для объединения нужны хотя бы два готовых документа. Если файл не открылся, исправьте его и нажмите **Повторить** или уберите его из списка. После объединения у отдельных документов остаются отметки о несохранённых изменениях.

Если общий файл вместе с заголовками превышает 6 МиБ, объяснение остаётся над документом. Сохраните файлы отдельно или объединяйте их небольшими группами. При ошибке записи попробуйте другое имя или папку, в которую можно записывать файлы.

В очереди помещается до 100 элементов и до 96 МиБ преобразованного текста. Один исходный файл может занимать до 48 МиБ. На один результат вместе с заголовками и метаданными отводится до 6 МиБ. Подробнее в [описании ограничений](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/guide.ru.md#ограничения).

## Где хранятся данные

Для работы не нужны учётная запись сервиса ИИ и ключ API. Программа не отправляет документы в сервисы ИИ. Предварительный просмотр не загружает внешние изображения и не открывает ссылки. Перед передачей результата проверьте текст, ссылки и имена файлов. История буфера обмена и синхронизируемые папки зависят от настроек Windows.

Сохраните работу перед закрытием окна. Очередь действует в пределах текущего сеанса. Настройки хранятся в `%LOCALAPPDATA%\Listok\settings.json`. Для данных WebView2 служит подпапка `View`. Этот каталог используют и ранние версии программы, которые назывались «Листок».

## Если что-то пошло не так

- **В редакторе видно только начало документа.** Результаты больше 160 000 байт в UTF-8 открываются в сокращённом виде только для чтения. Сохранить и скопировать можно весь текст.
- **npm 12 выдаёт `EALLOWREMOTE` при установке по ссылке.** Установите программу по имени пакета, как показано выше, или скачайте [пакет 1.0.4](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.4/md-converters-rust-1.0.4.tgz) без распаковки. Сверьте SHA-256 с [SHA256SUMS.txt](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.4/SHA256SUMS.txt). В папке загрузки выполните `npm.cmd install --global --ignore-scripts ".\md-converters-rust-1.0.4.tgz"`.
- **Обновление и удаление.** Закройте окно. Для обновления повторите команду установки из npm. Для удаления выполните `npm.cmd uninstall --global md-converters-rust`. Если вы распаковали ZIP, сохраните свои документы и удалите файлы программы.

## Автор и проект

Автор и сопровождающий проекта **Виталий Пиков**. Соавтор **OpenAI Codex**. Программа для Windows написана на Rust. В оформлении использованы оригинальные значок и логотип Виталия Пикова из MD Converters.

[Сборка и тестирование](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/development.md#разработка) · [Выпуск](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/releasing.md#выпуск) · [Участие](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/CONTRIBUTING.md) · [Безопасность](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/SECURITY.md) · [Изменения](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/CHANGELOG.md)

[Лицензия MIT](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/LICENSE) · [Условия сторонних компонентов](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/THIRD-PARTY-NOTICES.md) · [Перечень компонентов CycloneDX](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.4/sbom.cdx.json)
