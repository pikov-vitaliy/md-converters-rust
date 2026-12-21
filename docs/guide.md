# Using MD Converters Desktop

**English** · [Русский](guide.ru.md) · [Home](../README.md)

## Start the app

### Windows installer

1. [Download Setup for Windows 11 x64](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.4/md-converters-rust-1.0.4-setup-x64.exe). The app and installer are unsigned. [Check the file](#verify-a-download) before you run it.
2. Open the installer, choose your language and select **Next**. The Start menu shortcut is selected by default. You can also choose the desktop, both locations or neither. Setup adds a number if a shortcut name is taken.
3. Choose **Next**, **Install**, then **Finish**. Leave **Open MD Converters Desktop** selected to launch it now. Next time, use your shortcut. If you skipped both, press **Win+R** and enter `%LOCALAPPDATA%\Programs\MD Converters Desktop`. Double-click `md-converters-rust.exe`.

Close the app and run Setup again to update it or change the shortcuts. To uninstall, open **Settings**, **Apps**, **Installed apps** and find **MD Converters Desktop**. Store your documents outside the application folder. Setup does not manage copies you extracted or installed with npm.

### Portable ZIP

For a portable copy, [download the Windows 11 x64 ZIP](https://github.com/pikov-vitaliy/md-converters-rust/releases/download/v1.0.4/md-converters-rust-1.0.4-windows-x64.zip), choose **Extract All** and double-click `md-converters-rust.exe` in the extracted folder. Keep the folder in a stable location if you want to use shortcuts.

### If you used npm

Use 64-bit Node.js 22 or later on Windows 11 x64. Pick the instructions for the command you ran.

- **`npm i md-converters-rust`** installs the app in the project. In File Explorer, open the project folder and double-click `node_modules\md-converters-rust\native\md-converters-rust.exe`. You can also use PowerShell in the project folder. The short name alone may give a “not recognized” error. Run this instead.

```powershell
.\node_modules\.bin\md-converters-rust.cmd
```

- **`npm.cmd install --global md-converters-rust`** installs a command for use from any folder. Run `md-converters-rust.cmd`. If PowerShell cannot find it, run `npm.cmd prefix -g` and open the `md-converters-rust.cmd` file in the folder that command prints.

### Desktop and Start menu shortcuts

1. Find `md-converters-rust.exe`. For a ZIP, open the extracted folder. For a local npm install, open `node_modules\md-converters-rust\native` in the project. For a global install, run `npm.cmd root -g` and open `md-converters-rust\native` inside the folder it prints.
2. Right-click the EXE. Choose **Show more options**, **Send to**, **Desktop (create shortcut)**. Rename the shortcut **MD Converters Desktop**.
3. To add it to Start, copy the new shortcut. Press **Win+R**, type `shell:Programs` and press Enter. Paste the shortcut in that folder. Open Start and search for **MD Converters Desktop**.

The npm package creates no shortcuts. If you move the app, recreate shortcuts using its new location. Removing the npm package also removes its executable.

![Start screen with the original MD Converters logo, file picker and sample](screenshots/welcome-en.png)

## From a document to a note

Start with **Try an example**. It opens the [HTML handout](../examples/practice.html) embedded in the application. Press **Ctrl+3**. The left pane contains the actual Markdown and the right pane shows the preview. Change the first line to `# My first document`, then press **Ctrl+Shift+S** and choose a new file. [Compare the original output](practice.md).

The same steps work with your own documents. Drag them from File Explorer or use **Choose files**. **Add folder** reads only the top level and skips names starting with `~$`. Adding a path already in the queue does not add another copy. To read a changed file again, remove the old entry and reopen it. Save any edits first.

**Paste text** accepts plain text or Markdown. Press **Ctrl+Enter** to add it. Going back keeps the draft until you add the note or close the window. Save notes before exiting.

## Choose a destination

- **Save .md** saves the current item next to its source, or in the folder selected at the bottom. For a note or an example without a destination, pick a location.
- **One file per document.** After processing, check the destination. By default each result goes next to its source. **Change** sets a common folder. The highlighted button shows how many files are still to save. Click the destination below it to change folders. For a pasted note without a destination, choose a folder and review the new count before saving.
- **Example.** If 34 of 38 PDFs convert successfully, **Save 34 .md files** creates 34 files. The four failed PDFs stay in the queue. Select **Errors: 4** or press **F8** to see why each one failed. Correct the source and choose **Retry**. If one more PDF converts, you can save that one without duplicating the first 34.
- **If an individual document fails to save**, the converted text stays available. Check the message above the preview. Fix the problem and save again. A new destination makes previous results available to save there too.
- **Combine into one…** opens a Save dialog for a new file. It includes the current text of every item in order, even items already saved separately. A failed or pending entry blocks the export. Combining does not mark individual notes or edits as saved. If the combined file exceeds 6 MiB, the reason stays above the document. Save separately or reduce the group. If writing fails, choose **Combine into one…** again and try a different name or folder. Canceling the Save dialog keeps the explanation visible.

If the name exists, the app appends a number, including when you select an existing name in the Windows dialog. Use **Folder** to see where the current document was saved. **Metadata** adds a single header with source names and the converter name. Check these names before sharing the file. The app does not add source directories to this header. Paths already present in the text may remain. The app remembers separate copies with and without metadata for the current text and destination.

![Editor and preview in the dark theme](screenshots/dark-en.png)

## Limits

| Item | Limit or behavior |
| --- | --- |
| Queue | 100 entries (files, notes and examples) and 96 MiB of converted text |
| One input | 48 MiB |
| One conversion | 6 MiB of Markdown, including the final newline if added. |
| One export | 6 MiB in total, including any generated metadata. Combined exports also count headings and separators. |
| Editor and preview | Up to 160,000 UTF-8 bytes. Larger results are read-only excerpts. The preview draws block quotes and lists nested up to 32 levels deep, and a list with its items counts as two. The same limit applies to italic, bold and strikethrough inside one another. Text from deeper levels is shown at the last drawn level. Saving and copying use the full text. |
| Tables | Up to 250,000 cells. Wide, sparse sheets may reach this limit. |
| HTML nesting | Up to 1024 levels of elements inside one another, counting `html` and `body`. This applies to web pages, book chapters, HTML email and feed entries. |
| ZIP, TAR, 7Z | Up to 200 files and 120 MiB of uncompressed data. Nested archives are skipped. Check the skipped count. If a ZIP holds several entries with the same name, only one of them is read, and a note says so. |
| File conversion | A separate Windows process handles each file. The app stops slow or memory-intensive jobs after about a minute or when it observes a working set over 768 MiB. The worker is not a security sandbox. |

## Check the result

- **PDF.** Look for a selectable text layer. Run OCR elsewhere for scanned pages. Check columns, tables and reading order. When the app finds damaged page content, it does not convert the file, and the error names the page.
- **Word, slides, books and tables.** The output preserves text and supported structure. Check complex layouts and merged cells. Footnotes and endnotes from Word and ODT become `[^1]` markers, and their text is listed at the end of the document. In a combined file each document numbers its notes from 1, so the numbers can repeat. Comments, Word headers and footers, and text deleted with tracked changes are not converted. Speaker notes follow the text of their slide under a **Notes** heading. If the file lacks the notes of a slide, the slide is read without them, and a note says so. Macros are not run. Spreadsheet formulas use available saved values. Negative Excel calendar serials remain numbers. Durations can exceed 24 hours.
- **EPUB.** Chapters are read in the book's reading order. A note gives the number of chapters that the reading order names but the book does not contain, and the number of chapters without text, such as pages that hold only images. Each note names the first one.
- **CSV and TSV.** Use tabs for TSV. Add `sep=;` on the first CSV line if detection fails. A file with semicolons between columns and decimal commas in numbers, as Excel saves it in some locales, is split by semicolons. When the delimiter is a guess, the app shows a note. A quoted field needs a closing quote. To include a literal quote, double it. Cell values from CSV, TSV and JSON tables, spreadsheets (XLSX, XLSM, XLSB, XLS, ODS) and slide tables are kept as data: characters that Markdown would read as markup, such as `*`, `[` or `<`, get a backslash in front, so `2*3` is written `2\*3` and shown as typed.
- **JSON and IPYNB.** Keys within an object must be unique. Check the indicated line and character, starting at one. A notebook needs a `cells` array, and the `source` of each cell must be a string or a list of strings. The error names the first cells that break this rule. Fix the source and choose **Retry**. Numbers keep the digits written in the file, including long account numbers. An exponent can be spelled differently: `1e2` becomes `1e+2`.
- **Text encoding.** The app honours a byte order mark, then reads valid UTF-8, then uses the encoding declared in the file and names it in a note. An HTML page declares it in a `meta` tag within its first 1024 bytes or, without such a tag, in an XML declaration at its very start; the app finds it the way browsers do, by the HTML standard. XML and XHTML declare it only in the XML declaration on the first line. If the declared encoding is a Latin one, such as windows-1252 or iso-8859-1, but the text reads as Russian in Windows-1251, the text is read as Windows-1251 and a note says so. UTF-8 text with a few damaged bytes is still read as UTF-8: each damaged place becomes the � character, and a note gives their number. Any other text is read as Windows-1251, with a note asking you to check the Cyrillic characters. KOI8-R, CP866 and Western European text without a declaration is not detected: save such a file as UTF-8 first.
- **RSS and Atom.** Each entry gives its title, its full text, or its summary when the feed has no full text, then the address of the entry. Atom content marked as text, or not marked at all, is kept as text, with angle brackets shown as typed. A feed title and entry dates are not converted. An XML file is read as an Atom feed only when its root element is in the Atom namespace. Other XML, including files with a DOCTYPE, is shown as a code block.
- **Email.** The app reads the `text/plain` and `text/html` parts of a message. Parts marked as attachments and parts of other types are not read. In a message with several parts, the text parts follow in their order. When the same text comes in equivalent versions (`multipart/alternative`), one version is used, the plain text one first. If one of those versions cannot be decoded, the other is used without a note. If a separate part cannot be decoded and the rest of the text is read, a note says that a part was skipped. If no text can be read at all, the message fails with the reason. Text in an MSG file that is not stored as Unicode is read in the code page named in the message. Without one, it is read as Windows-1251. If the text has characters outside ASCII, a note asks you to check it.
- **HTML and email.** Open saved files. The app does not fetch a URL or export attachments. Images are not embedded. Existing Markdown may still contain image references. Preformatted text in a `<pre>` element becomes a fenced code block, so a listing keeps its line breaks and symbols.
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
| F8 | Show the next error |
| F1, Esc | Open Help, close a dialog |

The panel button next to the file name shows or hides the queue. **EN** and **RU** change labels, notices and help. Existing Markdown is left intact. Windows controls use the system language.

## Verify a download

Download the installer or ZIP and `SHA256SUMS.txt` from the same [release](https://github.com/pikov-vitaliy/md-converters-rust/releases). In PowerShell, from the download folder, run the following for version 1.0.4.

```powershell
Get-FileHash -Algorithm SHA256 .\md-converters-rust-1.0.4-setup-x64.exe
Get-Content .\SHA256SUMS.txt
```

For a ZIP, substitute the ZIP file name in the first command. Compare all 64 hexadecimal characters with the entry for the file you downloaded. A mismatch means you should stop and download again from the official release. The second checksum file inside the ZIP covers the EXE. These checks detect changes to the downloads. They do not establish the publisher’s identity. This release has no Windows code signature.

If the app cannot open its window, check the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download). For an offline PC, transfer Microsoft’s Evergreen Standalone Installer x64. If a folder is read-only, pick a writable location under **Change**.

To reset preferences, close all windows and remove `%LOCALAPPDATA%\Listok\settings.json`. Removing the whole `Listok` folder also removes the shared WebView2 profile. Earlier versions of the app were called Listok and use this folder too.
