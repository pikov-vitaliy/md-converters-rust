# Release checklist

**English** · [Русский](#выпуск) · [Build and test](development.md)

GitHub Releases hosts the Windows 11 x64 installer, the portable ZIP and the prepared npm archive. All three contain the same application. After the maintainer publishes the archive to the npm registry, users can also install the launcher by name. The command name is `md-converters-rust`. Keep `md-converters` and its release process separate.

## 1. Prepare the version

- Update `Cargo.toml`, `Cargo.lock`, `package.json`, both README download links, versioned examples, the changelog and release notes. Check English and Russian help, application properties and author credit.
- Start from a clean checkout of the intended commit. Run [all checks](development.md#check-a-change). Review the resolved dependencies and advisories, including maintenance warnings. When changing the loader or compiler, check the original terms and notice files.
- Keep the npm source manifest private. The packaged manifest is generated in a temporary directory after the EXE, notices and versions pass validation.

Keep the English overview and the Russian translation in a single root `README.md` in the npm archive. `README.ru.md` is a navigation page for existing GitHub links only. Check the first paragraph, npm description, keywords, screenshots and links in the packed file.

## 2. Package from PowerShell

Use the Windows toolchain in the repository and Inno Setup 7.1.1 x64. Set `MD_CONVERTERS_ISCC` to the full path of the verified `ISCC.exe`. See the [Windows workflow](../.github/workflows/ci.yml) for the compiler package, digest and signature checks. This sequence creates unsigned files. Close any copy of the app running from `dist`. Run one step at a time and stop on error.

```powershell
.\tools\release.ps1 -Offline
python tools/package.py
python tools/package.py --verify
python tools/smoke.py
```

The verification step rebuilds both archives from the same executable and compares the bytes. This check covers repeat packaging in the current environment. Separate Rust builds can produce different binaries. `smoke.py` compares the executable in both archives with the inventory and checks a temporary offline npm installation, launcher version and removal. It runs the packaged EXE on HTML and email samples, verifies the English and Russian sender labels and checks that both inputs stay intact. The Windows workflow validates the inventory against CycloneDX 1.6.

The installer embeds build times. Verification checks its digest without rebuilding it. Use PowerShell 7 to test a separate build with temporary destinations and its own application ID.

```powershell
.\tools\test_installer.ps1 -Iscc $env:MD_CONVERTERS_ISCC -PayloadDir (Resolve-Path .\dist\portable).Path -WorkDir (Join-Path $env:TEMP 'md-setup-check')
```

### Optional signing

For a signed release, use Windows SDK SignTool and a trusted code signing certificate with a private key in `CurrentUser\My`. Set `MD_CONVERTERS_CERT_SHA1` to the 40 hexadecimal digits of its thumbprint and `MD_CONVERTERS_TIMESTAMP_URL` to the provider’s HTTPS RFC 3161 endpoint. The thumbprint selects the certificate. Signatures and timestamps use SHA-256.

After `release.ps1`, sign the freshly built EXE. Adjust the path if you set `CARGO_TARGET_DIR`. Replace the two packaging commands with the signed versions below. Run the same smoke tests. Inno Setup signs the uninstaller and installer. Stop if signing, timestamping or verification fails.

```powershell
.\tools\sign.ps1 -FilePath .\target\release\md-converters-rust.exe
python tools/package.py --signed
python tools/package.py --signed --verify
```

For a local test on an unsigned build, run `.\tools\test_signing.ps1 -FilePath .\dist\portable\md-converters-rust.exe` in PowerShell 7.3 or later. It signs a temporary copy with a disposable certificate and checks that release verification rejects it. Never distribute a test signature.

## 3. Try the application

Extract the ZIP into a new folder. Check the version and icon. Use a clean test profile, open a folder with spaces and non-ASCII names, paste a note, edit a conversion and switch languages. Check both help pages and themes. Try a broken input, retry it after fixing it, then save separately and combine. Check for duplicate names, unsaved edits, metadata and unchanged originals. Repeat a conversion with the installed launcher. Record the Windows version, WebView2 version, file hashes and results.

## 4. Publish as maintainer

Wait for the Windows workflow on the intended commit. Tag that commit and create the matching [GitHub release](https://github.com/pikov-vitaliy/md-converters-rust/releases). Upload only these five files from `dist`.

| File | Purpose |
| --- | --- |
| `md-converters-rust-VERSION-setup-x64.exe` | Per-user installer with a choice of shortcuts |
| `md-converters-rust-VERSION-windows-x64.zip` | Portable app, starter guides, EXE checksum, inventory and licenses |
| `md-converters-rust-VERSION.tgz` | Prepared npm archive, including the same EXE |
| `sbom.cdx.json` | Windows dependency inventory |
| `SHA256SUMS.txt` | SHA-256 values for the four files above |

Download the published assets again. Compare every digest to the local release. From the project directory, run `python tools/smoke.py --dist "C:\path to verified files"` with the actual download folder. State whether the EXE is signed. A checksum alone cannot identify the publisher.

For npm, use the account authorized to maintain this package. In a separate folder containing the verified archive, replace the example version below if necessary. Check the name, version and file list in the dry run before the last command. Confirm any npm sign-in request in the browser.

```powershell
npm.cmd whoami --registry=https://registry.npmjs.org/
npm.cmd publish .\md-converters-rust-1.0.3.tgz --dry-run --ignore-scripts --access public --registry=https://registry.npmjs.org/
npm.cmd publish .\md-converters-rust-1.0.3.tgz --ignore-scripts --access public --registry=https://registry.npmjs.org/
```

If npm reports that it is processing the upload, wait for the registry to update before taking any action. A temporary `0.0.0-stage` entry or the previous version can still be visible. Do not send the same archive again. Check `npm.cmd view md-converters-rust@1.0.3 version dist.integrity` and `npm.cmd view md-converters-rust readmeFilename`. Open the [package page](https://www.npmjs.com/package/md-converters-rust) and confirm that the English text appears first. Verify that the registry archive matches the one from GitHub. Try a fresh installation and launch. Use a new version for corrections. See [npm publish](https://docs.npmjs.com/cli/v11/commands/npm-publish/) for publication rules.

## Выпуск

На GitHub размещаются установщик, ZIP и архив для установки через npm с одним и тем же приложением для Windows 11 x64. После публикации владельцем пакета `md-converters-rust` в реестре npm станет доступна установка по имени. Прежняя команда `md-converters` выпускается отдельно.

### Подготовка версии

- Обновите `Cargo.toml`, `Cargo.lock`, `package.json`, ссылки на загрузку в обеих версиях README, примеры с номером версии, журнал изменений и описание выпуска. Проверьте справку на двух языках, свойства программы и сведения об авторах.
- Выполните [проверки](development.md#проверка-изменений) в чистой копии нужного коммита. Проверьте предупреждения об уязвимостях и прекращении поддержки библиотек. При замене загрузчика или компилятора сверьте исходные лицензии и уведомления.
- Оставьте `private` в корневом `package.json`. Манифест для публикации создаётся во временной папке после проверки EXE, лицензий и версий.

В корне архива npm должен быть один `README.md`. Сначала идёт английское описание, затем русское. `README.ru.md` служит для перехода по старым ссылкам на GitHub. Проверьте начало текста, описание, ключевые слова, снимки и ссылки в самом пакете.

### Сборка

Для упаковки нужна Inno Setup 7.1.1 x64. В переменной `MD_CONVERTERS_ISCC` укажите полный путь к проверенному файлу `ISCC.exe`. Пакет компилятора, его контрольная сумма и проверка подписей указаны в [сценарии сборки](../.github/workflows/ci.yml). Следующие команды создают выпуск без цифровой подписи. Закройте копии программы, запущенные из `dist`. Выполняйте команды по одной. При ошибке остановитесь.

```powershell
.\tools\release.ps1 -Offline
python tools/package.py
python tools/package.py --verify
python tools/smoke.py
```

Первая команда собирает EXE, вторая упаковывает его. Третья команда повторно создаёт архивы из того же EXE и побайтно сравнивает их с предыдущими. Независимые сборки Rust могут давать разные исполняемые файлы. Последняя команда сверяет EXE из двух архивов и описи, проверяет установку без сети и версию команды запуска, преобразует HTML и письмо, проверяет английскую и русскую подписи отправителя, сверяет исходники и удаляет временную установку. Сценарий GitHub проверяет опись по схеме CycloneDX 1.6.

Установщик содержит время сборки. При проверке сверяется его контрольная сумма без повторной сборки. Для теста установки в PowerShell 7 выполните следующую команду. Она собирает отдельный установщик с временными папками и собственным идентификатором.

```powershell
.\tools\test_installer.ps1 -Iscc $env:MD_CONVERTERS_ISCC -PayloadDir (Resolve-Path .\dist\portable).Path -WorkDir (Join-Path $env:TEMP 'md-setup-check')
```

### Если есть сертификат подписи

Понадобятся SignTool из Windows SDK и доверенный сертификат подписи программ с закрытым ключом в `CurrentUser\My`. В `MD_CONVERTERS_CERT_SHA1` укажите 40 шестнадцатеричных цифр отпечатка сертификата. В `MD_CONVERTERS_TIMESTAMP_URL` укажите HTTPS-адрес службы меток времени RFC 3161 вашего поставщика. Отпечаток служит для выбора сертификата. Подпись и метка времени используют SHA-256.

После `release.ps1` подпишите новый EXE. Если задана `CARGO_TARGET_DIR`, скорректируйте путь. Замените обе команды упаковки командами ниже и выполните те же проверки. Inno Setup подпишет программы удаления и установки. При ошибке подписи, метки времени или проверки остановите выпуск.

```powershell
.\tools\sign.ps1 -FilePath .\target\release\md-converters-rust.exe
python tools/package.py --signed
python tools/package.py --signed --verify
```

Для пробы на неподписанной сборке выполните в PowerShell 7.3 или новее команду `.\tools\test_signing.ps1 -FilePath .\dist\portable\md-converters-rust.exe`. Она подписывает копию одноразовым сертификатом и проверяет, что при подготовке выпуска такая подпись будет отклонена. Не распространяйте тестовую копию.

### Проверка окна

Распакуйте ZIP в новую папку. Проверьте версию и значок. В чистом тестовом профиле откройте папку с пробелами и кириллицей в имени. Вставьте заметку, измените документ, переключите язык. Проверьте обе темы и справку на двух языках. Попробуйте ошибочный файл и повторите преобразование после исправления.

Сохраните файлы отдельно и вместе. Проверьте совпадение имён, несохранённые правки, метаданные и неизменность оригиналов. Повторите преобразование через установленную команду npm. Запишите версии Windows и WebView2, контрольные суммы и результаты.

### Публикация

Дождитесь успешной проверки GitHub для нужного коммита. Создайте тег и [выпуск](https://github.com/pikov-vitaliy/md-converters-rust/releases) с пятью файлами из `dist`. Это установщик `md-converters-rust-VERSION-setup-x64.exe`, ZIP для Windows, архив `.tgz` для npm, опись `sbom.cdx.json` и контрольные суммы этих четырёх файлов в `SHA256SUMS.txt`.

Скачайте файлы заново и сравните контрольные суммы с локальными. Из корня проекта выполните `python tools/smoke.py --dist "C:\папка с проверенными файлами"`, указав фактический путь. Уточните, подписан ли EXE. Контрольная сумма сама по себе не подтверждает личность издателя.

Владелец публикует пакет npm из отдельной папки с проверенным `.tgz`. Для другого выпуска замените номер версии в примерах. Первая команда показывает учётную запись. Вторая проверяет содержимое. Сверьте имя, версию и список файлов. **Третья команда публикует пакет**. При необходимости подтвердите действие на сайте npm.

```powershell
npm.cmd whoami --registry=https://registry.npmjs.org/
npm.cmd publish .\md-converters-rust-1.0.3.tgz --dry-run --ignore-scripts --access public --registry=https://registry.npmjs.org/
npm.cmd publish .\md-converters-rust-1.0.3.tgz --ignore-scripts --access public --registry=https://registry.npmjs.org/
```

Если npm принял архив в обработку, дождитесь обновления реестра. До этого момента может отображаться временная запись `0.0.0-stage` или предыдущая версия. Не отправляйте тот же архив повторно. Выполните `npm.cmd view md-converters-rust@1.0.3 version dist.integrity` и `npm.cmd view md-converters-rust readmeFilename`. Откройте [страницу пакета](https://www.npmjs.com/package/md-converters-rust) и убедитесь, что первым виден английский текст. Сравните версию и контрольную сумму архива из реестра с файлом из GitHub. Проверьте установку и запуск в чистой папке. Для исправлений выпускайте новую версию. [Правила публикации npm](https://docs.npmjs.com/cli/v11/commands/npm-publish/).
