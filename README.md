# MD Converters Desktop

**English** · [Русский](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/README.ru.md)

[![Windows build](https://github.com/pikov-vitaliy/md-converters-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/pikov-vitaliy/md-converters-rust/actions/workflows/ci.yml)
[![Download .tgz from GitHub](https://img.shields.io/badge/GitHub-download%20.tgz-bb302b.svg)](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.0/md-converters-rust-1.0.0.tgz)
[![MIT](https://img.shields.io/badge/license-MIT-3765b7.svg)](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/LICENSE)

Convert documents to Markdown in a Windows desktop window. Drop a folder of papers, check the text alongside the preview, and save one file per document or combine the queue into a single `.md`. Processing happens on your computer.

**[Download the Windows x64 ZIP](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.0/md-converters-rust-1.0.0-windows-x64.zip)** · [All releases and checksums](https://github.com/pikov-vitaliy/md-converters-rust/releases) · [User guide](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/guide.md)

![Three files in the queue, the Markdown editor and a live preview of a lesson plan](https://raw.githubusercontent.com/pikov-vitaliy/md-converters-rust/main/docs/screenshots/workspace-en.png)

## Open your first document

1. On **Windows 11 x64**, extract the ZIP and double-click **`md-converters-rust.exe`**. You can pin the executable or create a shortcut.
2. Select **Try an example** or drop files into the window. A folder adds supported files from its top level.
3. Use **Split** to edit the Markdown while watching the preview. Check PDF columns and tables before saving.
4. Choose **Save .md**. By default the result goes next to your original. If `Report.md` already exists, you get `Report (2).md`.

Press **F1** for built-in help. English is the default. The app remembers your choice, including a preference saved in Listok. Use **EN** or **RU** to switch languages. New conversions use the selected language for generated labels. Already-open text stays intact.

The ZIP runs without Rust, Node.js, Python or Microsoft Office. The window needs [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download). If Windows cannot find it, install the Evergreen Runtime from Microsoft. This release is unsigned. Check the source and [verify the checksum](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/guide.md#verify-a-download) before running it.

## Prepare a set of sources for an AI assistant

Add the reports, notes or slides you want to use together. Review each conversion, then choose **Combine into one…**. The app numbers the sections in queue order, uses file names as headings and includes your edits. Two files with the same name still get distinct numbers.

```markdown
## 1. Agenda.txt

Discuss the indexing experiment.

---

## 2. Results.txt

The second run processed 18 documents.
```

The combined export requires at least two ready documents. Retry or remove any failed file first. Use **Save separately** to keep individual copies. Combining leaves individual edits marked as unsaved.

No AI account or API key is needed. The app does not send documents to an AI service. Review sensitive content, file names and links before sharing your output.

## Supported inputs

| Group | Extensions |
| --- | --- |
| Documents and slides | PDF, DOCX, ODT, PPTX |
| Spreadsheets and tables | XLSX, XLSM, XLS, XLSB, ODS, CSV, TSV |
| Web files and books | HTML, HTM, XHTML, EPUB |
| Text, data and notebooks | TXT, MD, MARKDOWN, JSON, IPYNB, XML, RSS, ATOM |
| Email | EML, MSG |
| Archives | ZIP, TAR, 7Z |

**Paste text** accepts a note or existing Markdown. PDFs need a text layer. Use OCR first for scans. Images, email attachments and macros are skipped. Formulas are not recalculated. Nested archives are skipped. The [format notes and limits](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/guide.md#limits) explain what to check.

## Optional npm installation

On Windows x64 with **64-bit Node.js 22 or later**, run the commands below to install the `.tgz` from this GitHub release. The npm package includes the same executable as the ZIP. It has no install scripts, runtime npm dependencies or first-run binary download.

```powershell
npm.cmd install --global --ignore-scripts "https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.0/md-converters-rust-1.0.0.tgz"
md-converters-rust.cmd
```

The command above installs the archive from GitHub Releases. Once `pikov-vitaliy` publishes version 1.0.0 to the npm registry, you can also use `npm.cmd install --global md-converters-rust@1.0.0`.

To open specific files or a folder, pass their paths.

```powershell
md-converters-rust.cmd ".\Course notes" ".\Report.pdf"
```

The command opens the desktop window. For terminal conversion, see [md-converters](https://github.com/pikov-vitaliy/md-converters). The two packages have different command names and can coexist.

To update, close the app and install the archive from a newer release. To remove the launcher and executable, run `npm.cmd uninstall --global md-converters-rust`. For a portable copy, close the app and remove the extracted files. Keep any documents you saved there.

## Local data

- The queue and unsaved edits last for the current session. Save your changes before closing the window.
- Language, theme and metadata choices live in `%LOCALAPPDATA%\Listok\settings.json`. WebView2 uses the `View` subfolder. Earlier Listok builds share this location.
- The preview does not load external images or open document links. Saved Markdown may still contain links or markup. Clipboard history and synced folders follow your Windows settings.

## Project

[Build and test](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/development.md) · [Release process](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/docs/releasing.md) · [Contributing](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/CONTRIBUTING.md) · [Report a security issue](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/SECURITY.md) · [Changes](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/CHANGELOG.md)

**Vitaly Pikov** is the author and maintainer. **OpenAI Codex** is the co-author. The application uses Vitaly Pikov’s original MD Converters icon and logo. The desktop implementation is written in Rust.

Application code is available under the [MIT license](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/LICENSE). [Third-party notices](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/THIRD-PARTY-NOTICES.md) cover dependencies and the WebView2 loader.
