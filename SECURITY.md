# Security and privacy

**English** · [Русский](#безопасность)

## Report a security issue

Use [GitHub private vulnerability reporting](https://github.com/pikov-vitaliy/md-converters-rust/security/advisories/new) for issues affecting the desktop application or its npm launcher. Please do not post security details or sensitive documents in a public issue.

Include the app version, Windows version, installation method, file type and the smallest set of steps that shows the problem. Use an invented document. Remove names, local paths, message headers, account details and private links from examples and screenshots. If the private form is unavailable, ask the maintainer to enable private reporting without posting the details.

## Working with documents

- Use the latest release and keep Windows and [WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution) updated. The 1.0.4 Windows executable is unsigned. [Verify the download](docs/guide.md#verify-a-download).
- Conversion runs locally. The app does not upload documents or call an AI service. A conversion process has time and memory limits and runs with your user permissions. Use files from sources you trust.
- The restricted preview does not load external images or open document links. Other viewers can interpret saved Markdown differently. Inspect links, HTML, instructions, file names and metadata before sharing or using output with an AI tool.
- Settings and WebView2 data are stored under `%LOCALAPPDATA%\Listok`. Check the [user guide](docs/guide.md) before clearing shared preferences. Windows clipboard history and synced folders have their own settings.
- For dependency reports, quote the component, version and release. [Third-party notices](THIRD-PARTY-NOTICES.md) explain the scope of the published inventory.

## Безопасность

Об уязвимости в приложении или средстве запуска npm сообщите [через закрытую форму GitHub](https://github.com/pikov-vitaliy/md-converters-rust/security/advisories/new). Укажите версии программы и Windows, способ установки, формат файла и шаги для воспроизведения. Подготовьте вымышленный пример. Уберите имена, пути, заголовки писем, данные учётных записей и закрытые ссылки. Если форма недоступна, попросите автора включить её. Не публикуйте подробности в открытом обсуждении.

Используйте последнюю версию программы. Версия 1.0.4 без цифровой подписи. [Сверьте контрольную сумму](docs/guide.ru.md#проверка-загрузки). Обновляйте Windows и WebView2. Программа обрабатывает файлы на этом компьютере с правами текущего пользователя. Она не загружает документы на сервер и не обращается к сервисам ИИ. Ограничения времени и памяти не изолируют процесс от системы. Открывайте документы из проверенных источников.

Встроенный просмотр не загружает внешние изображения и не открывает ссылки из документа. Внешняя программа может иначе показать сохранённый Markdown. Проверьте ссылки, HTML-разметку, инструкции в тексте, имена файлов и метаданные перед передачей другим людям или сервисам ИИ. Настройки и данные WebView2 находятся в `%LOCALAPPDATA%\Listok`. У истории буфера обмена Windows и синхронизируемых папок собственные настройки. Перед сбросом общих настроек прочитайте [руководство](docs/guide.ru.md#проверка-загрузки).

Для сообщения о проблеме в сторонней библиотеке приведите её название и версию, а также версию программы. В [описании компонентов](THIRD-PARTY-NOTICES.md#сторонние-компоненты) указано, какие библиотеки вошли в выпуск.
