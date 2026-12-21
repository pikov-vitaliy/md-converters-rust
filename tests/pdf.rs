//! Small, deterministic PDFs with no external font or file dependencies.
use flate2::{
    Compression,
    read::{DeflateDecoder, ZlibDecoder},
    write::ZlibEncoder,
};
use md_converters_rust::convert::{convert, convert_with_language};
use md_converters_rust::locale::Language;
use pdf_extract::{Document, Object, ObjectId, Stream, content::Content, dictionary};
use std::io::{Read, Write};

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
    let filler: Vec<Object> = vec![0.into(), 65_535.into(), Object::Integer(500)];
    digits_among_other_fonts(widths, indirect, fillers, filler)
}

// The same page with `fillers` more fonts in the document, each with the given `/W`.
fn digits_among_other_fonts(
    widths: Vec<Object>,
    indirect: bool,
    fillers: usize,
    filler: Vec<Object>,
) -> Vec<u8> {
    fixture(&[""], |doc, root, _, pages| {
        for _ in 0..fillers {
            doc.add_object(dictionary! {
                "Type" => "Font", "Subtype" => "CIDFontType0", "BaseFont" => "Filler",
                "W" => filler.clone(),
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
    padded(&nested_figures(Figures::Labels), form, size, true)
}

// Without its label the form only calls the next one.
fn padded(figures: &[u8], form: usize, size: usize, keep_label: bool) -> Vec<u8> {
    let mut doc = Document::load_mem(figures).unwrap();
    let label = format!("(L{form}) Tj ET\n");
    let mut found = 0;
    for object in doc.objects.values_mut() {
        if let Ok(stream) = object.as_stream_mut()
            && let Ok(text) = String::from_utf8(stream.content.clone())
            && text.contains(&label)
        {
            let text = if keep_label {
                text.as_str()
            } else {
                "/Next Do"
            };
            let padding = " ".repeat(size - text.len());
            let padded = match text.split_once(&label) {
                Some((before, after)) => format!("{before}{label}{padding}{after}"),
                None => format!("{padding}{text}"),
            };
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

#[test]
fn large_form_always_counts_as_a_level() {
    // Twelve labelled forms that cannot be joined are as deep as the
    // extractor follows. A small form on top that only calls the next one is
    // bypassed. A large one is followed but never bypassed, so the chain is
    // one level too deep and is refused instead of losing the last label.
    let labels = nested_figures(Figures::DifferentFonts);
    for size in [8, 4096] {
        let doc = convert("pdf", &padded(&labels, 0, size, false)).unwrap();
        assert_eq!(
            doc.markdown
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
            "TOP L1 L2 L3 L4 L5 L6 L7 L8 L9 L10 L11 L12 BOTTOM",
            "form of {size} bytes"
        );
    }
    for size in [4097, 1 << 20] {
        let error = convert("pdf", &padded(&labels, 0, size, false)).unwrap_err();
        assert_eq!(
            error.ru,
            "Не удалось прочитать весь текст во вложенных рисунках PDF. \
             Упростите вложенные рисунки и повторите попытку.",
            "form of {size} bytes"
        );
    }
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
    let last_of_three: &[&[u8]] = &[
        b"BT /F1 12 Tf 32 720 Td (Line one) Tj ET",
        b"BT /F1 12 Tf 32 700 Td (Line two) Tj ET",
        b"BT /F1 12 Tf 32 680 Td (Line three) Tj (((( >>>> ]]]] ET",
    ];
    let trailing_operands: &[&[u8]] = &[b"BT /F1 12 Tf 32 720 Td (Line one) Tj ET 1 0 0"];
    for streams in [single, first_of_three, last_of_three, trailing_operands] {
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

const LINE_ONE: &[u8] = b"BT /F1 12 Tf 32 720 Td (Line one) Tj ET\n";
const LINE_TWO: &[u8] = b"BT /F1 12 Tf 32 700 Td (Line two) Tj ET\n";
const LINE_THREE: &[u8] = b"BT /F1 12 Tf 32 680 Td (Line three) Tj ET\n";
const LINE_FOUR: &[u8] = b"BT /F1 12 Tf 32 660 Td (Line four) Tj ET\n";

fn zlib(data: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data).unwrap();
    encoder.finish().unwrap()
}

// A compressed stream that decodes to its first part and then breaks: the
// encoder is flushed after that part, and the bytes behind that point are
// overwritten.
fn zlib_broken_after(first: &[u8], rest: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(first).unwrap();
    encoder.flush().unwrap();
    let whole = encoder.get_ref().len();
    encoder.write_all(rest).unwrap();
    let mut bytes = encoder.finish().unwrap();
    bytes[whole..].fill(0xff);
    bytes
}

fn inflates(mut reader: impl Read) -> bool {
    reader.read_to_end(&mut Vec::new()).is_ok()
}

fn ascii85(data: &[u8]) -> Vec<u8> {
    let mut text = Vec::new();
    for group in data.chunks(4) {
        let mut bytes = [0; 4];
        bytes[..group.len()].copy_from_slice(group);
        let mut value = u32::from_be_bytes(bytes);
        let mut digits = [0; 5];
        for digit in digits.iter_mut().rev() {
            *digit = b'!' + (value % 85) as u8;
            value /= 85;
        }
        text.extend_from_slice(&digits[..group.len() + 1]);
    }
    text.extend_from_slice(b"~>");
    text
}

fn ascii_hex(data: &[u8]) -> Vec<u8> {
    let mut text: Vec<u8> = data
        .iter()
        .flat_map(|byte| format!("{byte:02X}").into_bytes())
        .collect();
    text.push(b'>');
    text
}

#[derive(Clone, Copy, Debug)]
enum Filter {
    Name,
    List,
    Ascii85,
    AsciiHex,
}

fn compressed(doc: &mut Document, filter: Filter, data: Vec<u8>) -> Object {
    let stream = match filter {
        Filter::Name => Stream::new(dictionary! { "Filter" => "FlateDecode" }, data),
        Filter::List => Stream::new(
            dictionary! { "Filter" => vec![Object::Name(b"FlateDecode".to_vec())] },
            data,
        ),
        Filter::Ascii85 => Stream::new(
            dictionary! {
                "Filter" => vec![
                    Object::Name(b"ASCII85Decode".to_vec()),
                    Object::Name(b"FlateDecode".to_vec()),
                ],
            },
            ascii85(&data),
        ),
        Filter::AsciiHex => Stream::new(
            dictionary! {
                "Filter" => vec![
                    Object::Name(b"ASCIIHexDecode".to_vec()),
                    Object::Name(b"FlateDecode".to_vec()),
                ],
            },
            ascii_hex(&data),
        ),
    };
    doc.add_object(stream).into()
}

// Three pages. The second one has either one compressed stream, or the same
// stream between two whole ones. `data` is the compressed content of that
// stream; whole, it holds the second and the third line.
fn compressed_middle_page(filter: Filter, neighbours: bool, data: Vec<u8>) -> Vec<u8> {
    fixture(&["First", "Middle", "Last"], |doc, _, _, pages| {
        let contents = if neighbours {
            let first = compressed(doc, filter, zlib(LINE_ONE));
            let middle = compressed(doc, filter, data);
            let last = compressed(doc, filter, zlib(LINE_FOUR));
            Object::Array(vec![first, middle, last])
        } else {
            compressed(doc, filter, data)
        };
        doc.get_dictionary_mut(pages[1])
            .unwrap()
            .set("Contents", contents);
    })
}

#[test]
fn damaged_compressed_page_content_is_not_reported_as_readable() {
    // Any prefix of the drawing operations is valid content on its own, so
    // the part lopdf decodes before the damage cannot give the damage away.
    let drawing = b"q Q ".repeat(4096);
    let lines = [LINE_TWO, LINE_THREE].concat();
    let whole = zlib(&[&drawing[..], &lines].concat());
    let broken = zlib_broken_after(&drawing, &lines);
    let zeroed = vec![0; whole.len()];
    // Neither attempt lopdf makes can decode the damaged data to the end.
    for damaged in [&broken, &zeroed] {
        assert!(inflates(ZlibDecoder::new(&whole[..])));
        assert!(!inflates(ZlibDecoder::new(&damaged[..])));
        assert!(!inflates(DeflateDecoder::new(&damaged[2..])));
    }
    for filter in [
        Filter::Name,
        Filter::List,
        Filter::Ascii85,
        Filter::AsciiHex,
    ] {
        for neighbours in [true, false] {
            let case = format!("{filter:?}, neighbours: {neighbours}");
            let bytes = compressed_middle_page(filter, neighbours, whole.clone());
            let markdown = convert("pdf", &bytes).unwrap().markdown;
            let page = if neighbours {
                "Line one\n\nLine two\n\nLine three\n\nLine four"
            } else {
                "Line two\n\nLine three"
            };
            assert_eq!(
                markdown,
                format!("## Page 1\n\nFirst\n\n## Page 2\n\n{page}\n\n## Page 3\n\nLast\n"),
                "{case}"
            );
            for damaged in [&broken, &zeroed] {
                let bytes = compressed_middle_page(filter, neighbours, damaged.clone());
                // What lopdf makes of the page is valid content, so only a
                // check of the compressed data itself can notice the damage.
                let doc = Document::load_mem(&bytes).unwrap();
                let content = doc.get_page_content(doc.get_pages()[&2]);
                assert!(Content::decode_strict(&content).is_ok(), "{case}");
                let text = String::from_utf8(content).unwrap();
                assert!(!text.contains("Line t"), "{case}");
                // lopdf keeps what it decoded before the damage, if anything.
                assert_eq!(text.contains("q Q q Q"), damaged == &broken, "{case}");
                let error = convert("pdf", &bytes).unwrap_err();
                assert_eq!(
                    error.ru, "Не удалось прочитать страницу 2 PDF. Проверьте целостность файла.",
                    "{case}"
                );
            }
        }
    }
}

#[test]
fn unusual_but_whole_compressed_content_is_read() {
    let blank = "## Page 1\n\nFirst\n\n## Page 3\n\nLast\n";
    let full = "## Page 1\n\nFirst\n\n## Page 2\n\nLine two\n\n## Page 3\n\nLast\n";
    // Only the checksum at the end is wrong; every byte of text is there.
    let mut checksum = zlib(LINE_TWO);
    let end = checksum.len() - 1;
    checksum[end] ^= 0xff;
    assert!(!inflates(ZlibDecoder::new(&checksum[..])));
    assert!(inflates(DeflateDecoder::new(&checksum[2..])));
    for filter in [
        Filter::Name,
        Filter::List,
        Filter::Ascii85,
        Filter::AsciiHex,
    ] {
        for (data, expected) in [
            (zlib(b""), blank),
            (Vec::new(), blank),
            (checksum.clone(), full),
        ] {
            let bytes = compressed_middle_page(filter, false, data);
            let result = convert("pdf", &bytes).unwrap();
            assert_eq!(result.markdown, expected, "{filter:?}");
        }
    }
    // Hexadecimal data that is empty before the end mark, alone and in front
    // of the compression stage.
    for names in [&["ASCIIHexDecode"][..], &["ASCIIHexDecode", "FlateDecode"]] {
        let bytes = fixture(&["First", "Middle", "Last"], |doc, _, _, pages| {
            let filters: Vec<Object> = names.iter().map(|&name| name.into()).collect();
            let stream = Stream::new(dictionary! { "Filter" => filters }, b"   >".to_vec());
            let id = doc.add_object(stream);
            doc.get_dictionary_mut(pages[1])
                .unwrap()
                .set("Contents", id);
        });
        assert_eq!(convert("pdf", &bytes).unwrap().markdown, blank);
    }
}

const PAGE_2_RU: &str = "Не удалось прочитать страницу 2 PDF. Проверьте целостность файла.";

#[test]
fn wrong_checksum_of_a_long_stream_is_not_reported_as_readable() {
    // Only the checksum at the end is wrong. lopdf retries the data as raw
    // deflate only if the first attempt gave it nothing; of a longer stream it
    // keeps the part read before the error, without the last line.
    let content = [&b"q Q ".repeat(1024)[..], LINE_TWO].concat();
    let mut checksum = zlib(&content);
    let end = checksum.len() - 1;
    checksum[end] ^= 0xff;
    assert!(!inflates(ZlibDecoder::new(&checksum[..])));
    assert!(inflates(DeflateDecoder::new(&checksum[2..])));
    for filter in [Filter::Name, Filter::Ascii85, Filter::AsciiHex] {
        for neighbours in [true, false] {
            let bytes = compressed_middle_page(filter, neighbours, checksum.clone());
            let doc = Document::load_mem(&bytes).unwrap();
            let kept = doc.get_page_content(doc.get_pages()[&2]);
            assert!(kept.len() < content.len(), "{filter:?}");
            assert!(!String::from_utf8(kept).unwrap().contains("Line two"));
            let error = convert("pdf", &bytes).unwrap_err();
            assert_eq!(error.ru, PAGE_2_RU, "{filter:?}, neighbours: {neighbours}");
        }
    }
    // The same stream with its checksum in place is read.
    let bytes = compressed_middle_page(Filter::Name, false, zlib(&content));
    assert_eq!(
        convert("pdf", &bytes).unwrap().markdown,
        "## Page 1\n\nFirst\n\n## Page 2\n\nLine two\n\n## Page 3\n\nLast\n"
    );
}

// A PDF written by hand: object N is `bodies[N - 1]`.
fn raw_pdf(bodies: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let start = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", bodies.len() + 1).as_bytes(),
    );
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n",
            bodies.len() + 1
        )
        .as_bytes(),
    );
    out
}

// Two pages; the stream of the second one has the given dictionary, where `{len}`
// stands for the length of its content.
fn two_pages(second: &str) -> Vec<u8> {
    let text = |label: &str| format!("BT /F1 12 Tf 32 720 Td ({label}) Tj ET");
    let first = text("First");
    let middle = text("Second");
    raw_pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 /MediaBox [0 0 595 842] /Resources << /Font << /F1 7 0 R >> >> >>".into(),
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>".into(),
        format!("<< /Length {} >>\nstream\n{first}\nendstream", first.len()),
        "<< /Type /Page /Parent 2 0 R /Contents 6 0 R >>".into(),
        format!(
            "<< {} >>\nstream\n{middle}\nendstream",
            second.replace("{len}", &middle.len().to_string())
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        // The length of the second stream, for a dictionary that refers to it.
        format!("{}", middle.len()),
    ])
}

#[test]
fn stream_without_a_usable_length_is_not_a_blank_page() {
    let whole = "## Page 1\n\nFirst\n\n## Page 2\n\nSecond\n";
    // A length written in the dictionary or kept in another object is usual.
    for length in ["/Length {len}", "/Length 8 0 R"] {
        let bytes = two_pages(length);
        let doc = Document::load_mem(&bytes).unwrap();
        let stream = doc.get_object((6, 0)).unwrap().as_stream().unwrap();
        assert!(stream.start_position.is_none(), "{length}");
        assert_eq!(convert("pdf", &bytes).unwrap().markdown, whole, "{length}");
    }
    // A length written as a real number is read by lopdf only after the rest of the
    // file: the stream is filled in later and keeps the place it started at.
    let late = two_pages("/Length {len}.0");
    let doc = Document::load_mem(&late).unwrap();
    let stream = doc.get_object((6, 0)).unwrap().as_stream().unwrap();
    assert!(stream.start_position.is_some());
    assert_eq!(stream.content, b"BT /F1 12 Tf 32 720 Td (Second) Tj ET");
    assert_eq!(convert("pdf", &late).unwrap().markdown, whole);
    // No length, or a reference to an object the file does not have: lopdf
    // leaves the content empty, and the page used to be counted as a scan.
    for length in ["", "/Length 9 0 R"] {
        let error = convert("pdf", &two_pages(length)).unwrap_err();
        assert_eq!(error.ru, PAGE_2_RU, "{length}");
    }
    // A stream that really is empty is a blank page, as before.
    let doc = convert("pdf", &middle_page(&[b""])).unwrap();
    assert_eq!(doc.markdown, "## Page 1\n\nFirst\n\n## Page 3\n\nLast\n");
}

#[test]
fn width_ranges_keep_single_codes_and_leave_impossible_codes_alone() {
    // A range of one code is a range like any other.
    let single: Vec<Object> = vec![
        1.into(),
        1.into(),
        500.into(),
        2.into(),
        5.into(),
        500.into(),
    ];
    let bytes = digits_in_a_composite_font(single, false, 0);
    assert_eq!(convert("pdf", &bytes).unwrap().markdown, "352413\n");
    // A CID has 16 bits. A range beyond that would be wrapped around by the
    // extractor and replace the widths of codes 1 to 5, so the array is left
    // as it is and the list in it keeps the digits together.
    for (first, last) in [
        (4_294_967_297_i64, 4_294_967_301_i64),
        (65_534, 65_536),
        (-2, 3),
    ] {
        let beyond: Vec<Object> = vec![
            1.into(),
            vec![500.into(); 5].into(),
            first.into(),
            last.into(),
            0.into(),
        ];
        let bytes = digits_in_a_composite_font(beyond, false, 0);
        assert_eq!(
            convert("pdf", &bytes).unwrap().markdown,
            "352413\n",
            "{first} to {last}"
        );
    }
    // The last code of the range is 65 535: that range is expanded.
    let edge: Vec<Object> = vec![
        1.into(),
        5.into(),
        500.into(),
        65_535.into(),
        65_535.into(),
        0.into(),
    ];
    let bytes = digits_in_a_composite_font(edge, false, 0);
    assert_eq!(convert("pdf", &bytes).unwrap().markdown, "352413\n");
}

#[test]
fn width_lists_copied_into_a_font_count_against_the_budget() {
    // Each filler font holds a list of 60 000 widths and a range of one code.
    // Expanding the range gives the font its own copy of the list, so sixteen
    // fillers take 960 016 of the 1 000 000 widths, and a font that needs
    // 40 005 more is read as before.
    let filler = || -> Vec<Object> {
        vec![
            10.into(),
            vec![500.into(); 60_000].into(),
            60_010.into(),
            60_010.into(),
            500.into(),
        ]
    };
    let ranges = || -> Vec<Object> {
        vec![
            1.into(),
            5.into(),
            500.into(),
            6.into(),
            40_005.into(),
            500.into(),
        ]
    };
    let fits = digits_among_other_fonts(ranges(), false, 15, filler());
    assert_eq!(convert("pdf", &fits).unwrap().markdown, "352413\n");
    let exceeds = digits_among_other_fonts(ranges(), false, 16, filler());
    assert_eq!(convert("pdf", &exceeds).unwrap().markdown, "3 5 2 4 1 3\n");
}

// Changes the content of the form that prints the given label.
fn with_form(figures: &[u8], form: usize, change: impl Fn(&mut Stream, String)) -> Vec<u8> {
    let mut doc = Document::load_mem(figures).unwrap();
    let label = format!("(L{form}) Tj ET\n");
    let mut found = 0;
    for object in doc.objects.values_mut() {
        if let Ok(stream) = object.as_stream_mut()
            && let Ok(text) = String::from_utf8(stream.content.clone())
            && text.contains(&label)
        {
            change(stream, text);
            found += 1;
        }
    }
    assert_eq!(found, 1);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

fn words(markdown: &str) -> String {
    markdown.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn compressed_form_is_measured_by_its_decoded_size() {
    // 4142 bytes of content that take far less room in the file.
    let figures = padded_figures(0, 4142);
    let bytes = with_form(&figures, 0, |stream, _| {
        stream.compress().unwrap();
        assert!(stream.content.len() < 200, "{}", stream.content.len());
        assert!(stream.dict.has(b"Filter"));
    });
    assert_eq!(
        words(&convert("pdf", &bytes).unwrap().markdown),
        "TOP L0 L1 L2 L3 L4 L5 L6 L7 L8 L9 L10 L11 L12 BOTTOM"
    );
}

#[test]
fn form_that_calls_a_form_twice_does_not_hide_the_rest_of_the_chain() {
    let twice = |figures: &[u8], size: usize| {
        with_form(figures, 0, |stream, text| {
            let text = text.replace("/Next Do", "/Next Do /Next Do");
            let padding = " ".repeat(size.saturating_sub(text.len()));
            stream.set_plain_content(format!("{padding}{text}").into_bytes());
        })
    };
    let all = "L1 L2 L3 L4 L5 L6 L7 L8 L9 L10 L11 L12";
    // A wrapper that draws the next figure twice is not replaced by that figure.
    let mut doc = Document::load_mem(&nested_figures(Figures::Wrappers)).unwrap();
    let wrapper = doc
        .objects
        .values_mut()
        .filter_map(|object| object.as_stream_mut().ok())
        .find(|stream| stream.content == b"/Next Do")
        .unwrap();
    wrapper.set_plain_content(b"/Next Do /Next Do".to_vec());
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    assert_eq!(
        words(&convert("pdf", &bytes).unwrap().markdown),
        "TOP L12L12 BOTTOM"
    );
    // Labels that can be joined: the chain gets shorter and both calls show
    // every label, whether the calling form is small or large.
    for size in [0, 4100] {
        let bytes = twice(&nested_figures(Figures::Labels), size);
        assert_eq!(
            words(&convert("pdf", &bytes).unwrap().markdown),
            format!("TOP L0 {all} {all} BOTTOM"),
            "form of {size} bytes"
        );
    }
    // Labels that cannot be joined: thirteen forms deep is one more than the
    // extractor follows, and the last label must not be dropped silently.
    for size in [0, 4100] {
        let bytes = twice(&nested_figures(Figures::DifferentFonts), size);
        let error = convert("pdf", &bytes).unwrap_err();
        assert_eq!(
            error.ru,
            "Не удалось прочитать весь текст во вложенных рисунках PDF. \
             Упростите вложенные рисунки и повторите попытку.",
            "form of {size} bytes"
        );
    }
}

#[test]
fn form_that_calls_two_forms_is_as_deep_as_the_deeper_one() {
    // The first form draws a short side figure and then the long chain.
    let branch = |figures: &[u8]| {
        let mut doc = Document::load_mem(figures).unwrap();
        let side = doc.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject", "Subtype" => "Form",
                "BBox" => vec![0.into(), 0.into(), 500.into(), 700.into()],
                "Resources" => dictionary! {},
            },
            b"q Q".to_vec(),
        ));
        let mut found = 0;
        for object in doc.objects.values_mut() {
            if let Ok(stream) = object.as_stream_mut()
                && let Ok(text) = String::from_utf8(stream.content.clone())
                && text.contains("(L0) Tj ET\n")
            {
                let resources = stream.dict.get_mut(b"Resources").unwrap();
                let objects = resources
                    .as_dict_mut()
                    .unwrap()
                    .get_mut(b"XObject")
                    .unwrap()
                    .as_dict_mut()
                    .unwrap();
                objects.set("Side", side);
                stream
                    .set_plain_content(text.replace("/Next Do", "/Side Do /Next Do").into_bytes());
                found += 1;
            }
        }
        assert_eq!(found, 1);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).unwrap();
        bytes
    };
    let bytes = branch(&nested_figures(Figures::Labels));
    assert_eq!(
        words(&convert("pdf", &bytes).unwrap().markdown),
        "TOP L0 L1 L2 L3 L4 L5 L6 L7 L8 L9 L10 L11 L12 BOTTOM"
    );
    let error = convert("pdf", &branch(&nested_figures(Figures::DifferentFonts))).unwrap_err();
    assert!(error.en.contains("nested") && error.ru.contains("вложенных"));
}
