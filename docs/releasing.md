# Release checklist

**English** · [Русский](#выпуск) · [Build and test](development.md)

The maintainer publishes two copies of the same Windows x64 application. GitHub Releases hosts the portable ZIP and the prepared npm archive. The npm registry supplies a launcher for people who already use Node.js. The command name is `md-converters-rust`. Keep `md-converters` and its release process separate.

## 1. Prepare the version

- Update `Cargo.toml`, `Cargo.lock`, `package.json`, both README download links, versioned examples, the changelog and release notes. Check English and Russian help, application properties and author credit.
- Start from a clean checkout of the intended commit. Run [all checks](development.md#check-a-change). Review the resolved dependencies and advisories, including maintenance warnings. When changing the loader or compiler, check the original terms and notice files.
- Keep the npm source manifest private. The packaged manifest is generated in a temporary directory after the EXE, notices and versions pass validation.

## 2. Package from PowerShell

Use the Windows toolchain in the repository. Close any copy of the app running from `dist`. Run one step at a time and stop on error.

```powershell
.\tools\release.ps1 -Offline
python tools/package.py
python tools/package.py --verify
python tools/smoke.py
```

The verification step rebuilds both archives from the same executable and compares the bytes. This check covers repeat packaging in the current environment. Separate Rust builds can produce different binaries. `smoke.py` compares the executable in both archives with the inventory and checks a temporary offline npm installation, launcher version and removal. It runs the packaged EXE on a sample HTML file in both languages and verifies that the input stays intact. The Windows workflow validates the inventory against CycloneDX 1.6.

## 3. Try the application

Extract the ZIP into a new folder. Check the version and icon. Use a clean test profile, open a folder with spaces and non-ASCII names, paste a note, edit a conversion and switch languages. Check both help pages and themes. Try a broken input, retry it after fixing it, then save separately and combine. Check for duplicate names, unsaved edits, metadata and unchanged originals. Repeat a conversion with the installed launcher. Record the Windows version, WebView2 version, file hashes and results.

## 4. Publish as maintainer

Wait for the Windows workflow on the intended commit. Tag that commit and create the matching [GitHub release](https://github.com/pikov-vitaliy/md-converters-rust/releases). Upload only these four files from `dist`.

| File | Purpose |
| --- | --- |
| `md-converters-rust-VERSION-windows-x64.zip` | Portable app, starter guides, EXE checksum, inventory and licenses |
| `md-converters-rust-VERSION.tgz` | Prepared npm archive, including the same EXE |
| `sbom.cdx.json` | Windows dependency inventory |
| `SHA256SUMS.txt` | SHA-256 values for the three files above |

Download the published assets again. Compare every digest to the local release. From the project directory, run `python tools/smoke.py --dist "C:\path to verified files"` with the actual download folder. State whether the EXE is signed. A checksum alone cannot identify the publisher.

For npm, use the account authorized to maintain this package. In a separate folder containing the verified archive, replace the example version below if necessary. Check the name, version and file list in the dry run before the last command. Confirm any npm sign-in request in the browser.

```powershell
npm.cmd whoami --registry=https://registry.npmjs.org/
npm.cmd publish .\md-converters-rust-1.0.0.tgz --dry-run --ignore-scripts --access public --registry=https://registry.npmjs.org/
npm.cmd publish .\md-converters-rust-1.0.0.tgz --ignore-scripts --access public --registry=https://registry.npmjs.org/
```

Read back the version and `dist.integrity` with `npm.cmd view md-converters-rust@1.0.0 version dist.integrity`. Verify that the registry archive matches the one from GitHub. Try a fresh installation and launch. Use a new version for corrections. See [npm publish](https://docs.npmjs.com/cli/v11/commands/npm-publish/) for publication rules.

## Выпуск

1. Сверьте версии в Cargo и npm, обе инструкции и журнал изменений. Выполните [проверки](development.md#разработка) из чистой копии нужного коммита. Проверьте лицензии и предупреждения о зависимостях.
2. Закройте программу и выполните команды из раздела 2 по порядку. Первая собирает EXE, вторая упаковывает его, третья сравнивает повторную упаковку с первой. Последняя устанавливает пакет во временную папку, запускает конвертацию на обоих языках, проверяет целостность исходного файла и удаляет пакет.
3. Откройте распакованную программу. Проверьте интерфейс, оба языка, значок, справку, текст с кириллицей, повреждённый документ, повтор после исправления, правки, оба способа сохранения и защиту исходников.
4. После успешной сборки GitHub для нужного коммита создайте тег и выпуск с четырьмя файлами из таблицы. Скачайте их заново и сравните контрольные суммы. Укажите, есть ли цифровая подпись.
5. Для npm используйте проверенный `.tgz` из выпуска. Первая команда в разделе 4 показывает учётную запись. Вторая проверяет содержимое. **Третья публикует пакет**. Владелец выполняет её сам. При необходимости подтвердите вход на сайте npm. Сверьте версию и контрольную сумму архива из реестра, проверьте установку, запуск и удаление. Для исправлений выпускайте новую версию.

Исходный `package.json` помечен как `private`. Команда `npm publish` без пути к готовому архиву здесь не подходит. Пакет `md-converters` развивается отдельно.
