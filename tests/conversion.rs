//! Небольшие документы строятся в памяти. Не требуется Office или сеть.
use encoding_rs::WINDOWS_1251;
use md_converters_rust::convert::{FORMATS, MAX_MARKDOWN, convert, convert_with_language};
use md_converters_rust::locale::{Language, Topic};
use md_converters_rust::preview;
use std::io::{Cursor, Write};
use zip::{ZipWriter, write::SimpleFileOptions};

fn package(parts: &[(&str, &str)]) -> Vec<u8> {
    let parts: Vec<_> = parts
        .iter()
        .map(|(name, body)| (*name, body.as_bytes()))
        .collect();
    package_bytes(&parts)
}

fn package_bytes(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in parts {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn md(ext: &str, data: &[u8]) -> String {
    convert(ext, data).unwrap().markdown
}

#[test]
fn slides_respect_main_order_and_ignore_section_indexes() {
    let body = package(&[
        (
            "ppt/presentation.xml",
            r#"<presentation xmlns:r="rels" xmlns:s="sections">
        <sldIdLst><sldId id="7" r:id="b"/><sldId id="8" r:id="a"/></sldIdLst>
        <s:section><s:sldIdLst><s:sldId id="7"/></s:sldIdLst></s:section></presentation>"#,
        ),
        (
            "ppt/_rels/presentation.xml.rels",
            r#"<Relationships>
        <Relationship Id="a" Target="slides/slide1.xml"/>
        <Relationship Id="b" Target="/ppt/slides/slide2.xml"/></Relationships>"#,
        ),
        (
            "ppt/slides/slide1.xml",
            "<sld><p><r><t>Итог</t></r></p></sld>",
        ),
        (
            "ppt/slides/slide2.xml",
            "<sld><p><r><t>Начало</t></r></p></sld>",
        ),
    ]);
    let out = md("pptx", &body);
    assert_eq!(out.trim(), "## Slide 1\n\nНачало\n\n## Slide 2\n\nИтог");
}

#[test]
fn slide_table_and_text_survive() {
    let body = package(&[
        (
            "ppt/presentation.xml",
            r#"<p:presentation xmlns:p="p" xmlns:r="rels"><p:sldIdLst><p:sldId id="256" r:id="rId1"/></p:sldIdLst></p:presentation>"#,
        ),
        (
            "ppt/_rels/presentation.xml.rels",
            r#"<Relationships><Relationship Id="rId1" Target="slides/slide1.xml"/></Relationships>"#,
        ),
        (
            "ppt/slides/slide1.xml",
            r#"<p:sld xmlns:p="p" xmlns:a="a"><p:cSld><p:spTree>
            <p:sp><p:txBody><a:p><a:r><a:t>Итог</a:t></a:r></a:p></p:txBody></p:sp>
            <p:graphicFrame><a:graphic><a:graphicData><a:tbl>
              <a:tr><a:tc><a:txBody><a:p><a:r><a:t>A</a:t></a:r></a:p></a:txBody></a:tc><a:tc><a:txBody><a:p><a:r><a:t>B</a:t></a:r></a:p></a:txBody></a:tc></a:tr>
              <a:tr><a:tc><a:txBody><a:p><a:r><a:t>1</a:t></a:r></a:p></a:txBody></a:tc><a:tc><a:txBody><a:p><a:r><a:t>2</a:t></a:r></a:p></a:txBody></a:tc></a:tr>
            </a:tbl></a:graphicData></a:graphic></p:graphicFrame>
            </p:spTree></p:cSld></p:sld>"#,
        ),
    ]);
    assert_eq!(
        md("pptx", &body),
        "## Slide 1\n\nИтог\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n"
    );
}

#[test]
fn epub_decodes_url_encoded_cyrillic_in_chapter_name() {
    let body = package(&[
        (
            "META-INF/container.xml",
            r#"<container><rootfile full-path="Book/main.opf"/></container>"#,
        ),
        (
            "Book/main.opf",
            r#"<package><item id="a" href="Text/%D0%AF%20%D0%B8%20Rust.xhtml#top"/><itemref idref="a"/></package>"#,
        ),
        (
            "Book/Text/Я и Rust.xhtml",
            "<html><body><h1>Глава</h1></body></html>",
        ),
    ]);
    assert_eq!(md("epub", &body).trim(), "# Глава");
}

#[test]
fn odt_retains_explicit_whitespace() {
    let body = package(&[(
        "content.xml",
        r#"<office xmlns:t="text"><t:h t:outline-level="2">Урок</t:h><t:p>Раз<t:s/>два<t:s t:c="2"/>три<t:tab/>4<t:line-break/>5</t:p></office>"#,
    )]);
    assert_eq!(md("odt", &body), "## Урок\n\nРаз два  три\t4\n5\n");
}

#[test]
fn word_links_keep_web_addresses_only_and_use_own_styles() {
    let body = package(&[
        (
            "word/document.xml",
            r#"<document xmlns:r="rels"><body>
          <p><pPr><pStyle val="2"/></pPr><r><t>Тема</t></r></p>
          <p><hyperlink r:id="a"><r><t>Учеб</t></r><r><t>ник</t></r></hyperlink></p>
          <p><hyperlink r:id="b"><r><t>Файл</t></r></hyperlink></p>
          <p><r><rPr><b/></rPr><t>Текст</t></r><del><r><t>Убрано</t></r></del></p>
        </body></document>"#,
        ),
        (
            "word/styles.xml",
            r#"<styles><style type="paragraph" styleId="2"><name val="Заголовок 2"/></style></styles>"#,
        ),
        (
            "word/_rels/document.xml.rels",
            r#"<Relationships>
          <Relationship Id="a" Target="https://example.org/book" Type="rels/hyperlink"/>
          <Relationship Id="b" Target="file:///C:/test.docx" Type="rels/hyperlink"/>
        </Relationships>"#,
        ),
    ]);
    assert_eq!(
        md("docx", &body),
        "## Тема\n\n[Учебник](https://example.org/book)\n\nФайл\n\n**Текст**\n"
    );
}

#[test]
fn csv_honours_excel_separator_and_quoted_cells() {
    let out = md(
        "csv",
        "sep=;\r\nГруппа;Тема\r\nА;\"План; часть 1|2\"\r\n".as_bytes(),
    );
    assert_eq!(
        out,
        "| Группа | Тема |\n| --- | --- |\n| А | План; часть 1\\|2 |\n"
    );
}

#[test]
fn csv_does_not_eat_a_normal_first_row() {
    let out = md("csv", b"sep=header,other\n1,\"a\nb\"");
    assert_eq!(
        out,
        "| sep=header | other |\n| --- | --- |\n| 1 | a<br>b |\n"
    );
}

/// A TAR archive as the `tar` library writes it: a folder entry, then one file.
fn tar_archive(name: &str, body: &str) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    let mut folder = tar::Header::new_gnu();
    folder.set_entry_type(tar::EntryType::Directory);
    folder.set_mode(0o755);
    folder.set_size(0);
    tar.append_data(&mut folder, "empty/", std::io::empty())
        .unwrap();
    let mut file = tar::Header::new_gnu();
    file.set_mode(0o644);
    file.set_size(body.len() as u64);
    tar.append_data(&mut file, name, body.as_bytes()).unwrap();
    tar.into_inner().unwrap()
}

/// An archive made by 7-Zip 26.00 (x64) with default settings, LZMA2 and a compressed header.
/// It was packed from `a.txt` with the seven bytes `7Z TEXT` and an empty folder `empty`:
/// `7z a -t7z a.7z a.txt empty`
const SEVEN_ZIP: &[u8] = &[
    0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c, 0x00, 0x04, 0x4a, 0x62, 0xdd, 0x49, 0x68, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xdc, 0x72, 0x51, 0x83,
    0x01, 0x00, 0x06, 0x37, 0x5a, 0x20, 0x54, 0x45, 0x58, 0x54, 0x00, 0x00, 0x00, 0x81, 0x33, 0x07,
    0xae, 0x0f, 0xce, 0x85, 0xae, 0x92, 0xf7, 0xa0, 0x6d, 0xf3, 0x97, 0xf0, 0x9f, 0xe0, 0x73, 0xa3,
    0xf4, 0x8b, 0xb7, 0x60, 0x70, 0xc9, 0x6b, 0x84, 0xc0, 0x4b, 0x96, 0xee, 0x5a, 0x57, 0xb4, 0xe2,
    0xa7, 0xc4, 0xc1, 0x5f, 0x0f, 0xc5, 0xd9, 0xe6, 0x34, 0x9c, 0x38, 0xc2, 0xaf, 0x38, 0xea, 0x5c,
    0xcc, 0x2c, 0x98, 0x6a, 0x16, 0x90, 0x8a, 0x36, 0x5d, 0xbd, 0x88, 0xe3, 0x4a, 0x14, 0x17, 0x63,
    0x5d, 0x76, 0x3f, 0xb3, 0xef, 0xfa, 0xfb, 0x61, 0x00, 0x61, 0xa2, 0xa2, 0x99, 0xed, 0xa8, 0x66,
    0x38, 0xdd, 0x20, 0x3b, 0x14, 0xb4, 0x00, 0x00, 0x17, 0x06, 0x0b, 0x01, 0x09, 0x5d, 0x00, 0x07,
    0x0b, 0x01, 0x00, 0x01, 0x23, 0x03, 0x01, 0x01, 0x05, 0x5d, 0x00, 0x10, 0x00, 0x00, 0x0c, 0x6e,
    0x0a, 0x01, 0x55, 0x53, 0xd3, 0x1f, 0x00, 0x00,
];

#[test]
fn archive_keeps_text_and_excludes_nested_archives() {
    // The nested archive is a real one: a file that only carries the extension would be
    // skipped as unreadable even if nested archives were opened.
    let inner = package(&[("inner.txt", "INNER TEXT")]);
    assert_eq!(md("zip", &inner), "# inner.txt\n\nINNER TEXT\n");
    let body = package_bytes(&[
        ("data/day.txt", "Первый".as_bytes()),
        ("a.md", "Второй".as_bytes()),
        ("z.zip", &inner),
        ("a.bmp", b"SKIP2"),
    ]);
    let d = convert("zip", &body).unwrap();
    assert!(d.markdown.contains("Первый") && d.markdown.contains("Второй"));
    assert!(!d.markdown.contains("SKIP"));
    assert!(!d.markdown.contains("INNER TEXT") && !d.markdown.contains("inner.txt"));
    assert_eq!(
        d.markdown,
        "# data/day.txt\n\nПервый\n\n\n---\n\n# a.md\n\nВторой\n"
    );
    assert!(d.notices[0].ru.contains("Пропущено: 2"));
    assert_eq!(d.notices.len(), 1);

    // The same holds for TAR and 7z inside a ZIP.
    let tar = tar_archive("in-tar.txt", "TAR INNER");
    assert_eq!(md("tar", &tar), "# in-tar.txt\n\nTAR INNER\n");
    assert_eq!(md("7z", SEVEN_ZIP), "# a.txt\n\n7Z TEXT\n");
    let body = package_bytes(&[("a.txt", b"Outer"), ("in.tar", &tar), ("in.7z", SEVEN_ZIP)]);
    let d = convert("zip", &body).unwrap();
    assert_eq!(d.markdown, "# a.txt\n\nOuter\n");
    assert_eq!(d.notices.len(), 1);
    assert_eq!(d.notices[0].en, "Files combined: 1. Skipped: 2.");
}

#[test]
fn tar_and_7z_archives_are_read() {
    // The folder entry of each archive is neither read nor counted as skipped.
    for (ext, data, text) in [
        (
            "tar",
            tar_archive("a.txt", "TAR TEXT"),
            "# a.txt\n\nTAR TEXT\n",
        ),
        ("7z", SEVEN_ZIP.to_vec(), "# a.txt\n\n7Z TEXT\n"),
    ] {
        let doc = convert(ext, &data).unwrap();
        assert_eq!(doc.markdown, text, "{ext}");
        assert_eq!(doc.notices.len(), 1, "{ext}");
        assert_eq!(doc.notices[0].en, "Files combined: 1. Skipped: 0.", "{ext}");
        assert_eq!(
            doc.notices[0].ru, "В одном документе собрано файлов: 1. Пропущено: 0.",
            "{ext}"
        );
    }
}

fn position(data: &[u8], mark: &[u8]) -> usize {
    data.windows(mark.len())
        .position(|window| window == mark)
        .unwrap()
}

#[test]
fn archive_entry_with_overstated_size_is_damaged() {
    const DAMAGED_EN: &str = "A file in the archive is damaged.";
    const DAMAGED_RU: &str = "Повреждён файл внутри архива.";
    let text = "HELLO WORLD HELLO WORLD HELLO WORLD";

    // A stored ZIP entry of 35 bytes whose headers claim 60 bytes of data.
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("a.txt", stored).unwrap();
    zip.write_all(text.as_bytes()).unwrap();
    let mut data = zip.finish().unwrap().into_inner();
    assert_eq!(
        md("zip", &data),
        "# a.txt\n\nHELLO WORLD HELLO WORLD HELLO WORLD\n"
    );
    // The size after unpacking: once in the local header and once in the central directory.
    let local = position(&data, b"PK\x03\x04") + 22;
    let central = position(&data, b"PK\x01\x02") + 24;
    for at in [local, central] {
        assert_eq!(data[at..at + 4], 35u32.to_le_bytes());
        data[at..at + 4].copy_from_slice(&60u32.to_le_bytes());
    }
    let error = convert("zip", &data).unwrap_err();
    assert_eq!(error.en, DAMAGED_EN);
    assert_eq!(error.ru, DAMAGED_RU);

    // A TAR file cut off inside the data of its entry: the header promises 600 bytes and
    // 100 of them are there.
    let whole = tar_archive("a.txt", &"T".repeat(600));
    assert_eq!(
        md("tar", &whole),
        format!("# a.txt\n\n{}\n", "T".repeat(600))
    );
    let error = convert("tar", &whole[..2 * 512 + 100]).unwrap_err();
    assert_eq!(error.en, DAMAGED_EN);
    assert_eq!(error.ru, DAMAGED_RU);
}

#[test]
fn archive_skips_broken_tables_and_reports_both_sources() {
    let data = package(&[
        ("bad.csv", "A,B\n1,\"unfinished\n2,3"),
        ("bad.json", r#"{"x":1,"x":2}"#),
        ("good.txt", "Исходный текст"),
    ]);
    let doc = convert("zip", &data).unwrap();
    assert_eq!(doc.markdown, "# good.txt\n\nИсходный текст\n");
    assert!(doc.notices[0].ru.contains("Пропущено: 2"));
    assert!(doc.notices[1].ru.contains("bad.csv") && doc.notices[1].ru.contains("кавычк"));
    assert!(doc.notices[2].ru.contains("bad.json") && doc.notices[2].ru.contains("повтор"));
}

/// Renames an archive entry without moving a byte: once in its local header and once in the
/// central directory.
fn rename_entry(zip: &mut [u8], from: &str, to: &str) {
    assert_eq!(from.len(), to.len());
    let mut places = 0;
    let mut at = 0;
    while at + from.len() <= zip.len() {
        if &zip[at..at + from.len()] == from.as_bytes() {
            zip[at..at + from.len()].copy_from_slice(to.as_bytes());
            places += 1;
            at += from.len();
        } else {
            at += 1;
        }
    }
    assert_eq!(places, 2, "{from}");
}

#[test]
fn zip_with_repeated_names_reports_the_loss() {
    const SAME_NAME_EN: &str = "The archive has entries with the same name. Only one entry of each name was considered, so some data may be missing.";
    const SAME_NAME_RU: &str = "В архиве есть записи с одинаковыми именами. Из одноимённых записей учтена только одна, часть данных могла быть пропущена.";

    let mut two = package(&[("a.txt", "One"), ("b.txt", "Two")]);
    rename_entry(&mut two, "b.txt", "a.txt");
    let doc = convert("zip", &two).unwrap();
    assert_eq!(doc.markdown, "# a.txt\n\nTwo\n");
    assert_eq!(doc.notices.len(), 2);
    assert_eq!(doc.notices[0].en, "Files combined: 1. Skipped: 0.");
    assert_eq!(
        doc.notices[0].ru,
        "В одном документе собрано файлов: 1. Пропущено: 0."
    );
    assert_eq!(doc.notices[1].en, SAME_NAME_EN);
    assert_eq!(doc.notices[1].ru, SAME_NAME_RU);

    let mut three = package(&[("a.txt", "One"), ("b.txt", "Two"), ("c.txt", "Three")]);
    rename_entry(&mut three, "b.txt", "a.txt");
    rename_entry(&mut three, "c.txt", "a.txt");
    let doc = convert("zip", &three).unwrap();
    assert_eq!(doc.markdown, "# a.txt\n\nThree\n");
    assert_eq!(doc.notices.len(), 2);
    assert_eq!(
        doc.notices[0].ru,
        "В одном документе собрано файлов: 1. Пропущено: 0."
    );
    assert_eq!(doc.notices[1].ru, SAME_NAME_RU);

    // The repeated name belongs to a format that is skipped: the text of the other file stays
    // and the notice is still there.
    let mut skipped = package(&[("good.txt", "Good"), ("a.bmp", "One"), ("b.bmp", "Two")]);
    rename_entry(&mut skipped, "b.bmp", "a.bmp");
    let doc = convert("zip", &skipped).unwrap();
    assert_eq!(doc.markdown, "# good.txt\n\nGood\n");
    assert_eq!(doc.notices.len(), 2);
    assert_eq!(
        doc.notices[0].ru,
        "В одном документе собрано файлов: 1. Пропущено: 1."
    );
    assert_eq!(doc.notices[1].ru, SAME_NAME_RU);

    // Three files with notices of their own do not push the notice about names out.
    let mut noisy = package(&[
        ("bad1.csv", "A,B\n1,\"unfinished\n2,3"),
        ("bad.json", r#"{"x":1,"x":2}"#),
        ("bad2.csv", "A,B\n1,\"unfinished\n2,3"),
        ("a.txt", "One"),
        ("b.txt", "Two"),
    ]);
    rename_entry(&mut noisy, "b.txt", "a.txt");
    let doc = convert("zip", &noisy).unwrap();
    assert_eq!(doc.markdown, "# a.txt\n\nTwo\n");
    assert_eq!(doc.notices.len(), 5);
    assert_eq!(
        doc.notices[0].ru,
        "В одном документе собрано файлов: 1. Пропущено: 3."
    );
    assert_eq!(doc.notices[1].ru, SAME_NAME_RU);
    assert!(doc.notices[2].ru.contains("bad1.csv") && doc.notices[2].ru.contains("кавычк"));
    assert!(doc.notices[3].ru.contains("bad.json") && doc.notices[3].ru.contains("повтор"));
    assert!(doc.notices[4].ru.contains("bad2.csv") && doc.notices[4].ru.contains("кавычк"));

    // Different names: both files are read and nothing is said about names.
    let doc = convert("zip", &package(&[("a.txt", "One"), ("b.txt", "Two")])).unwrap();
    assert_eq!(doc.markdown, "# a.txt\n\nOne\n\n\n---\n\n# b.txt\n\nTwo\n");
    assert_eq!(doc.notices.len(), 1);
    assert_eq!(doc.notices[0].en, "Files combined: 2. Skipped: 0.");
    assert_eq!(
        doc.notices[0].ru,
        "В одном документе собрано файлов: 2. Пропущено: 0."
    );
}

#[test]
fn binary_empty_and_unknown_are_refused() {
    assert!(convert("txt", b"one\0two").is_err());
    assert!(convert("txt", b" \n").is_err());
    assert!(convert("bin", b"abc").is_err());
    for ext in FORMATS {
        assert!(convert(ext, b"").is_err(), "{ext}");
    }
}

#[test]
fn damaged_inputs_are_not_silent_successes() {
    for ext in [
        "pdf", "docx", "pptx", "odt", "xls", "xlsx", "epub", "zip", "tar", "7z", "json", "ipynb",
        "xml", "msg",
    ] {
        assert!(convert(ext, b"bad data").is_err(), "{ext}");
    }
}

#[test]
fn size_limit_includes_final_newline() {
    let large = vec![b'a'; MAX_MARKDOWN];
    assert!(convert("txt", &large).is_err());
    assert_eq!(md("txt", &large[..MAX_MARKDOWN - 1]).len(), MAX_MARKDOWN);
}

#[test]
fn text_handles_bom_and_old_cyrillic() {
    let d = convert("txt", b"\xcf\xf0\xe8\xe2\xe5\xf2").unwrap();
    assert_eq!(d.markdown, "Привет\n");
    assert!(!d.notices.is_empty());
    assert_eq!(md("md", b"\xef\xbb\xbf  a\r\nb\r"), "  a\nb\n");
    assert_eq!(md("txt", b"\xff\xfe\x2f\x04"), "Я\n");
}

#[test]
fn no_network_elements_in_preview() {
    let out = preview::render(
        "<script>not a tag</script>\n\n![text](https://example.org/a.png) [link](https://example.org/)",
    );
    assert!(!out.contains("<script") && !out.contains("<a ") && !out.contains("<img"));
    assert!(out.contains("link") && out.contains("text"));
    // A block of HTML is not dropped either: all of it is shown as text.
    assert_eq!(
        out,
        "&lt;script&gt;not a tag&lt;/script&gt;\n<p>text link</p>\n"
    );
    assert_eq!(
        preview::render(
            "<div class=\"x\">\n<img src=\"https://example.org/a.png\" onerror=\"alert(1)\">\n</div>\n"
        ),
        "&lt;div class=\"x\"&gt;\n&lt;img src=\"https://example.org/a.png\" onerror=\"alert(1)\"&gt;\n&lt;/div&gt;\n"
    );

    // HTML inside a paragraph, a heading and table cells is shown as typed, not as elements.
    let out = preview::render(concat!(
        "a <img src=https://example.org/x.png onerror=alert(1)> b\n\n",
        "# Title <b onclick=alert(2)>bold</b>\n\n",
        "| A <i id=x>h</i> | B |\n| --- | --- |\n",
        "| <a href=https://example.org/>x</a> | <img src=x onerror=alert(3)> |\n",
    ));
    assert_eq!(
        out,
        concat!(
            "<p>a &lt;img src=https://example.org/x.png onerror=alert(1)&gt; b</p>\n",
            "<h1>Title &lt;b onclick=alert(2)&gt;bold&lt;/b&gt;</h1>\n",
            "<table><thead><tr><th>A &lt;i id=x&gt;h&lt;/i&gt;</th><th>B</th></tr></thead><tbody>\n",
            "<tr><td>&lt;a href=https://example.org/&gt;x&lt;/a&gt;</td>",
            "<td>&lt;img src=x onerror=alert(3)&gt;</td></tr>\n",
            "</tbody></table>\n",
        )
    );
    assert!(!out.contains("<img") && !out.contains("<b ") && !out.contains("<a "));
    // Every element of the result is one the preview builds itself, and none has an attribute.
    let elements: Vec<_> = out
        .split('<')
        .skip(1)
        .map(|rest| rest.split('>').next().unwrap())
        .collect();
    assert_eq!(
        elements,
        [
            "p", "/p", "h1", "/h1", "table", "thead", "tr", "th", "/th", "th", "/th", "/tr",
            "/thead", "tbody", "tr", "td", "/td", "td", "/td", "/tr", "/tbody", "/table",
        ]
    );
}

#[test]
fn preview_never_cuts_a_character_or_changes_the_document() {
    let input = "я".repeat(79_999) + "a🙂последняя строка";
    let out = preview::excerpt(&input);
    assert_eq!(out.len(), 159_999);
    assert!(out.ends_with('a') && input.ends_with("последняя строка"));
}

#[test]
fn preview_caps_container_nesting() {
    let quotes =
        |n: usize, body: &str| "<blockquote>\n".repeat(n) + body + &"</blockquote>\n".repeat(n);
    // Обычная вложенность показывается как раньше.
    assert_eq!(
        preview::render("> a\n> > b\n"),
        "<blockquote>\n<p>a</p>\n<blockquote>\n<p>b</p>\n</blockquote>\n</blockquote>\n"
    );
    assert_eq!(
        preview::render(&(">".repeat(32) + " x\n")),
        quotes(32, "<p>x</p>\n")
    );
    // Цитата глубже 32-го уровня остаётся текстом на 32-м.
    assert_eq!(
        preview::render(&(">".repeat(33) + " x\n")),
        quotes(32, "<p>x</p>\n")
    );
    let deep = preview::render(&(">".repeat(159_990) + " x\n"));
    assert_eq!(deep.matches("<blockquote>").count(), 32);
    assert_eq!(deep, quotes(32, "<p>x</p>\n"));
    assert!(deep.len() < 4096);
    // После скрытых уровней разметка закрывается там же, где открыта.
    assert_eq!(
        preview::render(&(">".repeat(40) + " x\n\nafter\n")),
        quotes(32, "<p>x</p>\n") + "<p>after</p>\n"
    );
    assert_eq!(
        preview::render(&("> ".repeat(34) + "deep\n>\n> back\n")),
        "<blockquote>\n".repeat(32)
            + "<p>deep</p>\n"
            + &"</blockquote>\n".repeat(31)
            + "<p>back</p>\n</blockquote>\n"
    );

    // Список занимает два уровня: сам список и его пункт.
    let lists = |body: &str| {
        "<ul>\n<li>\n".repeat(15)
            + "<ul>\n<li>"
            + body
            + "</li>\n</ul>\n"
            + &"</li>\n</ul>\n".repeat(15)
    };
    assert_eq!(preview::render(&("- ".repeat(16) + "x")), lists("x"));
    let nested = preview::render(&("- ".repeat(100) + "x"));
    assert_eq!(nested.matches("<ul>").count(), 16);
    assert_eq!(nested, lists("x"));
    // Пункты скрытого списка не склеиваются в одно слово.
    let mut siblings = String::new();
    for level in 0..16 {
        siblings += &("  ".repeat(level) + "- t\n");
    }
    siblings += &("  ".repeat(16) + "- a\n" + &"  ".repeat(16) + "- b\n");
    assert_eq!(
        preview::render(&siblings),
        "<ul>\n<li>t\n".repeat(15)
            + "<ul>\n<li>t<br />\na<br />\nb</li>\n</ul>\n"
            + &"</li>\n</ul>\n".repeat(15)
    );
    // Разрыв строки ставится один раз и только после текста строки: после абзаца он
    // не нужен, а выделение, код, ссылка, картинка и сноска в конце строки его не отменяют.
    let hidden = |tail: &str| {
        let mut list = String::new();
        for level in 0..15 {
            list += &("  ".repeat(level) + "- t\n");
        }
        preview::render(&(list + &"  ".repeat(15) + tail))
    };
    let shown = |item: &str| {
        "<ul>\n<li>t\n".repeat(15)
            + "<ul>\n<li>"
            + item
            + "</li>\n</ul>\n"
            + &"</li>\n</ul>\n".repeat(15)
    };
    let deeper = "\n".to_owned() + &"  ".repeat(16);
    assert_eq!(hidden(&format!("- t{deeper}- - a\n")), shown("t<br />\na"));
    assert_eq!(
        hidden(&format!("- t{deeper}- a\n{deeper}- b\n")),
        shown("t<br />\n<p>a</p>\n<p>b</p>\n")
    );
    for (source, text) in [
        ("t *e*", "t <em>e</em>"),
        ("t `c`", "t <code>c</code>"),
        ("t [l](https://example.org/)", "t l"),
        ("t ![i](https://example.org/i.png)", "t i"),
        ("t <b>", "t &lt;b&gt;"),
    ] {
        assert_eq!(
            hidden(&format!("- {source}{deeper}- a\n")),
            shown(&format!("{text}<br />\na")),
            "{source}"
        );
    }
    // Разрыв, записанный в самом документе, второго не получает.
    assert_eq!(
        hidden(&format!("- t<br>{deeper}- a\n")),
        shown("t<br />\na")
    );
    assert_eq!(
        hidden(&format!("- t  \n{}u{deeper}- a\n", "  ".repeat(16))),
        shown("t<br />\nu<br />\na")
    );
    assert_eq!(
        hidden(&format!("- t[^1]{deeper}- a\n\n[^1]: n\n")),
        shown("t[^1]<br />\na")
            + "<div class=\"footnote-definition\"><span class=\"footnote-definition-label\">[^1]</span>\n<p>n</p>\n</div>\n"
    );
    // Список не показывается без своих пунктов: десять троек «цитата, список, пункт»
    // занимают 30 уровней, одиннадцатая цитата – 31-й, для списка с пунктом места нет.
    assert_eq!(
        preview::render(&("> - ".repeat(60) + "x")),
        "<blockquote>\n<ul>\n<li>\n".repeat(10)
            + "<blockquote>\nx</blockquote>\n"
            + &"</li>\n</ul>\n</blockquote>\n".repeat(10)
    );
}

#[test]
fn preview_caps_emphasis_nesting() {
    // Обычная вложенность показывается как раньше.
    assert_eq!(
        preview::render("*a **b ~~c~~** d*\n"),
        "<p><em>a <strong>b <del>c</del></strong> d</em></p>\n"
    );
    let nested = |n: usize| preview::render(&("*a ".repeat(n) + "x" + &"*".repeat(n) + "\n"));
    let marked = |plain: usize| {
        "<p>".to_owned()
            + &"<em>a ".repeat(32)
            + &"a ".repeat(plain)
            + "x"
            + &"</em>".repeat(32)
            + "</p>\n"
    };
    assert_eq!(nested(3), "<p><em>a <em>a <em>a x</em></em></em></p>\n");
    assert_eq!(nested(32), marked(0));
    // Выделение глубже 32-го уровня остаётся текстом без своей разметки.
    assert_eq!(nested(33), marked(1));
    let deep = nested(20_000);
    assert_eq!(deep.matches("<em>").count(), 32);
    assert_eq!(deep, marked(19_968));
    // Полужирный и зачёркнутый текст считаются вместе с курсивом.
    assert_eq!(
        preview::render(&("**a ~~b ".repeat(20) + "x" + &"~~**".repeat(20) + "\n")),
        "<p>".to_owned()
            + &"<strong>a <del>b ".repeat(16)
            + &"a b ".repeat(4)
            + "x"
            + &"</del></strong>".repeat(16)
            + "</p>\n"
    );
    // После скрытых уровней счёт начинается заново.
    assert_eq!(
        preview::render(&("*a ".repeat(40) + "x" + &"*".repeat(40) + "\n\n*after*\n")),
        marked(8) + "<p><em>after</em></p>\n"
    );
    // Выделения считаются отдельно от цитат и списков.
    assert_eq!(
        preview::render(&(">".repeat(32) + " *x*\n")),
        "<blockquote>\n".repeat(32) + "<p><em>x</em></p>\n" + &"</blockquote>\n".repeat(32)
    );
    assert_eq!(
        preview::render(&("- ".repeat(16) + &"*a ".repeat(32) + "x" + &"*".repeat(32))),
        "<ul>\n<li>\n".repeat(15)
            + "<ul>\n<li>"
            + &"<em>a ".repeat(32)
            + "x"
            + &"</em>".repeat(32)
            + "</li>\n</ul>\n"
            + &"</li>\n</ul>\n".repeat(15)
    );
}

#[test]
fn json_includes_extra_keys_in_original_order() {
    let out = md("json", br#"[{"b":1,"a":2},{"c":3}]"#);
    assert_eq!(
        out,
        "| b | a | c |\n| --- | --- | --- |\n| 1 | 2 |  |\n|  |  | 3 |\n"
    );
}

#[test]
fn archive_file_limit_is_applied_before_collecting_output() {
    let names: Vec<_> = (0..201).map(|i| format!("{i}.txt")).collect();
    let parts: Vec<_> = names.iter().map(|name| (name.as_str(), "test")).collect();
    assert!(
        convert("zip", &package(&parts))
            .unwrap_err()
            .ru
            .contains("200")
    );
}

#[test]
fn localized_display_name_does_not_break_builtin_word_heading() {
    let doc = package(&[
        (
            "word/document.xml",
            r#"<document><body><p><pStyle val="Heading1"/><r><t>Guide</t></r></p></body></document>"#,
        ),
        (
            "word/styles.xml",
            r#"<styles><style styleId="Heading1"><name val="Titre 1"/></style></styles>"#,
        ),
    ]);
    assert_eq!(md("docx", &doc), "# Guide\n");
}

#[test]
fn presentation_without_slide_list_has_clear_message() {
    let doc = package(&[
        ("ppt/presentation.xml", "<presentation/>"),
        ("ppt/_rels/presentation.xml.rels", "<Relationships/>"),
    ]);
    assert!(
        convert("pptx", &doc)
            .unwrap_err()
            .ru
            .contains("списка слайдов")
    );
}

#[test]
fn epub_cannot_reinterpret_encoded_slashes_as_path_separators() {
    let body = package(&[
        (
            "META-INF/container.xml",
            r#"<container><rootfile full-path="Book/main.opf"/></container>"#,
        ),
        (
            "Book/main.opf",
            r#"<package><item id="a" href="%2E%2E%2Fintro.xhtml"/><itemref idref="a"/></package>"#,
        ),
        ("intro.xhtml", "<p>Wrong chapter</p>"),
    ]);
    assert!(convert("epub", &body).is_err());
}

#[test]
fn xml_and_json_errors_show_location_in_russian() {
    for (ext, body) in [
        ("json", "{\n\"a\":}"),
        ("ipynb", "[\n?"),
        ("xml", "<a>\n</b>"),
    ] {
        let msg = convert(ext, body.as_bytes()).unwrap_err().ru;
        assert!(msg.contains("строку") && msg.contains("позицию"), "{msg}");
    }
}

#[test]
fn explicit_spaces_in_odt_are_bounded() {
    let body = package(&[(
        "content.xml",
        r#"<office><p>Текст<s c="6291456"/>Конец</p></office>"#,
    )]);
    assert!(convert("odt", &body).unwrap_err().ru.contains("6 МиБ"));
}

#[test]
fn quoted_csv_value_is_not_a_separator_directive() {
    assert!(md("csv", b"\"sep=;\"\na\nb\n").starts_with("| sep=; |"));
}

#[test]
fn hyperlink_in_word_table_preserves_its_address() {
    let doc = package(&[
        (
            "word/document.xml",
            r#"<document xmlns:r="rels"><body><tbl><tr><tc><p><hyperlink r:id="a"><r><t>Сайт</t></r></hyperlink></p></tc></tr></tbl></body></document>"#,
        ),
        (
            "word/_rels/document.xml.rels",
            r#"<Relationships><Relationship Id="a" Type="rels/hyperlink" Target="https://example.org/a(1)"/></Relationships>"#,
        ),
    ]);
    assert_eq!(
        md("docx", &doc),
        "| [Сайт](https://example.org/a%281%29) |\n| --- |\n"
    );
}

#[test]
fn msg_with_incomplete_utf16_falls_back_to_available_text() {
    let mut store = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    store
        .create_stream("/__substg1.0_1000001F")
        .unwrap()
        .write_all(b"A\0B")
        .unwrap();
    store
        .create_stream("/__substg1.0_1000001E")
        .unwrap()
        .write_all(b"Fallback body")
        .unwrap();
    let data = store.into_inner().into_inner();
    assert_eq!(md("msg", &data), "Fallback body\n");
}

#[test]
fn epub_supports_literal_percent_names_but_prefers_the_decoded_chapter() {
    let mut parts = vec![
        (
            "META-INF/container.xml",
            r#"<container><rootfile full-path="Book/main.opf"/></container>"#,
        ),
        (
            "Book/main.opf",
            r#"<package><item id="a" href="Text/../Text/%D0%AF.xhtml#p"/><itemref idref="a"/></package>"#,
        ),
        ("Book/Text/%D0%AF.xhtml", "<p>Кодированное имя</p>"),
    ];
    assert_eq!(md("epub", &package(&parts)).trim(), "Кодированное имя");
    parts.push(("Book/Text/Я.xhtml", "<p>Обычное имя</p>"));
    assert_eq!(md("epub", &package(&parts)).trim(), "Обычное имя");
}

#[test]
fn spreadsheet_date_and_duration_labels_survive_xlsx_input() {
    let data = package(&[
        (
            "[Content_Types].xml",
            r#"<Types><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
        ),
        (
            "xl/workbook.xml",
            r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Schedule" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
        ),
        (
            "xl/styles.xml",
            r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cellXfs count="3"><xf numFmtId="0"/><xf numFmtId="14"/><xf numFmtId="46"/></cellXfs></styleSheet>"#,
        ),
        (
            "xl/worksheets/sheet1.xml",
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" s="1"><v>25569</v></c><c r="B1" s="2"><v>1.5</v></c></row></sheetData></worksheet>"#,
        ),
    ]);
    use calamine::Reader;
    calamine::Xlsx::new(Cursor::new(&data)).expect("test workbook opens");
    assert!(md("xlsx", &data).contains("| 1970-01-01 | 36:00:00 |"));
}

/// Значения ячеек с знаками разметки Markdown и как они должны выглядеть в таблице:
/// знак получает обратную косую черту и показывается так, как набран (решение 4 плана).
const LITERAL_CELLS: [(&str, &str); 8] = [
    ("[a](b)", r"\[a](b)"),
    ("<br>", r"\<br>"),
    ("2*3*4", r"2\*3\*4"),
    ("__init__", r"\_\_init\_\_"),
    ("snake_case_name", "snake_case_name"),
    ("~old~", r"\~old\~"),
    ("a|b", r"a\|b"),
    (r"C:\path", r"C:\\path"),
];

fn xml_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Таблица «значение – ячейка» с ожидаемым видом; последней строкой – число из формулы.
fn literal_table(last: &str) -> String {
    let mut table = String::from("| value |\n| --- |\n");
    for (_, shown) in LITERAL_CELLS {
        table.push_str(&format!("| {shown} |\n"));
    }
    table.push_str(&format!("| {last} |\n"));
    table
}

#[test]
fn spreadsheet_and_slide_cells_stay_literal() {
    // XLSX: строки внутри ячеек и число, посчитанное формулой.
    let mut rows =
        String::from(r#"<row r="1"><c r="A1" t="inlineStr"><is><t>value</t></is></c></row>"#);
    for (index, (value, _)) in LITERAL_CELLS.iter().enumerate() {
        let n = index + 2;
        rows.push_str(&format!(
            r#"<row r="{n}"><c r="A{n}" t="inlineStr"><is><t>{}</t></is></c></row>"#,
            xml_text(value)
        ));
    }
    rows.push_str(r#"<row r="10"><c r="A10"><f>3*0.5</f><v>1.5</v></c></row>"#);
    let xlsx = package(&[
        (
            "[Content_Types].xml",
            r#"<Types><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
        ),
        (
            "xl/workbook.xml",
            r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
        ),
        (
            "xl/worksheets/sheet1.xml",
            &format!(
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{rows}</sheetData></worksheet>"#
            ),
        ),
    ]);
    {
        use calamine::Reader;
        calamine::Xlsx::new(Cursor::new(&xlsx)).expect("test workbook opens");
    }
    // XLSM читается тем же путём, что и XLSX.
    for ext in ["xlsx", "xlsm"] {
        assert_eq!(
            md(ext, &xlsx),
            format!("## Data\n\n{}\n", literal_table("1.5")),
            "{ext}"
        );
    }

    // ODS: те же значения и число.
    let cell = |value: &str| {
        format!(
            r#"<table:table-row><table:table-cell office:value-type="string"><text:p>{}</text:p></table:table-cell></table:table-row>"#,
            xml_text(value)
        )
    };
    let mut rows = cell("value");
    for (value, _) in LITERAL_CELLS {
        rows.push_str(&cell(value));
    }
    rows.push_str(r#"<table:table-row><table:table-cell office:value-type="float" office:value="2.5"><text:p>2.5</text:p></table:table-cell></table:table-row>"#);
    let content = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:version="1.2"><office:body><office:spreadsheet><table:table table:name="Data">{rows}</table:table></office:spreadsheet></office:body></office:document-content>"#
    );
    let ods = package(&[
        ("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
        (
            "META-INF/manifest.xml",
            r#"<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"><manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.spreadsheet"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/></manifest:manifest>"#,
        ),
        ("content.xml", &content),
    ]);
    {
        use calamine::Reader;
        calamine::Ods::new(Cursor::new(&ods)).expect("test spreadsheet opens");
    }
    assert_eq!(
        md("ods", &ods),
        format!("## Data\n\n{}\n", literal_table("2.5"))
    );

    // Таблица на слайде. Таблица Word остаётся разметкой документа: её проверяют тесты Word.
    let tc = |value: &str| {
        format!(
            "<a:tr><a:tc><a:txBody><a:p><a:r><a:t>{}</a:t></a:r></a:p></a:txBody></a:tc></a:tr>",
            xml_text(value)
        )
    };
    let mut rows = tc("value");
    for (value, _) in LITERAL_CELLS {
        rows.push_str(&tc(value));
    }
    rows.push_str(&tc("1.5"));
    let slide = format!(
        "<p:graphicFrame><a:graphic><a:graphicData><a:tbl>{rows}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"
    );
    assert_eq!(
        md("pptx", &pptx(&[slide])),
        format!("## Slide 1\n\n{}", literal_table("1.5"))
    );
    // В окне значения показываются как набраны.
    let shown = preview::render(&literal_table("1.5"));
    for (value, _) in LITERAL_CELLS {
        let html = value
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        assert!(
            shown.contains(&format!("<td>{html}</td>")),
            "{value}: {shown}"
        );
    }
}

#[test]
fn web_page_titles_do_not_duplicate_the_heading_or_leak_into_the_body() {
    let source = b"<!doctype html><html><head><title>Page title</title><style>body{}</style></head><body><h1>Page title</h1><p>Hello</p></body></html>";
    assert_eq!(md("html", source), "# Page title\n\nHello\n");
    for example in [
        include_str!("../examples/practice.html"),
        include_str!("../examples/practice.ru.html"),
    ] {
        assert!(md("html", example.as_bytes()).starts_with("# "));
    }
}

/// Word body with the prefixes real files use. The converter compares local names.
fn docx(body: &str) -> Vec<u8> {
    package(&[("word/document.xml", &word_xml(body))])
}

fn word_xml(body: &str) -> String {
    format!(
        r#"<w:document xmlns:w="w" xmlns:r="rels" xmlns:mc="mc" xmlns:wps="wps" xmlns:v="v" xmlns:x="x"><w:body>{body}</w:body></w:document>"#
    )
}

#[test]
fn word_comments_headers_and_footers_are_left_out() {
    let body = r#"<w:p><w:commentRangeStart w:id="0"/><w:r><w:t>Body text</w:t></w:r><w:commentRangeEnd w:id="0"/><w:r><w:commentReference w:id="0"/></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rId1"/><w:footerReference w:type="default" r:id="rId2"/></w:sectPr>"#;
    let file = package(&[
        ("word/document.xml", &word_xml(body)),
        (
            "word/comments.xml",
            r#"<w:comments xmlns:w="w"><w:comment w:id="0" w:author="Reviewer"><w:p><w:r><w:t>COMMENT TEXT</w:t></w:r></w:p></w:comment></w:comments>"#,
        ),
        (
            "word/header1.xml",
            r#"<w:hdr xmlns:w="w"><w:p><w:r><w:t>HEADER TEXT</w:t></w:r></w:p></w:hdr>"#,
        ),
        (
            "word/footer1.xml",
            r#"<w:ftr xmlns:w="w"><w:p><w:r><w:t>FOOTER TEXT</w:t></w:r></w:p></w:ftr>"#,
        ),
        (
            "word/_rels/document.xml.rels",
            r#"<Relationships><Relationship Id="rId1" Target="header1.xml"/><Relationship Id="rId2" Target="footer1.xml"/></Relationships>"#,
        ),
    ]);
    let doc = convert("docx", &file).unwrap();
    assert_eq!(doc.markdown, "Body text\n");
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
}

#[test]
fn word_keeps_non_breaking_hyphen() {
    let run = "<w:r><w:t>A</w:t><w:noBreakHyphen/><w:t>123</w:t></w:r>";
    assert_eq!(
        md("docx", &docx(&format!("<w:p>{run}</w:p>"))),
        "A\u{2011}123\n"
    );
    assert_eq!(
        md(
            "docx",
            &docx(&format!("<w:p><w:hyperlink>{run}</w:hyperlink></w:p>"))
        ),
        "A\u{2011}123\n"
    );
    assert_eq!(
        md(
            "docx",
            &docx(&format!(
                "<w:tbl><w:tr><w:tc><w:p>{run}</w:p></w:tc></w:tr></w:tbl>"
            ))
        ),
        "| A\u{2011}123 |\n| --- |\n"
    );
}

/// Сверяет все случаи и показывает каждое расхождение, а не только первое.
/// Ошибка преобразования записывается как `ERROR: текст`.
fn expect_all(ext: &str, cases: &[(&str, Vec<u8>, &str)]) {
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(name, data, expected)| {
            let actual = match convert(ext, data) {
                Ok(doc) => doc.markdown,
                Err(error) => format!("ERROR: {}", error.ru),
            };
            (actual != *expected)
                .then(|| format!("{name}:\n  получено {actual:?}\n  ожидалось {expected:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

fn cell(text: &str) -> String {
    format!("<w:tc><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:tc>")
}

fn row(properties: &str, cells: &[String]) -> String {
    format!("<w:tr>{properties}{}</w:tr>", cells.concat())
}

fn spanned(span: &str, text: &str) -> String {
    format!(
        r#"<w:tc><w:tcPr><w:gridSpan w:val="{span}"/></w:tcPr><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:tc>"#
    )
}

#[test]
fn word_table_rows_and_cells_inside_content_controls_are_kept() {
    let table = format!(
        r#"<w:tbl>{}<w:sdt><w:sdtPr><w:id w:val="1"/></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt><w:tr><w:sdt><w:sdtPr><w:id w:val="2"/></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt>{}</w:tr>{}</w:tbl>"#,
        row("", &[cell("Шапка 1"), cell("Шапка 2")]),
        row("", &[cell("Строка 1"), cell("Строка 2")]),
        cell("Ячейка"),
        cell("обычная"),
        row("", &[cell("низ 1"), cell("низ 2")]),
    );
    assert_eq!(
        md("docx", &docx(&table)),
        "| Шапка 1 | Шапка 2 |\n| --- | --- |\n| Строка 1 | Строка 2 |\n| Ячейка | обычная |\n| низ 1 | низ 2 |\n"
    );
}

#[test]
fn word_merged_cells_keep_the_following_column() {
    let header3 = row("", &[cell("К1"), cell("К2"), cell("К3")]);
    let header2 = row("", &[cell("К1"), cell("К2")]);
    let table = |rows: &[&str]| docx(&format!("<w:tbl>{}</w:tbl>", rows.concat()));
    let before = |n: &str| format!(r#"<w:trPr><w:gridBefore w:val="{n}"/></w:trPr>"#);
    let after = |n: &str| format!(r#"<w:trPr><w:gridAfter w:val="{n}"/></w:trPr>"#);
    let wide = row("", &[spanned("100000", "X")]);
    let too_large = "ERROR: Таблица слишком велика. Разделите её на несколько частей.";
    expect_all(
        "docx",
        &[
            (
                "нулевой gridSpan читается как одна ячейка",
                table(&[&header3, &row("", &[spanned("0", "A+B"), cell("C2")])]),
                "| К1 | К2 | К3 |\n| --- | --- | --- |\n| A+B | C2 |  |\n",
            ),
            (
                "нечисловой gridSpan читается как одна ячейка",
                table(&[&header3, &row("", &[spanned("x", "A+B"), cell("C2")])]),
                "| К1 | К2 | К3 |\n| --- | --- | --- |\n| A+B | C2 |  |\n",
            ),
            (
                "gridBefore 0 не сдвигает строку",
                table(&[&header2, &row(&before("0"), &[cell("X"), cell("Y")])]),
                "| К1 | К2 |\n| --- | --- |\n| X | Y |\n",
            ),
            (
                "gridAfter 0 не добавляет столбец",
                table(&[&header2, &row(&after("0"), &[cell("X"), cell("Y")])]),
                "| К1 | К2 |\n| --- | --- |\n| X | Y |\n",
            ),
            (
                "gridSpan 2 оставляет следующую ячейку в третьем столбце",
                table(&[&header3, &row("", &[spanned("2", "A+B"), cell("C2")])]),
                "| К1 | К2 | К3 |\n| --- | --- | --- |\n| A+B |  | C2 |\n",
            ),
            (
                "gridBefore 1 даёт пустую ячейку в начале",
                table(&[&header2, &row(&before("1"), &[cell("Y")])]),
                "| К1 | К2 |\n| --- | --- |\n|  | Y |\n",
            ),
            (
                "gridAfter 1 даёт пустую ячейку в конце",
                table(&[&header2, &row(&after("1"), &[cell("X"), cell("Y")])]),
                "| К1 | К2 |  |\n| --- | --- | --- |\n| X | Y |  |\n",
            ),
            (
                "gridSpan 300000 отклоняется",
                table(&[&row("", &[spanned("300000", "X")])]),
                too_large,
            ),
            (
                "три строки с gridSpan 100000 отклоняются",
                table(&[&wide, &wide, &wide]),
                too_large,
            ),
            // Пустые строки надписи не выводятся, но их ячейки создаются и идут в счёт
            // предела: иначе тысяча таких строк – это 250 млн ячеек.
            (
                "три пустые строки надписи с gridSpan 100000 отклоняются",
                docx(&format!(
                    "<w:p><w:r>{}</w:r></w:p>",
                    vml_box(&format!(
                        "<w:tbl>{}</w:tbl>",
                        row("", &[spanned("100000", "")]).repeat(3)
                    ))
                )),
                too_large,
            ),
            (
                "пустая строка надписи шириной 125000 и строка с текстом – ровно предел",
                docx(&format!(
                    "<w:p><w:r>{}</w:r></w:p>",
                    vml_box(&format!(
                        "<w:tbl>{}{}</w:tbl>",
                        row("", &[spanned("125000", "")]),
                        row("", &[cell("X")])
                    ))
                )),
                "| X |\n| --- |\n",
            ),
            (
                "пустая строка надписи шириной 125001 и строка с текстом – отказ",
                docx(&format!(
                    "<w:p><w:r>{}</w:r></w:p>",
                    vml_box(&format!(
                        "<w:tbl>{}{}</w:tbl>",
                        row("", &[spanned("125001", "")]),
                        row("", &[cell("X")])
                    ))
                )),
                too_large,
            ),
            // Без проверки до создания ячеек такой запрос памяти обрывает программу.
            (
                "gridSpan больше адресуемой памяти отклоняется до создания ячеек",
                table(&[&row("", &[spanned("18446744073709551615", "X")])]),
                too_large,
            ),
            (
                "gridBefore больше адресуемой памяти отклоняется до создания ячеек",
                table(&[&row(&before("18446744073709551615"), &[cell("X")])]),
                too_large,
            ),
        ],
    );
}

fn para(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

/// Надпись так, как её пишет Word 2010 и новее: рисунок в ветви Choice, VML в ветви Fallback.
fn text_box(content: &str) -> String {
    format!(
        r#"<mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wps:wsp><wps:txbx><w:txbxContent>{content}</w:txbxContent></wps:txbx></wps:wsp></w:drawing></mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>"#,
        vml_box(content)
    )
}

fn vml_box(content: &str) -> String {
    format!(
        "<w:pict><v:shape><v:textbox><w:txbxContent>{content}</w:txbxContent></v:textbox></v:shape></w:pict>"
    )
}

fn pptx(slides: &[String]) -> Vec<u8> {
    deck_with(slides, &[])
}

/// Презентация, к слайдам которой добавлены части с заданными именами.
fn deck_with(slides: &[String], extra: &[(&str, String)]) -> Vec<u8> {
    let mut ids = String::new();
    let mut rels = String::new();
    let mut parts = Vec::new();
    for (index, slide) in slides.iter().enumerate() {
        let n = index + 1;
        ids.push_str(&format!(r#"<p:sldId id="{}" r:id="rId{n}"/>"#, 255 + n));
        rels.push_str(&format!(
            r#"<Relationship Id="rId{n}" Target="slides/slide{n}.xml"/>"#
        ));
        parts.push((
            format!("ppt/slides/slide{n}.xml"),
            format!(
                r#"<p:sld xmlns:p="p" xmlns:a="a" xmlns:mc="mc" xmlns:x="x"><p:cSld><p:spTree>{slide}</p:spTree></p:cSld></p:sld>"#
            ),
        ));
    }
    parts.push((
        "ppt/presentation.xml".into(),
        format!(
            r#"<p:presentation xmlns:p="p" xmlns:r="rels"><p:sldIdLst>{ids}</p:sldIdLst></p:presentation>"#
        ),
    ));
    parts.push((
        "ppt/_rels/presentation.xml.rels".into(),
        format!("<Relationships>{rels}</Relationships>"),
    ));
    parts.extend(
        extra
            .iter()
            .map(|(name, body)| ((*name).to_owned(), body.clone())),
    );
    let borrowed: Vec<_> = parts
        .iter()
        .map(|(name, body)| (name.as_str(), body.as_str()))
        .collect();
    package(&borrowed)
}

fn shape(paragraphs: &str) -> String {
    format!("<p:sp><p:txBody>{paragraphs}</p:txBody></p:sp>")
}

fn slide_para(text: &str) -> String {
    format!("<a:p><a:r><a:t>{text}</a:t></a:r></a:p>")
}

#[test]
fn word_text_box_appears_once_after_its_paragraph() {
    let run = |text: &str| format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#);
    let heading =
        r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>В рамке</w:t></w:r></w:p>"#;
    expect_all(
        "docx",
        &[
            (
                "вложенная таблица остаётся текстом своей ячейки",
                docx(&format!(
                    "<w:tbl><w:tr><w:tc>{}<w:tbl><w:tr>{}</w:tr></w:tbl></w:tc></w:tr></w:tbl>",
                    para("снаружи"),
                    cell("внутри")
                )),
                "| снаружи<br>внутри |\n| --- |\n",
            ),
            (
                "надпись с двумя ветвями",
                docx(&format!(
                    "{}<w:p><w:r>{}</w:r>{}</w:p>",
                    para("First paragraph"),
                    text_box(&para("BOX")),
                    run("Last paragraph")
                )),
                "First paragraph\n\nLast paragraph\n\nBOX\n",
            ),
            (
                "надпись только в VML",
                docx(&format!(
                    "<w:p>{}<w:r>{}</w:r>{}</w:p>",
                    run("Слева"),
                    vml_box(&para("Надпись")),
                    run(" справа")
                )),
                "Слева справа\n\nНадпись\n",
            ),
            (
                "два абзаца надписи – два блока",
                docx(&format!(
                    "<w:p>{}<w:r>{}</w:r></w:p>",
                    run("Якорь"),
                    text_box(&(para("Раз") + &para("Два")))
                )),
                "Якорь\n\nРаз\n\nДва\n",
            ),
            (
                "стиль абзаца надписи не переходит на якорь",
                docx(&format!(
                    "<w:p>{}<w:r>{}</w:r></w:p>",
                    run("Якорь"),
                    text_box(heading)
                )),
                "Якорь\n\n# В рамке\n",
            ),
            (
                "надпись в ячейке таблицы",
                docx(&format!(
                    "<w:tbl><w:tr><w:tc><w:p>{}<w:r>{}</w:r></w:p></w:tc>{}</w:tr></w:tbl>",
                    run("до"),
                    text_box(&para("BOX")),
                    cell("после")
                )),
                "| до<br>BOX | после |\n| --- | --- |\n",
            ),
            (
                "таблица в надписи – отдельный блок",
                docx(&format!(
                    "<w:p>{}<w:r>{}</w:r></w:p>",
                    run("Якорь"),
                    vml_box(&format!("<w:tbl><w:tr>{}</w:tr></w:tbl>", cell("в рамке")))
                )),
                "Якорь\n\n| в рамке |\n| --- |\n",
            ),
            (
                // Ухудшение 6: таблица надписи на титульном листе держит отступы пустыми
                // строками; в Markdown они остались бы рядами пустых ячеек.
                "пустые строки таблицы в надписи не выводятся",
                docx(&format!(
                    "<w:p>{}<w:r>{}</w:r></w:p>",
                    run("Якорь"),
                    vml_box(&format!(
                        "<w:tbl>{}</w:tbl>",
                        [
                            row("", &[cell(""), cell("Заголовок")]),
                            row("", &[cell(""), cell("")]),
                            row("", &[cell(""), cell("Автор")]),
                            row("", &[cell(" "), cell("")]),
                            row("", &[cell(""), cell("")]),
                        ]
                        .concat()
                    ))
                )),
                "Якорь\n\n|  | Заголовок |\n| --- | --- |\n|  | Автор |\n",
            ),
            (
                "пустые строки обычной таблицы остаются",
                docx(&format!(
                    "<w:tbl>{}</w:tbl>",
                    [
                        row("", &[cell("A")]),
                        row("", &[cell("")]),
                        row("", &[cell("B")]),
                    ]
                    .concat()
                )),
                "| A |\n| --- |\n|  |\n| B |\n",
            ),
        ],
    );
}

#[test]
fn alternate_content_yields_one_branch() {
    let branches = |first: &str, second: &str, old: &str| {
        format!(
            r#"<mc:AlternateContent><mc:Choice Requires="w14">{first}</mc:Choice><mc:Choice Requires="w15">{second}</mc:Choice><mc:Fallback>{old}</mc:Fallback></mc:AlternateContent>"#
        )
    };
    let two = |choice: &str, old: &str| {
        format!(
            r#"<mc:AlternateContent><mc:Choice Requires="x">{choice}</mc:Choice><mc:Fallback>{old}</mc:Fallback></mc:AlternateContent>"#
        )
    };
    expect_all(
        "docx",
        &[
            (
                "только Fallback",
                docx(&format!(
                    "<mc:AlternateContent><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>",
                    para("Old")
                )),
                "Old\n",
            ),
            (
                "первая ветвь с текстом на уровне документа",
                docx(&branches(&para("First"), &para("Second"), &para("Old"))),
                "First\n",
            ),
            (
                "ветви внутри одного фрагмента",
                docx(&format!(
                    "<w:p><w:r>{}</w:r></w:p>",
                    two("<w:t>First</w:t>", "<w:t>Old</w:t>")
                )),
                "First\n",
            ),
            (
                "Choice без текста уступает Fallback",
                docx(&two("<w:p><w:r><w:drawing/></w:r></w:p>", &para("Old"))),
                "Old\n",
            ),
            (
                "текст вне фрагмента не делает ветвь читаемой",
                docx(&two("<x:shape><x:t>New</x:t></x:shape>", &para("Old"))),
                "Old\n",
            ),
            (
                "вторая Choice берётся, если в первой нет текста",
                docx(&branches(
                    "<w:p><w:r><w:drawing/></w:r></w:p>",
                    &para("Second"),
                    &para("Old"),
                )),
                "Second\n",
            ),
            (
                "ветви в ячейке таблицы",
                docx(&format!(
                    "<w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl>",
                    two(&para("First"), &para("Old"))
                )),
                "| First |\n| --- |\n",
            ),
            (
                "ветви вокруг строк таблицы",
                docx(&format!(
                    "<w:tbl>{}</w:tbl>",
                    two(&row("", &[cell("First")]), &row("", &[cell("Old")]))
                )),
                "| First |\n| --- |\n",
            ),
        ],
    );
}

#[test]
fn slide_alternate_content_yields_one_branch() {
    let branches = |first: &str, second: &str, old: &str| {
        format!(
            r#"<mc:AlternateContent><mc:Choice Requires="w14">{first}</mc:Choice><mc:Choice Requires="w15">{second}</mc:Choice><mc:Fallback>{old}</mc:Fallback></mc:AlternateContent>"#
        )
    };
    let two = |choice: &str, old: &str| {
        format!(
            r#"<mc:AlternateContent><mc:Choice Requires="x">{choice}</mc:Choice><mc:Fallback>{old}</mc:Fallback></mc:AlternateContent>"#
        )
    };
    expect_all(
        "pptx",
        &[
            (
                "слайд: первая ветвь с текстом",
                pptx(&[branches(
                    &shape(&slide_para("First")),
                    &shape(&slide_para("Second")),
                    &shape(&slide_para("Old")),
                )]),
                "## Slide 1\n\nFirst\n",
            ),
            (
                "слайд: ветви внутри абзаца",
                pptx(&[shape(&format!(
                    "<a:p><a:r><a:t>A</a:t></a:r>{}<a:r><a:t>B</a:t></a:r></a:p>",
                    two("<a:r><a:t>1</a:t></a:r>", "<a:r><a:t>2</a:t></a:r>")
                ))]),
                "## Slide 1\n\nA1B\n",
            ),
            (
                "слайд: ветви вокруг таблицы",
                pptx(&[two(
                    &format!(
                        "<a:tbl><a:tr><a:tc>{}</a:tc></a:tr></a:tbl>",
                        slide_para("First")
                    ),
                    &format!(
                        "<a:tbl><a:tr><a:tc>{}</a:tc></a:tr></a:tbl>",
                        slide_para("Old")
                    ),
                )]),
                "## Slide 1\n\n| First |\n| --- |\n",
            ),
        ],
    );
}

fn styled(properties: &str, text: &str) -> String {
    format!(r#"<w:r><w:rPr>{properties}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

#[test]
fn word_adjacent_runs_with_the_same_emphasis_share_markers() {
    let bold = |text: &str| styled("<w:b/>", text);
    let italic = |text: &str| styled("<w:i/>", text);
    let plain = |text: &str| styled("", text);
    let paragraph = |runs: &[String]| docx(&format!("<w:p>{}</w:p>", runs.concat()));
    let important = paragraph(&[bold("Важно:"), plain("текст")]);
    let total = paragraph(&[styled("<w:b/><w:i/>", "To"), styled("<w:b/><w:i/>", "tal")]);
    let linked = package(&[
        (
            "word/document.xml",
            &word_xml(&format!(
                r#"<w:p>{}<w:hyperlink r:id="a">{}</w:hyperlink>{}</w:p>"#,
                bold("до"),
                bold("сайт"),
                bold("после")
            )),
        ),
        (
            "word/_rels/document.xml.rels",
            r#"<Relationships><Relationship Id="a" Type="rels/hyperlink" Target="https://example.org/"/></Relationships>"#,
        ),
    ]);
    expect_all(
        "docx",
        &[
            (
                "пробел выносится за маркер, как раньше",
                paragraph(&[bold("Итого "), plain("по")]),
                "**Итого** по\n",
            ),
            (
                "отрезок из одних знаков остаётся как есть",
                paragraph(&[bold("---")]),
                "**---**\n",
            ),
            (
                "обычный пробел между жирными словами их не склеивает",
                paragraph(&[bold("раз"), plain(" "), bold("два")]),
                "**раз** **два**\n",
            ),
            (
                "знак перед пробелом остаётся внутри выделения",
                paragraph(&[bold("Важно:"), plain(" текст")]),
                "**Важно:** текст\n",
            ),
            (
                "слово из двух жирных фрагментов",
                paragraph(&[
                    plain("Слово "),
                    bold("полу"),
                    r#"<w:proofErr w:type="spellEnd"/>"#.into(),
                    bold("жирное"),
                    plain(" целиком."),
                ]),
                "Слово **полужирное** целиком.\n",
            ),
            (
                "слово из двух курсивных фрагментов",
                paragraph(&[italic("кур"), italic("сив")]),
                "*курсив*\n",
            ),
            (
                "жирный курсив из двух фрагментов",
                total.clone(),
                "***Total***\n",
            ),
            (
                "знак на краю выделения перед буквой",
                important.clone(),
                "**Важно**:текст\n",
            ),
            (
                "знаки с обеих сторон между буквами",
                paragraph(&[plain("а"), bold("(б)"), plain("в")]),
                "а(**б**)в\n",
            ),
            (
                "ссылка между жирными фрагментами остаётся отдельной",
                linked,
                "**до**[сайт](https://example.org/)**после**\n",
            ),
        ],
    );
    let shown = preview::render(&md("docx", &important));
    assert!(shown.contains("<strong>Важно</strong>:текст"), "{shown}");
    let shown = preview::render(&md("docx", &total));
    assert!(!shown.contains('*'), "{shown}");
    assert!(
        shown.contains("<em><strong>Total</strong></em>")
            || shown.contains("<strong><em>Total</em></strong>"),
        "{shown}"
    );
}

fn note_ref(kind: &str, id: &str) -> String {
    format!(r#"<w:r><w:{kind}Reference w:id="{id}"/></w:r>"#)
}

/// Часть сносок так, как её пишет Word: сначала служебные записи-разделители.
fn notes_xml(kind: &str, notes: &[(&str, &str)]) -> String {
    let mut body = format!(
        r#"<w:{kind} w:type="separator" w:id="-1"><w:p><w:r><w:t>РАЗДЕЛИТЕЛЬ</w:t></w:r></w:p></w:{kind}><w:{kind} w:type="continuationSeparator" w:id="0"><w:p><w:r><w:t>РАЗДЕЛИТЕЛЬ</w:t></w:r></w:p></w:{kind}><w:{kind} w:type="continuationNotice" w:id="9"><w:p><w:r><w:t>РАЗДЕЛИТЕЛЬ</w:t></w:r></w:p></w:{kind}>"#
    );
    for (id, content) in notes {
        body.push_str(&format!(r#"<w:{kind} w:id="{id}">{content}</w:{kind}>"#));
    }
    format!(r#"<w:{kind}s xmlns:w="w" xmlns:r="rels" xmlns:mc="mc">{body}</w:{kind}s>"#)
}

fn note_para(kind: &str, text: &str) -> String {
    format!(
        r#"<w:p><w:r><w:{kind}Ref/></w:r><w:r><w:t xml:space="preserve"> {text}</w:t></w:r></w:p>"#
    )
}

#[test]
fn word_footnotes_and_endnotes_are_kept() {
    let run = |text: &str| format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#);
    let with_notes = |body: &str, footnotes: &[(&str, &str)], endnotes: &[(&str, &str)]| {
        package(&[
            ("word/document.xml", &word_xml(body)),
            ("word/footnotes.xml", &notes_xml("footnote", footnotes)),
            ("word/endnotes.xml", &notes_xml("endnote", endnotes)),
            (
                "word/_rels/document.xml.rels",
                r#"<Relationships><Relationship Id="a" Type="rels/hyperlink" Target="https://example.org/"/></Relationships>"#,
            ),
        ])
    };
    let warning = note_para("footnote", "Warning") + &para("Second paragraph");
    let end_text = note_para("endnote", "End text");
    expect_all(
        "docx",
        &[
            (
                "ссылка на сноску без части сносок отметки не даёт",
                docx(&format!(
                    "<w:p>{}{}{}</w:p>",
                    run("See"),
                    note_ref("footnote", "1"),
                    run(" more")
                )),
                "See more\n",
            ),
            (
                "ссылка на отсутствующую и на служебную сноску отметки не даёт",
                with_notes(
                    &format!(
                        "<w:p>{}{}{}{}</w:p>",
                        run("See"),
                        note_ref("footnote", "7"),
                        note_ref("footnote", "0"),
                        run(" more")
                    ),
                    &[("1", &warning)],
                    &[],
                ),
                "See more\n",
            ),
            (
                "обычная и концевая сноска с одним номером, повторная ссылка",
                with_notes(
                    &format!(
                        "<w:p>{}{}{}{}</w:p><w:p>{}{}</w:p>",
                        run("See"),
                        note_ref("footnote", "1"),
                        run(" more"),
                        note_ref("endnote", "1"),
                        run("Again"),
                        note_ref("footnote", "1")
                    ),
                    &[("1", &warning)],
                    &[("1", &end_text)],
                ),
                "See[^1] more[^2]\n\nAgain[^1]\n\n[^1]: Warning\n\n    Second paragraph\n\n[^2]: End text\n",
            ),
            (
                "номер по первому упоминанию, а не по id",
                with_notes(
                    &format!(
                        "<w:p>{}{}{}{}</w:p>",
                        run("A"),
                        note_ref("footnote", "5"),
                        run("B"),
                        note_ref("footnote", "2")
                    ),
                    &[
                        ("2", &note_para("footnote", "Two")),
                        ("5", &note_para("footnote", "Five")),
                    ],
                    &[],
                ),
                "A[^1]B[^2]\n\n[^1]: Five\n\n[^2]: Two\n",
            ),
            (
                "сноска в ячейке таблицы и в ссылке",
                with_notes(
                    &format!(
                        r#"<w:tbl><w:tr><w:tc><w:p>{}{}</w:p></w:tc></w:tr></w:tbl><w:p><w:hyperlink r:id="a">{}{}</w:hyperlink></w:p>"#,
                        run("Cell"),
                        note_ref("footnote", "1"),
                        run("site"),
                        note_ref("footnote", "2")
                    ),
                    &[
                        ("1", &note_para("footnote", "In cell")),
                        ("2", &note_para("footnote", "In link")),
                    ],
                    &[],
                ),
                "| Cell[^1] |\n| --- |\n\n\n[site](https://example.org/)[^2]\n\n[^1]: In cell\n\n[^2]: In link\n",
            ),
            (
                "адрес ссылки документа не подставляется в сноску",
                with_notes(
                    &format!("<w:p>{}{}</w:p>", run("A"), note_ref("footnote", "1")),
                    &[(
                        "1",
                        r#"<w:p><w:r><w:footnoteRef/></w:r><w:hyperlink r:id="a"><w:r><w:t>site</w:t></w:r></w:hyperlink></w:p>"#,
                    )],
                    &[],
                ),
                "A[^1]\n\n[^1]: site\n",
            ),
            (
                "ссылка на сноску внутри сноски отметки не даёт",
                with_notes(
                    &format!("<w:p>{}{}</w:p>", run("A"), note_ref("footnote", "1")),
                    &[
                        (
                            "1",
                            &format!("<w:p>{}{}</w:p>", run("One"), note_ref("footnote", "2")),
                        ),
                        ("2", &note_para("footnote", "Two")),
                    ],
                    &[],
                ),
                "A[^1]\n\n[^1]: One\n",
            ),
            (
                "строки и таблица внутри сноски идут с отступом",
                with_notes(
                    &format!("<w:p>{}{}</w:p>", run("A"), note_ref("footnote", "1")),
                    &[(
                        "1",
                        &format!(
                            "<w:p><w:r><w:t>one</w:t><w:br/><w:t>two</w:t></w:r></w:p><w:tbl><w:tr>{}</w:tr></w:tbl>",
                            cell("x")
                        ),
                    )],
                    &[],
                ),
                "A[^1]\n\n[^1]: one\n    two\n\n    | x |\n    | --- |\n",
            ),
        ],
    );
}

#[test]
fn preview_shows_footnotes_as_text() {
    assert_eq!(
        preview::render("No definition[^9] here\n"),
        "<p>No definition[^9] here</p>\n"
    );
    assert_eq!(
        preview::render("A[^1]B\n\n[^1]: Note\n"),
        "<p>A[^1]B</p>\n<div class=\"footnote-definition\"><span class=\"footnote-definition-label\">[^1]</span>\n<p>Note</p>\n</div>\n"
    );
    let reversed = preview::render("A[^2] B[^1]\n\n[^2]: Two\n\n[^1]: One\n");
    assert!(
        reversed.contains("<span class=\"footnote-definition-label\">[^2]</span>\n<p>Two</p>"),
        "{reversed}"
    );
    assert!(
        reversed.contains("<span class=\"footnote-definition-label\">[^1]</span>\n<p>One</p>"),
        "{reversed}"
    );
    assert!(reversed.starts_with("<p>A[^2] B[^1]</p>\n"), "{reversed}");
    let named = preview::render("A[^paste]\n\n[^paste]: Note <b>x</b>\n");
    assert!(!named.contains(" id="), "{named}");
    assert!(
        named.contains("[^paste]") && named.contains("&lt;b&gt;"),
        "{named}"
    );
    let second = preview::render("A[^1]\n\n[^1]: First\n\n    Second paragraph\n");
    assert!(
        second.contains("<p>First</p>\n<p>Second paragraph</p>\n</div>"),
        "{second}"
    );
}

fn item(num_id: u32, level: u32, text: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/><w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{num_id}"/></w:numPr></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
    )
}

/// Номера `numId` и `abstractNumId` намеренно не совпадают, как в файлах Word.
const NUMBERING: &str = r#"<w:numbering xmlns:w="w">
  <w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/></w:lvl><w:lvl w:ilvl="1"><w:numFmt w:val="bullet"/></w:lvl></w:abstractNum>
  <w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/></w:lvl><w:lvl w:ilvl="1"><w:numFmt w:val="lowerLetter"/></w:lvl></w:abstractNum>
  <w:abstractNum w:abstractNumId="7"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/></w:lvl><w:lvl w:ilvl="1"><w:numFmt w:val="decimal"/></w:lvl><w:lvl w:ilvl="2"><w:numFmt w:val="decimal"/></w:lvl></w:abstractNum>
  <w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>
  <w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num>
  <w:num w:numId="3"><w:abstractNumId w:val="7"/></w:num>
</w:numbering>"#;

#[test]
fn word_numbered_lists_from_numbering_part() {
    let numbered = |body: &str| {
        package(&[
            ("word/document.xml", &word_xml(body)),
            ("word/numbering.xml", NUMBERING),
        ])
    };
    let mixed = [
        item(1, 0, "Шаг"),
        item(1, 1, "Точка"),
        item(2, 0, "Пункт"),
        item(2, 1, "Буква"),
    ]
    .concat();
    let steps = [
        item(3, 0, "Первый шаг"),
        item(3, 1, "Подшаг а"),
        item(3, 1, "Подшаг б"),
        item(3, 0, "Второй шаг"),
        item(2, 0, "Маркер"),
    ]
    .concat();
    let ten: String = (1..=10)
        .map(|n| item(3, 0, &format!("Пункт {n}")))
        .collect();
    let ten = ten + &item(3, 1, "Подшаг");
    let styled_list = |style: &str| {
        format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#)
    };
    let heading_item = |level: u32, text: &str| {
        format!(
            r#"<w:p><w:pPr><w:pStyle w:val="Heading2"/><w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="3"/></w:numPr></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
        )
    };
    let numbered_heading = heading_item(0, "Раздел");
    expect_all(
        "docx",
        &[
            (
                "списки по стилям выводятся как раньше",
                numbered(&(styled_list("ListNumber") + &styled_list("ListBullet"))),
                "1. x\n\n- x\n",
            ),
            (
                "нумерованный заголовок остаётся заголовком и не занимает номер",
                numbered(&(numbered_heading + &item(3, 0, "Первый"))),
                "## Раздел\n\n1. Первый\n",
            ),
            (
                "нумерованный заголовок начинает подпункты своего списка заново",
                numbered(
                    &[
                        heading_item(0, "А"),
                        item(3, 1, "a"),
                        item(3, 1, "b"),
                        heading_item(0, "Б"),
                        item(3, 1, "c"),
                    ]
                    .concat(),
                ),
                "## А\n\n1. a\n\n2. b\n\n## Б\n\n1. c\n",
            ),
            (
                "пункты одного уровня после обычного абзаца стоят на одном уровне",
                numbered(
                    &[
                        para("text"),
                        item(3, 2, "a"),
                        item(3, 2, "b"),
                        item(3, 1, "c"),
                        item(3, 2, "d"),
                    ]
                    .concat(),
                ),
                "text\n\n1. a\n\n2. b\n\n1. c\n\n   1. d\n",
            ),
            (
                "неизвестный numId даёт маркер, как раньше",
                numbered(&(item(9, 0, "Неизвестный") + &item(0, 0, "Нулевой"))),
                "- Неизвестный\n\n- Нулевой\n",
            ),
            (
                "пункт списка в надписи не делает якорь пунктом",
                docx(&format!(
                    "<w:p><w:r><w:t>Якорь</w:t></w:r><w:r>{}</w:r></w:p>",
                    vml_box(&item(1, 0, "В рамке"))
                )),
                "Якорь\n\n- В рамке\n",
            ),
            (
                "формат берётся по уровню через abstractNumId",
                numbered(&mixed),
                "1. Шаг\n\n   - Точка\n\n- Пункт\n\n  1. Буква\n",
            ),
            (
                "номера и вложенность",
                numbered(&steps),
                "1. Первый шаг\n\n   1. Подшаг а\n\n   2. Подшаг б\n\n2. Второй шаг\n\n- Маркер\n",
            ),
            (
                "документ начинается с глубокого пункта",
                numbered(&item(3, 2, "Глубокий")),
                "1. Глубокий\n",
            ),
            (
                "подпункт после десятого пункта",
                numbered(&ten),
                "1. Пункт 1\n\n2. Пункт 2\n\n3. Пункт 3\n\n4. Пункт 4\n\n5. Пункт 5\n\n6. Пункт 6\n\n7. Пункт 7\n\n8. Пункт 8\n\n9. Пункт 9\n\n10. Пункт 10\n\n    1. Подшаг\n",
            ),
            (
                "новый пункт верхнего уровня начинает подпункты заново",
                numbered(
                    &[
                        item(3, 0, "A"),
                        item(3, 1, "a"),
                        item(3, 1, "b"),
                        item(3, 0, "B"),
                        item(3, 1, "c"),
                    ]
                    .concat(),
                ),
                "1. A\n\n   1. a\n\n   2. b\n\n2. B\n\n   1. c\n",
            ),
            (
                "после обычного абзаца отступ начинается с нуля, а счёт продолжается",
                numbered(
                    &[
                        item(3, 0, "A"),
                        para("text"),
                        item(3, 1, "sub"),
                        item(3, 0, "B"),
                    ]
                    .concat(),
                ),
                "1. A\n\ntext\n\n1. sub\n\n2. B\n",
            ),
            (
                "без части нумерации остаются маркеры с теми же отступами",
                docx(&mixed),
                "- Шаг\n\n  - Точка\n\n- Пункт\n\n  - Буква\n",
            ),
        ],
    );
    let shown = preview::render(&md("docx", &numbered(&steps)));
    let second = shown.match_indices("<ol>").nth(1).map(|(at, _)| at);
    let close = shown.find("</ol>");
    assert!(second.is_some() && second < close, "{shown}");
    let shown = preview::render(&md("docx", &numbered(&ten)));
    assert!(
        shown.contains("<p>Пункт 10</p>\n<ol>\n<li>\n<p>Подшаг</p>")
            || shown.contains("<p>Пункт 10</p>\n<ol>\n<li>Подшаг</li>"),
        "{shown}"
    );
}

fn notes_part(shapes: &str) -> String {
    format!(
        r#"<p:notes xmlns:p="p" xmlns:a="a" xmlns:mc="mc"><p:cSld><p:spTree>{shapes}</p:spTree></p:cSld></p:notes>"#
    )
}

fn placeholder(kind: &str, paragraphs: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:nvPr><p:ph type="{kind}"/></p:nvPr></p:nvSpPr><p:txBody>{paragraphs}</p:txBody></p:sp>"#
    )
}

fn relationships(items: &[(&str, &str)]) -> String {
    let body: String = items
        .iter()
        .enumerate()
        .map(|(index, (kind, target))| {
            format!(
                r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{target}"/>"#,
                index + 1
            )
        })
        .collect();
    format!(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>"#
    )
}

#[test]
fn slide_notes_follow_their_own_slide() {
    let first_notes = notes_part(
        &[
            placeholder("sldImg", ""),
            placeholder("body", &slide_para("Заметка первого")),
            placeholder("sldNum", &slide_para("1")),
        ]
        .concat(),
    );
    let deck = deck_with(
        &[
            shape(&slide_para("Текст первого")),
            String::new(),
            shape(&slide_para("Текст третьего")),
            shape(&slide_para("Текст четвёртого")),
        ],
        &[
            // У настоящих файлов связь с макетом стоит раньше связи с заметками.
            (
                "ppt/slides/_rels/slide1.xml.rels",
                relationships(&[
                    ("slideLayout", "../slideLayouts/slideLayout1.xml"),
                    ("notesSlide", "../notesSlides/notesSlide7.xml"),
                ]),
            ),
            ("ppt/notesSlides/notesSlide7.xml", first_notes.clone()),
            (
                "ppt/slides/_rels/slide2.xml.rels",
                relationships(&[("notesSlide", "../notesSlides/notesSlide9.xml")]),
            ),
            (
                "ppt/notesSlides/notesSlide9.xml",
                notes_part(&placeholder("body", &slide_para("Заметка второго"))),
            ),
            (
                "ppt/slides/_rels/slide4.xml.rels",
                relationships(&[
                    ("slideLayout", "../slideLayouts/slideLayout1.xml"),
                    ("hyperlink", "https://example.org/"),
                ]),
            ),
            // Имя совпадает с номером второго слайда, но связи с ним нет.
            (
                "ppt/notesSlides/notesSlide2.xml",
                notes_part(&placeholder("body", &slide_para("Чужая заметка"))),
            ),
        ],
    );
    assert_eq!(
        md("pptx", &deck),
        "## Slide 1\n\nТекст первого\n\n### Notes\n\nЗаметка первого\n\n## Slide 2\n\n### Notes\n\nЗаметка второго\n\n## Slide 3\n\nТекст третьего\n\n## Slide 4\n\nТекст четвёртого\n"
    );
    assert_eq!(
        convert_with_language("pptx", &deck, Language::Ru)
            .unwrap()
            .markdown,
        "## Слайд 1\n\nТекст первого\n\n### Заметки\n\nЗаметка первого\n\n## Слайд 2\n\n### Заметки\n\nЗаметка второго\n\n## Слайд 3\n\nТекст третьего\n\n## Слайд 4\n\nТекст четвёртого\n"
    );
}

#[test]
fn slide_notes_paths_and_empty_notes() {
    let one = |target: &str, notes: &[(&str, String)]| {
        let mut extra = vec![(
            "ppt/slides/_rels/slide1.xml.rels",
            relationships(&[("notesSlide", target)]),
        )];
        extra.extend(notes.iter().cloned());
        deck_with(&[shape(&slide_para("Текст"))], &extra)
    };
    let two = notes_part(&placeholder(
        "body",
        &(slide_para("Первая") + "<a:p/>" + &slide_para("Вторая")),
    ));
    expect_all(
        "pptx",
        &[
            (
                "пустые заметки не дают заголовка",
                one(
                    "../notesSlides/notesSlide1.xml",
                    &[(
                        "ppt/notesSlides/notesSlide1.xml",
                        notes_part(
                            &(placeholder("body", "<a:p/>")
                                + &placeholder("sldNum", &slide_para("1"))),
                        ),
                    )],
                ),
                "## Slide 1\n\nТекст\n",
            ),
            (
                "путь от корня пакета",
                one(
                    "/ppt/notesSlides/notesSlide1.xml",
                    &[("ppt/notesSlides/notesSlide1.xml", two.clone())],
                ),
                "## Slide 1\n\nТекст\n\n### Notes\n\nПервая\n\nВторая\n",
            ),
            (
                "путь с выходом из папки и возвратом",
                one(
                    "../slides/../notesSlides/./notesSlide1.xml",
                    &[("ppt/notesSlides/notesSlide1.xml", two.clone())],
                ),
                "## Slide 1\n\nТекст\n\n### Notes\n\nПервая\n\nВторая\n",
            ),
            (
                "путь за пределы пакета",
                one(
                    "../../../notesSlide1.xml",
                    &[("notesSlide1.xml", two.clone())],
                ),
                "ERROR: Внутренняя разметка документа повреждена.",
            ),
            // причина: изменилось требование. Раньше здесь ожидался отказ всей
            // презентации; до заметок такой файл читался, и текст слайдов важнее
            // вспомогательной части. Уведомление о пропуске проверяет
            // slide_with_a_missing_notes_part_keeps_its_text.
            (
                "части заметок нет в пакете",
                one("../notesSlides/notesSlide5.xml", &[]),
                "## Slide 1\n\nТекст\n",
            ),
        ],
    );
}

fn odt(body: &str) -> Vec<u8> {
    package(&[(
        "content.xml",
        &format!(
            r#"<office:document-content xmlns:office="office" xmlns:text="text" xmlns:draw="draw" xmlns:dc="dc"><office:body><office:text>{body}</office:text></office:body></office:document-content>"#
        ),
    )])
}

fn odt_note(citation: &str, body: &str) -> String {
    format!(
        r#"<text:note text:id="ftn{citation}" text:note-class="footnote"><text:note-citation>{citation}</text:note-citation><text:note-body>{body}</text:note-body></text:note>"#
    )
}

#[test]
fn odt_notes_comments_and_frames_do_not_leak_into_paragraphs() {
    let comment = "<office:annotation><dc:creator>AUTHOR</dc:creator><dc:date>2026-01-01T10:00:00</dc:date><text:p>COMMENT</text:p></office:annotation>";
    let frame = "<draw:frame><draw:text-box><text:p>BOX</text:p></draw:text-box></draw:frame>";
    expect_all(
        "odt",
        &[
            (
                "сноска",
                odt(&format!(
                    "<text:p>A{}B</text:p>",
                    odt_note("1", "<text:p>Note</text:p>")
                )),
                "A[^1]B\n\n[^1]: Note\n",
            ),
            (
                "примечание",
                odt(&format!("<text:p>Last {comment}paragraph</text:p>")),
                "Last paragraph\n",
            ),
            (
                "рамка",
                odt(&format!("<text:p>{frame}Last paragraph</text:p>")),
                "Last paragraph\n\nBOX\n",
            ),
            (
                "две сноски, у второй два абзаца и своя метка в документе",
                odt(&format!(
                    "<text:h text:outline-level=\"2\">Title{}</text:h><text:p>B{}</text:p>",
                    odt_note("i", "<text:p>One</text:p>"),
                    odt_note(
                        "*",
                        "<text:p>Two<text:s text:c=\"2\"/>spaces</text:p><text:p>Second paragraph</text:p>"
                    )
                )),
                "## Title[^1]\n\nB[^2]\n\n[^1]: One\n\n[^2]: Two  spaces\n\n    Second paragraph\n",
            ),
            (
                "сноска без текста отметки не даёт",
                odt(&format!(
                    "<text:p>A{}B</text:p>",
                    odt_note("1", "<text:p> </text:p>")
                )),
                "AB\n",
            ),
            (
                "примечание и рамка внутри сноски",
                odt(&format!(
                    "<text:p>A{}B</text:p>",
                    odt_note("1", &format!("<text:p>Note {comment}text{frame}</text:p>"))
                )),
                "A[^1]B\n\n[^1]: Note text\n\n    BOX\n",
            ),
            (
                "сноска в абзаце рамки",
                odt(&format!(
                    "<text:p>Anchor<draw:frame><draw:text-box><text:p>In box{}</text:p></draw:text-box></draw:frame></text:p>",
                    odt_note("1", "<text:p>Note</text:p>")
                )),
                "Anchor\n\nIn box[^1]\n\n[^1]: Note\n",
            ),
        ],
    );
}

#[test]
fn odt_skips_deleted_text_from_tracked_changes() {
    let body = r#"<text:tracked-changes><text:changed-region text:id="ct1"><text:deletion><office:change-info><dc:creator>A</dc:creator><dc:date>2026-01-01T00:00:00</dc:date></office:change-info><text:p>Old</text:p></text:deletion></text:changed-region></text:tracked-changes><text:p><text:change text:change-id="ct1"/>New</text:p>"#;
    assert_eq!(md("odt", &odt(body)), "New\n");
}

#[test]
fn odt_note_text_counts_towards_the_size_limit() {
    let body = format!(
        "<text:p>A{}</text:p>",
        odt_note("1", r#"<text:p>Note<text:s text:c="6291456"/></text:p>"#)
    );
    assert!(
        convert("odt", &odt(&body))
            .unwrap_err()
            .ru
            .contains("6 МиБ")
    );
    // Счёт пробелов проверяется до выделения памяти: иначе такой запрос обрывает программу.
    let huge = r#"<text:s text:c="18446744073709551615"/>"#;
    expect_all(
        "odt",
        &[
            (
                "пробелы в абзаце",
                odt(&format!("<text:p>A{huge}</text:p>")),
                "ERROR: Текст ODT больше 6 МиБ.",
            ),
            (
                "пробелы в сноске",
                odt(&format!(
                    "<text:p>A{}</text:p>",
                    odt_note("1", &format!("<text:p>Note{huge}</text:p>"))
                )),
                "ERROR: Текст ODT больше 6 МиБ.",
            ),
        ],
    );
}

#[test]
fn word_table_rows_deleted_with_tracked_changes_are_left_out() {
    let deleted = r#"<w:trPr><w:del w:id="1" w:author="A"/></w:trPr>"#;
    let inserted = r#"<w:trPr><w:ins w:id="2" w:author="A"/></w:trPr>"#;
    expect_all(
        "docx",
        &[
            (
                "удалённая строка в элементе управления содержимым",
                docx(&format!(
                    "<w:tbl><w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>{}</w:tbl>",
                    row(deleted, &[cell("Old")]),
                    row("", &[cell("New")]),
                )),
                "| New |\n| --- |\n",
            ),
            (
                "удалённая строка без элемента управления",
                docx(&format!(
                    "<w:tbl>{}{}{}</w:tbl>",
                    row("", &[cell("Head")]),
                    row(deleted, &[cell("Old")]),
                    row("", &[cell("New")]),
                )),
                "| Head |\n| --- |\n| New |\n",
            ),
            (
                "удалённая строка вложенной таблицы",
                docx(&format!(
                    "<w:tbl>{}<w:tr><w:tc><w:tbl>{}{}</w:tbl></w:tc></w:tr></w:tbl>",
                    row("", &[cell("Head")]),
                    row(deleted, &[cell("Old")]),
                    row("", &[cell("New")]),
                )),
                "| Head |\n| --- |\n| New |\n",
            ),
            (
                "удалённая строка в Choice не мешает выбрать Fallback",
                docx(&format!(
                    r#"{}<mc:AlternateContent><mc:Choice Requires="x"><w:tbl>{}</w:tbl></mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>"#,
                    para("Head"),
                    row(deleted, &[cell("Deleted")]),
                    para("Actual"),
                )),
                "Head\n\nActual\n",
            ),
            (
                "удалённый текст в Choice не мешает выбрать Fallback",
                docx(&format!(
                    r#"{}<mc:AlternateContent><mc:Choice Requires="x"><w:p><w:del w:id="3" w:author="A"><w:r><w:t>Deleted</w:t></w:r></w:del></w:p></mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>"#,
                    para("Head"),
                    para("Actual"),
                )),
                "Head\n\nActual\n",
            ),
            (
                "вставленная строка остаётся",
                docx(&format!(
                    "<w:tbl>{}{}</w:tbl>",
                    row("", &[cell("Head")]),
                    row(inserted, &[cell("Added")]),
                )),
                "| Head |\n| --- |\n| Added |\n",
            ),
        ],
    );
}

#[test]
fn word_document_with_a_branch_choice_is_read_in_linear_time() {
    // Выбор ветви не должен перебирать соседние абзацы для каждого фрагмента текста:
    // так 20 000 абзацев читались бы десятки секунд вместо долей секунды.
    let choice = r#"<mc:AlternateContent><mc:Choice Requires="x"><w:p><w:r><w:t>New</w:t></w:r></w:p></mc:Choice><mc:Fallback><w:p><w:r><w:t>Old</w:t></w:r></w:p></mc:Fallback></mc:AlternateContent>"#;
    let body = format!("{choice}{}", para("A").repeat(20_000));
    let started = std::time::Instant::now();
    let result = md("docx", &docx(&body));
    let elapsed = started.elapsed();
    assert_eq!(result, format!("New{}\n", "\n\nA".repeat(20_000)));
    assert!(elapsed < std::time::Duration::from_secs(8), "{elapsed:?}");
}

#[test]
fn alternate_content_prefers_the_branch_with_visible_text() {
    let two = |choice: &str, old: &str| {
        format!(
            r#"<mc:AlternateContent><mc:Choice Requires="x">{choice}</mc:Choice><mc:Fallback>{old}</mc:Fallback></mc:AlternateContent>"#
        )
    };
    let space = r#"<w:p><w:r><w:t xml:space="preserve"> </w:t></w:r></w:p>"#;
    let space_run = r#"<w:r><w:t xml:space="preserve"> </w:t></w:r>"#;
    expect_all(
        "docx",
        &[
            (
                "Choice из одного пробела, текст в Fallback",
                docx(&(para("A") + &two(space, &para("Old")))),
                "A\n\nOld\n",
            ),
            (
                "пробел между словами в Choice, в Fallback текста нет",
                docx(&format!(
                    "<w:p><w:r><w:t>A</w:t></w:r>{}<w:r><w:t>B</w:t></w:r></w:p>",
                    two(space_run, "<w:r><w:pict/></w:r>")
                )),
                "A B\n",
            ),
        ],
    );
    let field = r#"<a:p><a:fld id="{3020C398-20AD-43DC-A20B-0866D5E35C2F}" type="datetime1"><a:t>2026</a:t></a:fld></a:p>"#;
    expect_all(
        "pptx",
        &[
            (
                "поле с текстом в Choice, рисунок в Fallback",
                pptx(&[shape(&slide_para("Anchor")) + &two(&shape(field), "<p:pic/>")]),
                "## Slide 1\n\nAnchor\n\n2026\n",
            ),
            (
                "поле с текстом в Choice, другой текст в Fallback",
                pptx(&[
                    shape(&slide_para("Anchor")) + &two(&shape(field), &shape(&slide_para("Old")))
                ]),
                "## Slide 1\n\nAnchor\n\n2026\n",
            ),
            (
                "Choice из одного пробела, текст в Fallback",
                pptx(&[shape(&slide_para("Anchor"))
                    + &two(&shape(&slide_para(" ")), &shape(&slide_para("Old")))]),
                "## Slide 1\n\nAnchor\n\nOld\n",
            ),
        ],
    );
}

#[test]
fn word_note_marks_stay_whole_next_to_emphasis_and_colons() {
    let run = |text: &str| format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#);
    let marked = |properties: &str, kind: &str| {
        format!(r#"<w:r><w:rPr>{properties}</w:rPr><w:{kind}Reference w:id="1"/></w:r>"#)
    };
    let with_notes = |body: &str| {
        package(&[
            ("word/document.xml", &word_xml(body)),
            (
                "word/footnotes.xml",
                &notes_xml("footnote", &[("1", &note_para("footnote", "Note"))]),
            ),
            (
                "word/endnotes.xml",
                &notes_xml("endnote", &[("1", &note_para("endnote", "End"))]),
            ),
        ])
    };
    expect_all(
        "docx",
        &[
            (
                "полужирная отметка сноски между обычным текстом",
                with_notes(&format!(
                    "<w:p>{}{}{}</w:p>",
                    run("See"),
                    marked("<w:b/>", "footnote"),
                    run(" next")
                )),
                "See[^1] next\n\n[^1]: Note\n",
            ),
            (
                "курсивная отметка концевой сноски после курсива",
                with_notes(&format!(
                    "<w:p>{}{}{}</w:p>",
                    styled("<w:i/>", "See"),
                    marked("<w:i/>", "endnote"),
                    run("next")
                )),
                "*See*[^1]next\n\n[^1]: End\n",
            ),
            (
                "отметка и текст в одном полужирном фрагменте",
                with_notes(&format!(
                    r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Bold</w:t><w:footnoteReference w:id="1"/><w:t>more</w:t></w:r>{}</w:p>"#,
                    run(" plain")
                )),
                "**Bold**[^1]**more** plain\n\n[^1]: Note\n",
            ),
            (
                "отметка в начале абзаца перед двоеточием не становится определением",
                with_notes(&format!(
                    "<w:p>{}{}</w:p>",
                    note_ref("footnote", "1"),
                    run(": text")
                )),
                "[^1]\\: text\n\n[^1]: Note\n",
            ),
        ],
    );
    // То же после пустой строки внутри абзаца; после одного переноса строки
    // определение не начинается, но обратная косая черта и там безвредна.
    let breaks = |count: usize| {
        with_notes(&format!(
            "<w:p>{}<w:r>{}</w:r>{}{}</w:p>",
            run("Start"),
            "<w:br/>".repeat(count),
            note_ref("footnote", "1"),
            run(": text")
        ))
    };
    assert_eq!(
        md("docx", &breaks(2)),
        "Start\n\n[^1]\\: text\n\n[^1]: Note\n"
    );
    assert_eq!(
        md("docx", &breaks(1)),
        "Start\n[^1]\\: text\n\n[^1]: Note\n"
    );
    let shown = preview::render(&md("docx", &breaks(2)));
    assert_eq!(shown.matches("footnote-definition-label").count(), 1);
    assert_eq!(
        md(
            "odt",
            &odt(&format!(
                "<text:p>Start<text:line-break/><text:line-break/>{}: text</text:p>",
                odt_note("1", "<text:p>Note</text:p>")
            ))
        ),
        "Start\n\n[^1]\\: text\n\n[^1]: Note\n"
    );
    // В заголовке ODT и после возврата каретки, записанного числовой ссылкой.
    assert_eq!(
        md(
            "odt",
            &odt(&format!(
                r#"<text:h text:outline-level="1">Start<text:line-break/><text:line-break/>{}: text</text:h>"#,
                odt_note("1", "<text:p>Note</text:p>")
            ))
        ),
        "# Start\n\n[^1]\\: text\n\n[^1]: Note\n"
    );
    assert_eq!(
        md(
            "odt",
            &odt(&format!(
                "<text:p>Start&#13;&#13;{}: text</text:p>",
                odt_note("1", "<text:p>Note</text:p>")
            ))
        ),
        "Start\n\n[^1]\\: text\n\n[^1]: Note\n"
    );
    let shown = preview::render("[^1]\\: text\n\n[^1]: Note\n");
    assert_eq!(
        shown,
        "<p>[^1]: text</p>\n<div class=\"footnote-definition\"><span class=\"footnote-definition-label\">[^1]</span>\n<p>Note</p>\n</div>\n"
    );
    assert_eq!(
        md(
            "odt",
            &odt(&format!(
                "<text:p>{}: text</text:p>",
                odt_note("1", "<text:p>Note</text:p>")
            ))
        ),
        "[^1]\\: text\n\n[^1]: Note\n"
    );
}

#[test]
fn note_mark_on_an_indented_code_line_keeps_its_colon() {
    // Строка с отступом в четыре пробела вне списка – строка блока кода либо продолжение
    // абзаца: определением сноски она не станет, а обратная косая черта была бы в коде
    // видна. С отступом в три пробела определение по-прежнему возможно.
    let note = odt_note("1", "<text:p>Note</text:p>");
    let heading = |spaces: usize| {
        odt(&format!(
            r#"<text:h text:outline-level="1">Start<text:line-break/><text:line-break/><text:s text:c="{spaces}"/>{note}: text</text:h>"#
        ))
    };
    let paragraph = |spaces: usize| {
        odt(&format!(
            r#"<text:p>Start&#13;&#13;<text:s text:c="{spaces}"/>{note}: text</text:p>"#
        ))
    };
    let labels = |markdown: &str| {
        preview::render(markdown)
            .matches("footnote-definition-label")
            .count()
    };
    for (data, expected, code) in [
        (
            heading(4),
            "# Start\n\n    [^1]: text\n\n[^1]: Note\n",
            "<pre><code>[^1]: text\n</code></pre>",
        ),
        (
            paragraph(4),
            "Start\n\n    [^1]: text\n\n[^1]: Note\n",
            "<pre><code>[^1]: text\n</code></pre>",
        ),
        (
            heading(7),
            "# Start\n\n       [^1]: text\n\n[^1]: Note\n",
            "<pre><code>   [^1]: text\n</code></pre>",
        ),
    ] {
        let markdown = md("odt", &data);
        assert_eq!(markdown, expected);
        let shown = preview::render(&markdown);
        assert!(shown.contains(code), "{shown}");
        assert_eq!(labels(&markdown), 1, "{shown}");
    }
    // После одного переноса строка с отступом в четыре пробела продолжает абзац:
    // определением она не станет, косая черта не нужна. С отступом в три пробела
    // определение прервало бы абзац.
    let continued = |spaces: usize| {
        odt(&format!(
            r#"<text:p>Start&#13;<text:s text:c="{spaces}"/>{note}: text</text:p>"#
        ))
    };
    let markdown = md("odt", &continued(4));
    assert_eq!(markdown, "Start\n    [^1]: text\n\n[^1]: Note\n");
    assert_eq!(labels(&markdown), 1);
    assert!(preview::render(&markdown).contains("<p>Start\n[^1]: text</p>"));
    let markdown = md("odt", &continued(3));
    assert_eq!(markdown, "Start\n   [^1]\\: text\n\n[^1]: Note\n");
    assert_eq!(labels(&markdown), 1);
    // Больше 64 защит: документ не разбирается на каждую, но строка блока кода по-прежнему
    // остаётся без черты.
    let mut body: String = (0..65)
        .map(|n| format!("<text:p>[^1]: a{n}</text:p>"))
        .collect();
    // Строка с отступом в четыре пробела после абзаца с чертой – блок кода; без черты
    // у предыдущей строки она была бы продолжением определения.
    body.push_str(r#"<text:p><text:s text:c="4"/>[^1]: code2</text:p>"#);
    body.push_str("<text:p>```<text:line-break/>[^1]: code<text:line-break/>```</text:p>");
    let markdown = md("odt", &odt(&body));
    assert_eq!(markdown.matches("[^1]\\: a").count(), 65);
    assert!(markdown.contains("\n\n    [^1]: code2\n"), "{markdown}");
    assert!(markdown.contains("```\n[^1]: code\n```"), "{markdown}");
    // Защит много: документ разбирается один раз, а не на каждую защиту.
    let body: String = (0..20_000)
        .map(|n| format!("<text:p>[^1]: a{n}</text:p>"))
        .collect();
    let started = std::time::Instant::now();
    let markdown = md("odt", &odt(&body));
    assert!(
        started.elapsed().as_secs_f64() < 8.0,
        "{:?}",
        started.elapsed()
    );
    assert_eq!(markdown.matches("[^1]\\: a").count(), 20_000);
    // Две отметки после пустой строки: первая была бы определением, черта нужна. Вторая
    // с отступом в четыре пробела после этого – строка кода, черта в ней была бы видна.
    let markdown = md(
        "odt",
        &odt(&format!(
            r#"<text:p>{note}: start</text:p><text:p><text:s text:c="4"/>{}: code</text:p>"#,
            odt_note("2", "<text:p>Second</text:p>")
        )),
    );
    assert_eq!(
        markdown,
        "[^1]\\: start\n\n    [^2]: code\n\n[^1]: Note\n\n[^2]: Second\n"
    );
    assert!(preview::render(&markdown).contains("<pre><code>[^2]: code\n</code></pre>"));
    // Две отметки: первой черта не нужна, второй нужна. Место второй считается в тексте,
    // где первая защита уже убрана.
    let second = odt_note("2", "<text:p>Second</text:p>");
    let markdown = md(
        "odt",
        &odt(&format!(
            r#"<text:p>Start&#13;<text:s text:c="4"/>{note}: a&#13;&#13;{second}: b</text:p>"#
        )),
    );
    assert_eq!(
        markdown,
        "Start\n    [^1]: a\n\n[^2]\\: b\n\n[^1]: Note\n\n[^2]: Second\n"
    );
    assert_eq!(labels(&markdown), 2);
    for (data, expected) in [
        (heading(3), "# Start\n\n   [^1]\\: text\n\n[^1]: Note\n"),
        (paragraph(3), "Start\n\n   [^1]\\: text\n\n[^1]: Note\n"),
    ] {
        let markdown = md("odt", &data);
        assert_eq!(markdown, expected);
        let shown = preview::render(&markdown);
        assert!(shown.contains("<p>[^1]: text</p>"), "{shown}");
        assert_eq!(labels(&markdown), 1, "{shown}");
    }
    // То же в абзаце Word; знак табуляции равен отступу в четыре пробела.
    let run = |text: &str| format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#);
    let word = |style: &str, indent: &str| {
        package(&[
            (
                "word/document.xml",
                &word_xml(&format!(
                    "<w:p>{style}{}<w:r><w:br/><w:br/></w:r>{}{}{}</w:p>",
                    run("Start"),
                    run(indent),
                    note_ref("footnote", "1"),
                    run(": text")
                )),
            ),
            (
                "word/footnotes.xml",
                &notes_xml("footnote", &[("1", &note_para("footnote", "Note"))]),
            ),
        ])
    };
    assert_eq!(
        md("docx", &word("", "    ")),
        "Start\n\n    [^1]: text\n\n[^1]: Note\n"
    );
    assert_eq!(
        md("docx", &word("", "\t")),
        "Start\n\n\t[^1]: text\n\n[^1]: Note\n"
    );
    assert_eq!(labels("Start\n\n\t[^1]: text\n\n[^1]: Note\n"), 1);
    assert_eq!(
        md("docx", &word("", "   ")),
        "Start\n\n   [^1]\\: text\n\n[^1]: Note\n"
    );
    // В пункте списка отступ отсчитывается от текста пункта: строка с четырьмя пробелами
    // осталась бы там определением, и двоеточие экранируется. С шестью пробелами это
    // уже строка кода внутри пункта.
    let bullet = r#"<w:pPr><w:pStyle w:val="ListBullet"/></w:pPr>"#;
    let listed = md("docx", &word(bullet, "    "));
    assert_eq!(listed, "- Start\n\n    [^1]\\: text\n\n[^1]: Note\n");
    assert_eq!(labels(&listed), 1);
    assert_eq!(labels("- Start\n\n    [^1]: text\n\n[^1]: Note\n"), 2);
    let listed = md("docx", &word(bullet, "      "));
    assert_eq!(listed, "- Start\n\n      [^1]: text\n\n[^1]: Note\n");
    assert_eq!(labels(&listed), 1);
    // Пункт списка бывает и набран знаками в обычном абзаце, в том числе в предыдущем.
    let typed = |start: &str, indent: &str| {
        package(&[
            (
                "word/document.xml",
                &word_xml(&format!(
                    "<w:p>{}<w:r><w:br/><w:br/></w:r>{}{}{}</w:p>",
                    run(start),
                    run(indent),
                    note_ref("footnote", "1"),
                    run(": text")
                )),
            ),
            (
                "word/footnotes.xml",
                &notes_xml("footnote", &[("1", &note_para("footnote", "Note"))]),
            ),
        ])
    };
    for start in ["- Start", "1. Start", "* Start"] {
        let markdown = md("docx", &typed(start, "    "));
        assert_eq!(
            markdown,
            format!("{start}\n\n    [^1]\\: text\n\n[^1]: Note\n")
        );
        assert_eq!(labels(&markdown), 1, "{start}");
    }
    let markdown = md(
        "odt",
        &odt(&format!(
            r#"<text:p>- item</text:p><text:p><text:s text:c="4"/>{note}: text</text:p>"#
        )),
    );
    assert_eq!(markdown, "- item\n\n    [^1]\\: text\n\n[^1]: Note\n");
    assert_eq!(labels(&markdown), 1);
    // Строка внутри набранного ограждения – тоже код.
    let fenced = package(&[
        (
            "word/document.xml",
            &word_xml(&format!(
                "<w:p>{}<w:r><w:br/></w:r>{}{}<w:r><w:br/></w:r>{}</w:p>",
                run("```"),
                note_ref("footnote", "1"),
                run(": text"),
                run("```")
            )),
        ),
        (
            "word/footnotes.xml",
            &notes_xml("footnote", &[("1", &note_para("footnote", "Note"))]),
        ),
    ]);
    let markdown = md("docx", &fenced);
    assert_eq!(markdown, "```\n[^1]: text\n```\n\n[^1]: Note\n");
    assert_eq!(labels(&markdown), 1);
    assert!(preview::render(&markdown).contains("<pre><code>[^1]: text\n</code></pre>"));
    // Пока документ собирается, место защиты отмечено управляющим знаком U+0001.
    // Из текста документа он прийти не может: XML такого знака не допускает.
    for body in ["a\u{1}b", "a&#1;b"] {
        let error = convert("docx", &docx(&para(body))).unwrap_err();
        assert_eq!(error.ru, "Внутренняя разметка документа повреждена.");
        let error = convert("odt", &odt(&format!("<text:p>{body}</text:p>"))).unwrap_err();
        assert_eq!(error.ru, "Внутренняя разметка документа повреждена.");
    }
}

#[test]
fn word_emphasis_is_closed_before_a_blank_line_and_keeps_accents() {
    let bold = |text: &str| styled("<w:b/>", text);
    let plain = |text: &str| styled("", text);
    let breaks = |inner: &str| format!("<w:r><w:rPr><w:b/></w:rPr>{inner}</w:r>");
    let paragraph = |runs: &[String]| docx(&format!("<w:p>{}</w:p>", runs.concat()));
    expect_all(
        "docx",
        &[
            (
                "два переноса между полужирными фрагментами",
                paragraph(&[bold("one"), breaks("<w:br/><w:br/>"), bold("two")]),
                "**one**\n\n**two**\n",
            ),
            (
                "перенос, пробел и возврат каретки",
                paragraph(&[
                    bold("one"),
                    breaks("<w:br/><w:t xml:space=\"preserve\"> </w:t><w:cr/>"),
                    bold("two"),
                ]),
                "**one**\n \n**two**\n",
            ),
            (
                "один перенос выделения не рвёт",
                paragraph(&[bold("one"), breaks("<w:br/>"), bold("two")]),
                "**one\ntwo**\n",
            ),
            (
                "знак ударения на краю выделения остаётся со своей буквой",
                paragraph(&[bold("cafe\u{301}"), plain("s")]),
                "**cafe\u{301}**s\n",
            ),
            (
                "знак после буквы с ударением выносится за выделение",
                paragraph(&[bold("cafe\u{301}:"), plain("s")]),
                "**cafe\u{301}**:s\n",
            ),
        ],
    );
    let shown = preview::render(&md(
        "docx",
        &paragraph(&[bold("one"), breaks("<w:br/><w:br/>"), bold("two")]),
    ));
    assert_eq!(
        shown,
        "<p><strong>one</strong></p>\n<p><strong>two</strong></p>\n"
    );
}

#[test]
fn word_list_level_without_a_format_restarts_its_sub_items() {
    let numbering = r#"<w:numbering xmlns:w="w"><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="1"/></w:lvl><w:lvl w:ilvl="1"><w:numFmt w:val="decimal"/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#;
    let body = [
        item(1, 0, "A"),
        item(1, 1, "B"),
        item(1, 0, "C"),
        item(1, 1, "D"),
    ]
    .concat();
    let file = package(&[
        ("word/document.xml", &word_xml(&body)),
        ("word/numbering.xml", numbering),
    ]);
    assert_eq!(md("docx", &file), "- A\n\n  1. B\n\n- C\n\n  1. D\n");
}

#[test]
fn slide_with_a_missing_notes_part_keeps_its_text() {
    let deck = deck_with(
        &[shape(&slide_para("Текст")), shape(&slide_para("Второй"))],
        &[
            (
                "ppt/slides/_rels/slide1.xml.rels",
                relationships(&[("notesSlide", "../notesSlides/notesSlide5.xml")]),
            ),
            (
                "ppt/slides/_rels/slide2.xml.rels",
                relationships(&[("notesSlide", "../notesSlides/notesSlide2.xml")]),
            ),
            (
                "ppt/notesSlides/notesSlide2.xml",
                notes_part(&placeholder("body", &slide_para("Заметка второго"))),
            ),
        ],
    );
    let doc = convert("pptx", &deck).unwrap();
    assert_eq!(
        doc.markdown,
        "## Slide 1\n\nТекст\n\n## Slide 2\n\nВторой\n\n### Notes\n\nЗаметка второго\n"
    );
    assert_eq!(doc.notices.len(), 1, "{:?}", doc.notices);
    assert_eq!(
        doc.notices[0].ru,
        "Заметки докладчика не найдены в файле и пропущены. Слайдов без заметок: 1. Первый: 1."
    );
    assert_eq!(
        doc.notices[0].en,
        "Speaker notes are missing from the file and were skipped. Slides without their notes: 1. First: 1."
    );
    // Презентация, где все заметки на месте, уведомления не даёт.
    let whole = deck_with(
        &[shape(&slide_para("Текст"))],
        &[
            (
                "ppt/slides/_rels/slide1.xml.rels",
                relationships(&[("notesSlide", "../notesSlides/notesSlide1.xml")]),
            ),
            (
                "ppt/notesSlides/notesSlide1.xml",
                notes_part(&placeholder("body", &slide_para("Заметка"))),
            ),
        ],
    );
    let doc = convert("pptx", &whole).unwrap();
    assert_eq!(
        doc.markdown,
        "## Slide 1\n\nТекст\n\n### Notes\n\nЗаметка\n"
    );
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
}

#[test]
fn word_edge_cases_found_in_review_keep_their_shape() {
    let run = |text: &str| format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#);
    let blank_note = r#"<w:p><w:r><w:t xml:space="preserve"> </w:t></w:r></w:p>"#;
    let noted = |kind: &str| {
        let body = format!(
            "<w:p>{}{}{}{}</w:p>",
            run("A"),
            note_ref(kind, "1"),
            run("B"),
            note_ref(kind, "2")
        );
        let notes = notes_xml(kind, &[("1", blank_note), ("2", &note_para(kind, "Real"))]);
        package(&[
            ("word/document.xml", &word_xml(&body)),
            (&format!("word/{kind}s.xml"), &notes),
        ])
    };
    let numbered = |body: &str| {
        package(&[
            ("word/document.xml", &word_xml(body)),
            ("word/numbering.xml", NUMBERING),
        ])
    };
    let branch_cell = format!(
        r#"<mc:AlternateContent><mc:Choice Requires="x">{}</mc:Choice><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>"#,
        cell("A"),
        spanned("2", "Old")
    );
    expect_all(
        "docx",
        &[
            (
                "сноска без текста не получает ни отметки, ни номера",
                noted("footnote"),
                "AB[^1]\n\n[^1]: Real\n",
            ),
            (
                "концевая сноска без текста не получает ни отметки, ни номера",
                noted("endnote"),
                "AB[^1]\n\n[^1]: Real\n",
            ),
            (
                "выключенное полужирное начертание закрывает выделение",
                docx(&format!(
                    "<w:p>{}{}</w:p>",
                    styled("<w:b/>", "Bold"),
                    styled(r#"<w:b w:val="0"/>"#, "Normal")
                )),
                "**Bold**Normal\n",
            ),
            (
                "выключенный курсив: false и off",
                docx(&format!(
                    "<w:p>{}{}{}{}</w:p>",
                    styled("<w:i/>", "It"),
                    styled(r#"<w:i w:val="false"/>"#, "al "),
                    styled(r#"<w:i w:val="true"/>"#, "ic"),
                    styled(r#"<w:i w:val="off"/>"#, "s")
                )),
                "*It*al *ic*s\n",
            ),
            (
                "пункт другого списка не обнуляет счётчик",
                numbered(&[item(3, 1, "A"), item(1, 0, "B"), item(3, 1, "C")].concat()),
                "1. A\n\n1. B\n\n   2. C\n",
            ),
            (
                "нумерованный заголовок другого списка не обнуляет счётчик",
                numbered(&format!(
                    r#"{}<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Title</w:t></w:r></w:p>{}"#,
                    item(3, 1, "A"),
                    item(3, 1, "C")
                )),
                "1. A\n\n# Title\n\n2. C\n",
            ),
            (
                "начертание надписи не переходит на текст того же фрагмента",
                docx(&format!(
                    "<w:p><w:r><w:t>A</w:t>{}</w:r></w:p>",
                    vml_box("<w:p><w:r><w:rPr><w:b/><w:i/></w:rPr><w:t>BOX</w:t></w:r></w:p>")
                )),
                "A\n\n***BOX***\n",
            ),
            (
                "ячейка из невыбранной ветви не занимает столбец",
                docx(&format!(
                    "<w:tbl>{}<w:tr>{branch_cell}{}</w:tr></w:tbl>",
                    row("", &[cell("H1"), cell("H2")]),
                    cell("B")
                )),
                "| H1 | H2 |\n| --- | --- |\n| A | B |\n",
            ),
            (
                "две строки в одном элементе управления содержимым",
                docx(&format!(
                    "<w:tbl>{}<w:sdt><w:sdtContent>{}{}</w:sdtContent></w:sdt>{}</w:tbl>",
                    row("", &[cell("H")]),
                    row("", &[cell("X")]),
                    row("", &[cell("Y")]),
                    row("", &[cell("Z")]),
                )),
                "| H |\n| --- |\n| X |\n| Y |\n| Z |\n",
            ),
            (
                "ячейка на три столбца",
                docx(&format!(
                    "<w:tbl>{}{}{}</w:tbl>",
                    row("", &[cell("H1"), cell("H2"), cell("H3"), cell("H4")]),
                    row("", &[spanned("3", "ABC"), cell("D")]),
                    row(
                        r#"<w:trPr><w:gridBefore w:val="1"/></w:trPr>"#,
                        &[spanned("2", "EF"), cell("G")]
                    ),
                )),
                "| H1 | H2 | H3 | H4 |\n| --- | --- | --- | --- |\n| ABC |  |  | D |\n|  | EF |  | G |\n",
            ),
            (
                "неразрывный дефис отдельным фрагментом",
                docx(
                    "<w:p><w:r><w:t>A</w:t></w:r><w:r><w:noBreakHyphen/></w:r><w:r><w:t>B</w:t></w:r></w:p>",
                ),
                "A\u{2011}B\n",
            ),
            (
                "неразрывный дефис перед текстом своего фрагмента",
                docx(
                    "<w:p><w:r><w:t>из</w:t></w:r><w:r><w:noBreakHyphen/><w:t>за</w:t></w:r></w:p>",
                ),
                "из\u{2011}за\n",
            ),
        ],
    );
}

#[test]
fn slide_notes_leave_out_header_footer_and_date_placeholders() {
    let notes = notes_part(
        &[
            placeholder("hdr", &slide_para("Header")),
            placeholder("dt", &slide_para("Date")),
            placeholder("body", &slide_para("Body")),
            placeholder("ftr", &slide_para("Footer")),
            placeholder("sldNum", &slide_para("7")),
        ]
        .concat(),
    );
    let deck = deck_with(
        &[shape(&slide_para("Текст"))],
        &[
            (
                "ppt/slides/_rels/slide1.xml.rels",
                relationships(&[("notesSlide", "../notesSlides/notesSlide1.xml")]),
            ),
            ("ppt/notesSlides/notesSlide1.xml", notes),
        ],
    );
    assert_eq!(
        md("pptx", &deck),
        "## Slide 1\n\nТекст\n\n### Notes\n\nBody\n"
    );
}

#[test]
fn odt_skips_deleted_headings_and_headings_inside_comments() {
    let deleted = r#"<text:tracked-changes><text:changed-region text:id="ct1"><text:deletion><office:change-info><dc:creator>A</dc:creator><dc:date>2026-01-01T00:00:00</dc:date></office:change-info><text:h text:outline-level="1">Old</text:h></text:deletion></text:changed-region></text:tracked-changes><text:p><text:change text:change-id="ct1"/>New</text:p>"#;
    let comment = r#"<text:p>A<office:annotation><dc:creator>AUTHOR</dc:creator><text:h text:outline-level="1">Old</text:h></office:annotation>B</text:p>"#;
    let note = format!(
        "<text:p>A{}B</text:p>",
        odt_note("1", r#"<text:h text:outline-level="2">Head</text:h>"#)
    );
    expect_all(
        "odt",
        &[
            ("удалённый заголовок", odt(deleted), "New\n"),
            ("заголовок в примечании", odt(comment), "AB\n"),
            (
                "заголовок в сноске остаётся в сноске",
                odt(&note),
                "A[^1]B\n\n[^1]: Head\n",
            ),
        ],
    );
}

#[test]
fn preview_shows_markup_in_note_labels_as_text() {
    assert_eq!(
        preview::render("A[^<i>]\n\n[^<i>]: Note\n"),
        "<p>A[^&lt;i&gt;]</p>\n<div class=\"footnote-definition\"><span class=\"footnote-definition-label\">[^&lt;i&gt;]</span>\n<p>Note</p>\n</div>\n"
    );
    assert_eq!(
        preview::render("A[^a&\"b]\n\n[^a&\"b]: Note\n"),
        "<p>A[^a&amp;\"b]</p>\n<div class=\"footnote-definition\"><span class=\"footnote-definition-label\">[^a&amp;\"b]</span>\n<p>Note</p>\n</div>\n"
    );
}

/// «Привет» в KOI8-R.
const KOI8_HELLO: &[u8] = b"\xF0\xD2\xC9\xD7\xC5\xD4";

fn joined(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

#[test]
fn declared_encoding_is_honoured() {
    // Три записи одного объявления в HTML.
    for meta in [
        "<meta charset=windows-1252>",
        r#"<meta charset="windows-1252">"#,
        "<meta charset='windows-1252'>",
        "<META CharSet = \"Windows-1252\" />",
    ] {
        let page = joined(&[
            b"<html><head>",
            meta.as_bytes(),
            b"</head><body><p>Caf\xE9 Z\xFCrich na\xEFve</p></body></html>",
        ]);
        let doc = convert("html", &page).unwrap();
        assert_eq!(doc.markdown, "Café Zürich naïve\n", "{meta}");
        assert_eq!(doc.notices.len(), 1, "{meta}");
        assert_eq!(
            doc.notices[0].en,
            "The text was read as windows-1252, the encoding declared in the file."
        );
        assert_eq!(
            doc.notices[0].ru,
            "Текст прочитан в кодировке windows-1252, указанной в файле."
        );
    }
    let page = joined(&[
        br#"<html><head><meta http-equiv="Content-Type" content="text/html; charset=koi8-r"></head><body><p>"#,
        KOI8_HELLO,
        b"</p></body></html>",
    ]);
    let doc = convert("htm", &page).unwrap();
    assert_eq!(doc.markdown, "Привет\n");
    assert!(doc.notices[0].ru.contains("KOI8-R"), "{:?}", doc.notices);

    let xml = joined(&[
        br#"<?xml version="1.0" encoding="koi8-r"?><root>"#,
        KOI8_HELLO,
        b"</root>",
    ]);
    for ext in ["xml", "rss", "atom"] {
        let doc = convert(ext, &xml).unwrap();
        assert_eq!(
            doc.markdown,
            "```xml\n<?xml version=\"1.0\" encoding=\"koi8-r\"?><root>Привет</root>\n```\n",
            "{ext}"
        );
        assert!(doc.notices[0].ru.contains("KOI8-R"), "{:?}", doc.notices);
    }
    // Одинарные кавычки и пробел перед концом объявления.
    let xml = joined(&[
        b"<?xml version='1.0' encoding='KOI8-R' ?><root>",
        KOI8_HELLO,
        b"</root>",
    ]);
    assert!(md("xml", &xml).contains("<root>Привет</root>"));

    let body = joined(&[b"<body><p>", KOI8_HELLO, b"</p></body></html>"]);
    for head in [
        // Только объявление XML.
        &br#"<?xml version="1.0" encoding="koi8-r"?><html><head><title>T</title></head>"#[..],
        // причина: требование изменилось. Кодировку XHTML задаёт только объявление XML,
        // как в спецификации XML; случай «только meta» перенесён в
        // `xhtml_and_xml_take_the_encoding_only_from_the_xml_declaration`.
        // Оба: объявление XML действует, meta не читается.
        &br#"<?xml version="1.0" encoding="koi8-r"?><html><head><meta charset="windows-1251"/><title>T</title></head>"#[..],
    ] {
        let doc = convert("xhtml", &joined(&[head, &body])).unwrap();
        assert_eq!(doc.markdown, "Привет\n");
        assert!(doc.notices[0].ru.contains("KOI8-R"), "{:?}", doc.notices);
    }

    // Объявление читается только там, где оно положено формату.
    let old = "Текст прочитан как Windows-1251. Проверьте кириллицу.";
    for (ext, data) in [
        // причина: требование изменилось. Случай «в HTML объявление XML не действует»
        // убран: по стандарту HTML объявление XML в начале страницы – запасной путь,
        // когда meta нет (тест `html_page_falls_back_to_its_xml_declaration`).
        // В XML meta не действует.
        (
            "xml",
            joined(&[b"<root><meta charset=\"koi8-r\"/>", KOI8_HELLO, b"</root>"]),
        ),
        // В обычном тексте объявлений нет.
        ("txt", joined(&[b"<meta charset=koi8-r> ", KOI8_HELLO])),
        // Объявление дальше первых 1024 байт не ищется.
        (
            "html",
            joined(&[
                &b" ".repeat(1024)[..],
                b"<meta charset=koi8-r><p>",
                KOI8_HELLO,
                b"</p>",
            ]),
        ),
        // Слово charset вне тега meta – не объявление.
        (
            "html",
            joined(&[b"<p>charset=koi8-r ", KOI8_HELLO, b"</p>"]),
        ),
        // Атрибут другого тега – не объявление.
        (
            "html",
            joined(&[
                b"<form accept-charset=koi8-r><p>",
                KOI8_HELLO,
                b"</p></form>",
            ]),
        ),
        // Неизвестная метка.
        (
            "html",
            joined(&[b"<meta charset=no-such-thing><p>", KOI8_HELLO, b"</p>"]),
        ),
        // UTF-16 без BOM объявить нельзя: такой файл не начинался бы с читаемого тега.
        (
            "html",
            joined(&[b"<meta charset=utf-16le><p>", KOI8_HELLO, b"</p>"]),
        ),
        // Объявленный UTF-8 при неверных байтах не принимается на веру.
        (
            "html",
            joined(&[b"<meta charset=utf-8><p>", KOI8_HELLO, b"</p>"]),
        ),
    ] {
        let doc = convert(ext, &data).unwrap();
        assert!(!doc.markdown.contains("Привет"), "{ext}: {}", doc.markdown);
        assert_eq!(doc.notices.len(), 1, "{ext}");
        assert_eq!(doc.notices[0].ru, old, "{ext}");
    }
    // Корректный UTF-8 главнее объявления, BOM главнее обоих.
    let doc = convert("html", "<meta charset=koi8-r><p>Привет</p>".as_bytes()).unwrap();
    assert_eq!(doc.markdown, "Привет\n");
    assert!(doc.notices.is_empty());
    let doc = convert(
        "html",
        &joined(&[
            b"\xEF\xBB\xBF",
            "<meta charset=koi8-r><p>Привет</p>".as_bytes(),
        ]),
    )
    .unwrap();
    assert_eq!(doc.markdown, "Привет\n");
    assert!(doc.notices.is_empty());
}

#[test]
fn mostly_utf8_text_is_not_reread_as_windows_1251() {
    let damaged =
        |before: &str, after: &str| joined(&[before.as_bytes(), b"\xD1", after.as_bytes()]);
    // 20 букв и одно повреждение.
    let doc = convert("txt", &damaged("Привет, ми", " всем и каждому")).unwrap();
    assert_eq!(doc.markdown, "Привет, ми\u{FFFD} всем и каждому\n");
    assert_eq!(doc.notices.len(), 1);
    assert_eq!(
        doc.notices[0].ru,
        "В тексте UTF-8 есть повреждённые места: 1. Они заменены знаком \u{FFFD}."
    );
    assert_eq!(
        doc.notices[0].en,
        "The UTF-8 text has damaged places: 1. They were replaced with the \u{FFFD} character."
    );
    // Граница: десять букв на одно повреждение – ещё UTF-8, обрыв в конце файла.
    let doc = convert("txt", &damaged("Приветикам", "")).unwrap();
    assert_eq!(doc.markdown, "Приветикам\u{FFFD}\n");
    assert!(doc.notices[0].ru.contains("повреждённые места: 1."));
    // Девять букв – прежний путь.
    let doc = convert("txt", &damaged("Приветики", "")).unwrap();
    assert_eq!(
        doc.notices[0].ru,
        "Текст прочитан как Windows-1251. Проверьте кириллицу."
    );
    assert!(!doc.markdown.contains('\u{FFFD}'), "{}", doc.markdown);
    // Два повреждения требуют двадцати букв, латиница в счёт не идёт.
    let two = joined(&[
        "Привет, мир и все".as_bytes(),
        b"\xD1 ",
        "люди".as_bytes(),
        b"\xFF plain ascii text does not count",
    ]);
    let doc = convert("txt", &two).unwrap();
    assert!(
        doc.notices[0].ru.contains("Windows-1251"),
        "{:?}",
        doc.notices
    );
    let two = joined(&[
        "Привет, мир и все".as_bytes(),
        b"\xD1 ",
        "люди, а он".as_bytes(),
        b"\xFF",
    ]);
    let doc = convert("txt", &two).unwrap();
    assert_eq!(
        doc.markdown,
        "Привет, мир и все\u{FFFD} люди, а он\u{FFFD}\n"
    );
    assert!(doc.notices[0].ru.contains("повреждённые места: 2."));
    // Объявленная кодировка главнее: текст в KOI8-R не становится «почти UTF-8».
    let page = joined(&[b"<meta charset=koi8-r><p>", KOI8_HELLO, b"</p>"]);
    assert_eq!(md("html", &page), "Привет\n");
    // И наоборот: объявленная кодировка применяется раньше, чем правило о повреждённом UTF-8.
    let page = joined(&[
        "<meta charset=windows-1252><p>Привет, мир и все".as_bytes(),
        b"\xD1</p>",
    ]);
    let doc = convert("html", &page).unwrap();
    assert!(
        doc.markdown.starts_with("ÐŸÑ€Ð¸Ð²ÐµÑ‚, Ð¼Ð¸Ñ€"),
        "{}",
        doc.markdown
    );
    assert_eq!(
        doc.notices[0].ru,
        "Текст прочитан в кодировке windows-1252, указанной в файле."
    );
    // Объявленный UTF-8 с одним повреждением читается как UTF-8 с пометкой.
    let page = joined(&[
        "<meta charset=utf-8><p>Привет, мир".as_bytes(),
        b"\xD1",
        " и все</p>".as_bytes(),
    ]);
    let doc = convert("html", &page).unwrap();
    assert_eq!(doc.markdown, "Привет, мир\u{FFFD} и все\n");
    assert!(doc.notices[0].ru.contains("повреждённые места: 1."));
    // Старая кириллица по-прежнему читается.
    assert_eq!(md("txt", b"\xcf\xf0\xe8\xe2\xe5\xf2"), "Привет\n");
}

#[test]
fn bare_pre_becomes_a_fenced_block() {
    assert_eq!(
        md(
            "html",
            b"<p>Listing:</p><pre>fn main() {\n    let v: Vec&lt;u8&gt; = Vec::new();\n}\n# build with: cargo build\n&lt;script&gt;alert(1)&lt;/script&gt;</pre><p>End</p>"
        ),
        "Listing:\n\n```\nfn main() {\n    let v: Vec<u8> = Vec::new();\n}\n# build with: cargo build\n<script>alert(1)</script>\n```\n\nEnd\n"
    );
    // Листинг из находки целиком: разметка внутри блока остаётся текстом и в просмотре.
    let listing = md(
        "html",
        b"<p>Listing:</p><pre>fn main() {\n    let v: Vec&lt;u8&gt; = Vec::new();\n    println!(\"*hi* and _there_\");\n}\n# build with: cargo build\n&lt;script&gt;alert(1)&lt;/script&gt;\n&lt;img src=https://example.org/p.png onerror=alert(2)&gt;</pre><p>End</p>",
    );
    assert_eq!(
        listing,
        "Listing:\n\n```\nfn main() {\n    let v: Vec<u8> = Vec::new();\n    println!(\"*hi* and _there_\");\n}\n# build with: cargo build\n<script>alert(1)</script>\n<img src=https://example.org/p.png onerror=alert(2)>\n```\n\nEnd\n"
    );
    let shown = preview::render(&listing);
    assert!(shown.contains("<pre><code>fn main() {\n"), "{shown}");
    assert!(shown.contains("*hi* and _there_"), "{shown}");
    for markup in ["<em>", "<h1>", "<script", "<img"] {
        assert!(!shown.contains(markup), "{markup}: {shown}");
    }
    // Ограждение длиннее самой длинной цепочки обратных кавычек в тексте.
    assert_eq!(
        md("html", b"<pre>a ``` b\n````\nc</pre>"),
        "`````\na ``` b\n````\nc\n`````\n"
    );
    // Блок с <code> и текст в ячейке таблицы – как раньше.
    assert_eq!(
        md("html", b"<pre><code>x = 1\n</code></pre>"),
        "```\nx = 1\n```\n"
    );
    assert_eq!(
        md(
            "html",
            b"<table><tr><th>A</th></tr><tr><td><pre>x  y</pre></td></tr></table>"
        ),
        "| A    |\n| ---- |\n| x  y |\n"
    );
}

const ROW_HEADERS: &str = r#"<table><thead><tr><th>Показатель</th><th>2025</th><th>2026</th></tr></thead><tbody><tr><th scope="row">Выручка</th><td>120</td><td>150</td></tr><tr><th scope="row">Прибыль</th><td>10</td><td>25</td></tr></tbody></table>"#;

fn book(chapters: &[(&str, &str)], spine: &[&str]) -> Vec<u8> {
    let mut manifest = String::new();
    for (name, _) in chapters {
        let id = name.trim_end_matches(".xhtml");
        manifest.push_str(&format!(r#"<item id="{id}" href="{name}"/>"#));
    }
    let order: String = spine
        .iter()
        .map(|id| format!(r#"<itemref idref="{id}"/>"#))
        .collect();
    let opf = format!("<package><manifest>{manifest}</manifest><spine>{order}</spine></package>");
    let mut parts = vec![
        (
            "META-INF/container.xml",
            r#"<container><rootfile full-path="book.opf"/></container>"#,
        ),
        ("book.opf", opf.as_str()),
    ];
    parts.extend_from_slice(chapters);
    package(&parts)
}

fn feed_item(description: &str) -> String {
    format!(
        r#"<rss version="2.0"><channel><item><title>T</title><description><![CDATA[{description}]]></description></item></channel></rss>"#
    )
}

#[test]
fn html_table_row_headers_keep_every_cell() {
    assert_eq!(
        md("html", ROW_HEADERS.as_bytes()),
        "| Показатель | 2025 | 2026 |\n| ---------- | ---- | ---- |\n| Выручка    | 120  | 150  |\n| Прибыль    | 10   | 25   |\n"
    );
    assert_eq!(
        md(
            "html",
            "<table><caption>Отчёт</caption><tr><th>Вес</th><td>5 кг</td></tr><tr><th>Цвет</th><td>синий</td></tr><tr><th>Цена</th><td>990 руб.</td></tr></table>".as_bytes()
        ),
        "Отчёт\n\n| Вес  | 5 кг     |\n| ---- | -------- |\n| Цвет | синий    |\n| Цена | 990 руб. |\n"
    );
    // Та же таблица в главе книги, в письме и в ленте.
    let chapter = format!("<html><body>{ROW_HEADERS}</body></html>");
    let letter =
        format!("Subject: S\r\nContent-Type: text/html; charset=utf-8\r\n\r\n{ROW_HEADERS}\r\n");
    for (ext, data) in [
        ("epub", book(&[("a.xhtml", &chapter)], &["a"])),
        ("eml", letter.into_bytes()),
        ("rss", feed_item(ROW_HEADERS).into_bytes()),
    ] {
        let out = md(ext, &data);
        let rows: Vec<_> = out.lines().filter(|line| line.starts_with("| ")).collect();
        assert_eq!(
            rows,
            [
                "| Показатель | 2025 | 2026 |",
                "| ---------- | ---- | ---- |",
                "| Выручка    | 120  | 150  |",
                "| Прибыль    | 10   | 25   |"
            ],
            "{ext}: {out}"
        );
    }
    // Одна строка: условие срабатывает по смешанной первой строке.
    assert_eq!(
        md(
            "html",
            "<table><caption>Отчёт</caption><tr><th>Вес</th><td>5 кг</td></tr></table>".as_bytes()
        ),
        "Отчёт\n\n| Вес | 5 кг |\n| --- | ---- |\n"
    );
    // Заголовки строк в подвале и после строки данных, текст вокруг таблицы.
    assert_eq!(
        md(
            "html",
            b"<p>before</p><table><tr><td>a</td><td>b</td></tr><tfoot><tr><th>1</th><td>2</td><td>3</td></tr></tfoot></table><p>after</p>"
        ),
        "before\n\n| a | b |   |\n| - | - | - |\n| 1 | 2 | 3 |\n\nafter\n"
    );
    // Строка из одних заголовков ниже первой строки не пропадает.
    for first in ["<td>a</td><td>b</td>", "<th>a</th><th>b</th>"] {
        let source = format!("<table><tr>{first}</tr><tr><th>1</th><th>2</th></tr></table>");
        assert_eq!(
            md("html", source.as_bytes()),
            "| a | b |\n| - | - |\n| 1 | 2 |\n",
            "{first}"
        );
    }
    // Содержимое ячейки записывается так же, как в обычной таблице.
    assert_eq!(
        md(
            "html",
            b"<table><tr><th>K</th><td>a|b<br>c <b>d</b></td></tr><tr><th>P</th><td><p>one</p><p>two</p></td></tr><tr><th></th><td></td></tr></table>"
        ),
        "| K | a\\|b   c **d** |\n| - | -------------- |\n| P | one  two       |\n|   |                |\n"
    );
    // Обычные таблицы выводятся как раньше: заголовки только в первой строке,
    // подпись, короткие и длинные строки, таблица без заголовков и вложенная таблица.
    for (source, expected) in [
        (
            "<table><caption>Отчёт</caption><tr><th>A</th><th>B</th></tr><tr><td>1</td><td>2</td></tr></table>",
            "Отчёт\n\n| A | B |\n| - | - |\n| 1 | 2 |\n",
        ),
        (
            "<table><tr><th>A</th><th>B</th></tr><tr><td>1</td></tr><tr><td>1</td><td>2</td><td>3</td></tr></table>",
            "| A | B |   |\n| - | - | - |\n| 1 |   |   |\n| 1 | 2 | 3 |\n",
        ),
        (
            "<table><tr><td>a</td><td>b</td></tr><tr><td>1</td><td>2</td></tr></table>",
            "a\n\nb\n\n1\n\n2\n",
        ),
        (
            "<table><tr><th>K</th><th>V</th></tr><tr><td>x</td><td><table><tr><th>in</th><td>ner</td></tr></table></td></tr></table>",
            "| K | V       |\n| - | ------- |\n| x | in  ner |\n",
        ),
    ] {
        assert_eq!(md("html", source.as_bytes()), expected, "{source}");
    }
}

/// Одна часть письма: заголовки и тело.
fn mime(headers: &str, body: &str) -> String {
    format!("{headers}\r\n\r\n{body}\r\n")
}

fn multipart(kind: &str, boundary: &str, parts: &[String]) -> String {
    let mut body = String::new();
    for part in parts {
        body.push_str(&format!("--{boundary}\r\n{part}"));
    }
    body.push_str(&format!("--{boundary}--"));
    mime(
        &format!(r#"Content-Type: multipart/{kind}; boundary="{boundary}""#),
        &body,
    )
}

fn plain(text: &str) -> String {
    mime("Content-Type: text/plain; charset=utf-8", text)
}

fn web(text: &str) -> String {
    mime("Content-Type: text/html; charset=utf-8", text)
}

const BROKEN_BASE64: &str =
    "Content-Type: text/plain; charset=UTF-8\r\nContent-Transfer-Encoding: base64";

fn mail(part: &str) -> Vec<u8> {
    format!("Subject: S\r\nMIME-Version: 1.0\r\n{part}").into_bytes()
}

#[test]
fn multipart_mail_keeps_every_text_part() {
    let pdf = mime("Content-Type: application/pdf", "%PDF-1.4 FAKE");
    let attached = mime(
        "Content-Type: application/pdf\r\nContent-Disposition: attachment; filename=\"a.pdf\"",
        "%PDF-1.4 FAKE",
    );
    for binary in [pdf, attached] {
        let letter = multipart("mixed", "MIX", &[plain("First"), binary, plain("Second")]);
        assert_eq!(md("eml", &mail(&letter)), "# S\n\nFirst\n\nSecond\n");
    }
    // Письмо рассылки: основной текст в двух версиях и подвал списка.
    let both = multipart(
        "alternative",
        "ALT",
        &[plain("MAIN BODY"), web("<p>MAIN BODY</p>")],
    );
    let footer = mime(
        "Content-Type: text/plain; charset=us-ascii\r\nContent-Disposition: inline",
        "LIST FOOTER",
    );
    let list = format!(
        "From: list@example.org\r\nSubject: S\r\nMIME-Version: 1.0\r\n{}",
        multipart("mixed", "MIX", &[both, footer])
    );
    assert_eq!(
        md("eml", list.as_bytes()),
        "# S\n\n**From:** list@example.org\n\nMAIN BODY\n\nLIST FOOTER\n"
    );
    // Текстовое вложение – всё равно вложение.
    let notes = mime(
        "Content-Type: text/plain; charset=utf-8\r\nContent-Disposition: attachment; filename=\"notes.txt\"",
        "SECRET NOTES",
    );
    let letter = multipart("mixed", "MIX", &[plain("Body"), notes.clone()]);
    assert_eq!(md("eml", &mail(&letter)), "# S\n\nBody\n");
    // Письмо из одного вложения текста не имеет.
    assert_eq!(
        convert("eml", &mail(&multipart("mixed", "MIX", &[notes])))
            .unwrap_err()
            .ru,
        "Не удалось найти текст письма. Вложения не обрабатываются."
    );
    // Из равнозначных версий берётся одна: текстовая, а без неё – HTML.
    let both = multipart("alternative", "ALT", &[plain("P"), web("<p>H</p>")]);
    assert_eq!(md("eml", &mail(&both)), "# S\n\nP\n");
    let both = multipart("alternative", "ALT", &[web("<p>H</p>"), plain("P")]);
    assert_eq!(md("eml", &mail(&both)), "# S\n\nP\n");
    let both = multipart("alternative", "ALT", &[plain(" "), web("<p>H</p>")]);
    assert_eq!(md("eml", &mail(&both)), "# S\n\nH\n");
    // HTML с картинкой внутри равнозначных версий, затем подпись.
    let related = multipart(
        "related",
        "REL",
        &[web("<p>H</p>"), mime("Content-Type: image/png", "PNGDATA")],
    );
    let both = multipart("alternative", "ALT", &[related]);
    let letter = multipart("mixed", "MIX", &[both, plain("Sign")]);
    assert_eq!(md("eml", &mail(&letter)), "# S\n\nH\n\nSign\n");
    // Обычное письмо из одной части.
    assert_eq!(md("eml", &mail(&plain("Only"))), "# S\n\nOnly\n");
    assert_eq!(
        md("eml", &mail(&web("<h2>T</h2><p>x</p>"))),
        "# S\n\n## T\n\nx\n"
    );
}

#[test]
fn mail_decoding_failure_is_named() {
    let broken = mime(BROKEN_BASE64, "%%%%");
    let error = convert("eml", &mail(&broken)).unwrap_err();
    assert_eq!(
        error.ru,
        "Не удалось декодировать текст письма: повреждены данные Base64."
    );
    assert_eq!(
        error.en,
        "Could not decode the message text: the Base64 data is damaged."
    );
    // Нарушения в quoted-printable библиотека не считает ошибкой: текст читается как есть.
    let quoted = mime(
        "Content-Type: text/plain; charset=UTF-8\r\nContent-Transfer-Encoding: quoted-printable",
        "caf=ZZ =D0=9F",
    );
    assert_eq!(md("eml", &mail(&quoted)), "# S\n\ncaf=ZZ П\n");
    // Читаемая версия того же текста заменяет повреждённую без уведомления.
    let both = multipart("alternative", "ALT", &[broken.clone(), web("<p>H</p>")]);
    let doc = convert("eml", &mail(&both)).unwrap();
    assert_eq!(doc.markdown, "# S\n\nH\n");
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
    // Самостоятельная часть пропала: текст остаётся, пропуск назван.
    let letter = multipart("mixed", "MIX", &[plain("First"), broken.clone()]);
    let doc = convert("eml", &mail(&letter)).unwrap();
    assert_eq!(doc.markdown, "# S\n\nFirst\n");
    assert_eq!(doc.notices.len(), 1);
    assert_eq!(
        doc.notices[0].ru,
        "Часть текста письма не удалось декодировать, она пропущена."
    );
    assert_eq!(
        doc.notices[0].en,
        "Part of the message text could not be decoded and was skipped."
    );
    // Обе версии повреждены, другого текста нет.
    let both = multipart("alternative", "ALT", &[broken.clone(), broken.clone()]);
    assert_eq!(
        convert("eml", &mail(&both)).unwrap_err().ru,
        "Не удалось декодировать текст письма: повреждены данные Base64."
    );
    // Повреждённое вложение текстом не считается.
    let attachment = mime(
        &format!("{BROKEN_BASE64}\r\nContent-Disposition: attachment"),
        "%%%%",
    );
    let letter = multipart("mixed", "MIX", &[plain("First"), attachment]);
    let doc = convert("eml", &mail(&letter)).unwrap();
    assert_eq!(doc.markdown, "# S\n\nFirst\n");
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
    // Исправный Base64 читается.
    let fine = mime(BROKEN_BASE64, "0J/RgNC40LLQtdGC");
    assert_eq!(md("eml", &mail(&fine)), "# S\n\nПривет\n");
}

// причина: требование изменилось. Предел 256 отклонял страницы, которые читала
// версия 1.0.3 (до 525 уровней); теперь предел 1024.
const TOO_DEEP: &str =
    "Вложенность HTML больше 1024 уровней. Упростите разметку и повторите попытку.";

fn nested_divs(depth: usize) -> String {
    format!("{}дно{}", "<div>".repeat(depth), "</div>".repeat(depth))
}

#[test]
fn deep_html_is_refused_inside_mail_and_feeds() {
    let deep = nested_divs(2000);
    for (ext, data) in [
        ("html", deep.clone()),
        ("xhtml", deep.clone()),
        ("eml", String::from_utf8(mail(&web(&deep))).unwrap()),
        ("rss", feed_item(&deep)),
        // Читаемая текстовая часть не спасает письмо с такой страницей рядом.
        (
            "eml",
            String::from_utf8(mail(&multipart(
                "mixed",
                "MIX",
                &[plain("Body"), web(&deep)],
            )))
            .unwrap(),
        ),
    ] {
        let error = convert(ext, data.as_bytes()).unwrap_err();
        assert_eq!(error.ru, TOO_DEEP, "{ext}");
        assert_eq!(error.topic, Some(Topic::Limits), "{ext}");
    }
    let chapter = format!("<html><body>{deep}</body></html>");
    let error = convert("epub", &book(&[("a.xhtml", &chapter)], &["a"])).unwrap_err();
    assert_eq!(error.ru, TOO_DEEP);
    // В счёт входят <html> и <body>: 1022 вложенных блока проходят, 1023 – уже нет.
    assert_eq!(md("html", nested_divs(1022).as_bytes()), "дно\n");
    assert_eq!(
        convert("html", nested_divs(1023).as_bytes())
            .unwrap_err()
            .ru,
        TOO_DEEP
    );
    // Из равнозначных версий письма берётся текстовая, глубокая страница не читается.
    let both = multipart("alternative", "ALT", &[plain("P"), web(&deep)]);
    assert_eq!(md("eml", &mail(&both)), "# S\n\nP\n");
}

fn xhtml_page(head: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\"><head>{head}</head><body>{body}</body></html>"
    )
}

#[test]
fn xhtml_self_closing_title_and_script_keep_the_body() {
    let page = xhtml_page(
        r#"<title/><script type="text/javascript" src="../js/reader.js"/>"#,
        "<h1>Head</h1><p>Para</p>",
    );
    assert_eq!(md("xhtml", page.as_bytes()), "# Head\n\nPara\n");
    // Каждый тег отдельно: пустой элемент не забирает в себя остаток страницы.
    for head in [
        "<title/>",
        "<title />",
        r#"<script src="a>b.js"/>"#,
        "<script src='r.js' />",
        "<style/>",
        "<template/>",
        "<noscript/>",
    ] {
        let page = xhtml_page(head, "<h1>Head</h1><p>Para</p>");
        assert_eq!(md("xhtml", page.as_bytes()), "# Head\n\nPara\n", "{head}");
    }
    for inside in [
        "<textarea/>",
        "<iframe/>",
        "<xmp/>",
        "<noembed/>",
        "<noframes/>",
    ] {
        let page = xhtml_page(
            "<title>T</title>",
            &format!("<h1>Head</h1>{inside}<p>Para</p>"),
        );
        assert_eq!(md("xhtml", page.as_bytes()), "# Head\n\nPara\n", "{inside}");
    }
    // Комментарии, CDATA и значения атрибутов не меняются: вывод тот же, что до правки.
    for (head, body, expected) in [
        (
            "<title>T</title><!-- <script/> -->",
            "<h1>Head</h1><!-- <title/> --><p>Para</p><br/><p>End</p>",
            "# Head\n\nPara\n\n  \n\nEnd\n",
        ),
        (
            "<title>T</title><!-- <script/> -->",
            "<h1>Head</h1><p>Para <![CDATA[<title/>]]></p><br/><p>End</p>",
            // причина: исправлен дефект. Секция CDATA – текст; прежде от неё
            // в документ попадал только хвост «]]>».
            "# Head\n\nPara \\<title/>\n\n  \n\nEnd\n",
        ),
        (
            "<title>T</title>",
            "<h1>Head</h1><p title='<title/>'>Para</p><p>End</p>",
            "# Head\n\nPara\n\nEnd\n",
        ),
    ] {
        let page = xhtml_page(head, body);
        assert_eq!(md("xhtml", page.as_bytes()), expected, "{body}");
    }
    // Кавычка в комментарии или в CDATA не прячет следующие теги.
    let page = xhtml_page("<!-- don't --><title/>", "<h1>Head</h1><p>Para</p>");
    assert_eq!(md("xhtml", page.as_bytes()), "# Head\n\nPara\n");
    let page = xhtml_page(
        "<title/>",
        "<h1>Head</h1><p>It's <![CDATA[a \"b]]> <i>x</i></p><script/><p>Para</p>",
    );
    // причина: исправлен дефект. Текст секции CDATA прежде пропадал.
    assert_eq!(
        md("xhtml", page.as_bytes()),
        "# Head\n\nIt's a \"b *x*\n\nPara\n"
    );
    // В HTML такая запись – открывающий тег, поведение прежнее.
    let page = "<html><head><title/></head><body><h1>Head</h1><p>Para</p></body></html>";
    assert_eq!(
        convert("html", page.as_bytes()).unwrap_err().ru,
        "Не удалось найти текст для преобразования."
    );
}

#[test]
fn epub_reports_missing_and_empty_chapters() {
    let a = xhtml_page("<title>A</title>", "<p>Ch1</p>");
    let c = xhtml_page("<title/>", "<p>Ch3</p>");
    let d = xhtml_page(r#"<title>T</title><script src="r.js"/>"#, "<p>Ch4</p>");
    let e = xhtml_page("<title>E</title>", r#"<img src="x.png"/>"#);
    let chapters = [
        ("a.xhtml", a.as_str()),
        ("c.xhtml", c.as_str()),
        ("d.xhtml", d.as_str()),
        ("e.xhtml", e.as_str()),
    ];
    let doc = convert("epub", &book(&chapters, &["a", "b", "c", "d", "e"])).unwrap();
    assert_eq!(doc.markdown, "Ch1\n\nCh3\n\nCh4\n\n");
    assert_eq!(doc.notices.len(), 2, "{:?}", doc.notices);
    assert_eq!(
        doc.notices[0].ru,
        "В порядке чтения есть главы, которых нет в списке файлов книги: 1. Первая: b."
    );
    assert_eq!(
        doc.notices[0].en,
        "The reading order lists chapters that are missing from the book's file list: 1. First: b."
    );
    assert_eq!(
        doc.notices[1].ru,
        "Глав без текста: 1. Первая: e.xhtml. Такой бывает глава из одних изображений."
    );
    assert_eq!(
        doc.notices[1].en,
        "Chapters without text: 1. First: e.xhtml. A chapter that holds only images looks like this."
    );
    // Тысяча ссылок на отсутствующую главу – одно уведомление.
    let mut spine = vec!["a"];
    spine.extend(std::iter::repeat_n("x", 1000));
    let doc = convert("epub", &book(&chapters[..1], &spine)).unwrap();
    assert_eq!(doc.markdown, "Ch1\n\n");
    assert_eq!(doc.notices.len(), 1, "{:?}", doc.notices);
    assert_eq!(
        doc.notices[0].ru,
        "В порядке чтения есть главы, которых нет в списке файлов книги: 1000. Первая: x."
    );
    // Книга без текста: ошибка называет и отсутствующие главы, и главы без текста.
    let error = convert("epub", &book(&chapters[..1], &["b", "c"])).unwrap_err();
    assert_eq!(
        error.ru,
        "В книге не найден текст. Глав, которых нет в списке файлов книги: 2. Первая: b."
    );
    assert_eq!(
        error.en,
        "No text was found in the book. Chapters missing from the book's file list: 2. First: b."
    );
    let error = convert("epub", &book(&chapters[3..], &["b", "e"])).unwrap_err();
    assert_eq!(
        error.ru,
        "В книге не найден текст. Глав, которых нет в списке файлов книги: 1. Первая: b. Глав без текста: 1. Первая: e.xhtml."
    );
    // Полная книга уведомлений не даёт.
    let doc = convert("epub", &book(&chapters[..3], &["a", "c", "d"])).unwrap();
    assert_eq!(doc.markdown, "Ch1\n\nCh3\n\nCh4\n\n");
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
    // Длинное имя и ссылка без idref: в уведомление идут первые 80 знаков имени.
    let long = "я".repeat(81);
    for (spine, count, first) in [
        (
            format!(r#"<itemref idref="{long}"/><itemref/><itemref idref="a"/>"#),
            2,
            "я".repeat(80),
        ),
        (
            r#"<itemref idref="a"/><itemref/>"#.to_owned(),
            1,
            "(без idref)".to_owned(),
        ),
    ] {
        let opf = format!(
            r#"<package><manifest><item id="a" href="a.xhtml"/></manifest><spine>{spine}</spine></package>"#
        );
        let data = package(&[
            (
                "META-INF/container.xml",
                r#"<container><rootfile full-path="book.opf"/></container>"#,
            ),
            ("book.opf", &opf),
            ("a.xhtml", &a),
        ]);
        let doc = convert("epub", &data).unwrap();
        assert_eq!(doc.markdown, "Ch1\n\n");
        assert_eq!(doc.notices.len(), 1, "{:?}", doc.notices);
        assert_eq!(
            doc.notices[0].ru,
            format!(
                "В порядке чтения есть главы, которых нет в списке файлов книги: {count}. Первая: {first}."
            )
        );
    }
    // Книга из одной главы с картинкой: ошибка называет главу.
    let error = convert("epub", &book(&chapters[3..], &["e"])).unwrap_err();
    assert_eq!(
        error.ru,
        "В книге не найден текст. Глав без текста: 1. Первая: e.xhtml."
    );
    assert_eq!(
        error.en,
        "No text was found in the book. Chapters without text: 1. First: e.xhtml."
    );
}

#[test]
fn xml_with_doctype_is_kept() {
    let plist = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Имя</key><string>Значение</string></dict></plist>";
    assert_eq!(
        md("xml", plist.as_bytes()),
        format!("```xml\n{plist}\n```\n")
    );
    let note = r#"<!DOCTYPE note SYSTEM "note.dtd"><note>x</note>"#;
    assert_eq!(md("xml", note.as_bytes()), format!("```xml\n{note}\n```\n"));
    // Внутренняя сущность не мешает показать файл как есть.
    let inner = r#"<!DOCTYPE a [<!ENTITY who "мир">]><a>Привет, &who;</a>"#;
    assert_eq!(
        md("xml", inner.as_bytes()),
        format!("```xml\n{inner}\n```\n")
    );
    // Лавина вложенных сущностей – ошибка с местом, а не долгий разбор.
    let mut bomb = String::from(r#"<!DOCTYPE a [<!ENTITY a "aaaaaaaaaa">"#);
    for (name, previous) in [
        ("b", "a"),
        ("c", "b"),
        ("d", "c"),
        ("e", "d"),
        ("f", "e"),
        ("g", "f"),
        ("h", "g"),
    ] {
        bomb.push_str(&format!(
            r#"<!ENTITY {name} "{}">"#,
            format!("&{previous};").repeat(10)
        ));
    }
    bomb.push_str("]><a>&h;</a>");
    assert_eq!(
        convert("xml", bomb.as_bytes()).unwrap_err().ru,
        "Ошибка в структуре XML. Проверьте строку 1, позицию 68."
    );
    // Сущность, которая ссылается на себя.
    let cycle = r#"<!DOCTYPE a [<!ENTITY x "&y;"><!ENTITY y "&x;">]><a>&x;</a>"#;
    let message = convert("xml", cycle.as_bytes()).unwrap_err().ru;
    assert!(
        message.starts_with("Ошибка в структуре XML. Проверьте строку 1, позицию "),
        "{message}"
    );
    // Ошибка в самом XML по-прежнему называет своё место.
    assert_eq!(
        convert("xml", "<!DOCTYPE a>\n<a></b>".as_bytes())
            .unwrap_err()
            .ru,
        "Ошибка в структуре XML. Проверьте строку 2, позицию 4."
    );
}

const ATOM: &str = "http://www.w3.org/2005/Atom";

#[test]
fn plain_xml_named_feed_is_not_a_feed() {
    let data = r#"<feed><header>H</header><entry id="1"><user>A</user></entry></feed>"#;
    assert_eq!(md("xml", data.as_bytes()), format!("```xml\n{data}\n```\n"));
    let other =
        r#"<feed xmlns="urn:other"><entry><title>T</title><summary>S</summary></entry></feed>"#;
    assert_eq!(
        md("atom", other.as_bytes()),
        format!("```xml\n{other}\n```\n")
    );
    // Ленты Atom обеих версий, с префиксом и без, читаются как раньше.
    for feed in [
        format!(r#"<feed xmlns="{ATOM}"><entry><title>T</title><summary>S</summary></entry></feed>"#),
        r#"<feed xmlns="http://purl.org/atom/ns#"><entry><title>T</title><summary>S</summary></entry></feed>"#.to_owned(),
        format!(
            r#"<a:feed xmlns:a="{ATOM}"><a:entry><a:title>T</a:title><a:summary>S</a:summary></a:entry></a:feed>"#
        ),
    ] {
        assert_eq!(md("xml", feed.as_bytes()), "## T\n\nS\n", "{feed}");
    }
    // RSS и RDF распознаются по имени корня, как раньше.
    assert_eq!(
        md(
            "xml",
            b"<RDF><item><title>T</title><description>Body</description></item></RDF>"
        ),
        "## T\n\nBody\n"
    );
    assert_eq!(
        md(
            "xml",
            b"<rss><item><title>T</title><content>Body</content></item></rss>"
        ),
        "## T\n\nBody\n"
    );
}

const CONTENT: &str = "http://purl.org/rss/1.0/modules/content/";
const FULL_HTML: &str =
    r#"<content type="html">&lt;p&gt;Full &lt;b&gt;text&lt;/b&gt;&lt;/p&gt;</content>"#;

fn atom(entries: &str) -> String {
    format!(r#"<feed xmlns="{ATOM}" xmlns:content="{CONTENT}">{entries}</feed>"#)
}

fn rss(items: &str) -> String {
    format!(
        r#"<rss version="2.0" xmlns:content="{CONTENT}" xmlns:media="http://search.yahoo.com/mrss/" xmlns:atom="{ATOM}"><channel>{items}</channel></rss>"#
    )
}

#[test]
fn feed_entries_give_full_text_or_else_summary() {
    let links = r#"<link rel="self" href="https://example.org/api/1"/><link rel="alternate" href="https://example.org/post/1"/>"#;
    // причина: требование изменилось (решение 3 плана). Прежде выводились и аннотация,
    // и полный текст; теперь полный текст, а аннотация – только когда его нет.
    // Порядок аннотации и полного текста в записи не важен.
    for fields in [
        format!("<summary>Short</summary>{FULL_HTML}"),
        format!("{FULL_HTML}<summary>Short</summary>"),
    ] {
        let feed = atom(&format!("<entry><title>T</title>{fields}{links}</entry>"));
        assert_eq!(
            md("atom", feed.as_bytes()),
            "## T\n\nFull **text**\n\nhttps://example.org/post/1\n",
            "{fields}"
        );
    }
    // Ссылка без rel – тоже адрес записи; если подходящей нет, берётся первая.
    for (links, address) in [
        (
            r#"<link rel="self" href="https://example.org/api/1"/><link href="https://example.org/post/1"/>"#,
            "https://example.org/post/1",
        ),
        (
            r#"<link rel="self" href="https://example.org/api/1"/><link rel="edit" href="https://example.org/edit/1"/>"#,
            "https://example.org/api/1",
        ),
    ] {
        let feed = atom(&format!(
            "<entry><title>T</title><summary>S</summary>{links}</entry>"
        ));
        assert_eq!(
            md("atom", feed.as_bytes()),
            format!("## T\n\nS\n\n{address}\n"),
            "{links}"
        );
    }
    // Прежнее чтение RSS.
    assert_eq!(
        md(
            "rss",
            b"<rss><item><title>T</title><content>Body</content></item></rss>"
        ),
        "## T\n\nBody\n"
    );
    assert_eq!(
        md(
            "rss",
            b"<rss><channel><item><title>T</title><link>https://example.org/1</link></item></channel></rss>"
        ),
        "## T\n\n\n\nhttps://example.org/1\n"
    );
    // В RSS ссылка берётся первой, как раньше.
    let feed = rss(
        r#"<item><title>T</title><description>D</description><atom:link rel="self" href="https://example.org/api"/><link>https://example.org/1</link></item>"#,
    );
    assert_eq!(
        md("rss", feed.as_bytes()),
        "## T\n\nD\n\nhttps://example.org/api\n"
    );
    // Анонс и полный текст, как в лентах WordPress: выводится полный текст
    // (причина изменения ожидания – решение 3 плана).
    let full = "<content:encoded><![CDATA[<p>FULL TEXT</p>]]></content:encoded>";
    let link = "<link>https://example.org/1</link>";
    for fields in [
        format!("<description>Teaser.</description>{full}"),
        format!(r#"<description>Teaser.</description><media:content url="x.jpg"/>{full}"#),
        format!("{full}<description>Teaser.</description>"),
    ] {
        let feed = rss(&format!("<item><title>T</title>{fields}{link}</item>"));
        assert_eq!(
            md("rss", feed.as_bytes()),
            "## T\n\nFULL TEXT\n\nhttps://example.org/1\n",
            "{fields}"
        );
    }
    let feed = rss(&format!("<item><title>T</title>{full}{link}</item>"));
    assert_eq!(
        md("rss", feed.as_bytes()),
        "## T\n\nFULL TEXT\n\nhttps://example.org/1\n"
    );
    // Одинаковые анонс и полный текст выводятся один раз.
    let feed = rss(
        "<item><title>T</title><description>&lt;p&gt;Same&lt;/p&gt;</description><content:encoded>Same</content:encoded></item>",
    );
    assert_eq!(md("rss", feed.as_bytes()), "## T\n\nSame\n");
    // У ленты Atom главнее своё поле content, у RSS – content:encoded.
    let feed = atom(
        "<entry><title>T</title><content>Body</content><content:encoded>Other</content:encoded></entry>",
    );
    assert_eq!(md("atom", feed.as_bytes()), "## T\n\nBody\n");
    let feed = atom(
        "<entry><title>T</title><content> </content><content:encoded>Other</content:encoded></entry>",
    );
    assert_eq!(md("atom", feed.as_bytes()), "## T\n\nOther\n");
    let feed = rss(
        "<item><title>T</title><content>Body</content><content:encoded>Other</content:encoded></item>",
    );
    assert_eq!(md("rss", feed.as_bytes()), "## T\n\nOther\n");
    let feed = rss("<item><title>T</title><content>Body</content><content:encoded/></item>");
    assert_eq!(md("rss", feed.as_bytes()), "## T\n\nBody\n");
    let feed = rss(
        r#"<item><title>T</title><description>D</description><x:encoded xmlns:x="urn:other">OTHER</x:encoded></item>"#,
    );
    assert_eq!(md("rss", feed.as_bytes()), "## T\n\nD\n");
    // Одноимённое поле чужого пространства имён – не текст записи.
    let feed = rss(
        "<item><title>T</title><description>D</description><media:content>MEDIA</media:content></item>",
    );
    assert_eq!(md("rss", feed.as_bytes()), "## T\n\nD\n");
    // Полное поле из одной разметки без текста (черта, пустой листинг) – не полный
    // текст: выводится аннотация, как в 1.0.3. Черта рядом с текстом остаётся.
    let feed = atom(
        r#"<entry><title>T</title><summary>Описание</summary><content type="html">&lt;hr&gt;</content></entry><entry><title>T2</title><summary>S2</summary><content type="html">&lt;pre&gt;&lt;/pre&gt;</content></entry><entry><title>T3</title><summary>Кратко</summary><content type="html">&lt;p&gt;Полный&lt;/p&gt;&lt;hr&gt;</content></entry>"#,
    );
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## T\n\nОписание\n\n## T2\n\nS2\n\n## T3\n\nПолный\n\n* * *\n"
    );
    let feed = rss(
        "<item><title>T</title><description>Описание</description><content:encoded>&lt;hr/&gt;</content:encoded></item>",
    );
    assert_eq!(md("rss", feed.as_bytes()), "## T\n\nОписание\n");
    // Текст решается по самому полю: знаки препинания в тексте – текст, пустой пункт
    // нумерованного списка – нет, хотя Markdown даёт ему номер. Ожидания – как у 1.0.3.
    let feed = atom(
        r#"<entry><title>T</title><content type="text">:-)</content><summary>Описание</summary></entry><entry><title>T2</title><summary>Описание</summary><content type="html">&lt;ol&gt;&lt;li&gt;&lt;/li&gt;&lt;/ol&gt;</content></entry><entry><title>T3</title><content type="html">&lt;p&gt;:-)&lt;/p&gt;</content><summary>S3</summary></entry>"#,
    );
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## T\n\n:-)\n\n## T2\n\nОписание\n\n## T3\n\n:-)\n"
    );
    let feed = rss(
        "<item><title>T</title><description>Описание</description><content:encoded>&lt;ol&gt;&lt;li&gt;&lt;/li&gt;&lt;/ol&gt;</content:encoded></item>",
    );
    assert_eq!(md("rss", feed.as_bytes()), "## T\n\nОписание\n");
    // Невидимые знаки (пробел нулевой ширины, BOM, соединитель слов, мягкий перенос) – не текст, пока
    // рядом нет видимого. Порядок «аннотация, потом полное поле» 1.0.3 читала как
    // аннотацию: S, S2, S3, S5 и «Описание» – как у 1.0.3.
    let feed = atom(
        r#"<entry><title>T</title><summary>S</summary><content type="html">&lt;ol&gt;&lt;li&gt;&amp;#8203;&lt;/li&gt;&lt;/ol&gt;</content></entry><entry><title>T2</title><summary>S2</summary><content type="text">&#8203;&#xFEFF;</content></entry><entry><title>T3</title><summary>S3</summary><content type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml"><p>&#x2060;</p></div></content></entry><entry><title>T4</title><summary>S4</summary><content type="text">a&#8203;b</content></entry><entry><title>T5</title><summary>S5</summary><content type="application/xml"><a xmlns="urn:a"><b>&#xAD;</b></a></content></entry>"#,
    );
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## T\n\nS\n\n## T2\n\nS2\n\n## T3\n\nS3\n\n## T4\n\na\u{200b}b\n\n## T5\n\nS5\n"
    );
    let feed = rss(
        "<item><title>T</title><description>Описание</description><content:encoded>&lt;p&gt;&amp;#xFEFF;&lt;/p&gt;</content:encoded></item>",
    );
    assert_eq!(md("rss", feed.as_bytes()), "## T\n\nОписание\n");
    // Знаки направления текста (изоляторы, встраивания, знак арабской буквы) – тоже не
    // текст. Невидимый знак перед видимыми буквами полный текст не отменяет.
    let feed = atom(
        r#"<entry><title>T</title><summary>S</summary><content>&#x2066;&#x2069;</content></entry><entry><title>T2</title><summary>S2</summary><content type="html">&lt;p&gt;&amp;#x202A;&amp;#x202C;&amp;#x61C;&lt;/p&gt;</content></entry><entry><title>T3</title><summary>S3</summary><content type="text">&#8203;Body</content></entry><entry><title>T4</title><summary>S4</summary><content type="html">&lt;p&gt;&amp;#8203;Body&lt;/p&gt;</content></entry><entry><title>T5</title><summary>S5</summary><content type="application/xml"><a xmlns="urn:a">&#8203;Body</a></content></entry>"#,
    );
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## T\n\nS\n\n## T2\n\nS2\n\n## T3\n\n\u{200b}Body\n\n## T4\n\n\u{200b}Body\n\n## T5\n\n\u{200b}Body\n"
    );
    // Все невидимые по умолчанию знаки Юникода (Default_Ignorable_Code_Point): селекторы
    // вариантов, соединитель графем, заполнители хангыля, монгольские селекторы, теги,
    // пустые изоляторы. Аннотация остаётся, как у 1.0.3; знак с селектором – текст.
    let feed = atom(
        r#"<entry><title>T</title><summary>S</summary><content>&#xFE0F;</content></entry><entry><title>T2</title><summary>S2</summary><content>&#x34F;&#x115F;&#x3164;&#xFFA0;&#x180B;&#x180F;&#x17B4;</content></entry><entry><title>T3</title><summary>S3</summary><content>&#xE0041;&#xE0100;&#x1BCA0;&#x1D173;&#xFFF0;</content></entry><entry><title>T4</title><summary>S4</summary><content>&#x2067;&#x2069;&#x2068;&#x2069;&#x206A;&#x206F;</content></entry><entry><title>T5</title><summary>S5</summary><content>&#x2764;&#xFE0F;</content></entry>"#,
    );
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## T\n\nS\n\n## T2\n\nS2\n\n## T3\n\nS3\n\n## T4\n\nS4\n\n## T5\n\n\u{2764}\u{fe0f}\n"
    );
    let feed = rss(
        "<item><title>T</title><description>Описание</description><content:encoded>&#xFE0F;</content:encoded></item>",
    );
    assert_eq!(md("rss", feed.as_bytes()), "## T\n\nОписание\n");
    // Арабское слово после знака арабской буквы и внутри изолятора – видимый текст.
    let feed = atom(
        r#"<entry><title>T</title><summary>S</summary><content>&#x61C;&#x633;&#x644;&#x627;&#x645;</content></entry><entry><title>T2</title><summary>S2</summary><content>&#x2067;&#x633;&#x644;&#x627;&#x645;&#x2069;</content></entry>"#,
    );
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## T\n\n\u{61c}\u{633}\u{644}\u{627}\u{645}\n\n## T2\n\n\u{2067}\u{633}\u{644}\u{627}\u{645}\u{2069}\n"
    );
    // То же для содержимого XHTML и XML: элементы без текста – не полный текст. Здесь
    // ожидания – по решению о полном тексте, а не по 1.0.3: та брала первое поле и
    // вложенных элементов не читала.
    let feed = atom(
        r#"<entry><title>T</title><content type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml"><hr/></div></content><summary>S</summary></entry><entry><title>T2</title><content type="application/xml"><a xmlns="urn:a"><b/></a></content><summary>S2</summary></entry><entry><title>T3</title><content type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml"><p>;)</p></div></content><summary>S3</summary></entry><entry><title>T4</title><content type="html">&lt;p&gt;&amp;nbsp;&lt;/p&gt;</content><summary>S4</summary></entry>"#,
    );
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## T\n\nS\n\n## T2\n\nS2\n\n## T3\n\n;)\n\n## T4\n\nS4\n"
    );
    // Без аннотации или с пустой аннотацией остаётся то, что есть.
    let feed = atom(
        r#"<entry><title>T</title><content type="html">&lt;hr&gt;</content></entry><entry><title>T2</title><summary/><content type="html">&lt;hr&gt;</content></entry>"#,
    );
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## T\n\n* * *\n\n## T2\n\n* * *\n"
    );
    // Atom: полное поле из одной разметки уступает content:encoded с текстом.
    let feed = atom(
        r#"<entry><title>T</title><content type="html">&lt;hr&gt;</content><content:encoded>Other</content:encoded></entry>"#,
    );
    assert_eq!(md("atom", feed.as_bytes()), "## T\n\nOther\n");
    // Запись Atom – только entry в пространстве имён Atom, даже рядом с настоящей.
    let feed = atom(
        r#"<entry><title>Настоящая</title><summary>S</summary></entry><x:entry xmlns:x="urn:extra"><x:title>Лишняя</x:title></x:entry><a:entry xmlns:a="http://www.w3.org/2005/Atom"><a:title>С префиксом</a:title></a:entry>"#,
    );
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## Настоящая\n\nS\n\n## С префиксом\n"
    );
}

#[test]
fn atom_content_types_are_respected() {
    let xhtml = "http://www.w3.org/1999/xhtml";
    let feed = atom(&format!(
        r#"<entry><content type="xhtml"><div xmlns="{xhtml}"><p>XHTML BODY</p></div></content></entry><entry><title>T2</title><content type="text">Use &lt;div&gt; for layout</content></entry>"#
    ));
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## Post\n\nXHTML BODY\n\n## T2\n\nUse \\<div> for layout\n"
    );
    // Без типа поле Atom – обычный текст; аннотация с типом html разбирается как HTML.
    // причина изменения входа: при полном тексте аннотация не выводится (решение 3
    // плана), поэтому аннотация и содержимое без типа проверяются в разных записях.
    let feed = atom(
        r#"<entry><title>T</title><summary>a &lt;b&gt; c &amp;amp; d</summary></entry><entry><title>T1</title><content>x &lt; y</content></entry><entry><title>T2</title><summary type="html">&lt;b&gt;x&lt;/b&gt;</summary></entry>"#,
    );
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## T\n\na \\<b> c \\&amp; d\n\n## T1\n\nx < y\n\n## T2\n\n**x**\n"
    );
    // Разметка XHTML сохраняет структуру; пустой script не стирает текст.
    let feed = atom(&format!(
        r#"<entry><title>T</title><content type="xhtml"><div xmlns="{xhtml}"><script src="r.js"/><h3>Head</h3><p>Body <em>word</em></p></div></content></entry>"#
    ));
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## T\n\n### Head\n\nBody *word*\n"
    );
    // Теги XHTML с префиксом читаются по именам без префикса, как и теги без него.
    // Префикс может совпасть с именем самого тега.
    // причина: изменилось требование. Раньше у содержимого с префиксом ожидались одни
    // абзацы без разметки; из-за этого склеивались ячейки таблиц и терялись отступы
    // листингов, хотя пространство имён то же, что у тегов без префикса.
    for prefix in ["x", "p"] {
        let feed = atom(&format!(
            r#"<entry><title>T</title><content type="xhtml"><{prefix}:div xmlns:{prefix}="{xhtml}"><{prefix}:p>A</{prefix}:p><{prefix}:p>B <{prefix}:b>bold</{prefix}:b></{prefix}:p></{prefix}:div></content></entry>"#
        ));
        assert_eq!(
            md("atom", feed.as_bytes()),
            "## T\n\nA\n\nB **bold**\n",
            "{prefix}"
        );
    }
    let feed = atom(&format!(
        r#"<entry><title>T</title><content type="xhtml"><p:p xmlns:p="{xhtml}">A</p:p><p:p xmlns:p="{xhtml}">B</p:p></content></entry>"#
    ));
    assert_eq!(md("atom", feed.as_bytes()), "## T\n\nA\n\nB\n");
    // Если в ленте объявлены сущности, текст берётся из разобранного дерева.
    // причина: изменилось требование. Раньше при объявленных сущностях ожидались одни
    // абзацы без разметки; теперь разметка строится из дерева, и выделение со списком
    // сохраняются так же, как в ленте без сущностей.
    let with_entities = |entity: &str, content: &str| {
        format!(
            r#"<!DOCTYPE feed [<!ENTITY b "{entity}"><!ENTITY mid "то">]><feed xmlns="{ATOM}"><entry><title>T</title><content type="xhtml">{content}</content></entry></feed>"#
        )
    };
    let feed = with_entities(
        "FROM ENTITY",
        &format!(
            r#"<div xmlns="{xhtml}">Intro<script>INTERNAL</script><style>p{{color:red}}</style><title>HIDDEN</title><p>&b;</p><p>ав<strong>&mid;</strong>р</p><ul><li>one</li><li>two *x* &lt;b&gt;y&lt;/b&gt;</li></ul></div>"#
        ),
    );
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## T\n\nIntro\n\nFROM ENTITY\n\nав**то**р\n\n*   one\n*   two \\*x\\* \\<b>y\\</b>\n"
    );
    let feed = with_entities(
        &format!("<div xmlns='{xhtml}'><p>FROM ENTITY</p></div>"),
        " &b;",
    );
    assert_eq!(md("atom", feed.as_bytes()), "## T\n\nFROM ENTITY\n");
    // Двоичное содержимое Atom (Base64 с типом, который не текст и не XML) – не полный
    // текст: выводится аннотация. Содержимое с типом text/* – текст.
    let feed = atom(
        r#"<entry><title>T</title><summary>Описание вложения</summary><content type="application/octet-stream">AQID</content></entry><entry><title>T2</title><summary>S</summary><content type="text/plain">Plain &lt;b&gt;</content></entry><entry><title>T3</title><content type="image/png">iVBORw0K</content></entry>"#,
    );
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## T\n\nОписание вложения\n\n## T2\n\nPlain \\<b>\n\n## T3\n"
    );
    // Тип MIME сравнивается без учёта регистра и параметров; текст содержимого XML
    // берётся из вложенных элементов.
    let feed = atom(
        r#"<entry><title>T</title><summary>S</summary><content type="Text/Plain; charset=utf-8">Полный текст</content></entry><entry><title>T2</title><summary>S2</summary><content type="application/xml"><article xmlns="urn:article"><p>Полный</p><p>текст</p></article></content></entry><entry><title>T3</title><summary>S3</summary><content type="Application/Octet-Stream">AQID</content></entry>"#,
    );
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## T\n\nПолный текст\n\n## T2\n\nПолный текст\n\n## T3\n\nS3\n"
    );
    // Параметры типа отбрасываются и у XML и HTML; соседние куски текста XML, между
    // которыми только комментарий, не разделяются; элемент item внутри содержимого –
    // не запись ленты.
    let feed = atom(
        r#"<entry><title>T</title><summary>S</summary><content type="Application/Xml; charset=utf-8"><p xmlns="urn:test">Полный текст</p></content></entry><entry><title>T2</title><summary>S2</summary><content type="Text/Html; charset=utf-8">&lt;b&gt;x&lt;/b&gt;</content></entry><entry><title>T3</title><content type="application/xml"><r xmlns="urn:test">12<!-- разделитель -->34</r></content></entry><entry><title>T4</title><content type="application/xml"><items xmlns="urn:inventory"><item>Товар</item></items></content></entry><entry><title>T5</title><content type="application/xml"><r xmlns="urn:test"><v>12</v>кг</r></content></entry><x:item xmlns:x="urn:inventory">Товар</x:item>"#,
    );
    assert_eq!(
        md("atom", feed.as_bytes()),
        "## T\n\nПолный текст\n\n## T2\n\n**x**\n\n## T3\n\n1234\n\n## T4\n\nТовар\n\n## T5\n\n12 кг\n"
    );
    // Аннотация, которую не выводят, не читается: её ошибка не мешает полному тексту.
    let deep = format!(
        "{}x{}",
        "&lt;div&gt;".repeat(1023),
        "&lt;/div&gt;".repeat(1023)
    );
    let feed = atom(&format!(
        r#"<entry><title>T</title><summary type="html">{deep}</summary><content>Полный текст</content></entry>"#
    ));
    assert_eq!(md("atom", feed.as_bytes()), "## T\n\nПолный текст\n");
    // Пустое содержимое не ломает запись.
    let feed =
        atom(r#"<entry><title>T</title><summary>S</summary><content type="xhtml"/></entry>"#);
    assert_eq!(md("atom", feed.as_bytes()), "## T\n\nS\n");
}

/// Запись потока свойств MSG: целое свойство с номером `id`.
fn msg_number(id: u16, value: u32) -> Vec<u8> {
    let mut record = vec![0x03, 0x00];
    record.extend_from_slice(&id.to_le_bytes());
    record.extend_from_slice(&[0x06, 0, 0, 0]);
    record.extend_from_slice(&value.to_le_bytes());
    record.extend_from_slice(&[0; 4]);
    record
}

fn msg_file(properties: Option<&[Vec<u8>]>, body: &[u8]) -> Vec<u8> {
    let mut store = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    if let Some(records) = properties {
        let mut stream = vec![0; 32];
        for record in records {
            stream.extend_from_slice(record);
        }
        store
            .create_stream("/__properties_version1.0")
            .unwrap()
            .write_all(&stream)
            .unwrap();
    }
    store
        .create_stream("/__substg1.0_1000001E")
        .unwrap()
        .write_all(body)
        .unwrap();
    store.into_inner().into_inner()
}

#[test]
fn msg_uses_the_message_code_page() {
    const CODE_PAGE: u16 = 0x3FFD;
    const INTERNET_CODE_PAGE: u16 = 0x3FDE;
    assert_eq!(
        msg_number(CODE_PAGE, 1252),
        [
            0x03, 0x00, 0xFD, 0x3F, 0x06, 0, 0, 0, 0xE4, 0x04, 0, 0, 0, 0, 0, 0
        ]
    );
    let doc = convert(
        "msg",
        &msg_file(Some(&[msg_number(CODE_PAGE, 1252)]), b"Caf\xE9"),
    )
    .unwrap();
    assert_eq!(doc.markdown, "Café\n");
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
    // Нужная запись может стоять не первой; кодовая страница сообщения главнее.
    for (records, body, expected) in [
        (
            vec![msg_number(0x0E07, 1), msg_number(INTERNET_CODE_PAGE, 20866)],
            KOI8_HELLO,
            "Привет\n",
        ),
        (
            vec![
                msg_number(INTERNET_CODE_PAGE, 1251),
                msg_number(CODE_PAGE, 20866),
            ],
            KOI8_HELLO,
            "Привет\n",
        ),
        (
            vec![msg_number(CODE_PAGE, 65001)],
            "Привет".as_bytes(),
            "Привет\n",
        ),
        (
            vec![msg_number(CODE_PAGE, 866)],
            b"\x8F\xE0\xA8\xA2\xA5\xE2",
            "Привет\n",
        ),
        (
            vec![msg_number(CODE_PAGE, 28595)],
            b"\xBF\xE0\xD8\xD2\xD5\xE2",
            "Привет\n",
        ),
        (vec![msg_number(CODE_PAGE, 28591)], b"Caf\xE9", "Café\n"),
    ] {
        let doc = convert("msg", &msg_file(Some(&records), body)).unwrap();
        assert_eq!(doc.markdown, expected);
        assert!(doc.notices.is_empty(), "{:?}", doc.notices);
    }
    // Кодовая страница не названа или неизвестна: Windows-1251 и уведомление.
    for properties in [
        None,
        Some(vec![msg_number(CODE_PAGE, 99999)]),
        Some(vec![msg_number(0x0E07, 1252)]),
        Some(vec![]),
    ] {
        let doc = convert("msg", &msg_file(properties.as_deref(), b"Caf\xE9")).unwrap();
        assert_eq!(doc.markdown, "Cafй\n");
        assert_eq!(doc.notices.len(), 1, "{:?}", doc.notices);
        assert_eq!(
            doc.notices[0].ru,
            "Текст письма прочитан как Windows-1251. Проверьте кириллицу."
        );
        assert_eq!(
            doc.notices[0].en,
            "The message text was read as Windows-1251. Check the Cyrillic characters."
        );
    }
    // Латиница читается одинаково в любой из этих кодировок: проверять нечего.
    let doc = convert("msg", &msg_file(None, b"Plain body")).unwrap();
    assert_eq!(doc.markdown, "Plain body\n");
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
}

/// «Привет» в Windows-1251.
const HELLO_1251: &[u8] = b"\xCF\xF0\xE8\xE2\xE5\xF2";
const FALLBACK_1251: &str = "Текст прочитан как Windows-1251. Проверьте кириллицу.";

fn declared_as(encoding: &str) -> String {
    format!("Текст прочитан в кодировке {encoding}, указанной в файле.")
}

/// Какое объявление нашёл поиск – видно по единственному уведомлению. Текст страницы –
/// «Привет» в Windows-1251, а приманки объявляют KOI8-R: она не латинская, поэтому
/// проверка неверно объявленной латиницы на выбор не влияет.
fn found_declaration(ext: &str, head: &str) -> String {
    let doc = convert(
        ext,
        &joined(&[head.as_bytes(), b"<p>", HELLO_1251, b"</p>"]),
    )
    .unwrap_or_else(|error| panic!("{head}: {}", error.ru));
    assert_eq!(doc.notices.len(), 1, "{head}: {:?}", doc.notices);
    let notice = doc.notices[0].ru.clone();
    // Текст страницы прочитан в найденной кодировке: «Привет» в Windows-1251 читается
    // так в Windows-1251 и как «оПХБЕР» в KOI8-R.
    let body = if notice == declared_as("KOI8-R") {
        "оПХБЕР"
    } else {
        "Привет"
    };
    assert!(doc.markdown.contains(body), "{head}: {}", doc.markdown);
    notice
}

// Объявление в HTML ищется алгоритмом «prescan a byte stream to determine its encoding»
// стандарта HTML (WHATWG, раздел 13.2.3.2) в первых 1024 байтах.
#[test]
fn encoding_prescan_follows_the_html_standard() {
    let koi8 = declared_as("KOI8-R");
    let cp1251 = declared_as("windows-1251");
    let none = FALLBACK_1251.to_owned();
    let filler = "x".repeat(1100);
    let cases: Vec<(&str, String, &String)> = vec![
        // Шаги алгоритма.
        (
            "комментарий перед meta",
            "<!-- <meta charset=koi8-r> --><meta charset=windows-1251>".into(),
            &cp1251,
        ),
        (
            "комментарий <!--> кончается сразу: дефисы общие с началом",
            "<!--><meta charset=koi8-r>".into(),
            &koi8,
        ),
        (
            "http-equiv и content",
            r#"<meta http-equiv="Content-Type" content="text/html; charset=koi8-r">"#.into(),
            &koi8,
        ),
        (
            "content раньше http-equiv",
            r#"<meta content="text/html; charset=koi8-r" http-equiv=content-type>"#.into(),
            &koi8,
        ),
        (
            "content без http-equiv не действует",
            r#"<meta content="text/html; charset=koi8-r"><meta charset=windows-1251>"#.into(),
            &cp1251,
        ),
        (
            "http-equiv другого вида не действует",
            r#"<meta http-equiv="refresh" content="5; charset=koi8-r"><meta charset=windows-1251>"#
                .into(),
            &cp1251,
        ),
        (
            "charset главнее content",
            r#"<meta http-equiv="Content-Type" content="text/html; charset=koi8-r" charset="windows-1251">"#
                .into(),
            &cp1251,
        ),
        (
            "повтор атрибута не учитывается",
            r#"<meta charset="koi8-r" charset="windows-1251">"#.into(),
            &koi8,
        ),
        (
            "неизвестная метка: поиск идёт дальше",
            r#"<meta charset="no-such-thing"><meta charset=koi8-r>"#.into(),
            &koi8,
        ),
        (
            "кавычки внутри content",
            r#"<meta http-equiv=Content-Type content="text/html; charset='koi8-r'">"#.into(),
            &koi8,
        ),
        (
            "косая черта вместо пробела после имени",
            "<meta/charset=koi8-r>".into(),
            &koi8,
        ),
        (
            "тег с другим именем",
            "<metas charset=koi8-r><meta charset=windows-1251>".into(),
            &cp1251,
        ),
        (
            "другой атрибут с тем же окончанием",
            "<meta data-charset=koi8-r><meta charset=windows-1251>".into(),
            &cp1251,
        ),
        (
            "слово charset в описании страницы",
            r#"<meta name="description" content="how to set charset=koi8-r"><meta charset=windows-1251>"#
                .into(),
            &cp1251,
        ),
        (
            "знак > в значении атрибута",
            r#"<meta name="x" content="a > b"><meta charset=windows-1251>"#.into(),
            &cp1251,
        ),
        (
            "объявление в значении атрибута другого тега",
            r#"<p title="x><meta charset=koi8-r>"><meta charset=windows-1251>"#.into(),
            &cp1251,
        ),
        (
            "служебный meta перед объявлением",
            r#"<meta name="viewport" content="width=device-width"><meta charset=koi8-r>"#.into(),
            &koi8,
        ),
        (
            "DOCTYPE и инструкция обработки пропускаются",
            "<!DOCTYPE html><?php x ?><meta charset=koi8-r>".into(),
            &koi8,
        ),
        (
            "R4-03: пустой title внутри svg в template",
            "<html><head><template><svg><title/></svg></template><meta charset=koi8-r></head><body>"
                .into(),
            &koi8,
        ),
        (
            "пустой script внутри svg",
            "<svg><script/></svg><meta charset=koi8-r>".into(),
            &koi8,
        ),
        (
            "глубокая вложенность перед объявлением",
            format!("{}<meta charset=koi8-r>", "<b>".repeat(200)),
            &koi8,
        ),
        // Граница в 1024 байта.
        (
            "объявление после первых 1024 байт",
            format!("<p>{filler}</p><meta charset=koi8-r>"),
            &none,
        ),
        (
            "тег meta кончается последним из 1024 байт",
            format!("{}<meta charset=koi8-r>", " ".repeat(1003)),
            &koi8,
        ),
        (
            "тег meta кончается 1025-м байтом",
            format!("{}<meta charset=koi8-r>", " ".repeat(1004)),
            &none,
        ),
        (
            "тег meta не кончается в первых 1024 байтах",
            format!("<p>{}</p><meta charset=koi8-r>", "x".repeat(1000)),
            &none,
        ),
        (
            "комментарий не кончается в первых 1024 байтах",
            format!("<!-- <meta charset=windows-1251> {filler} --><meta charset=koi8-r>"),
            &none,
        ),
        (
            "значение атрибута не кончается в первых 1024 байтах",
            format!(r#"<div data-example="<meta charset=koi8-r>{filler}"></div><meta charset=koi8-r>"#),
            &none,
        ),
        // причина: требование изменилось. Прежний поиск разбирал страницу как HTML и
        // пропускал текст сценариев, стилей, заголовка и полей ввода. Стандартный
        // алгоритм этих элементов не знает: разметка в их тексте читается как теги.
        (
            "объявление в строке сценария",
            r#"<script>document.write("<meta charset=koi8-r>");</script><meta charset=windows-1251>"#
                .into(),
            &koi8,
        ),
        (
            "объявление в тексте стиля",
            "<STYLE>/* <meta charset=koi8-r> */</STYLE><meta charset=windows-1251>".into(),
            &koi8,
        ),
        (
            "объявление в тексте поля ввода",
            "<textarea><meta charset=koi8-r></textarea><meta charset=windows-1251>".into(),
            &koi8,
        ),
        (
            "объявление внутри template",
            "<template><meta charset=koi8-r></template><meta charset=windows-1251>".into(),
            &koi8,
        ),
        (
            "объявление в тексте noscript",
            "<noscript><meta charset=koi8-r></noscript><meta charset=windows-1251>".into(),
            &koi8,
        ),
        (
            "объявление в тексте xmp",
            "<xmp><meta charset=koi8-r></xmp><meta charset=windows-1251>".into(),
            &koi8,
        ),
        (
            "слово, которое начинается как закрывающий тег сценария",
            r#"<script>const s = "</scripture><meta charset=koi8-r>";</script><meta charset=windows-1251>"#
                .into(),
            &koi8,
        ),
        (
            "незакрытая кавычка в заголовке страницы",
            r#"<title>Use <a href="x</title><meta charset=windows-1251>"#.into(),
            &none,
        ),
        (
            "незакрытая кавычка в строке сценария",
            r#"<script>const s = "<div class='";</script><meta charset=windows-1251>"#.into(),
            &none,
        ),
        (
            "косая черта после значения без кавычек входит в метку",
            "<meta charset=koi8-r/><meta charset=windows-1251>".into(),
            &cp1251,
        ),
        (
            "пробелы вокруг знака равенства",
            "<meta charset =\t\"koi8-r\">".into(),
            &koi8,
        ),
        (
            "пробелы по краям метки в кавычках отбрасываются",
            "<meta charset=\" koi8-r\n\">".into(),
            &koi8,
        ),
        (
            "атрибуты закрывающего тега не читаются",
            "</meta charset=koi8-r><meta charset=windows-1251>".into(),
            &cp1251,
        ),
    ];
    for (name, head, expected) in &cases {
        assert_eq!(found_declaration("html", head), **expected, "{name}");
    }
    // Объявление UTF-16 означает UTF-8, x-user-defined – windows-1252.
    let doc = convert("html", b"<meta charset=x-user-defined><p>Caf\xE9</p>").unwrap();
    assert_eq!(doc.markdown, "Café\n");
    assert_eq!(doc.notices[0].ru, declared_as("windows-1252"));
}

#[test]
fn html_page_falls_back_to_its_xml_declaration() {
    // Стандарт HTML: без подходящего meta кодировку даёт объявление XML в самом начале.
    let koi8 = declared_as("KOI8-R");
    let cases: Vec<(&str, &str, &str)> = vec![
        (
            "только объявление XML",
            r#"<?xml version="1.0" encoding="koi8-r"?>"#,
            &koi8,
        ),
        (
            "одинарные кавычки и пробелы вокруг знака равенства",
            "<?xml version='1.0' encoding = 'KOI8-R'?>",
            &koi8,
        ),
        (
            "meta главнее объявления XML",
            r#"<?xml version="1.0" encoding="koi8-r"?><meta charset=windows-1251>"#,
            "Текст прочитан в кодировке windows-1251, указанной в файле.",
        ),
        (
            "объявление не в начале файла",
            r#" <?xml version="1.0" encoding="koi8-r"?>"#,
            FALLBACK_1251,
        ),
        (
            "слово ENCODING заглавными",
            r#"<?xml version="1.0" ENCODING="koi8-r"?>"#,
            FALLBACK_1251,
        ),
        (
            "слово encoding после конца объявления",
            r#"<?xml version="1.0"?><p title='encoding="koi8-r"'>"#,
            FALLBACK_1251,
        ),
        // «Get an XML encoding»: вокруг знака равенства пропускается любой байт до 0x20,
        // а метка с таким байтом внутри кавычек не принимается, даже по краям.
        (
            "управляющие байты вокруг знака равенства",
            "<?xml version=\"1.0\" encoding\x0B=\x01\"koi8-r\"?>",
            &koi8,
        ),
        (
            "пробел перед меткой в кавычках",
            r#"<?xml version="1.0" encoding=" koi8-r"?>"#,
            FALLBACK_1251,
        ),
        (
            "перевод строки после метки в кавычках",
            "<?xml version=\"1.0\" encoding='koi8-r\n'?>",
            FALLBACK_1251,
        ),
    ];
    for (name, head, expected) in cases {
        assert_eq!(found_declaration("html", head), expected, "{name}");
    }
    // Объявление XML в UTF-16 без BOM узнаётся по первым байтам «<?x».
    let page = "<?xml version=\"1.0\"?><p>Привет</p>";
    let le: Vec<u8> = page.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let be: Vec<u8> = page.encode_utf16().flat_map(u16::to_be_bytes).collect();
    for (bytes, name) in [(le, "UTF-16LE"), (be, "UTF-16BE")] {
        let doc = convert("html", &bytes).unwrap();
        assert_eq!(doc.markdown, "Привет\n", "{name}");
        assert_eq!(doc.notices.len(), 1, "{name}: {:?}", doc.notices);
        assert_eq!(doc.notices[0].ru, declared_as(name));
    }
}

#[test]
fn xhtml_and_xml_take_the_encoding_only_from_the_xml_declaration() {
    // R4-04: в XHTML без объявления XML элемент meta не читается – ни настоящий, ни в
    // комментарии внутри заголовка.
    let page = joined(&[
        br#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title><!-- </title><meta charset="windows-1252"/> --></title><meta charset="windows-1251"/></head><body><p>"#,
        HELLO_1251,
        b"</p></body></html>",
    ]);
    let doc = convert("xhtml", &page).unwrap();
    assert_eq!(doc.markdown, "Привет\n");
    assert_eq!(doc.notices.len(), 1, "{:?}", doc.notices);
    assert_eq!(doc.notices[0].ru, FALLBACK_1251);
    // причина: требование изменилось: прежде XHTML без объявления XML брал кодировку из meta.
    let page = joined(&[
        b"<html><head><meta charset=koi8-r /><title>T</title></head><body><p>",
        KOI8_HELLO,
        b"</p></body></html>",
    ]);
    let doc = convert("xhtml", &page).unwrap();
    assert!(!doc.markdown.contains("Привет"), "{}", doc.markdown);
    assert_eq!(doc.notices[0].ru, FALLBACK_1251);
    // Объявление XML по спецификации XML: в самом начале файла, после версии, значение
    // в кавычках, имя кодировки из латинских букв, цифр, точки, подчёркивания и дефиса.
    let koi8 = declared_as("KOI8-R");
    for (name, head, expected) in [
        (
            "двойные кавычки",
            r#"<?xml version="1.0" encoding="koi8-r"?>"#,
            koi8.as_str(),
        ),
        (
            "одинарные кавычки, пробелы и standalone",
            "<?xml version='1.0'  encoding = 'KOI8-R' standalone='yes' ?>",
            koi8.as_str(),
        ),
        ("без версии", r#"<?xml encoding="koi8-r"?>"#, FALLBACK_1251),
        (
            "не в начале файла",
            r#" <?xml version="1.0" encoding="koi8-r"?>"#,
            FALLBACK_1251,
        ),
        (
            "значение без кавычек",
            r#"<?xml version="1.0" encoding=koi8-r?>"#,
            FALLBACK_1251,
        ),
        (
            "в комментарии после объявления",
            r#"<?xml version="1.0"?><!-- encoding="koi8-r" -->"#,
            FALLBACK_1251,
        ),
        (
            "атрибут корневого элемента",
            r#"<doc encoding="koi8-r">"#,
            FALLBACK_1251,
        ),
        (
            "недопустимое имя кодировки",
            r#"<?xml version="1.0" encoding="koi 8"?>"#,
            FALLBACK_1251,
        ),
        (
            "неверная версия",
            r#"<?xml version="bad" encoding="koi8-r"?>"#,
            FALLBACK_1251,
        ),
        (
            "версия не из цифр",
            r#"<?xml version="1.x" encoding="koi8-r"?>"#,
            FALLBACK_1251,
        ),
        (
            "объявление без «?>»",
            r#"<?xml version="1.0" encoding="koi8-r">"#,
            FALLBACK_1251,
        ),
        (
            "неверное значение standalone",
            r#"<?xml version="1.0" encoding="koi8-r" standalone="maybe"?>"#,
            FALLBACK_1251,
        ),
        (
            "лишний атрибут",
            r#"<?xml version="1.0" encoding="koi8-r" x="1"?>"#,
            FALLBACK_1251,
        ),
    ] {
        // Документ XML с таким началом неверен и получает отказ разбора; XHTML читается.
        let valid_xml = !matches!(
            name,
            "без версии"
                | "не в начале файла"
                | "значение без кавычек"
                | "недопустимое имя кодировки"
                | "атрибут корневого элемента"
                | "неверная версия"
                | "версия не из цифр"
                | "объявление без «?>»"
                | "неверное значение standalone"
                | "лишний атрибут"
        );
        for ext in ["xml", "xhtml"]
            .into_iter()
            .filter(|ext| valid_xml || *ext == "xhtml")
        {
            let page = joined(&[head.as_bytes(), b"<r>", HELLO_1251, b"</r>"]);
            let doc =
                convert(ext, &page).unwrap_or_else(|error| panic!("{name} {ext}: {}", error.ru));
            assert_eq!(doc.notices.len(), 1, "{name} {ext}: {:?}", doc.notices);
            assert_eq!(doc.notices[0].ru, expected, "{name} {ext}");
        }
    }
}

#[test]
fn html_table_written_by_the_library_keeps_the_cell_limit() {
    // Строка заголовка из одной ячейки и строки данных по 500 ячеек: библиотека дополняет
    // заголовок до 500 столбцов. С 499 строками данных выводится ровно 250 000 ячеек.
    let page = |rows: usize| {
        let row = format!("<tr>{}</tr>", "<td>x</td>".repeat(500));
        format!("<table><tr><th>A</th></tr>{}</table>", row.repeat(rows))
    };
    let markdown = md("html", page(499).as_bytes());
    let lines: Vec<&str> = markdown.lines().filter(|l| l.starts_with('|')).collect();
    // Заголовок, разделитель и 499 строк данных по 500 ячеек.
    assert_eq!(lines.len(), 501);
    assert!(lines.iter().all(|line| line.matches('|').count() == 501));
    let error = convert("html", page(500).as_bytes()).unwrap_err();
    assert_eq!(
        error.ru,
        "Таблица слишком велика. Разделите её на несколько частей."
    );
    assert_eq!(error.topic, Some(Topic::Limits));
    // Заголовок шире строк данных: библиотека дополняет каждую строку до 500 ячеек.
    let wide_header = |rows: usize| {
        format!(
            "<table><tr>{}</tr>{}</table>",
            "<th>h</th>".repeat(500),
            "<tr><td>x</td></tr>".repeat(rows)
        )
    };
    let markdown = md("html", wide_header(499).as_bytes());
    assert_eq!(markdown.lines().filter(|l| l.starts_with('|')).count(), 501);
    let error = convert("html", wide_header(500).as_bytes()).unwrap_err();
    assert_eq!(
        error.ru,
        "Таблица слишком велика. Разделите её на несколько частей."
    );
    // Таблица без заголовков в библиотеке таблицей не становится: предел к ней не относится.
    let plain = format!(
        "<table>{}</table>",
        format!("<tr>{}</tr>", "<td>x</td>".repeat(500)).repeat(501)
    );
    assert!(convert("html", plain.as_bytes()).is_ok());
}

#[test]
fn html_table_with_spans_keeps_values_under_their_headers() {
    // Таблица с заголовками только в первой строке и объединёнными ячейками: значение
    // стоит в своём столбце, а не сдвигается влево.
    let page = r#"<table><tr><th>A</th><th>B</th></tr><tr><td rowspan="2">X</td><td>Y</td></tr><tr><td>Z</td></tr></table>"#;
    assert_eq!(
        md("html", page.as_bytes()),
        "| A | B |\n| - | - |\n| X | Y |\n|   | Z |\n"
    );
    let page = r#"<table><tr><th colspan="2">Name</th><th>Age</th></tr><tr><td>Ann</td><td>Lee</td><td>30</td></tr></table>"#;
    assert_eq!(
        md("html", page.as_bytes()),
        "| Name |     | Age |\n| ---- | --- | --- |\n| Ann  | Lee | 30  |\n"
    );
    // Вторая строка заголовка из <td> не теряется.
    let page = "<table><thead><tr><th>A</th><th>B</th></tr><tr><td>кг</td><td>м</td></tr></thead><tbody><tr><td>5</td><td>7</td></tr></tbody></table>";
    assert_eq!(
        md("html", page.as_bytes()),
        "| A  | B |\n| -- | - |\n| кг | м |\n| 5  | 7 |\n"
    );
    // Сетка с объединением ровно в предел: пустая строка <thead> в счёт не идёт.
    let mut body = String::from("<tr><td colspan=\"2\">x</td>");
    body.push_str(&"<td>x</td>".repeat(498));
    body.push_str("</tr>");
    body.push_str(&format!("<tr>{}</tr>", "<td>x</td>".repeat(500)).repeat(499));
    let page = format!("<table><thead><tr></tr></thead><tbody>{body}</tbody></table>");
    let markdown = md("html", page.as_bytes());
    assert_eq!(markdown.lines().filter(|l| l.starts_with('|')).count(), 501);
    // Таблицы, вложенные друг в друга через подписи, разбираются по одному разу.
    let mut nested = String::from("x");
    for _ in 0..18 {
        nested = format!(
            "<table><caption>{nested}</caption><tr><th>h</th></tr><tr><td>v</td></tr></table>"
        );
    }
    let started = std::time::Instant::now();
    let markdown = md("html", nested.as_bytes());
    assert!(
        started.elapsed().as_secs_f64() < 5.0,
        "{:?}",
        started.elapsed()
    );
    assert!(markdown.starts_with("x\n\n| h |"), "{markdown}");
    // Строка заголовка с ячейками после пустой строки <thead> тоже не теряется.
    let page = "<table><thead><tr></tr><tr><th>Цена</th></tr></thead><tbody><tr><td>100</td></tr></tbody></table>";
    assert_eq!(
        md("html", page.as_bytes()),
        "| Цена |\n| ---- |\n| 100  |\n"
    );
    // Широкая таблица без объединений, которую нельзя выровнять, собирается сеткой: пустая
    // строка <thead> не идёт в счёт и здесь.
    let mut body = format!(
        "<tr><td>{}</td>{}</tr>",
        "y".repeat(200),
        "<td>x</td>".repeat(499)
    );
    body.push_str(&format!("<tr>{}</tr>", "<td>x</td>".repeat(500)).repeat(499));
    let page = format!("<table><thead><tr></tr></thead><tbody>{body}</tbody></table>");
    let markdown = md("html", page.as_bytes());
    assert_eq!(markdown.lines().filter(|l| l.starts_with('|')).count(), 501);
    // Два раздела <thead>: библиотека оставила бы только последний.
    let page = "<table><thead><tr><th>Товар</th></tr></thead><thead><tr><td>Название</td></tr></thead><tbody><tr><td>Хлеб</td></tr></tbody></table>";
    assert_eq!(
        md("html", page.as_bytes()),
        "| Товар    |\n| -------- |\n| Название |\n| Хлеб     |\n"
    );
    // Таблица, из которой библиотека не извлекла бы ни одной ячейки (строки только из
    // <th> после пустого <thead>), тоже разбирается по одному разу.
    let mut nested = String::from("x");
    for _ in 0..22 {
        nested = format!(
            "<table><caption>{nested}</caption><thead><tr></tr></thead><tbody><tr><th>H</th></tr></tbody></table>"
        );
    }
    let started = std::time::Instant::now();
    let markdown = md("html", nested.as_bytes());
    assert!(
        started.elapsed().as_secs_f64() < 5.0,
        "{:?}",
        started.elapsed()
    );
    assert!(markdown.starts_with("x\n\nH"), "{markdown}");
    // Пустые таблицы, вложенные через подписи, тоже разбираются по одному разу.
    let mut nested = String::from("x");
    for _ in 0..22 {
        nested = format!(
            "<table><caption>{nested}</caption><thead><tr></tr></thead></table><table><thead><tr></tr></thead></table>"
        );
    }
    let started = std::time::Instant::now();
    let markdown = md("html", nested.as_bytes());
    assert!(
        started.elapsed().as_secs_f64() < 5.0,
        "{:?}",
        started.elapsed()
    );
    assert_eq!(markdown, "x\n");
    // Без объединений таблицу по-прежнему пишет библиотека.
    let page = "<table><tr><th>A</th><th>B</th></tr><tr><td>1</td><td>2</td></tr></table>";
    assert_eq!(
        md("html", page.as_bytes()),
        "| A | B |\n| - | - |\n| 1 | 2 |\n"
    );
}

#[test]
fn html_table_with_a_long_cell_is_not_padded_by_the_library() {
    // Одна ячейка в 7000 знаков: выравнивание пробелами дало бы её ширину каждой из
    // 1000 строк, больше 7 млн знаков. Такая таблица выводится без выравнивания.
    let long = "x".repeat(7000);
    let page = format!(
        "<table><tr><th>{long}</th><th>B</th></tr>{}</table>",
        "<tr><td>1</td><td>2</td></tr>".repeat(1000)
    );
    let markdown = md("html", page.as_bytes());
    assert!(markdown.len() < 20_000, "{}", markdown.len());
    let lines: Vec<&str> = markdown.lines().collect();
    assert_eq!(lines[0], format!("| {long} | B |"));
    assert_eq!(lines[1], "| --- | --- |");
    assert_eq!(lines[2], "| 1 | 2 |");
    assert_eq!(lines.len(), 1002);
}

#[test]
fn preview_does_not_add_cells_the_markdown_lacks() {
    // R4-02: заголовок в 1001 столбец и 250 строк по две ячейки. Разбор Markdown дополнил бы
    // строки до ширины заголовка: 251 251 ячейка в окне вместо 1501 записанной.
    let markdown = format!(
        "| {} |\n|{}\n{}",
        vec!["h"; 1001].join(" | "),
        " --- |".repeat(1001),
        "| k | v |\n".repeat(250)
    );
    let started = std::time::Instant::now();
    let html = preview::render(&markdown);
    let spent = started.elapsed();
    assert_eq!(html.matches("<th>").count(), 1001);
    assert_eq!(html.matches("<td>").count(), 500);
    assert_eq!(html.matches("</td>").count(), 500);
    assert!(spent.as_secs_f64() < 1.0, "{spent:?}");
    // Записанные пустые ячейки остаются, в том числе без пробела и в последней строке.
    let html = preview::render("| a | b | c |\n| --- | --- | --- |\n| 1 |  | 3 |\n|| 2 |");
    assert_eq!(html.matches("<td>").count(), 5, "{html}");
    assert!(html.contains("<td></td><td>3</td>"), "{html}");
}

#[test]
fn xml_comments_in_xhtml_never_become_text() {
    // XHTML разбирается как HTML, а там в заголовке страницы комментарий – просто текст:
    // его конец попадал в документ.
    let page = br#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title><!-- a </title> b --></title></head><body><p>x<!-- y -->z <![CDATA[<c>]]></p></body></html>"#;
    assert_eq!(md("xhtml", page), "xz \\<c>\n");
}

#[test]
fn russian_punctuation_under_a_latin_declaration() {
    // Кавычки «», тире, № и неразрывный пробел – не кириллица в Windows-1251 и идут в
    // долю 90% против неё, поэтому короткий русский текст с обычной типографикой под
    // объявлением windows-1252 остаётся в объявленной кодировке (известное ограничение;
    // 1.0.3 читала его верно, 8e4bb8d – так же, как здесь). Причина замены прежней
    // проверки, где этот текст читался как Windows-1251: решение владельца 21.12 –
    // угадывание кодировки неверно объявленных страниц в 1.0.4 не дорабатывается, а доля
    // без этих знаков переключала и правильно объявленный короткий западный текст
    // («Żółć — co to?», см. western_text_in_every_latin_declaration_keeps_the_declared_encoding).
    for text in [
        "«Привет»",
        "Он сказал: «Да» — и ушёл.",
        "ООО «Ромашка», ЗАО «Лютик»",
        "№ 1 Иванов",
        "Отчёт № 5 — «Итоги года»",
        "Молоко\u{a0}да",
    ] {
        let body = WINDOWS_1251.encode(text).0;
        let page = joined(&[b"<meta charset=windows-1252><p>", &body, b"</p>"]);
        let doc = convert("html", &page).unwrap();
        let declared = encoding_rs::WINDOWS_1252
            .decode_without_bom_handling(&body)
            .0;
        assert_eq!(doc.markdown, format!("{declared}\n"), "{text}");
        assert_eq!(doc.notices[0].ru, declared_as("windows-1252"), "{text}");
    }
    // Текст подлиннее, где знаков меньше десятой доли байтов выше 0x7F, читается как
    // Windows-1251.
    let text = "Он сказал: «Да» — и ушёл домой, потому что работа закончилась";
    let page = joined(&[
        b"<meta charset=windows-1252><p>",
        &WINDOWS_1251.encode(text).0,
        b"</p>",
    ]);
    let doc = convert("html", &page).unwrap();
    assert_eq!(doc.markdown, format!("{text}\n"));
    assert_eq!(
        doc.notices[0].ru,
        "Объявлена кодировка windows-1252, но текст похож на Windows-1251; прочитан как Windows-1251."
    );
    // Граница 90% с байтом FF («я»): «Курс — Связь» – 9 русских букв из 10 байтов выше
    // 0x7F, читается как Windows-1251.
    let doc = convert(
        "html",
        b"<meta charset=windows-1252><p>\xCA\xF3\xF0\xF1 \x97 \xD1\xE2\xFF\xE7\xFC</p>",
    )
    .unwrap();
    assert_eq!(doc.markdown, "Курс — Связь\n");
    assert_eq!(
        doc.notices[0].ru,
        "Объявлена кодировка windows-1252, но текст похож на Windows-1251; прочитан как Windows-1251."
    );
    // Байт, который буква в объявленной кодировке, идёт в долю против Windows-1251, даже
    // если в Windows-1251 это знак: польское «ą» (B9 в windows-1250, B1 в iso-8859-2) –
    // «№» и «±».
    // Так «Książę» не становится «Ksi№їк», как у 1.0.3.
    for (label, name, body) in [
        (
            "windows-1250",
            "windows-1250",
            &b"Ksi\xB9\xBF\xEA Harry i ksi\xB9\xBF\xEA William"[..],
        ),
        (
            "iso-8859-2",
            "ISO-8859-2",
            b"Ksi\xB1\xBF\xEA Harry i ksi\xB1\xBF\xEA William",
        ),
    ] {
        let page = joined(&[format!("<meta charset={label}><p>").as_bytes(), body]);
        let doc = convert("html", &page).unwrap();
        assert_eq!(doc.markdown, "Książę Harry i książę William\n", "{label}");
        assert_eq!(doc.notices[0].ru, declared_as(name), "{label}");
    }
    // Поэтому в iso-8859-2 и macintosh, где «», № или тире – буквы («Ť», «š», «π», «ó»),
    // русский текст с ними остаётся в объявленной кодировке (известное ограничение).
    // Причина замены прежней проверки, где этот текст читался как Windows-1251: так
    // читалось и «Książę» выше.
    for (label, name) in [("iso-8859-2", "ISO-8859-2"), ("macintosh", "macintosh")] {
        let page = joined(&[
            format!("<meta charset={label}><p>").as_bytes(),
            &WINDOWS_1251.encode("Отчёт № 5 — «Итоги года»").0,
            b"</p>",
        ]);
        let doc = convert("html", &page).unwrap();
        assert_eq!(doc.notices[0].ru, declared_as(name), "{label}");
    }
    // Знаки, которые не буквы в объявленной кодировке и не русские буквы в Windows-1251,
    // за Windows-1251 не говорят: «€» в windows-1252 – сербская «Ђ». Без тире так было и
    // у 1.0.3 и 8e4bb8d («Prix : €€ €€€» – известное ограничение), с тире текст остаётся.
    let doc = convert(
        "html",
        b"<meta charset=windows-1252><p>Prix : \x80\x80 \x96 \x80\x80\x80</p>",
    )
    .unwrap();
    assert_eq!(doc.markdown, "Prix : €€ – €€€\n");
    assert_eq!(doc.notices[0].ru, declared_as("windows-1252"));
    // Польское предложение с одним словом «żółć» и тире остаётся польским, как у 8e4bb8d.
    let page = joined(&[
        b"<meta charset=windows-1250><p>",
        &encoding_rs::WINDOWS_1250
            .encode("Żółć – co to jest i jak powstaje w organizmie człowieka?")
            .0,
        b"</p>",
    ]);
    let doc = convert("html", &page).unwrap();
    assert_eq!(
        doc.markdown,
        "Żółć – co to jest i jak powstaje w organizmie człowieka?\n"
    );
    assert_eq!(doc.notices[0].ru, declared_as("windows-1250"));
    // Граница доли 90% по всем байтам выше 0x7F: «Привет» с латиницей (6 и 6) в кавычках
    // – 6 из 8, ниже границы, остаётся в объявленной кодировке. Причина замены прежней
    // проверки, где эта строка читалась как Windows-1251: та же, что у первой проверки.
    let body = WINDOWS_1251.encode("«Привет» Python").0;
    let page = joined(&[b"<meta charset=windows-1252><p>", &body, b"</p>"]);
    assert_eq!(
        convert("html", &page).unwrap().markdown,
        "\u{ab}\u{cf}\u{f0}\u{e8}\u{e2}\u{e5}\u{f2}\u{bb} Python\n"
    );
    // Первой доли хватает и без похожих слов: «ЦБ РФ» – одни русские буквы.
    let page = joined(&[
        b"<meta charset=windows-1252><p>",
        &WINDOWS_1251.encode("ЦБ РФ").0,
        b"</p>",
    ]);
    assert_eq!(convert("html", &page).unwrap().markdown, "ЦБ РФ\n");
    // Почти UTF-8 с двумя повреждёнными местами (20 верных букв на 2) – не Windows-1251.
    let mut page = b"<meta charset=windows-1252><p>".to_vec();
    for _ in 0..2 {
        page.extend_from_slice(&b"\xD0\xB8".repeat(10));
        page.extend_from_slice(b"\xFF ");
    }
    page.extend_from_slice(b"</p>");
    let doc = convert("html", &page).unwrap();
    assert_eq!(
        doc.markdown,
        "Ð¸Ð¸Ð¸Ð¸Ð¸Ð¸Ð¸Ð¸Ð¸Ð¸ÿ Ð¸Ð¸Ð¸Ð¸Ð¸Ð¸Ð¸Ð¸Ð¸Ð¸ÿ\n"
    );
    assert_eq!(doc.notices[0].ru, declared_as("windows-1252"));
}

#[test]
fn latin_declaration_over_windows_1251_text_is_read_as_windows_1251() {
    // Ухудшение 2: «Привет, мир» в Windows-1251 при объявленной латинице.
    let text: &[u8] = b"\xCF\xF0\xE8\xE2\xE5\xF2, \xEC\xE8\xF0";
    for (name, ext, label, head) in [
        (
            "meta charset",
            "html",
            "windows-1252",
            &b"<meta charset=windows-1252><p>"[..],
        ),
        (
            "http-equiv с iso-8859-1",
            "html",
            "windows-1252",
            br#"<meta http-equiv="Content-Type" content="text/html; charset=iso-8859-1"><p>"#,
        ),
        (
            "центральноевропейская кодировка",
            "html",
            "windows-1250",
            b"<meta charset=windows-1250><p>",
        ),
        (
            "объявление XML",
            "xml",
            "windows-1252",
            br#"<?xml version="1.0" encoding="windows-1252"?><r>"#,
        ),
        (
            "объявление XML с iso-8859-1",
            "xml",
            "windows-1252",
            br#"<?xml version="1.0" encoding="ISO-8859-1"?><r>"#,
        ),
    ] {
        let close: &[u8] = if ext == "xml" { b"</r>" } else { b"</p>" };
        let doc = convert(ext, &joined(&[head, text, close])).unwrap();
        assert!(
            doc.markdown.contains("Привет, мир"),
            "{name}: {}",
            doc.markdown
        );
        assert_eq!(doc.notices.len(), 1, "{name}: {:?}", doc.notices);
        assert_eq!(
            doc.notices[0].ru,
            format!(
                "Объявлена кодировка {label}, но текст похож на Windows-1251; прочитан как Windows-1251."
            ),
            "{name}"
        );
        assert_eq!(
            doc.notices[0].en,
            format!(
                "The file declares the encoding {label}, but the text looks like Windows-1251. It was read as Windows-1251."
            ),
            "{name}"
        );
    }
    // Западноевропейский текст остаётся в объявленной кодировке. Буквы с диакритикой
    // стоят в словах рядом с латинскими, даже по две подряд, а отдельным словом бывают
    // только из одной буквы. Каждый байт 0xC0–0xFF в Windows-1251 – русская буква,
    // поэтому одной доли кириллицы для решения мало.
    for (body, expected) in [
        (&b"Caf\xE9 Z\xFCrich na\xEFve"[..], "Café Zürich naïve"),
        (b"Gr\xF6\xDFe", "Größe"),
        (
            b"Il est \xE0 Paris, d\xE9j\xE0 l\xE0",
            "Il est à Paris, déjà là",
        ),
        (b"\xC9t\xE9", "Été"),
        // Слово только из таких букв, но в Windows-1251 это не кириллица: знак микро.
        (b"5 \xB5\xB5", "5 µµ"),
    ] {
        let doc = convert("html", &joined(&[b"<meta charset=windows-1252><p>", body])).unwrap();
        assert_eq!(doc.markdown, format!("{expected}\n"));
        assert_eq!(doc.notices.len(), 1, "{expected}: {:?}", doc.notices);
        assert_eq!(doc.notices[0].ru, declared_as("windows-1252"), "{expected}");
    }
    // Порог 90%: из десяти байтов выше 0x7F девять – кириллица, десятый – знак микро
    // (B5), буква и в windows-1252, и в Windows-1251. «Привет мир» переключается,
    // «Молоко да» с долей 8 из 9 – нет.
    // Причина замены неразрывного пробела (A0) на B5: с A0 «Молоко да» – это ещё и
    // проверка русской типографики, она отдельно в russian_punctuation_under_a_latin_declaration;
    // здесь проверяется только граница доли.
    let switched = convert(
        "html",
        b"<meta charset=windows-1252><p>\xCF\xF0\xE8\xE2\xE5\xF2\xB5\xEC\xE8\xF0</p>",
    )
    .unwrap();
    assert_eq!(switched.markdown, "Привет\u{b5}мир\n");
    assert_eq!(
        switched.notices[0].ru,
        "Объявлена кодировка windows-1252, но текст похож на Windows-1251; прочитан как Windows-1251."
    );
    let kept = convert(
        "html",
        b"<meta charset=windows-1252><p>\xCC\xEE\xEB\xEE\xEA\xEE\xB5\xE4\xE0</p>",
    )
    .unwrap();
    assert_eq!(kept.markdown, "Ìîëîêîµäà\n");
    assert_eq!(kept.notices[0].ru, declared_as("windows-1252"));
    // Считается текст вне тегов: латиница разметки и стилей решению не мешает, а русский
    // текст с английским словом остаётся русским.
    let mut page = b"<meta charset=windows-1252><style>body { font-family: Arial, Helvetica, sans-serif; margin: 0 auto; }</style><p class=\"lead\">".to_vec();
    page.extend_from_slice(&WINDOWS_1251.encode("Скачайте Windows сейчас").0);
    page.extend_from_slice(b"</p>");
    let doc = convert("html", &page).unwrap();
    assert_eq!(doc.markdown, "Скачайте Windows сейчас\n");
    assert!(
        doc.notices[0]
            .ru
            .starts_with("Объявлена кодировка windows-1252")
    );
    // «Отчёт»: в Windows-1252 «ч» и «ё» дают знаки ÷ и ¸, а не буквы, и делят слово.
    let report = convert(
        "html",
        b"<meta charset=windows-1252><p>\xCE\xF2\xF7\xB8\xF2</p>",
    )
    .unwrap();
    assert_eq!(report.markdown, "Отчёт\n");
    // Западные слова только из букв с диакритикой остаются в объявленной кодировке,
    // когда остальной текст латинский.
    for (label, body, expected) in [
        ("windows-1252", &b"\xDE\xFA ert best"[..], "Þú ert best"),
        ("windows-1252", b"\xC4\xD6\xDC und mehr", "ÄÖÜ und mehr"),
        (
            "windows-1250",
            b"Za\xBF\xF3\xB3\xE6 g\xEA\x9Cl\xB9 ja\x9F\xF1",
            "Zażółć gęślą jaźń",
        ),
    ] {
        let page = joined(&[format!("<meta charset={label}><p>").as_bytes(), body]);
        let doc = convert("html", &page).unwrap();
        assert_eq!(doc.markdown, format!("{expected}\n"), "{label}");
        assert_eq!(doc.notices[0].ru, declared_as(label), "{expected}");
    }
    // Выделение слова тегом не отделяет его от латинского текста вокруг.
    let doc = convert(
        "html",
        b"<meta charset=windows-1252><p><b>\xDE\xFA</b> ert best</p>",
    )
    .unwrap();
    assert_eq!(doc.markdown, "**Þú** ert best\n");
    assert_eq!(doc.notices[0].ru, declared_as("windows-1252"));
    // Текст сценария не латинский текст страницы: русская страница с ним переключается.
    let mut page = b"<meta charset=windows-1252><script>var settings = { language: 'english', theme: 'default' };</script><p>".to_vec();
    page.extend_from_slice(&WINDOWS_1251.encode("Привет").0);
    let doc = convert("html", &page).unwrap();
    assert_eq!(doc.markdown, "Привет\n");
    assert!(
        doc.notices[0]
            .ru
            .starts_with("Объявлена кодировка windows-1252")
    );
    // Считается только текст, который войдёт в документ: заголовок страницы, значения
    // атрибутов (даже со знаком «>») и имена тегов – нет.
    for head in [
        &b"<meta charset=windows-1252><title>Welcome to the site</title><p>"[..],
        b"<meta charset=windows-1252><p title=\"x > description of the page\">",
        b"<meta charset=windows-1252><style-guide>",
        // Соседние абзацы без пробела между ними – разные слова.
        b"<meta charset=windows-1252><p>FAQ</p><p>",
    ] {
        let mut page = head.to_vec();
        page.extend_from_slice(&WINDOWS_1251.encode("Привет").0);
        let doc = convert("html", &page).unwrap();
        assert!(doc.markdown.contains("Привет"), "{}", doc.markdown);
        assert!(
            doc.notices[0]
                .ru
                .starts_with("Объявлена кодировка windows-1252"),
            "{:?}",
            doc.notices
        );
    }
    // Комментарий внутри CDATA – текст секции.
    let mut xml = br#"<?xml version="1.0" encoding="windows-1252"?><r><![CDATA[<!--"#.to_vec();
    xml.extend_from_slice(&WINDOWS_1251.encode("Привет").0);
    xml.extend_from_slice(b"-->]]></r>");
    let doc = convert("xml", &xml).unwrap();
    assert!(doc.markdown.contains("<!--Привет-->"), "{}", doc.markdown);
    assert!(
        doc.notices[0]
            .ru
            .starts_with("Объявлена кодировка windows-1252")
    );
    // Текст секции CDATA – тоже текст.
    let mut xml = br#"<?xml version="1.0" encoding="windows-1252"?><r><![CDATA["#.to_vec();
    xml.extend_from_slice(&WINDOWS_1251.encode("Привет").0);
    xml.extend_from_slice(b"]]></r>");
    let doc = convert("xml", &xml).unwrap();
    assert!(
        doc.markdown.contains("<![CDATA[Привет]]>"),
        "{}",
        doc.markdown
    );
    assert!(
        doc.notices[0]
            .ru
            .starts_with("Объявлена кодировка windows-1252")
    );
    // Не латинская кодировка не проверяется: KOI8-R остаётся KOI8-R.
    let doc = convert("html", &joined(&[b"<meta charset=koi8-r><p>", KOI8_HELLO])).unwrap();
    assert_eq!(doc.markdown, "Привет\n");
    assert_eq!(doc.notices[0].ru, declared_as("KOI8-R"));
}

#[test]
fn bare_pre_keeps_the_text_of_nested_markup_only() {
    assert_eq!(
        md("html", b"<pre><b>foo</b> <i>bar</i> &lt;x&gt;</pre>"),
        "```\nfoo bar <x>\n```\n"
    );
    assert_eq!(
        md(
            "html",
            b"<p>Code:</p><pre><b>int</b> main() {\n    <i>return</i> 0; // <a href=\"https://example.org\">see</a>\n}</pre>"
        ),
        "Code:\n\n```\nint main() {\n    return 0; // see\n}\n```\n"
    );
    // Подсветка синтаксиса, перенос строки тегом и выделение со звёздочками в тексте.
    assert_eq!(
        md(
            "html",
            b"<pre><span class=\"k\">let</span> a = 2 * 3;<br><strong>*bold*</strong> `tick`</pre>"
        ),
        "```\nlet a = 2 * 3;\n*bold* `tick`\n```\n"
    );
    // Пустые строки в конце листинга остаются, заданы они переводами строк или тегами.
    assert_eq!(md("html", b"<pre>a\n\n\n</pre>"), "```\na\n\n\n```\n");
    assert_eq!(md("html", b"<pre>a<br><br></pre>"), "```\na\n\n```\n");
    assert_eq!(md("html", b"<pre>a\n</pre>"), "```\na\n```\n");
    // Текст из тегов, которые очистка убирает вместе с содержимым, в листинг не попадает.
    assert_eq!(
        md("html", b"<pre>a<script>alert(1)</script>b</pre>"),
        "```\nab\n```\n"
    );
}

#[test]
fn html_table_spans_keep_values_under_their_headers() {
    assert_eq!(
        md(
            "html",
            br#"<table><tr><th>Kind</th><th>Item</th><th>Cost</th></tr><tr><th colspan="2">Total</th><td>12</td></tr></table>"#
        ),
        "| Kind  | Item | Cost |\n| ----- | ---- | ---- |\n| Total |      | 12   |\n"
    );
    assert_eq!(
        md(
            "html",
            br#"<table><tr><th rowspan="2">A</th><td>B</td></tr><tr><td>C</td></tr><tr><th>D</th><td>E</td></tr></table>"#
        ),
        "| A | B |\n| - | - |\n|   | C |\n| D | E |\n"
    );
    // Ячейка на две строки и два столбца посередине таблицы.
    assert_eq!(
        md(
            "html",
            br#"<table><tr><th>H1</th><th>H2</th><th>H3</th><th>H4</th></tr><tr><th>r1</th><td rowspan="2" colspan="2">X</td><td>a</td></tr><tr><th>r2</th><td>b</td></tr><tr><th>r3</th><td>1</td><td>2</td><td>3</td></tr></table>"#
        ),
        "| H1 | H2 | H3 | H4 |\n| -- | -- | -- | -- |\n| r1 | X  |    | a  |\n| r2 |    |    | b  |\n| r3 | 1  | 2  | 3  |\n"
    );
    // Неверные и нулевые значения читаются как одна ячейка.
    assert_eq!(
        md(
            "html",
            br#"<table><tr><th>A</th><th>B</th></tr><tr><th colspan="0">x</th><td rowspan="-3">y</td></tr><tr><th colspan="two">z</th><td>w</td></tr></table>"#
        ),
        "| A | B |\n| - | - |\n| x | y |\n| z | w |\n"
    );
    // Значения больше допустимых в HTML урезаются: одна ячейка занимает не больше 1000 столбцов.
    let wide = md(
        "html",
        br#"<table><tr><th>A</th><td>B</td></tr><tr><th colspan="70000" rowspan="60000">x</th><td>y</td></tr></table>"#,
    );
    let lines: Vec<&str> = wide.lines().collect();
    assert_eq!(lines.len(), 3, "{}", wide.len());
    assert_eq!(lines[2].matches('|').count(), 1002);
    assert!(lines[2].starts_with("| x |") && lines[2].ends_with("| y |"));
    // причина: требование изменилось. Таблица, чья сетка больше предела ячеек, раньше
    // выводилась без сетки; такая запись сама выходила за предел, а просмотр дополнял
    // её строки до ширины первой. Теперь это отказ по размеру таблицы, как у таблиц
    // Word и Excel: тест `html_table_larger_than_the_cell_limit_is_refused`.
    // Ниже предела та же таблица выводится сеткой: 1001 столбец на 249 строк.
    let mut page = String::from(r#"<table><tr><th colspan="1000">Head</th><td>Value</td></tr>"#);
    for _ in 0..248 {
        page.push_str("<tr><th>Name</th><td>Item</td></tr>");
    }
    page.push_str("</table>");
    let grid = md("html", page.as_bytes());
    assert_eq!(grid.lines().count(), 250);
    assert!(grid.lines().all(|line| line.matches('|').count() == 1002));
}

fn cells_shown(html: &str) -> usize {
    html.matches("<td").count() + html.matches("<th").count()
}

#[test]
fn html_table_larger_than_the_cell_limit_is_refused() {
    let refused = |name: &str, ext: &str, page: &[u8]| {
        // В сообщение о провале идёт только длина результата, а не вся таблица.
        let error = convert(ext, page)
            .map(|document| document.markdown.len())
            .expect_err(name);
        assert_eq!(
            error.en, "The table is too large. Split it into smaller parts.",
            "{name}"
        );
        assert_eq!(
            error.ru, "Таблица слишком велика. Разделите её на несколько частей.",
            "{name}"
        );
        assert_eq!(error.topic, Some(Topic::Limits), "{name}");
    };
    let rows = |count: usize, row: &str| row.repeat(count);
    let wide_key = r#"<tr><th colspan="1000">k</th><td>v</td></tr>"#;
    // Первая строка из одной ячейки, дальше строки по 500 ячеек: 501 строка на 500
    // столбцов – 250 500 ячеек.
    let full = format!("<tr>{}</tr>", "<td>x</td>".repeat(500));
    let last = format!("<tr>{}<th>z</th></tr>", "<td>x</td>".repeat(499));
    let page = |full_rows: usize| {
        format!(
            "<table><tr><th>A</th></tr>{}{last}</table>",
            rows(full_rows, &full)
        )
    };
    refused("короткая первая строка", "html", page(499).as_bytes());
    // Ровно предел: 500 строк на 500 столбцов. Каждая строка записана полностью.
    let grid = md("html", page(498).as_bytes());
    assert_eq!(grid.lines().count(), 501);
    assert!(grid.lines().all(|line| line.matches('|').count() == 501));
    assert!(grid.starts_with("| A |"));
    assert!(grid.trim_end().ends_with("| x | z |"));
    // Широкая первая строка и объединённые ячейки в остальных: 1001 столбец на 251 строку.
    let wide_head = format!("<tr><th>A</th>{}</tr>", "<td>B</td>".repeat(1000));
    refused(
        "широкая первая строка",
        "html",
        format!("<table>{wide_head}{}</table>", rows(250, wide_key)).as_bytes(),
    );
    refused(
        "объединённые ячейки ниже узкой первой строки",
        "html",
        format!(
            "<table><tr><th>A</th><td>B</td></tr>{}</table>",
            rows(300, wide_key)
        )
        .as_bytes(),
    );
    refused(
        "объединённая ячейка в первой строке",
        "html",
        format!(
            r#"<table><tr><th colspan="1000">Head</th><td>Value</td></tr>{}</table>"#,
            rows(250, "<tr><th>Name</th><td>Item</td></tr>")
        )
        .as_bytes(),
    );
    refused(
        "три ячейки в строке при узкой первой",
        "html",
        format!(
            "<table><tr><th>A</th></tr>{}</table>",
            rows(
                300,
                r#"<tr><th colspan="1000">k</th><td>v</td><td>w</td></tr>"#
            )
        )
        .as_bytes(),
    );
    // Столбцы, занятые ячейкой сверху, тоже входят в ширину строки.
    refused(
        "ширина из-за rowspan",
        "html",
        format!(
            r#"<table><tr><th>A</th><td colspan="1000" rowspan="0">B</td></tr>{}</table>"#,
            rows(250, "<tr><th>k</th></tr>")
        )
        .as_bytes(),
    );
    // Отказ доходит из тела письма.
    let letter = mail(&web(&format!(
        "<table><tr><th>A</th><td>B</td></tr>{}</table>",
        rows(300, wide_key)
    )));
    refused("таблица в письме", "eml", &letter);
    // Текст после слишком большой таблицы отказ не отменяет, как и вторая таблица.
    refused(
        "текст и таблица после большой таблицы",
        "html",
        format!(
            "<table><tr><th>A</th><td>B</td></tr>{}</table><p>After</p><table><tr><th>K</th><td>V</td></tr></table>",
            rows(300, wide_key)
        )
        .as_bytes(),
    );
    // Таблица у самого предела выводится сеткой, и просмотр не добавляет к ней ячеек:
    // в окне их не больше, чем записано в показанной части текста.
    let near = md(
        "html",
        format!("<table>{wide_head}{}</table>", rows(248, wide_key)).as_bytes(),
    );
    assert_eq!(near.lines().count(), 250);
    assert!(near.lines().all(|line| line.matches('|').count() == 1002));
    let written = preview::excerpt(&near).matches('|').count();
    let shown = cells_shown(&preview::render(&near));
    assert!(shown > 1001 && shown <= written, "{shown} {written}");
}

#[test]
fn html_table_row_spans_end_with_their_rows_and_sections() {
    // Пустая строка тоже занимает строку объединения.
    assert_eq!(
        md(
            "html",
            br#"<table><tr><th rowspan="2">A</th><td rowspan="2">B</td></tr><tr></tr><tr><th>C</th><td>D</td></tr></table>"#
        ),
        "| A | B |\n| - | - |\n| C | D |\n"
    );
    // Объединение не переходит из заголовка таблицы в её тело.
    assert_eq!(
        md(
            "html",
            br#"<table><thead><tr><th rowspan="2">A</th><th>B</th></tr></thead><tbody><tr><th>C</th><td>D</td></tr></tbody></table>"#
        ),
        "| A | B |\n| - | - |\n| C | D |\n"
    );
    // rowspan="0" не кончается раньше своей группы, сколько бы в ней ни было строк.
    let long = format!(
        r#"<table><tbody><tr><th rowspan="0">A</th><td>1</td></tr>{}<tr><td>last</td></tr></tbody></table>"#,
        "<tr><td>2</td></tr>".repeat(65_534)
    );
    let long = md("html", long.as_bytes());
    assert_eq!(long.lines().count(), 65_537);
    assert_eq!(long.lines().last(), Some("|   | last |"));
    // rowspan="0" – до конца своей группы строк.
    assert_eq!(
        md(
            "html",
            br#"<table><tbody><tr><th rowspan="0">A</th><td>1</td></tr><tr><td>2</td></tr><tr><td>3</td></tr></tbody><tbody><tr><th>B</th><td>4</td></tr></tbody></table>"#
        ),
        "| A | 1 |\n| - | - |\n|   | 2 |\n|   | 3 |\n| B | 4 |\n"
    );
}

#[test]
fn html_table_with_a_long_cell_is_not_padded_beyond_the_size_limit() {
    let long = "x".repeat(7000);
    let mut page =
        format!("<table><tr><th>Key</th><th>Value</th></tr><tr><th>{long}</th><td>b</td></tr>");
    for _ in 0..1000 {
        page.push_str("<tr><th>key</th><td>12</td></tr>");
    }
    page.push_str("</table>");
    let result = md("html", page.as_bytes());
    assert_eq!(
        result,
        format!(
            "| Key | Value |\n| --- | --- |\n| {long} | b |\n{}",
            "| key | 12 |\n".repeat(1000)
        )
    );
}

// Преобразование в отдельном потоке: зависшее не держит весь прогон тестов.
fn md_within(ext: &'static str, data: Vec<u8>, seconds: u64) -> String {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(convert(ext, &data).map(|document| document.markdown));
    });
    match receiver.recv_timeout(std::time::Duration::from_secs(seconds)) {
        Ok(result) => result.unwrap(),
        Err(_) => panic!("conversion took longer than {seconds} s"),
    }
}

#[test]
fn html_tables_nested_through_captions_are_read_once() {
    // Каждая таблица вложена в подпись следующей. Если таблица разбирает свои части,
    // а затем отдаёт себя библиотеке, работа удваивается на каждом уровне: 40 уровней –
    // 2^40 разборов.
    let shapes = [
        // Обычная таблица со строкой заголовка: её пишет библиотека.
        "<table><caption>{}</caption><tr><th>h</th></tr><tr><td>v</td></tr></table>",
        // Таблица с заголовками строк: её пишет сетка.
        "<table><caption>{}</caption><tr><th>h</th><td>v</td></tr></table>",
        // Таблица с объединённой ячейкой: тоже сетка.
        r#"<table><caption>{}</caption><tr><th>h</th><th>g</th></tr><tr><td colspan="2">v</td></tr></table>"#,
        // Заголовок в <thead>.
        "<table><caption>{}</caption><thead><tr><th>h</th></tr></thead><tbody><tr><td>v</td></tr></tbody></table>",
    ];
    for shape in shapes {
        let mut page = String::from("x");
        for _ in 0..40 {
            page = shape.replace("{}", &page);
        }
        let markdown = md_within("html", page.into_bytes(), 30);
        // Текст каждого уровня на месте: подпись самой глубокой таблицы и 40 значений.
        assert!(markdown.starts_with("x\n\n"), "{shape}\n{markdown}");
        assert_eq!(markdown.matches('v').count(), 40, "{shape}\n{markdown}");
        assert_eq!(markdown.matches('h').count(), 40, "{shape}\n{markdown}");
    }
    // Два уровня целиком: внутренняя таблица выводится перед внешней, как подпись.
    let inner = "<table><caption>x</caption><tr><th>h</th><td>v</td></tr></table>";
    let page =
        format!("<table><caption>{inner}</caption><tr><th>A</th></tr><tr><td>1</td></tr></table>");
    assert_eq!(
        md("html", page.as_bytes()),
        "x\n\n| h | v |\n| - | - |\n\n| A |\n| - |\n| 1 |\n"
    );
}

#[test]
fn html_ordinary_tables_are_written_as_before() {
    // Обычная таблица с подписью и строкой заголовка: её по-прежнему пишет библиотека.
    let page = "<table><caption>Итоги <b>года</b></caption><thead><tr><th>Месяц</th><th>Сумма</th></tr></thead><tbody><tr><td>Январь</td><td>1 200</td></tr><tr><td>Май</td><td>35</td></tr></tbody></table>";
    assert_eq!(
        md("html", page.as_bytes()),
        "Итоги **года**\n\n| Месяц  | Сумма |\n| ------ | ----- |\n| Январь | 1 200 |\n| Май    | 35    |\n"
    );
    // Таблица с объединениями собирается сеткой.
    let page = r#"<table><caption>План</caption><tr><th>Этап</th><th colspan="2">Срок</th></tr><tr><td rowspan="2">Сборка</td><td>пн</td><td>вт</td></tr><tr><td>ср</td><td>чт</td></tr></table>"#;
    assert_eq!(
        md("html", page.as_bytes()),
        "План\n\n| Этап   | Срок |    |\n| ------ | ---- | -- |\n| Сборка | пн   | вт |\n|        | ср   | чт |\n"
    );
    // Таблица с заголовками строк тоже собирается сеткой.
    let page =
        "<table><tr><th>Вес</th><td>5 кг</td></tr><tr><th>Цвет</th><td>синий</td></tr></table>";
    assert_eq!(
        md("html", page.as_bytes()),
        "| Вес  | 5 кг  |\n| ---- | ----- |\n| Цвет | синий |\n"
    );
}

#[test]
fn html_large_ordinary_table_keeps_its_alignment() {
    // 1000 строк по 30 ячеек с абзацем внутри: таблица укладывается в предел выравнивания
    // и записана, как у библиотеки: столбцы выровнены пробелами.
    let header: String = (0..30).map(|c| format!("<th>C{c:02}</th>")).collect();
    let row: String = (0..30).map(|_| "<td><p>v</p></td>").collect();
    let page = format!(
        "<table><tr>{header}</tr>{}</table>",
        format!("<tr>{row}</tr>").repeat(1000)
    );
    let head: String = (0..30).map(|c| format!(" C{c:02} |")).collect();
    let expected = format!(
        "|{head}\n|{}\n{}",
        " --- |".repeat(30),
        format!("|{}\n", " v   |".repeat(30)).repeat(1000)
    );
    assert_eq!(md("html", page.as_bytes()), expected);
}

#[test]
fn html_table_cell_with_long_markup_is_not_padded() {
    // Короткий текст ссылки, длинный адрес: ширина ячейки в Markdown – это адрес, и
    // выравнивание по ней дало бы 20 000 пробелов каждой из 1000 строк.
    let url = format!("https://example.org/{}", "a".repeat(20_000));
    let page = format!(
        r#"<table><tr><th>K</th><th>V</th></tr><tr><td><a href="{url}">x</a></td><td>1</td></tr>{}</table>"#,
        "<tr><td>k</td><td>2</td></tr>".repeat(1000)
    );
    let markdown = md("html", page.as_bytes());
    assert!(markdown.len() < 40_000, "{}", markdown.len());
    assert!(
        markdown.contains(&format!("| [x]({url}) | 1 |\n")),
        "{markdown:.200}"
    );
    // Вложенные цитаты добавляют отступ каждой строке ячейки.
    let mut quote = "q<br>".repeat(100);
    for _ in 0..40 {
        quote = format!("<blockquote>{quote}</blockquote>");
    }
    let page = format!(
        "<table><tr><th>K</th></tr><tr><td>{quote}</td></tr>{}</table>",
        "<tr><td>k</td></tr>".repeat(200)
    );
    let markdown = md("html", page.as_bytes());
    assert!(markdown.contains("| k |\n"), "{markdown:.200}");
    assert!(markdown.len() < 200_000, "{}", markdown.len());
    // Каждая звёздочка экранируется: 3000 знаков текста дают ячейку в 6000 знаков, и
    // выравнивание по ней дало бы 6000 пробелов каждой из 300 строк.
    let page = format!(
        "<table><tr><th>K</th></tr><tr><td>{}</td></tr>{}</table>",
        "*".repeat(3000),
        "<tr><td>k</td></tr>".repeat(300)
    );
    assert_eq!(
        md("html", page.as_bytes()),
        format!(
            "| K |\n| --- |\n| {} |\n{}",
            "\\*".repeat(3000),
            "| k |\n".repeat(300)
        )
    );
}

#[test]
fn html_table_the_library_would_overfill_is_written_by_the_grid() {
    // Пустая строка <thead> и 500 строк по 500 пустых ячеек. Библиотека добавила бы
    // строку заголовка из 500 ячеек: 250 500 ячеек, больше предела. Сетка пишет ровно
    // 250 000: первая строка данных становится заголовком.
    let page = format!(
        "<table><thead><tr></tr></thead><tbody>{}</tbody></table>",
        format!("<tr>{}</tr>", "<td></td>".repeat(500)).repeat(500)
    );
    let markdown = md("html", page.as_bytes());
    let lines: Vec<&str> = markdown.lines().filter(|l| l.starts_with('|')).collect();
    // Строка заголовка, разделитель и 499 строк данных.
    assert_eq!(lines.len(), 501);
    assert_eq!(lines[1], format!("|{}", " - |".repeat(500)));
}

#[test]
fn html_table_with_nested_code_spans_is_not_padded() {
    // Каждый вложенный <code> добавляет ограждение длиннее прежнего: 1000 обратных кавычек
    // в 40 уровнях дают ячейку больше 80 000 знаков. Выравнивание по ней каждой из 100
    // строк превысило бы предел результата.
    let mut code = "`".repeat(1000);
    for _ in 0..40 {
        code = format!("<code>{code}</code>");
    }
    let page = format!(
        "<table><tr><th>{code}</th></tr>{}</table>",
        "<tr><td>x</td></tr>".repeat(100)
    );
    let markdown = md("html", page.as_bytes());
    let lines: Vec<&str> = markdown.lines().collect();
    assert_eq!(lines.len(), 102);
    assert!(lines[0].len() > 80_000, "{}", lines[0].len());
    assert_eq!(lines[1], "| --- |");
    assert!(lines[2..].iter().all(|line| *line == "| x |"));
}

#[test]
fn html_table_with_an_empty_head_row_keeps_it_empty() {
    // Пустая строка <thead>: библиотека пишет пустую строку заголовка, а все строки
    // данных остаются данными.
    let mut body = format!("<tr><td>{}</td></tr>", "x".repeat(200));
    body.push_str(&"<tr><td>y</td></tr>".repeat(999));
    let page = format!("<table><thead><tr></tr></thead><tbody>{body}</tbody></table>");
    let pad = |cell: &str| format!("| {cell}{} |\n", " ".repeat(200 - cell.len()));
    let expected = format!(
        "{}| {} |\n{}{}",
        pad(""),
        "-".repeat(200),
        pad(&"x".repeat(200)),
        pad("y").repeat(999)
    );
    assert_eq!(md("html", page.as_bytes()), expected);
    // Строка <thead> только из <td> после строк тела: библиотека ставит её заголовком.
    let page =
        "<table><tbody><tr><td>1</td></tr></tbody><thead><tr><td>H</td></tr></thead></table>";
    assert_eq!(md("html", page.as_bytes()), "| H |\n| - |\n| 1 |\n");
    // Строки нескольких <tbody> идут в данные в порядке документа. Тег <tfoot> очистка
    // разметки снимает, его строки остаются на своём месте.
    let page = "<table><thead></thead><tfoot><tr><td>F</td></tr></tfoot><tbody><tr><td>B</td></tr></tbody></table>";
    assert_eq!(md("html", page.as_bytes()), "|   |\n| - |\n| F |\n| B |\n");
    let page = "<table><thead><tr><th>H</th></tr></thead><tbody><tr><td>1</td></tr></tbody><tbody><tr><td>2</td></tr></tbody><tfoot><tr><td>3</td></tr></tfoot></table>";
    assert_eq!(
        md("html", page.as_bytes()),
        "| H |\n| - |\n| 1 |\n| 2 |\n| 3 |\n"
    );
}

#[test]
fn html_table_keeps_cells_the_library_would_drop() {
    // После пустой строки <thead> библиотека не берёт строку из <th> ни в заголовок, ни в
    // данные: «Цена» пропадала. Такую таблицу пишет сетка.
    let page = "<table><thead><tr></tr></thead><tbody><tr><th>Цена</th></tr><tr><td>100</td></tr></tbody></table>";
    assert_eq!(
        md("html", page.as_bytes()),
        "| Цена |\n| ---- |\n| 100  |\n"
    );
    // Второй <thead> с пустой строкой заменил бы у библиотеки заголовок из первого.
    let page = "<table><thead><tr><th>A</th></tr></thead><thead><tr></tr></thead><tbody><tr><td>1</td></tr></tbody></table>";
    assert_eq!(md("html", page.as_bytes()), "| A |\n| - |\n| 1 |\n");
    // То же, когда заголовок стоит после тела: он остаётся заголовком, а строка данных –
    // данными.
    let page = "<table><tbody><tr><td>1</td></tr></tbody><thead><tr><td>H</td></tr></thead><thead><tr></tr></thead></table>";
    assert_eq!(md("html", page.as_bytes()), "| H |\n| - |\n| 1 |\n");
    // <thead> после строки заголовка из <th> тоже заменил бы её.
    let page = "<table><tbody><tr><th>A</th></tr><tr><td>1</td></tr></tbody><thead><tr><td>H</td></tr></thead></table>";
    assert_eq!(md("html", page.as_bytes()), "| A |\n| - |\n| 1 |\n| H |\n");
    // Подписи и вложенность в подпись не меняют правила.
    let page = "<table><caption>Итог</caption><thead><tr></tr></thead><tbody><tr><th>Цена</th></tr><tr><td>100</td></tr></tbody></table>";
    assert_eq!(
        md("html", page.as_bytes()),
        "Итог\n\n| Цена |\n| ---- |\n| 100  |\n"
    );
}

#[test]
fn html_table_with_many_empty_rows_is_read_quickly() {
    // Широкая строка из 250 ячеек по 1000 столбцов и 200 000 пустых строк под ней. Если
    // каждая пустая строка обходит все 250 000 столбцов, работа – 5·10^10 шагов.
    for cell in [
        r#"<th colspan="1000">x</th>"#,
        r#"<th colspan="1000" rowspan="0">x</th>"#,
    ] {
        let page = format!(
            "<table><tbody><tr>{}</tr>{}</tbody></table>",
            cell.repeat(250),
            "<tr></tr>".repeat(200_000)
        );
        let markdown = md_within("html", page.into_bytes(), 30);
        let lines: Vec<&str> = markdown.lines().collect();
        assert_eq!(lines.len(), 2, "{cell}");
        assert!(lines[0].starts_with("| x |  |"), "{cell}");
        assert_eq!(lines[0].matches('x').count(), 250, "{cell}");
    }
}

#[test]
fn html_tables_in_captions_keep_the_limits() {
    // Таблица в подписи проходит те же проверки, что и снаружи: больше предела – отказ,
    // длинная ячейка не выравнивается.
    let row = format!("<tr>{}</tr>", "<td>x</td>".repeat(500));
    let large = format!("<table><tr><th>A</th></tr>{}</table>", row.repeat(500));
    let page =
        format!("<table><caption>{large}</caption><tr><th>h</th></tr><tr><td>v</td></tr></table>");
    let error = convert("html", page.as_bytes()).unwrap_err();
    assert_eq!(
        error.ru,
        "Таблица слишком велика. Разделите её на несколько частей."
    );
    let long = "y".repeat(7000);
    let inner = format!(
        "<table><tr><th>{long}</th><th>B</th></tr>{}</table>",
        "<tr><td>1</td><td>2</td></tr>".repeat(1000)
    );
    let page =
        format!("<table><caption>{inner}</caption><tr><th>h</th></tr><tr><td>v</td></tr></table>");
    let markdown = md("html", page.as_bytes());
    assert!(markdown.len() < 20_000, "{}", markdown.len());
    assert!(markdown.contains(&format!("| {long} | B |\n| --- | --- |\n| 1 | 2 |\n")));
    assert!(
        markdown.ends_with("| h |\n| - |\n| v |\n"),
        "{}",
        &markdown[markdown.len() - 40..]
    );
}

#[test]
fn feed_text_keeps_cdata_comments_and_prefixed_structure() {
    let xhtml = "http://www.w3.org/1999/xhtml";
    let entry = |content: &str| {
        atom(&format!(
            r#"<entry><title>T</title><content type="xhtml">{content}</content></entry>"#
        ))
    };
    let cases = [
        (
            "секция CDATA в абзаце",
            entry(&format!(
                r#"<div xmlns="{xhtml}"><p><![CDATA[Body]]></p></div>"#
            )),
            "## T\n\nBody\n",
        ),
        (
            "секция CDATA между текстом, разметка в ней остаётся текстом",
            entry(&format!(
                r#"<div xmlns="{xhtml}"><p>A<![CDATA[ <b> ]]>C</p></div>"#
            )),
            "## T\n\nA \\<b> C\n",
        ),
        (
            "таблица с префиксом",
            entry(&format!(
                r#"<x:div xmlns:x="{xhtml}"><x:table><x:tr><x:th>H1</x:th><x:th>H2</x:th></x:tr><x:tr><x:td>A</x:td><x:td>B</x:td></x:tr></x:table></x:div>"#
            )),
            "## T\n\n| H1 | H2 |\n| -- | -- |\n| A  | B  |\n",
        ),
        (
            "та же таблица без префикса",
            entry(&format!(
                r#"<div xmlns="{xhtml}"><table><tr><th>H1</th><th>H2</th></tr><tr><td>A</td><td>B</td></tr></table></div>"#
            )),
            "## T\n\n| H1 | H2 |\n| -- | -- |\n| A  | B  |\n",
        ),
        (
            "листинг с префиксом",
            entry(&format!(
                "<x:div xmlns:x=\"{xhtml}\"><x:pre>print(1)\n  pass</x:pre></x:div>"
            )),
            "## T\n\n```\nprint(1)\n  pass\n```\n",
        ),
        (
            "тот же листинг без префикса",
            entry(&format!(
                "<div xmlns=\"{xhtml}\"><pre>print(1)\n  pass</pre></div>"
            )),
            "## T\n\n```\nprint(1)\n  pass\n```\n",
        ),
        (
            "ссылка, перенос строки и пустой абзац с префиксом",
            entry(&format!(
                r#"<x:div xmlns:x="{xhtml}"><x:p>See <x:a href="https://example.org/?a=1&amp;b=2">site</x:a><x:br/>next</x:p><x:p/><x:p>End</x:p></x:div>"#
            )),
            "## T\n\nSee [site](https://example.org/?a=1\\&b=2)  \nnext\n\nEnd\n",
        ),
        (
            "атрибут чужого пространства имён не подменяет адрес ссылки",
            entry(&format!(
                r#"<div xmlns="{xhtml}" xmlns:extra="urn:custom"><p><a extra:href="https://example.org/a" href="https://example.org/b">one</a> <a href="https://example.org/b" extra:href="https://example.org/a">two</a></p></div>"#
            )),
            "## T\n\n[one](https://example.org/b) [two](https://example.org/b)\n",
        ),
        (
            "содержимое без объявленного пространства имён XHTML",
            entry("<div><p>No <b>namespace</b></p></div>"),
            "## T\n\nNo **namespace**\n",
        ),
        (
            "элемент чужого пространства имён не становится разметкой",
            entry(&format!(
                r#"<div xmlns="{xhtml}" xmlns:m="urn:custom"><p>A <m:b>plain</m:b> <b>bold</b></p></div>"#
            )),
            "## T\n\nA plain **bold**\n",
        ),
        (
            "комментарий в полном тексте RSS",
            rss(
                "<item><title>T</title><content:encoded>First<!--x-->Last</content:encoded></item>",
            ),
            "## T\n\nFirstLast\n",
        ),
        (
            "комментарий в начале поля и в заголовке",
            rss(
                "<item><title><!--x-->Ti<!--y-->tle</title><description><!--x-->Only</description></item>",
            ),
            "## Title\n\nOnly\n",
        ),
        (
            "комментарий в поле Atom вида html",
            atom(
                r#"<entry><title>T</title><content type="html">&lt;p&gt;One&lt;/p&gt;<!--x-->&lt;p&gt;Two&lt;/p&gt;</content></entry>"#,
            ),
            "## T\n\nOne\n\nTwo\n",
        ),
        (
            "содержимое Atom без вида остаётся текстом",
            atom("<entry><title>T</title><content>Use &lt;div&gt; for layout</content></entry>"),
            "## T\n\nUse \\<div> for layout\n",
        ),
    ];
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(name, feed, expected)| {
            let actual = md("xml", feed.as_bytes());
            (actual != *expected)
                .then(|| format!("{name}:\n  получено {actual:?}\n  ожидалось {expected:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn mail_reports_a_lost_part_of_the_chosen_version() {
    let broken = mime(BROKEN_BASE64, "%%%%");
    let notice = "Часть текста письма не удалось декодировать, она пропущена.";
    // Единственная версия письма – составная, одна её часть не читается.
    let inner = multipart("mixed", "MIX", &[plain("First"), broken.clone()]);
    let doc = convert("eml", &mail(&multipart("alternative", "ALT", &[inner]))).unwrap();
    assert_eq!(doc.markdown, "# S\n\nFirst\n");
    assert_eq!(doc.notices.len(), 1, "{:?}", doc.notices);
    assert_eq!(doc.notices[0].ru, notice);
    // Нечитаемая текстовая версия отвергнута, выбранная составная потеряла часть.
    let inner = multipart("mixed", "MIX", &[web("<p>Readable</p>"), broken.clone()]);
    let letter = multipart("alternative", "ALT", &[broken.clone(), inner]);
    let doc = convert("eml", &mail(&letter)).unwrap();
    assert_eq!(doc.markdown, "# S\n\nReadable\n");
    assert_eq!(doc.notices.len(), 1, "{:?}", doc.notices);
    assert_eq!(doc.notices[0].ru, notice);
    // Отвергнутая версия с потерей не даёт уведомления, когда выбрана целая.
    let inner = multipart("mixed", "MIX", &[broken.clone(), broken.clone()]);
    let letter = multipart("alternative", "ALT", &[inner, web("<p>Whole</p>")]);
    let doc = convert("eml", &mail(&letter)).unwrap();
    assert_eq!(doc.markdown, "# S\n\nWhole\n");
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
}

#[test]
fn mail_keeps_equal_parts_and_leaves_out_html_attachments() {
    let report = mime(
        "Content-Type: text/html; charset=utf-8\r\nContent-Disposition: attachment; filename=\"report.html\"",
        "<p>REPORT</p>",
    );
    let letter = multipart("mixed", "MIX", &[plain("A"), report.clone(), plain("B")]);
    assert_eq!(md("eml", &mail(&letter)), "# S\n\nA\n\nB\n");
    // Составное вложение с читаемыми частями тоже не раскрывается.
    let bundle = multipart("mixed", "IN", &[plain("INNER"), web("<p>INNER HTML</p>")]).replacen(
        "Content-Type: multipart/mixed",
        "Content-Disposition: attachment\r\nContent-Type: multipart/mixed",
        1,
    );
    let letter = multipart("mixed", "MIX", &[plain("A"), bundle, plain("B")]);
    assert_eq!(md("eml", &mail(&letter)), "# S\n\nA\n\nB\n");
    // Две самостоятельные части с одним текстом – это две части.
    let letter = multipart("mixed", "MIX", &[plain("First"), plain("First")]);
    assert_eq!(md("eml", &mail(&letter)), "# S\n\nFirst\n\nFirst\n");
}

#[test]
fn msg_subject_and_sender_use_the_message_code_page() {
    let mut store = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    let mut properties = vec![0; 32];
    properties.extend_from_slice(&msg_number(0x3FFD, 1252));
    store
        .create_stream("/__properties_version1.0")
        .unwrap()
        .write_all(&properties)
        .unwrap();
    for (id, text) in [
        ("0037", &b"Caf\xE9 subject"[..]),
        ("0C1A", &b"Ren\xE9e"[..]),
        ("1000", &b"Caf\xE9 body"[..]),
    ] {
        store
            .create_stream(format!("/__substg1.0_{id}001E"))
            .unwrap()
            .write_all(text)
            .unwrap();
    }
    let doc = convert("msg", &store.into_inner().into_inner()).unwrap();
    assert_eq!(
        doc.markdown,
        "# Café subject\n\n**From:** Renée\n\nCafé body\n"
    );
    assert!(doc.notices.is_empty(), "{:?}", doc.notices);
}

#[test]
fn epub_names_the_first_of_several_missing_chapters() {
    let a = xhtml_page("<title>A</title>", "<p>Ch1</p>");
    let doc = convert("epub", &book(&[("a.xhtml", a.as_str())], &["a", "b", "c"])).unwrap();
    assert_eq!(doc.markdown, "Ch1\n\n");
    assert_eq!(doc.notices.len(), 1, "{:?}", doc.notices);
    assert_eq!(
        doc.notices[0].ru,
        "В порядке чтения есть главы, которых нет в списке файлов книги: 2. Первая: b."
    );
}

#[test]
fn western_text_in_every_latin_declaration_keeps_the_declared_encoding() {
    // Обратная сторона правила «латиница поверх Windows-1251»: обычный западный текст
    // в каждой из четырнадцати латинских кодировок остаётся в объявленной кодировке.
    for (encoding, text) in [
        (
            encoding_rs::WINDOWS_1252,
            "Le garçon a mangé une crème brûlée à côté de l'hôtel. Où est la bibliothèque? Ça va très bien.",
        ),
        (
            encoding_rs::WINDOWS_1252,
            "Größere Änderungen für Übersetzungen: die Straße führt über die Brücke nach München.",
        ),
        (
            encoding_rs::WINDOWS_1252,
            "El niño comió piña en la montaña. ¿Dónde está él? Mañana iré allí.",
        ),
        (
            encoding_rs::WINDOWS_1252,
            "Þú ert góður. Ég á heima í Reykjavík og þú býrð á Akureyri. Þó að það sé kalt.",
        ),
        (
            encoding_rs::WINDOWS_1252,
            "Blåbærsyltetøy og rødgrød med fløde. Hyvää päivää! Älä mene sinne, öljy ja jää.",
        ),
        (encoding_rs::WINDOWS_1252, "Umlaute ÄÖÜ und äöü, dazu ß."),
        (
            encoding_rs::ISO_8859_15,
            "Le cœur de l'œuvre coûte 5 € à Paris.",
        ),
        (
            encoding_rs::WINDOWS_1250,
            "Zażółć gęślą jaźń. Część ludzi idzie do szkoły, że już późno.",
        ),
        (
            encoding_rs::WINDOWS_1250,
            "Příliš žluťoučký kůň úpěl ďábelské ódy. Árvíztűrő tükörfúrógép.",
        ),
        (
            encoding_rs::ISO_8859_2,
            "Ďakujem, že ste prišli. Čo robíš? Příliš žluťoučký kůň.",
        ),
        (
            encoding_rs::ISO_8859_3,
            "Ĉu vi parolas Esperanton? Ĝi estas facila. Ŝi manĝas ĉiutage.",
        ),
        (
            encoding_rs::ISO_8859_4,
            "Ģimene dzīvo Rīgā. Ačiū, šiandien šilta.",
        ),
        (
            encoding_rs::ISO_8859_10,
            "Þú ert góður. Ég á heima í Reykjavík.",
        ),
        (
            encoding_rs::ISO_8859_13,
            "Ačiū, labai ačiū. Šiandien šilta, ūkininkas ėjo į laukus.",
        ),
        (
            encoding_rs::ISO_8859_14,
            "Mae'r ŵyn yn y cae. Dŵr a tŷ ar y bryn.",
        ),
        (
            encoding_rs::ISO_8859_16,
            "Știința și școala sunt în oraș. Țara este frumoasă.",
        ),
        (
            encoding_rs::WINDOWS_1254,
            "Işık ılık süt içtiğim günü özlüyorum. Çok güzel şeyler oldu.",
        ),
        (
            encoding_rs::WINDOWS_1257,
            "Ģimene dzīvo Rīgā. Ūdens ir auksts, ačiū.",
        ),
        (
            encoding_rs::WINDOWS_1258,
            "Tiê\u{301}ng Viê\u{323}t ră\u{301}t đe\u{323}p. Tôi ơ\u{309} đây.",
        ),
        (encoding_rs::MACINTOSH, "Café crème à Zürich, naïve Größe."),
        // Знаки препинания macintosh, которые в Windows-1251 – буквы, и буква в кавычках.
        (encoding_rs::MACINTOSH, "Il dit «…» et elle ajoute “…”."),
        (encoding_rs::MACINTOSH, "Comment taper «é» et «è» sur Mac ?"),
        // Кавычки – два знака из трёх: меньше половины букв, хотя «Â» – буква.
        (encoding_rs::MACINTOSH, "Comment taper «Â» et «Ê» sur Mac ?"),
        // Короткий текст, где слова из одних букв с диакритикой с кавычками и тире дают
        // не меньше букв, чем латиница: читался как Windows-1251 («Їуіж — co to?»), хотя
        // 8e4bb8d читала его верно.
        (encoding_rs::WINDOWS_1250, "Żółć — co to?"),
        (encoding_rs::WINDOWS_1250, "„Čí“ – Čí je to?"),
        (encoding_rs::WINDOWS_1250, "„Żółć“ – „Żółć“"),
        (encoding_rs::WINDOWS_1254, "« Çığ » – Çığ riski"),
        (encoding_rs::WINDOWS_1254, "« Çığ » – « Çığ »"),
    ] {
        let (body, _, unmappable) = encoding.encode(text);
        assert!(!unmappable, "{}: {text}", encoding.name());
        let page = joined(&[
            format!("<meta charset={}><p>", encoding.name()).as_bytes(),
            &body,
            b"</p>",
        ]);
        let doc = convert("html", &page).unwrap();
        assert_eq!(doc.markdown, format!("{text}\n"), "{}", encoding.name());
        assert_eq!(doc.notices.len(), 1, "{text}: {:?}", doc.notices);
        assert_eq!(doc.notices[0].ru, declared_as(encoding.name()), "{text}");
    }
}

#[test]
fn windows_1251_text_with_more_latin_than_cyrillic_is_read_as_windows_1251() {
    // Русская статья с листингом на Python и объявленной латиницей: латинских букв в
    // тексте больше, чем русских. 1.0.3 читала её как Windows-1251.
    let article = "<h1>Как прочитать файл</h1><p>Функция ниже читает файл построчно и печатает каждую строку.</p>\n<pre><code>def read_lines(path):\n    with open(path, encoding=\"utf-8\") as handle:\n        for line in handle:\n            print(line.rstrip())\n\nif __name__ == \"__main__\":\n    read_lines(\"example.txt\")\n</code></pre><p>Готово.</p>";
    let body = WINDOWS_1251.encode(article).0;
    for (ext, label, head, tail) in [
        ("html", "windows-1252", &b"<meta charset=windows-1252>"[..], &b""[..]),
        (
            "html",
            "windows-1252",
            br#"<meta http-equiv="Content-Type" content="text/html; charset=iso-8859-1">"#,
            b"",
        ),
        (
            "xhtml",
            "windows-1252",
            br#"<?xml version="1.0" encoding="iso-8859-1"?><html xmlns="http://www.w3.org/1999/xhtml"><body>"#,
            b"</body></html>",
        ),
    ] {
        let doc = convert(ext, &joined(&[head, &body, tail])).unwrap();
        assert!(
            doc.markdown.starts_with("# Как прочитать файл\n\nФункция ниже читает файл построчно и печатает каждую строку.\n"),
            "{ext} {label}: {}",
            doc.markdown
        );
        assert!(doc.markdown.ends_with("Готово.\n"), "{}", doc.markdown);
        assert_eq!(doc.notices.len(), 1, "{:?}", doc.notices);
        assert_eq!(
            doc.notices[0].ru,
            format!(
                "Объявлена кодировка {label}, но текст похож на Windows-1251; прочитан как Windows-1251."
            )
        );
    }
    // Граница прежнего правила: 14 русских букв и 15 латинских, во всех трёх формах.
    let text = WINDOWS_1251.encode("Привет мир текст abcdefghijabcde").0;
    for (ext, head, tail) in [
        ("html", &b"<meta charset=windows-1252><p>"[..], &b"</p>"[..]),
        (
            "html",
            br#"<meta http-equiv="Content-Type" content="text/html; charset=iso-8859-1"><p>"#,
            b"</p>",
        ),
        (
            "xml",
            br#"<?xml version="1.0" encoding="windows-1252"?><r>"#,
            b"</r>",
        ),
    ] {
        let doc = convert(ext, &joined(&[head, &text, tail])).unwrap();
        assert!(
            doc.markdown.contains("Привет мир текст abcdefghijabcde"),
            "{ext}: {}",
            doc.markdown
        );
    }
    // Одно русское слово среди английского текста.
    let doc = convert(
        "html",
        &joined(&[
            b"<meta charset=windows-1252><p>",
            &WINDOWS_1251.encode("Привет, this is my home page").0,
        ]),
    )
    .unwrap();
    assert_eq!(doc.markdown, "Привет, this is my home page\n");
    // То же прописными: гласные ищутся без учёта регистра.
    let doc = convert(
        "html",
        &joined(&[
            b"<meta charset=windows-1252><p>",
            &WINDOWS_1251.encode("ПРИВЕТ, this is my home page").0,
        ]),
    )
    .unwrap();
    assert_eq!(doc.markdown, "ПРИВЕТ, this is my home page\n");
    // Латиницы больше, но в словах, похожих на кириллические, не меньше четырёх букв: буквы
    // разных слов и повторов складываются, сокращения без гласных не мешают.
    for (label, text, expected) in [
        ("windows-1252", "Код для Windows", "Код для Windows\n"),
        ("windows-1252", "Код на Python", "Код на Python\n"),
        ("windows-1252", "Войти в Microsoft", "Войти в Microsoft\n"),
        (
            "windows-1252",
            "Курс ЦБ РФ USD EUR GBP",
            "Курс ЦБ РФ USD EUR GBP\n",
        ),
        (
            "windows-1252",
            "Да, мы, this is my home page",
            "Да, мы, this is my home page\n",
        ),
        (
            "windows-1252",
            "Цена iPhone 15: $699. Цена iPhone 16: $799.",
            "Цена iPhone 15: \\$699. Цена iPhone 16: \\$799.\n",
        ),
        // Ровно 3/4 букв 1251 в словах без латиницы (6 из 8).
        (
            "windows-1252",
            "Привет, Wordу Excelю",
            "Привет, Wordу Excelю\n",
        ),
        ("windows-1250", "Привет Windows", "Привет Windows\n"),
        (
            "macintosh",
            "Привет, this is my home page",
            "Привет, this is my home page\n",
        ),
        // Четыре буквы набирает только повтор: «да» дважды.
        ("windows-1252", "Да, да Windows", "Да, да Windows\n"),
        // Украинская «ї» и белорусская «ў»: без них слово не похоже на кириллическое.
        (
            "windows-1252",
            "Київ, this is my home page",
            "Київ, this is my home page\n",
        ),
        (
            "windows-1252",
            "Воўк, this is my home page",
            "Воўк, this is my home page\n",
        ),
    ] {
        let doc = convert(
            "html",
            &joined(&[
                format!("<meta charset={label}><p>").as_bytes(),
                &WINDOWS_1251.encode(text).0,
            ]),
        )
        .unwrap();
        assert_eq!(doc.markdown, expected, "{label}");
        assert_eq!(
            doc.notices[0].ru,
            format!(
                "Объявлена кодировка {label}, но текст похож на Windows-1251; прочитан как Windows-1251."
            ),
            "{text}"
        );
    }
    // Остаются западными: слова без гласной в Windows-1251 («ДЦЬ»), с твёрдым знаком в
    // конце («Юъ»), с сербской буквой («љу»), похожих слов меньше четырёх букв, буквы в
    // словах с латиницей, условие 2 не выполнено.
    for (label, body, expected) in [
        (
            "windows-1252",
            &b"\xC4\xD6\xDC \xE4\xF6\xFC und mehr"[..],
            "ÄÖÜ äöü und mehr",
        ),
        (
            "windows-1252",
            b"\xDE\xFA ert best, \xDE\xFA ert vinur, \xDE\xFA ert h\xE9r",
            "Þú ert best, Þú ert vinur, Þú ert hér",
        ),
        // Три буквы – на одну меньше нужных четырёх.
        ("windows-1252", b"\xC0\xC9\xC8 und mehr", "ÀÉÈ und mehr"),
        // «Größe» – «ця»: буквы в словах с латиницей к четырём не прибавляются.
        (
            "windows-1252",
            b"\xC0\xC9\xC8, \xC4\xD6\xDC und mehr Gr\xF6\xDFe",
            "ÀÉÈ, ÄÖÜ und mehr Größe",
        ),
        // Шесть букв в похожих словах, но букв с диакритикой в словах с латиницей больше
        // четверти (6 из 13).
        (
            "windows-1252",
            b"\xC7\xE0 et l\xE0, \xDE\xF3 \xFE\xE1, und Gr\xF6\xDFe, Gr\xF6\xDFe, Gr\xF6\xDFe",
            "Çà et là, Þó þá, und Größe, Größe, Größe",
        ),
        // Без правила о «ъ» «Þú» и «Þó» дали бы четыре буквы, в том числе прописными.
        (
            "windows-1252",
            b"\xDE\xFA ert h\xE9r, \xDE\xF3 ekki.",
            "Þú ert hér, Þó ekki.",
        ),
        (
            "windows-1252",
            b"\xDE\xDA ert h\xE9r, \xDE\xD3 ekki.",
            "ÞÚ ert hér, ÞÓ ekki.",
        ),
        (
            "windows-1250",
            b"\x9A\xF3\x9A\xF3 und mehr",
            "šóšó und mehr",
        ),
    ] {
        let doc = convert(
            "html",
            &joined(&[format!("<meta charset={label}><p>").as_bytes(), body]),
        )
        .unwrap();
        assert_eq!(doc.markdown, format!("{expected}\n"));
        assert_eq!(doc.notices[0].ru, declared_as(label), "{expected}");
    }
}
