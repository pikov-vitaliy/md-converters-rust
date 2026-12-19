//! Small, deterministic PDFs with no external font or file dependencies.
use md_converters_rust::convert::{convert, convert_with_language};
use md_converters_rust::locale::Language;
use pdf_extract::{Document, Object, ObjectId, Stream, dictionary};

fn fixture(
    labels: &[&str],
    customize: impl FnOnce(&mut Document, ObjectId, ObjectId, &[ObjectId]),
) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let root = doc.new_object_id();
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
    });
    let mut pages = Vec::new();
    for label in labels {
        let mut page = dictionary! { "Type" => "Page", "Parent" => root };
        if !label.is_empty() {
            let body = format!("BT /F1 12 Tf 32 720 Td ({label}) Tj ET");
            let id = doc.add_object(Stream::new(dictionary! {}, body.into_bytes()));
            page.set("Contents", id);
        }
        pages.push(doc.add_object(page));
    }
    doc.objects.insert(
        root,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => pages.iter().copied().map(Object::Reference).collect::<Vec<_>>(),
            "Count" => pages.len() as i64,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
        }),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    doc.trailer.set("Root", catalog);
    customize(&mut doc, root, font, &pages);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

#[test]
fn blank_pages_keep_original_numbers_in_both_languages() {
    let bytes = fixture(&["First", "", "Last"], |_, _, _, _| {});
    for (language, label) in [(Language::En, "Page"), (Language::Ru, "Страница")] {
        let result = convert_with_language("pdf", &bytes, language).unwrap();
        assert_eq!(
            result.markdown,
            format!("## {label} 1\n\nFirst\n\n## {label} 3\n\nLast\n")
        );
        assert!(result.notices[0].en.contains("without text: 1"));
        assert!(result.notices[0].ru.contains("без текста: 1"));
    }
}

#[test]
fn a_textless_pdf_explains_ocr() {
    let bytes = fixture(&[""], |_, _, _, _| {});
    let error = convert("pdf", &bytes).unwrap_err();
    assert!(error.en.contains("OCR") && error.ru.contains("OCR"));
}

#[test]
fn font_mapping_preserves_cyrillic_independent_of_ui_language() {
    let bytes = fixture(&["ABC"], |doc, _, font, _| {
        let map = b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap
            /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def
            /CMapName /Test def /CMapType 2 def
            1 begincodespacerange <00> <FF> endcodespacerange
            3 beginbfchar <41> <041C> <42> <0438> <43> <0440> endbfchar
            endcmap CMapName currentdict /CMap defineresource pop end end";
        let mapping = doc.add_object(Stream::new(dictionary! {}, map.to_vec()));
        doc.get_dictionary_mut(font)
            .unwrap()
            .set("ToUnicode", mapping);
    });
    assert_eq!(convert("pdf", &bytes).unwrap().markdown, "Мир\n");
}

#[test]
fn a_broken_stream_on_page_two_rejects_the_whole_document() {
    for array in [false, true] {
        let bytes = fixture(&["First", "Middle", "Last"], |doc, _, _, pages| {
            let missing = Object::Reference(doc.new_object_id());
            let page = doc.get_dictionary_mut(pages[1]).unwrap();
            if array {
                let good = page.get(b"Contents").unwrap().clone();
                page.set("Contents", vec![good, missing]);
            } else {
                page.set("Contents", missing);
            }
        });
        let error = convert("pdf", &bytes).unwrap_err();
        assert!(error.en.contains("page 2") && error.ru.contains("страницу 2"));
    }
}

#[test]
fn truncated_page_tree_cannot_be_reported_as_success() {
    let bytes = fixture(&["First", "Last"], |doc, root, _, pages| {
        doc.get_dictionary_mut(root)
            .unwrap()
            .set("Kids", vec![Object::Reference(pages[0])]);
    });
    let error = convert("pdf", &bytes).unwrap_err();
    assert!(error.en.contains("PDF") && !error.en.contains("OCR"));
}

enum Figures {
    Wrappers,
    Labels,
    DifferentFonts,
    WrapperFont,
    WrapperLeading,
    InheritedFont,
    OutsideFont,
    OutsideLeading,
    Cycle,
}

fn nested_figures(kind: Figures) -> Vec<u8> {
    fixture(&[""], |doc, _, font, pages| {
        let fonts = doc.add_object(dictionary! { "F1" => font });
        let forms: Vec<_> = (0..13).map(|_| doc.new_object_id()).collect();
        for (i, &id) in forms.iter().enumerate() {
            let local = if matches!(kind, Figures::DifferentFonts | Figures::WrapperFont) {
                doc.add_object(dictionary! { "F1" => font })
            } else {
                fonts
            };
            let mut resources = dictionary! { "Font" => local };
            let mut commands = match (&kind, i) {
                (Figures::InheritedFont, 12) => "BT 12 416 Td (A) Tj ET".into(),
                (Figures::WrapperLeading, 12) => {
                    "BT /F1 12 Tf 12 416 Td (A) Tj T* (B) Tj ET".into()
                }
                (_, 12) | (Figures::Labels | Figures::DifferentFonts, _) => {
                    format!("BT /F1 12 Tf 12 {} Td (L{i}) Tj ET\n", 680 - i * 22)
                }
                (Figures::InheritedFont, _) => "BT /F1 18 Tf ET\n".into(),
                (Figures::OutsideFont, _) => "/F1 18 Tf\n".into(),
                (Figures::OutsideLeading, _) => "42 TL\n".into(),
                (Figures::WrapperFont, _) => "BT /F1 18 Tf ET\n".into(),
                (Figures::WrapperLeading, _) => "BT 42 TL ET\n".into(),
                _ => String::new(),
            };
            if i < 12 || matches!(kind, Figures::Cycle) {
                resources.set(
                    "XObject",
                    dictionary! { "Next" => forms[(i+1) % forms.len()] },
                );
                commands.push_str("/Next Do");
            }
            let dict = dictionary! {
                "Type" => "XObject", "Subtype" => "Form",
                "BBox" => vec![0.into(), 0.into(), 500.into(), 700.into()],
                "Resources" => resources,
            };
            doc.objects
                .insert(id, Object::Stream(Stream::new(dict, commands.into_bytes())));
        }
        let body =
            b"BT /F1 12 Tf 12 740 Td (TOP) Tj ET /Next Do BT /F1 12 Tf 12 90 Td (BOTTOM) Tj ET";
        let stream = doc.add_object(Stream::new(dictionary! {}, body.to_vec()));
        let page = doc.get_dictionary_mut(pages[0]).unwrap();
        page.set("Contents", stream);
        page.set(
            "Resources",
            dictionary! {
                "Font" => fonts, "XObject" => dictionary! { "Next" => forms[0] },
            },
        );
    })
}

#[test]
fn nested_figures_keep_the_innermost_label_and_reading_order() {
    for (kind, expected) in [
        (Figures::Wrappers, "TOP L12 BOTTOM"),
        (
            Figures::Labels,
            "TOP L0 L1 L2 L3 L4 L5 L6 L7 L8 L9 L10 L11 L12 BOTTOM",
        ),
    ] {
        let doc = convert("pdf", &nested_figures(kind)).unwrap();
        assert_eq!(
            doc.markdown
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
            expected
        );
    }
}

#[test]
fn repeated_font_names_do_not_authorize_merging_unrelated_resources() {
    let error = convert("pdf", &nested_figures(Figures::DifferentFonts)).unwrap_err();
    assert!(error.en.contains("nested") && error.ru.contains("вложенных"));
}

#[test]
fn nested_form_cannot_drop_a_font_selection_before_do() {
    let error = convert("pdf", &nested_figures(Figures::WrapperFont)).unwrap_err();
    assert!(error.en.contains("nested") && error.ru.contains("вложенных"));
}

#[test]
fn nested_form_cannot_borrow_its_callers_line_spacing() {
    let error = convert("pdf", &nested_figures(Figures::WrapperLeading)).unwrap_err();
    assert!(error.en.contains("nested") && error.ru.contains("вложенных"));
}

#[test]
fn cyclic_form_references_fail_without_returning_a_prefix() {
    let error = convert("pdf", &nested_figures(Figures::Cycle)).unwrap_err();
    assert!(error.en.contains("PDF") && error.ru.contains("PDF"));
}

#[test]
fn shared_font_dictionary_does_not_replace_a_missing_font_selection() {
    let error = convert("pdf", &nested_figures(Figures::InheritedFont)).unwrap_err();
    assert!(error.en.contains("nested") && error.ru.contains("вложенных"));
}

#[test]
fn text_operators_outside_text_objects_are_not_transparent_wrappers() {
    for kind in [Figures::OutsideFont, Figures::OutsideLeading] {
        let error = convert("pdf", &nested_figures(kind)).unwrap_err();
        assert!(error.en.contains("nested") && error.ru.contains("вложенных"));
    }
}
