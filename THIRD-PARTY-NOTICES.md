# Third-party notices

MD Converters Desktop is distributed under the [MIT license](LICENSE). Each dependency retains its own terms. The Windows ZIP and npm package include the following files.

| File | Contents |
| --- | --- |
| `licenses/THIRD-PARTY.txt` | Cargo package names, source links, license expressions and indexed texts, plus Microsoft’s loader terms |
| `licenses/COPYRIGHT-library.html` | Rust standard library copyright and license notices from the distribution toolchain |
| `licenses/WebView2-LICENSE.txt` and `licenses/WebView2-NOTICE.txt` | Original Microsoft license and notices for the static x64 loader |
| `licenses/sources/` | Unmodified source archives of the MPL 2.0 packages listed below |
| `sbom.cdx.json` | CycloneDX 1.6 inventory of the resolved Windows Cargo graph, including build dependencies and the Microsoft loader |

**In the app**, open Help, then Libraries. Search by name and expand an entry to read its terms. The source repository keeps the catalog in [assets/components.json](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/assets/components.json). Older Cargo license strings sometimes use a slash for a choice between licenses. The inventory represents this as `OR`.

## Mozilla Public License 2.0

The following packages are included unchanged. The source files are available inside the distribution as gzip-compressed tar archives with the `.crate` extension. You may also retrieve them directly from crates.io.

- [cssparser 0.38.0](https://static.crates.io/crates/cssparser/cssparser-0.38.0.crate)
- [cssparser-macros 0.7.1](https://static.crates.io/crates/cssparser-macros/cssparser-macros-0.7.1.crate)
- [dtoa-short 0.3.5](https://static.crates.io/crates/dtoa-short/dtoa-short-0.3.5.crate)

These files remain subject to the [Mozilla Public License 2.0](https://www.mozilla.org/MPL/2.0/). The license text is included in `licenses/THIRD-PARTY.txt`. Checksums for these source archives come from `Cargo.lock`.

## License sources

The catalog reads license and notice files from the locked Cargo archives. The following entries also use files from the source repository.

- [clipboard-win 5.5.0](https://github.com/DoumanAsh/clipboard-win/blob/a71229f8eab05000491982a0e6b4b3e66b3e0c6c/LICENSE) uses the upstream Boost Software License text.
- The [webview2-rs license](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE) covers the three Rust binding crates.
- [adobe-cmap-parser 0.4.1](https://docs.rs/crate/adobe-cmap-parser/0.4.1/source/Cargo.toml.orig), [pdf-extract 0.12.1](https://docs.rs/crate/pdf-extract/0.12.1/source/Cargo.toml.orig) and [type1-encoding-parser 0.1.1](https://docs.rs/crate/type1-encoding-parser/0.1.1/source/Cargo.toml.orig) declare MIT and list Jeff Muizelaar as author. Their archives have no separate license file. The catalog pairs that attribution with the [MIT terms](https://opensource.org/license/mit).

The `pdf-extract` entry also includes [glyph data notices](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/tools/licenses/PDF-glyphs-NOTICE.txt) for the name-to-Unicode mappings. Its [generator](https://docs.rs/crate/pdf-extract/0.12.1/source/src/glyphlist-export.py) identifies the extended glyph list, TeX mappings and Apache PDFBox additions. Adobe and Apache notices appear both in the application and in `licenses/THIRD-PARTY.txt`.

## Microsoft WebView2

The Windows executable links the x64 loader from [Microsoft.Web.WebView2 1.0.3800.47](https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47), as provided by `webview2-com-sys`. The Rust bindings and the Microsoft loader have separate notices. Microsoft Edge WebView2 Runtime is installed separately and is subject to Microsoft's terms.

The inventory describes packages selected by Cargo for Windows x64, including build tools. It does not enumerate every internal compiler component, operating system library or the installed WebView2 Runtime. Cargo hashes identify source archives. The loader hash identifies the static library. The application hash identifies the distributed EXE.

## Сторонние компоненты

[Лицензия MIT](LICENSE) относится к коду приложения. У сторонних компонентов свои условия. В программе откройте «Справка», затем «Библиотеки». Там можно найти компонент по названию и прочитать его лицензию.

В обоих дистрибутивах папка `licenses` содержит тексты лицензий, уведомления Microsoft и сведения о стандартной библиотеке Rust. В `licenses/sources` лежат исходные архивы трёх перечисленных выше библиотек MPL 2.0 без изменений. Архив `.crate` можно открыть как `.tar.gz`.

Условия для [clipboard-win 5.5.0](https://github.com/DoumanAsh/clipboard-win/blob/a71229f8eab05000491982a0e6b4b3e66b3e0c6c/LICENSE) и [webview2-rs](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE) взяты из репозиториев этих библиотек. Три библиотеки чтения PDF указывают лицензию MIT и автора Jeff Muizelaar в описаниях пакетов [adobe-cmap-parser 0.4.1](https://docs.rs/crate/adobe-cmap-parser/0.4.1/source/Cargo.toml.orig), [pdf-extract 0.12.1](https://docs.rs/crate/pdf-extract/0.12.1/source/Cargo.toml.orig) и [type1-encoding-parser 0.1.1](https://docs.rs/crate/type1-encoding-parser/0.1.1/source/Cargo.toml.orig). В перечне приведены эти сведения и [условия MIT](https://opensource.org/license/mit).

У записи `pdf-extract` есть отдельный раздел об [источниках таблиц символов](https://github.com/pikov-vitaliy/md-converters-rust/blob/main/tools/licenses/PDF-glyphs-NOTICE.txt), включая уведомления Adobe и Apache. Найти его можно в программе и в файле `licenses/THIRD-PARTY.txt`.

Файл `sbom.cdx.json` описывает зависимости Cargo для Windows x64, включая средства сборки, и встроенный загрузчик WebView2. Контрольные суммы относятся к исходным архивам Cargo, статической библиотеке загрузчика и файлу программы соответственно. Внутренние компоненты компилятора, системные библиотеки и отдельно установленная среда WebView2 в эту опись не входят.
