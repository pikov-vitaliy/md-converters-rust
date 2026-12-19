# Release checklist

**English** · [Русский](#выпуск) · [Build and test](development.md)

The maintainer publishes two copies of the same Windows 11 x64 application. GitHub Releases hosts the portable ZIP and the prepared npm archive. After the maintainer publishes the archive to the npm registry, users can also install the launcher by name. The command name is `md-converters-rust`. Keep `md-converters` and its release process separate.

## 1. Prepare the version

- Update `Cargo.toml`, `Cargo.lock`, `package.json`, both README download links, versioned examples, the changelog and release notes. Check English and Russian help, application properties and author credit.
- Start from a clean checkout of the intended commit. Run [all checks](development.md#check-a-change). Review the resolved dependencies and advisories, including maintenance warnings. When changing the loader or compiler, check the original terms and notice files.
- Keep the npm source manifest private. The packaged manifest is generated in a temporary directory after the EXE, notices and versions pass validation.

Keep the English overview and the Russian translation in a single root `README.md` in the npm archive. `README.ru.md` is a navigation page for existing GitHub links only. Check the first paragraph, npm description, keywords, screenshots and links in the packed file.

## 2. Package from PowerShell

Use the Windows toolchain in the repository. Close any copy of the app running from `dist`. Run one step at a time and stop on error.

```powershell
.\tools\release.ps1 -Offline
python tools/package.py
python tools/package.py --verify
python tools/smoke.py
```

The verification step rebuilds both archives from the same executable and compares the bytes. This check covers repeat packaging in the current environment. Separate Rust builds can produce different binaries. `smoke.py` compares the executable in both archives with the inventory and checks a temporary offline npm installation, launcher version and removal. It runs the packaged EXE on HTML and email samples, verifies the English and Russian sender labels and checks that both inputs stay intact. The Windows workflow validates the inventory against CycloneDX 1.6.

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
npm.cmd publish .\md-converters-rust-1.0.2.tgz --dry-run --ignore-scripts --access public --registry=https://registry.npmjs.org/
npm.cmd publish .\md-converters-rust-1.0.2.tgz --ignore-scripts --access public --registry=https://registry.npmjs.org/
```

If npm reports that it is processing the upload, wait for the registry to update before taking any action. A temporary `0.0.0-stage` entry or the previous version can still be visible. Do not send the same archive again. Check `npm.cmd view md-converters-rust@1.0.2 version dist.integrity` and `npm.cmd view md-converters-rust readmeFilename`. Open the [package page](https://www.npmjs.com/package/md-converters-rust) and confirm that the English text appears first. Verify that the registry archive matches the one from GitHub. Try a fresh installation and launch. Use a new version for corrections. See [npm publish](https://docs.npmjs.com/cli/v11/commands/npm-publish/) for publication rules.

## Выпуск

На GitHub размещаются ZIP и архив для установки через npm с одним и тем же приложением для Windows 11 x64. После публикации владельцем пакета `md-converters-rust` в реестре npm станет доступна установка по имени. Прежняя команда `md-converters` выпускается отдельно.

### Подготовка версии

- Обновите `Cargo.toml`, `Cargo.lock`, `package.json`, ссылки на загрузку в обеих версиях README, примеры с номером версии, журнал изменений и описание выпуска. Проверьте справку на двух языках, свойства программы и сведения об авторах.
- Выполните [проверки](development.md#проверка-изменений) в чистой копии нужного коммита. Проверьте предупреждения об уязвимостях и прекращении поддержки библиотек. При замене загрузчика или компилятора сверьте исходные лицензии и уведомления.
- Оставьте `private` в корневом `package.json`. Манифест для публикации создаётся во временной папке после проверки EXE, лицензий и версий.

В корне архива npm должен быть один `README.md`. Сначала идёт английское описание, затем русское. `README.ru.md` служит для перехода по старым ссылкам на GitHub. Проверьте начало текста, описание, ключевые слова, снимки и ссылки в самом пакете.

### Сборка

Закройте копии программы, запущенные из `dist`. Выполняйте команды по одной. При ошибке остановитесь.

```powershell
.\tools\release.ps1 -Offline
python tools/package.py
python tools/package.py --verify
python tools/smoke.py
```

Первая команда собирает EXE, вторая упаковывает его. Третья команда повторно создаёт архивы из того же EXE и побайтно сравнивает их с предыдущими. Независимые сборки Rust могут давать разные исполняемые файлы. Последняя команда сверяет EXE из двух архивов и описи, проверяет установку без сети и версию команды запуска, преобразует HTML и письмо, проверяет английскую и русскую подписи отправителя, сверяет исходники и удаляет временную установку. Сценарий GitHub проверяет опись по схеме CycloneDX 1.6.

### Проверка окна

Распакуйте ZIP в новую папку. Проверьте версию и значок. В чистом тестовом профиле откройте папку с пробелами и кириллицей в имени. Вставьте заметку, измените документ, переключите язык. Проверьте обе темы и справку на двух языках. Попробуйте ошибочный файл и повторите преобразование после исправления.

Сохраните файлы отдельно и вместе. Проверьте совпадение имён, несохранённые правки, метаданные и неизменность оригиналов. Повторите преобразование через установленную команду npm. Запишите версии Windows и WebView2, контрольные суммы и результаты.

### Публикация

Дождитесь успешной проверки GitHub для нужного коммита. Создайте тег и [выпуск](https://github.com/pikov-vitaliy/md-converters-rust/releases) с четырьмя файлами из `dist`. Это ZIP для Windows, архив `.tgz` для npm, опись `sbom.cdx.json` и контрольные суммы этих трёх файлов в `SHA256SUMS.txt`.

Скачайте файлы заново и сравните контрольные суммы с локальными. Из корня проекта выполните `python tools/smoke.py --dist "C:\папка с проверенными файлами"`, указав фактический путь. Уточните, подписан ли EXE. Контрольная сумма сама по себе не подтверждает личность издателя.

Владелец публикует пакет npm из отдельной папки с проверенным `.tgz`. Для другого выпуска замените номер версии в примерах. Первая команда показывает учётную запись. Вторая проверяет содержимое. Сверьте имя, версию и список файлов. **Третья команда публикует пакет**. При необходимости подтвердите действие на сайте npm.

```powershell
npm.cmd whoami --registry=https://registry.npmjs.org/
npm.cmd publish .\md-converters-rust-1.0.2.tgz --dry-run --ignore-scripts --access public --registry=https://registry.npmjs.org/
npm.cmd publish .\md-converters-rust-1.0.2.tgz --ignore-scripts --access public --registry=https://registry.npmjs.org/
```

Если npm принял архив в обработку, дождитесь обновления реестра. До этого момента может отображаться временная запись `0.0.0-stage` или предыдущая версия. Не отправляйте тот же архив повторно. Выполните `npm.cmd view md-converters-rust@1.0.2 version dist.integrity` и `npm.cmd view md-converters-rust readmeFilename`. Откройте [страницу пакета](https://www.npmjs.com/package/md-converters-rust) и убедитесь, что первым виден английский текст. Сравните версию и контрольную сумму архива из реестра с файлом из GitHub. Проверьте установку и запуск в чистой папке. Для исправлений выпускайте новую версию. [Правила публикации npm](https://docs.npmjs.com/cli/v11/commands/npm-publish/).
