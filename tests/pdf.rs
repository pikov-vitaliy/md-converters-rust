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

// Chromium (Skia/PDF) writes glyph widths as `first last width` ranges.
fn digits_in_a_composite_font(widths: Vec<Object>, indirect: bool, fillers: usize) -> Vec<u8> {
    fixture(&[""], |doc, root, _, pages| {
        for _ in 0..fillers {
            doc.add_object(dictionary! {
                "Type" => "Font", "Subtype" => "CIDFontType0", "BaseFont" => "Filler",
                "W" => vec![0.into(), 65_535.into(), Object::Integer(500)],
            });
        }
        let widths = if indirect {
            Object::Reference(doc.add_object(widths))
        } else {
            widths.into()
        };
        let map = b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap
            /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def
            /CMapName /Test def /CMapType 2 def
            1 begincodespacerange <0000> <FFFF> endcodespacerange
            5 beginbfchar <0001> <0031> <0002> <0032> <0003> <0033>
            <0004> <0034> <0005> <0035> endbfchar
            endcmap CMapName currentdict /CMap defineresource pop end end";
        let mapping = doc.add_object(Stream::new(dictionary! {}, map.to_vec()));
        let descriptor = doc.add_object(dictionary! {
            "Type" => "FontDescriptor", "FontName" => "Test", "Flags" => 4,
            "FontBBox" => vec![0.into(), 0.into(), 1000.into(), 1000.into()],
            "ItalicAngle" => 0, "Ascent" => 800, "Descent" => -200,
            "CapHeight" => 700, "StemV" => 80,
        });
        let descendant = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "CIDFontType2", "BaseFont" => "Test",
            "CIDSystemInfo" => dictionary! {
                "Registry" => Object::string_literal("Adobe"),
                "Ordering" => Object::string_literal("Identity"),
                "Supplement" => 0,
            },
            "FontDescriptor" => descriptor, "DW" => 0, "W" => widths,
        });
        let font = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type0", "BaseFont" => "Test",
            "Encoding" => "Identity-H",
            "DescendantFonts" => vec![Object::Reference(descendant)],
            "ToUnicode" => mapping,
        });
        // Every code is followed by one more glyph placed exactly one glyph
        // width further, so a lost width for any code shows up as a space.
        let body = b"BT /F2 10 Tf 32 720 Td <0003> Tj 5 0 Td <0005> Tj 5 0 Td <0002> Tj \
            5 0 Td <0004> Tj 5 0 Td <0001> Tj 5 0 Td <0003> Tj ET";
        let id = doc.add_object(Stream::new(dictionary! {}, body.to_vec()));
        doc.get_dictionary_mut(pages[0])
            .unwrap()
            .set("Contents", id);
        doc.get_dictionary_mut(root).unwrap().set(
            "Resources",
            dictionary! { "Font" => dictionary! { "F2" => font } },
        );
    })
}

#[test]
fn chromium_style_width_ranges_do_not_split_digits() {
    let list: Vec<Object> = vec![1.into(), vec![500.into(); 5].into()];
    let ranges: Vec<Object> = vec![
        1.into(),
        vec![500.into()].into(),
        2.into(),
        3.into(),
        500.into(),
        4.into(),
        5.into(),
        Object::Real(499.5),
    ];
    for (widths, indirect) in [(list, false), (ranges.clone(), false), (ranges, true)] {
        let bytes = digits_in_a_composite_font(widths, indirect, 0);
        assert_eq!(convert("pdf", &bytes).unwrap().markdown, "352413\n");
    }
}

#[test]
fn width_ranges_are_expanded_within_a_document_budget() {
    // Each filler font takes 65 536 of the 1 000 000 widths a document may
    // gain. After fifteen of them the next range no longer fits and its font
    // is read as before.
    let range = || -> Vec<Object> { vec![1.into(), 5.into(), 500.into()] };
    let fits = digits_in_a_composite_font(range(), false, 15);
    assert_eq!(convert("pdf", &fits).unwrap().markdown, "352413\n");
    let wide = || -> Vec<Object> { vec![0.into(), 65_535.into(), 500.into()] };
    let fits = digits_in_a_composite_font(wide(), false, 14);
    assert_eq!(convert("pdf", &fits).unwrap().markdown, "352413\n");
    let exceeds = digits_in_a_composite_font(wide(), false, 15);
    assert_eq!(convert("pdf", &exceeds).unwrap().markdown, "3 5 2 4 1 3\n");
}

// Blank padding brings one nested form to the given size and changes nothing else.
fn padded_figures(form: usize, size: usize) -> Vec<u8> {
    let mut doc = Document::load_mem(&nested_figures(Figures::Labels)).unwrap();
    let label = format!("(L{form}) Tj ET\n");
    let mut found = 0;
    for object in doc.objects.values_mut() {
        if let Ok(stream) = object.as_stream_mut()
            && let Ok(text) = String::from_utf8(stream.content.clone())
            && text.contains(&label)
        {
            let padding = " ".repeat(size - text.len());
            let padded = text.replace(&label, &format!("{label}{padding}"));
            assert_eq!(padded.len(), size);
            stream.set_plain_content(padded.into_bytes());
            found += 1;
        }
    }
    assert_eq!(found, 1);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

#[test]
fn oversized_form_does_not_hide_a_nested_label() {
    // Forms up to 4096 bytes were always followed. Larger ones were not, and
    // the label at the bottom of the chain was silently lost.
    for (form, size) in [(0, 4096), (0, 4097), (5, 4097), (0, 1 << 20)] {
        let doc = convert("pdf", &padded_figures(form, size)).unwrap();
        assert_eq!(
            doc.markdown
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
            "TOP L0 L1 L2 L3 L4 L5 L6 L7 L8 L9 L10 L11 L12 BOTTOM",
            "form {form} of {size} bytes"
        );
    }
    // Text of a large innermost form cannot move into its caller, so the
    // chain stays too deep and is refused as before.
    let error = convert("pdf", &padded_figures(12, 4097)).unwrap_err();
    assert!(error.en.contains("nested") && error.ru.contains("вложенных"));
}

// Three pages; the content of the second one is replaced by the given streams.
fn middle_page(streams: &[&[u8]]) -> Vec<u8> {
    fixture(&["First", "Middle", "Last"], |doc, _, _, pages| {
        let ids: Vec<Object> = streams
            .iter()
            .map(|body| {
                doc.add_object(Stream::new(dictionary! {}, body.to_vec()))
                    .into()
            })
            .collect();
        let page = doc.get_dictionary_mut(pages[1]).unwrap();
        match ids.as_slice() {
            [single] => page.set("Contents", single.clone()),
            _ => page.set("Contents", ids),
        }
    })
}

#[test]
fn damaged_page_content_is_not_reported_as_readable() {
    let single: &[&[u8]] = &[b"BT /F1 12 Tf 32 720 Td (Line one) Tj ET (((( >>>> ]]]] \
        BT /F1 12 Tf 32 700 Td (Line two) Tj ET"];
    let first_of_three: &[&[u8]] = &[
        b"BT /F1 12 Tf 32 720 Td (Line one) Tj ET (((( >>>> ]]]]",
        b"BT /F1 12 Tf 32 700 Td (Line two) Tj ET",
        b"BT /F1 12 Tf 32 680 Td (Line three) Tj ET",
    ];
    let trailing_operands: &[&[u8]] = &[b"BT /F1 12 Tf 32 720 Td (Line one) Tj ET 1 0 0"];
    for streams in [single, first_of_three, trailing_operands] {
        let error = convert("pdf", &middle_page(streams)).unwrap_err();
        assert_eq!(
            error.ru,
            "Не удалось прочитать страницу 2 PDF. Проверьте целостность файла."
        );
        assert_eq!(
            error.en,
            "Could not read page 2 of the PDF. Check the file for damage."
        );
    }
}

#[test]
fn comments_and_split_operators_do_not_reject_a_page() {
    let page = |streams: &[&[u8]]| {
        let markdown = convert("pdf", &middle_page(streams)).unwrap().markdown;
        let (before, after) = markdown
            .strip_prefix("## Page 1\n\nFirst\n\n## Page 2\n\n")
            .and_then(|rest| rest.split_once("## Page 3\n\nLast\n"))
            .unwrap();
        assert_eq!(after, "");
        before.trim_end().to_owned()
    };
    for (streams, expected) in [
        (
            &[&b"BT /F1 12 Tf 32 720 Td (OK) Tj ET 1 % width\nw"[..]][..],
            "OK",
        ),
        (&[b"BT /F1 12 Tf 32 720 Td (OK) Tj ET\n% end"], "OK"),
        (&[b"BT /F1 12 Tf 32 720 Td (OK) Tj ET\r\n% end\r\n"], "OK"),
        (&[b"BT /F1 12 Tf 32 720 Td (100% sure) Tj ET"], "100% sure"),
        (
            &[b"BT /F1 12 Tf 32 720 Td (a \\) % b) Tj ET 1 % w\nw"],
            "a ) % b",
        ),
        (&[b"BT /F1 12 Tf 32 720 Td <25> Tj ET 1 % w\nw"], "%"),
        (
            &[b"/Span << /MCID 0 >> BDC BT /F1 12 Tf 32 720 Td (OK) Tj ET EMC 1 % w\nw"],
            "OK",
        ),
        (&[b"BT /F1 12 Tf 32 720 Td (Split)", b"Tj ET"], "Split"),
    ] {
        assert_eq!(page(streams), expected);
    }
    // Six image bytes that look like the end of the image and a comment.
    let image = b"BT /F1 12 Tf 32 720 Td (OK) Tj ET q BI /W 6 /H 1 /BPC 8 /CS /G ID A EI % EI Q";
    assert_eq!(page(&[image]), "OK");
    let with_comment = [&image[..], b" 1 % width\nw"].concat();
    assert_eq!(page(&[&with_comment]), "OK");
}

#[test]
fn oversized_page_content_is_read_as_before() {
    // Checking every operation of a page takes memory in proportion to its
    // content, so content above 1 MiB is passed to the extractor unchecked.
    let mut body = b" ".repeat(1024 * 1024);
    body.extend_from_slice(b"BT /F1 12 Tf 32 720 Td (Big) Tj ET ((((");
    let markdown = convert("pdf", &middle_page(&[&body])).unwrap().markdown;
    assert_eq!(
        markdown,
        "## Page 1\n\nFirst\n\n## Page 2\n\nBig\n\n## Page 3\n\nLast\n"
    );
}
