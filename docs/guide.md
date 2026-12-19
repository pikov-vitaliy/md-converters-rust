# Using MD Converters Desktop

**English** · [Русский](guide.ru.md) · [Home](../README.md)

![Start screen with the original MD Converters logo, file picker and sample](screenshots/welcome-en.png)

## From a document to a note

Start with **Try an example**. It opens the [HTML handout](../examples/practice.html) embedded in the application. Press **Ctrl+3**. The left pane contains the actual Markdown and the right pane shows the preview. Change the first line to `# My first document`, then press **Ctrl+Shift+S** and choose a new file. [Compare the original output](practice.md).

The same steps work with your own documents. Drag them from File Explorer or use **Choose files**. **Add folder** reads only the top level and skips names starting with `~$`. Adding a path already in the queue does not add another copy. To read a changed file again, remove the old entry and reopen it. Save any edits first.

**Paste text** accepts plain text or Markdown. Press **Ctrl+Enter** to add it. Going back keeps the draft until you add the note or close the window. Save notes before exiting.

## Choose a destination

- **Save .md** saves the current item next to its source, or in the folder selected at the bottom. For a note or an example without a destination, pick a location.
- **Save separately** saves ready items that have not yet been saved. A failed file remains in the queue. **Change** sets a common destination and makes the items available for export there. Choosing a common folder when saving a note has the same effect.
- **Combine into one…** opens a Save dialog for a new file. It includes the current text of every item in order, even items already saved separately. A failed or pending entry blocks the export. Combining does not mark individual notes or edits as saved.

If the name exists, the app appends a number, including when you select an existing name in the Windows dialog. Use **Folder** to see where the current document was saved. **Metadata** adds a single header with source names and the converter name. Check these names before sharing the file. The app does not add source directories to this header. Paths already present in the text may remain. The app remembers separate copies with and without metadata for the current text and destination.

![Editor and preview in the dark theme](screenshots/dark-en.png)

## Limits

| Item | Limit or behavior |
| --- | --- |
| Queue | 100 entries (files, notes and examples) and 96 MiB of converted text |
| One input | 48 MiB |
| One conversion | 6 MiB of Markdown, including the final newline if added. |
| One export | 6 MiB in total, including any generated metadata. Combined exports also count headings and separators. |
| Editor and preview | Up to 160,000 UTF-8 bytes. Larger results are read-only excerpts. Saving and copying use the full text. |
| Tables | Up to 250,000 cells. Wide, sparse sheets may reach this limit. |
| ZIP, TAR, 7Z | Up to 200 files and 120 MiB of uncompressed data. Nested archives are skipped. Check the skipped count. |
| File conversion | A separate Windows process handles each file. The app stops slow or memory-intensive jobs after about a minute or when it observes a working set over 768 MiB. The worker is not a security sandbox. |

## Check the result

- **PDF.** Look for a selectable text layer. Run OCR elsewhere for scanned pages. Check columns, tables and reading order.
- **Word, slides, books and tables.** The output preserves text and supported structure. Check complex layouts and merged cells. Macros are not run. Spreadsheet formulas use available saved values. Negative Excel calendar serials remain numbers. Durations can exceed 24 hours.
- **CSV and TSV.** Use tabs for TSV. Add `sep=;` on the first CSV line if detection fails. A quoted field needs a closing quote. To include a literal quote, double it.
- **JSON and IPYNB.** Keys within an object must be unique. Check the indicated line and character, starting at one. A notebook needs a `cells` array. Fix the source and choose **Retry**.
- **HTML and email.** Open saved files. The app does not fetch a URL or export attachments. Images are not embedded. Existing Markdown may still contain image references.
- **Sensitive files.** Use trusted inputs. Review saved links, markup, names and contents before passing them to a viewer or AI tool. A synced folder or Windows clipboard history may copy data independently.

## Shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+O | Choose documents |
| Ctrl+V | Paste into a note or the editor |
| Ctrl+Enter | Add the note |
| Ctrl+1, Ctrl+2, Ctrl+3 | Preview, Markdown, Split |
| Ctrl+S | Save the current document |
| Ctrl+Shift+S | Choose a new name or location |
| F1, Esc | Open Help, close a dialog |

The panel button next to the file name shows or hides the queue. **EN** and **RU** change labels, notices and help. Existing Markdown is left intact. Windows controls use the system language.

## Verify a download

Download the Windows ZIP and `SHA256SUMS.txt` from the same [release](https://github.com/pikov-vitaliy/md-converters-rust/releases). In PowerShell, from the download folder, run the following for version 1.0.0.

```powershell
Get-FileHash -Algorithm SHA256 .\md-converters-rust-1.0.0-windows-x64.zip
Get-Content .\SHA256SUMS.txt
```

Compare all 64 hexadecimal characters with the ZIP entry. A mismatch means you should stop and download again from the official release. The second checksum file inside the ZIP covers the EXE. These checks detect changes to the downloads. They do not establish the publisher’s identity. This release has no Windows code signature.

If the app cannot open its window, check the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download). For an offline PC, transfer Microsoft’s Evergreen Standalone Installer x64. If a folder is read-only, pick a writable location under **Change**.

To reset preferences, close all windows and remove `%LOCALAPPDATA%\Listok\settings.json`. Removing the whole `Listok` folder also removes the shared WebView2 profile. Earlier Listok builds use this folder too.
