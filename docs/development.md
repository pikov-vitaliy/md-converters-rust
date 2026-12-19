# Build and test on Windows

**English** · [Русский](#разработка) · [Home](../README.md)

To use the app, [download the ZIP](https://github.com/pikov-vitaliy/md-converters-rust/releases). The following tools are for contributors.

## Prepare a workstation

Use Windows 11 x64 with [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/#build-tools-for-visual-studio) (Desktop development with C++ and Windows SDK), [rustup](https://rustup.rs/) for the MSVC x64 target, Git and [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download). Use 64-bit Node.js 22 or later with npm for launcher tests and Python 3.11 or later for packaging. No npm dependency installation is needed.

For a new checkout, open PowerShell in the parent folder and run the two commands below. If you already have the repository, open PowerShell in its root and skip this block.

```powershell
git clone https://github.com/pikov-vitaliy/md-converters-rust.git
Set-Location md-converters-rust
```

From the repository root, fetch the locked dependencies, then build and open the app. Rustup installs the toolchain selected in [rust-toolchain.toml](../rust-toolchain.toml). The first build can take several minutes.

```powershell
cargo fetch --locked --target x86_64-pc-windows-msvc
cargo run --locked --offline
```

Check **Try an example**, then **Split**. Close the window to return to the prompt. For a guided change, follow [Your first edit in Rust](rust.md).

## Where a document goes

1. [main.rs](../src/main.rs) creates the Windows window. [ui](../ui/) holds the embedded HTML, CSS, JavaScript and help pages. There is no separate web server to start.
2. [app.rs](../src/app.rs) tracks queue entries, edits, preferences and save commands. [locale.rs](../src/locale.rs) provides localized messages.
3. [worker.rs](../src/worker.rs) runs file conversions in another process. [convert](../src/convert/) reads the supported formats.
4. [preview.rs](../src/preview.rs) renders a restricted preview. [output.rs](../src/output.rs) handles Markdown exports. The [test suite](../tests/) uses synthetic data.

## Check a change

Run each command from the project root and stop if it fails. Use the same terminal for the release steps.

```powershell
cargo fmt --all --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline --all-targets
node --check ui/app.js
npm.cmd test
python tools/test_package.py -v
python tools/notices.py
git diff --exit-code -- assets/components.json
```

If a dependency changed intentionally, review its license, regenerated entries and [notices](../THIRD-PARTY-NOTICES.md) before committing them. The [Windows workflow](../.github/workflows/ci.yml) also creates the ZIP and npm package and checks offline installation and file conversion. It does not publish releases.

Cargo keeps intermediates in `target` by default. They can take several gigabytes. To keep them outside the checkout, set `$env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA 'md-converters-rust-build'` before running Cargo. Use a directory dedicated to this project. After copying the release, `cargo clean` removes the active build cache. Keep your own files out of that directory.

## Разработка

Для работы с документами достаточно [скачать ZIP](https://github.com/pikov-vitaliy/md-converters-rust/releases). Чтобы изменить программу, подготовьте Windows 11 x64, [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/#build-tools-for-visual-studio) с компонентами C++ и Windows SDK, [rustup](https://rustup.rs/) для MSVC x64, Git и [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download). Для проверки команды запуска понадобится 64-разрядный Node.js 22 или новее с npm, для упаковки Python 3.11 или новее. Устанавливать библиотеки npm отдельно не нужно.

Если у вас уже есть копия проекта, откройте PowerShell в её корневой папке и пропустите первый блок. Для новой копии откройте PowerShell в папке, где хотите разместить проект, и выполните две команды.

```powershell
git clone https://github.com/pikov-vitaliy/md-converters-rust.git
Set-Location md-converters-rust
```

В корневой папке проекта выполните следующий блок. Команда `cargo fetch` загрузит библиотеки, а `cargo run` соберёт и запустит приложение. Rustup установит версию компилятора из [rust-toolchain.toml](../rust-toolchain.toml). Первая сборка может занять несколько минут.

```powershell
cargo fetch --locked --target x86_64-pc-windows-msvc
cargo run --locked --offline
```

В окне нажмите **RU**, **Открыть пример** и **Рядом**. Закройте окно, чтобы вернуться в PowerShell. Попробуйте [изменить программу](rust.ru.md).

### Что происходит при открытии файла

1. В [main.rs](../src/main.rs) создаётся окно Windows. В [ui](../ui/) находятся HTML, CSS, JavaScript и справка. Запускать веб-сервер не нужно.
2. За очередь, изменения текста, настройки и сохранение отвечает [app.rs](../src/app.rs). В [locale.rs](../src/locale.rs) собраны сообщения на двух языках.
3. [worker.rs](../src/worker.rs) запускает преобразование в отдельном процессе. Чтение форматов находится в [src/convert](../src/convert/).
4. [preview.rs](../src/preview.rs) отвечает за предварительный просмотр, [output.rs](../src/output.rs) за сохранение Markdown. Для [тестов](../tests/) используются вымышленные данные.

### Проверка изменений

Выполните команды по порядку из корня проекта. При ошибке остановитесь и разберитесь в причине. Для подготовки выпуска используйте то же окно PowerShell.

```powershell
cargo fmt --all --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline --all-targets
node --check ui/app.js
npm.cmd test
python tools/test_package.py -v
python tools/notices.py
git diff --exit-code -- assets/components.json
```

Если изменились библиотеки, проверьте лицензии, обновлённый список компонентов и [уведомления](../THIRD-PARTY-NOTICES.md). [Проверка GitHub](../.github/workflows/ci.yml) также собирает ZIP и пакет npm, проверяет преобразование документа и установку без интернета. Публикация в этот процесс не входит.

По умолчанию Cargo создаёт несколько гигабайт временных файлов в `target`. Для них можно выделить отдельную папку. До запуска Cargo выполните `$env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA 'md-converters-rust-build'`. После копирования готовой программы команда `cargo clean` очищает выбранный каталог сборки. Храните там только временные файлы Cargo.

[Как подготовить выпуск](releasing.md#выпуск) · [Главная страница](../README.ru.md)
