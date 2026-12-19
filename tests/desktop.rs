use md_converters_rust::{
    convert::{MAX_MARKDOWN, convert, convert_with_language},
    locale::{Language, Message},
    output::{CombineError, check_combined, combine},
};

#[test]
fn legacy_and_unknown_language_values_default_to_english() {
    assert_eq!(Language::default(), Language::En);
    for code in ["", "en", "unknown", "fr"] {
        assert_eq!(Language::from_code(code), Language::En);
    }
    assert_eq!(Language::from_code("ru"), Language::Ru);
    for lang in [Language::En, Language::Ru] {
        assert_eq!(Language::from_code(lang.code()), lang);
    }
}

#[test]
fn both_diagnostics_survive_worker_serialization() {
    for (ext, input, check_en, check_ru) in [
        ("txt", "", "empty", "пуст"),
        ("json", r#"{"x":0,"x":1}"#, "Duplicate", "повтор"),
        ("ipynb", "{}", "cells", "ячеек"),
        ("xml", "<broken>", "line", "строку"),
        ("csv", "x,y\n1,\"unfinished", "line 2", "строке 2"),
        ("txt", "foo\0bar", "binary", "двоичные"),
        ("docx", "invalid", "damaged", "повреждён"),
        ("zip", "invalid", "archive", "архив"),
        ("pdf", "invalid", "PDF", "PDF"),
        ("msg", "invalid", "MSG", "MSG"),
        ("exe", "invalid", "supported", "поддерживается"),
    ] {
        let msg = convert(ext, input.as_bytes()).unwrap_err();
        let data = serde_json::to_string(&msg).unwrap();
        let copy: Message = serde_json::from_str(&data).unwrap();
        assert_eq!(msg, copy);
        assert!(
            copy.for_language(Language::En).contains(check_en),
            "{ext}: {copy:?}"
        );
        assert!(
            copy.for_language(Language::Ru).contains(check_ru),
            "{ext}: {copy:?}"
        );
    }
}

#[test]
fn labels_follow_the_requested_language_without_translating_the_source() {
    let source = b"Subject: Meeting\r\nFrom: a@example.org\r\nDate: Tue, 16 Jun 2026 10:00:00 +0000\r\n\r\nMinutes";
    for (language, from, date, title) in [
        (Language::En, "From", "Date", "Post"),
        (Language::Ru, "От", "Дата", "Публикация"),
    ] {
        let text = convert_with_language("eml", source, language)
            .unwrap()
            .markdown;
        assert!(text.contains(&format!("**{from}:** a@example.org")));
        assert!(text.contains(&format!("**{date}:** Tue, 16 Jun")));
        assert!(text.contains("# Meeting") && text.contains("Minutes"));
        let feed = "<rss><item><description>Документ λ</description></item></rss>";
        let out = convert_with_language("rss", feed.as_bytes(), language)
            .unwrap()
            .markdown;
        assert_eq!(out.trim(), format!("## {title}\n\nДокумент λ"));
    }
}

#[test]
fn combining_requires_every_selected_result() {
    let valid = ("a", Some("first"));
    let pending = ("b", None);
    assert_eq!(combine(&[pending], false), Err(CombineError::Incomplete));
    assert_eq!(combine(&[], false), Err(CombineError::TooFew));
    assert_eq!(combine(&[valid], true), Err(CombineError::TooFew));
    assert_eq!(
        combine(&[valid, pending, valid], false),
        Err(CombineError::Incomplete)
    );
    assert_eq!(
        combine(&[pending, pending], true),
        Err(CombineError::Incomplete)
    );
}

#[test]
fn combining_uses_the_current_text_and_escapes_only_the_headings() {
    let parts = [
        (r"V:\private\report.md", Some("  changed **text**\n")),
        ("/private/report.md", Some("документ\n\n")),
        ("[file](link) #*\n.md", Some("## All <tags> & content")),
    ];
    let out = combine(&parts, false).unwrap();
    assert_eq!(
        out,
        "## 1. report.md\n\n  changed **text**\n\n---\n\n## 2. report.md\n\nдокумент\n\n\n---\n\n## 3. \\[file\\]\\(link\\) \\#\\* .md\n\n## All <tags> & content\n"
    );
}

#[test]
fn combined_metadata_uses_base_names_and_never_exposes_parent_directories() {
    let parts = [
        (r"C:\secret\report 1.md", Some("one")),
        ("folder/λ: \"name\".txt", Some("two")),
    ];
    let out = combine(&parts, true).unwrap();
    assert!(out.starts_with("---\nsources: [\"report 1.md\",\"λ: \\\"name\\\".txt\"]\nconverter: MD Converters Desktop\n---\n\n"));
    assert!(!out.contains("secret") && !out.contains("folder"));
    assert_eq!(out.matches("\nconverter:").count(), 1);
}

#[test]
fn combined_limit_includes_headers_delimiters_metadata_and_final_newline() {
    for metadata in [false, true] {
        let length =
            |body: &str| combine(&[("a", Some("λ")), ("б", Some(body))], metadata).map(|s| s.len());
        let overhead = length("").unwrap();
        let text = "a".repeat(MAX_MARKDOWN - overhead - "λ".len()) + "λ";
        assert_eq!(length(&text), Ok(MAX_MARKDOWN));
        assert_eq!(length(&(text + "a")), Err(CombineError::TooLarge));
    }
}

#[test]
fn a_small_edit_must_not_clear_an_oversized_combination() {
    // Independent byte count for escaped names, UTF-8, separators and final LF.
    let headings = "## 1. a\\*.md\n\nλ\n\n---\n\n## 2. б.md\n\n\n";
    let mut body = "x".repeat(MAX_MARKDOWN - headings.len() + 2);
    for excess in [2, 1, 0] {
        let parts = [("a*.md", Some("λ")), ("б.md", Some(body.as_str()))];
        let check = check_combined(&parts, false);
        assert_eq!(check, combine(&parts, false).map(|_| ()));
        if excess == 0 {
            assert_eq!(check, Ok(()));
            assert_eq!(combine(&parts, false).unwrap().len(), MAX_MARKDOWN);
        } else {
            assert_eq!(check, Err(CombineError::TooLarge));
        }
        assert_eq!(check_combined(&parts, true), Err(CombineError::TooLarge));
        body.pop();
    }
    assert_eq!(check_combined(&[], false), Err(CombineError::TooFew));
    assert_eq!(
        check_combined(&[("a", Some("one")), ("b", None)], false),
        Err(CombineError::Incomplete)
    );
}
