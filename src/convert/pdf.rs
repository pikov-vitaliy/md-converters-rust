use super::{MAX_MARKDOWN, Result};
use crate::locale::{Language, Message, Topic};
use flate2::read::{DeflateDecoder, ZlibDecoder};
use pdf_extract::{
    Document, Object, ObjectId, PlainTextOutput, Stream, content::Content, dictionary,
    output_doc_page,
};
use std::collections::BTreeMap;
use std::io::{self, Read};

// anymd-pdf-extract stops following Form XObjects at this depth.
const FORM_DEPTH: usize = 12;
const SMALL_FORM_BYTES: usize = 4096;
const LARGE_FORM_BYTES: usize = 1 << 20;

fn is_form(stream: &Stream) -> bool {
    stream.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Form")
}

fn identity(values: &[Object]) -> bool {
    values
        .iter()
        .map(|value| value.as_float().ok())
        .eq([1.0, 0.0, 0.0, 1.0, 0.0, 0.0].map(Some))
}

fn untransformed(form: &Stream) -> bool {
    match form.dict.get(b"Matrix") {
        Ok(matrix) => matrix.as_array().is_ok_and(|values| identity(values)),
        Err(_) => true,
    }
}

fn small_form(form: &Stream) -> Option<Content> {
    let bytes = form.get_plain_content_with_limit(SMALL_FORM_BYTES).ok()?;
    Content::decode_strict(&bytes).ok()
}

// The forms a form draws, and whether the form is a plain wrapper that can be
// bypassed: a single call in unchanged coordinates with no text operators.
// Even an empty text block may set the font or the leading before Do.
struct Link {
    children: Vec<ObjectId>,
    plain: bool,
}

fn form_link(doc: &Document, form: &Stream) -> Option<Link> {
    let resources = form
        .dict
        .get_deref(b"Resources", doc)
        .ok()?
        .as_dict()
        .ok()?;
    let objects = resources.get_deref(b"XObject", doc).ok()?.as_dict().ok()?;
    // A form above the small limit is never bypassed or joined, but the forms
    // it calls still count towards the depth. Skipping it here would hide the
    // rest of the chain and lose the innermost text without an error.
    let (content, small) = match small_form(form) {
        Some(content) => (content, true),
        None => {
            let bytes = form.get_plain_content_with_limit(LARGE_FORM_BYTES).ok()?;
            (Content::decode_strict(&bytes).ok()?, false)
        }
    };
    let mut plain = small && untransformed(form);
    let mut children = Vec::new();
    let mut calls = 0;
    let mut saves = 0;
    for op in content.operations {
        match op.operator.as_str() {
            "q" if op.operands.is_empty() => saves += 1,
            "Q" if op.operands.is_empty() && saves > 0 => saves -= 1,
            "cm" => plain &= identity(&op.operands),
            "Do" => {
                calls += 1;
                // A call that cannot be followed makes the form no wrapper, and
                // so does a called form that relies on resources of its caller.
                // The other calls of the form still count: a form that calls
                // two forms, or one form twice, is as deep as the deeper call.
                let child = match op.operands.as_slice() {
                    [name] => name
                        .as_name()
                        .ok()
                        .and_then(|name| objects.get(name).ok()?.as_reference().ok()),
                    _ => None,
                }
                .filter(|&id| {
                    doc.get_object(id)
                        .and_then(Object::as_stream)
                        .is_ok_and(is_form)
                });
                let Some(id) = child else {
                    plain = false;
                    continue;
                };
                plain &= doc
                    .get_object(id)
                    .and_then(Object::as_stream)
                    .and_then(|target| target.dict.get_deref(b"Resources", doc))
                    .and_then(Object::as_dict)
                    .is_ok();
                if !children.contains(&id) {
                    children.push(id);
                }
            }
            _ => plain = false,
        }
    }
    let plain = plain && saves == 0 && calls == 1;
    (!children.is_empty()).then_some(Link { children, plain })
}

// A terminal text fragment can be moved into the caller only when the font
// dictionary is literally the same object. Equal font names are not enough.
fn join_text(doc: &Document, parent: ObjectId, leaf: ObjectId) -> Option<Vec<u8>> {
    let text = |id, caller| {
        let form = doc.get_object(id).ok()?.as_stream().ok()?;
        if !untransformed(form) {
            return None;
        }
        let fonts = form
            .dict
            .get_deref(b"Resources", doc)
            .ok()?
            .as_dict()
            .ok()?
            .get(b"Font")
            .ok()?
            .as_reference()
            .ok()?;
        let mut content = small_form(form)?;
        if caller && content.operations.pop()?.operator != "Do" {
            return None;
        }
        // Check each stream independently. Joining must never make a leaf's
        // text rely on the caller's font or line spacing.
        let mut selected = false;
        let mut leading = false;
        let mut in_text = false;
        for op in &content.operations {
            match op.operator.as_str() {
                "cm" if identity(&op.operands) => {}
                "BT" if !in_text => in_text = true,
                "ET" if in_text => in_text = false,
                "Tm" | "Td" if in_text => {}
                "TL" if in_text => leading = true,
                "T*" if in_text && leading => {}
                "Tf" if in_text => selected = true,
                "Tj" | "TJ" if in_text && selected => {}
                _ => return None,
            }
        }
        (!in_text).then_some((fonts, content))
    };
    let (parent_fonts, mut first) = text(parent, true)?;
    let (leaf_fonts, last) = text(leaf, false)?;
    if parent_fonts != leaf_fonts {
        return None;
    }
    first.operations.extend(last.operations);
    let bytes = first.encode().ok()?;
    (bytes.len() <= SMALL_FORM_BYTES).then_some(bytes)
}

fn compact_forms(doc: &mut Document) -> Result<()> {
    let forms = doc.objects.iter().filter_map(|(&id, object)| {
        let stream = object.as_stream().ok()?;
        is_form(stream).then_some((id, stream))
    });
    if forms.clone().take(FORM_DEPTH + 1).count() <= FORM_DEPTH {
        return Ok(());
    }
    // Keep this optional pass bounded: at most 1024 forms, each read once.
    let links: BTreeMap<_, _> = forms
        .take(1024)
        .filter_map(|(id, form)| Some((id, form_link(doc, form)?)))
        .collect();
    // Independent figures are common. Only rewrite forms if a chain really
    // reaches the extractor's limit. The walk is bounded in depth, so it also
    // terminates on cycles, and each form is asked once for each length.
    fn reaches(
        links: &BTreeMap<ObjectId, Link>,
        seen: &mut BTreeMap<(ObjectId, usize), bool>,
        from: ObjectId,
        steps: usize,
    ) -> bool {
        if steps == 0 {
            return true;
        }
        let Some(link) = links.get(&from) else {
            return false;
        };
        if let Some(&known) = seen.get(&(from, steps)) {
            return known;
        }
        let found = link
            .children
            .iter()
            .any(|&child| reaches(links, seen, child, steps - 1));
        seen.insert((from, steps), found);
        found
    }
    let mut seen = BTreeMap::new();
    if !links
        .keys()
        .any(|&start| reaches(&links, &mut seen, start, FORM_DEPTH))
    {
        return Ok(());
    }
    // For each form: the form that is drawn in its place, and how many forms
    // deep the drawing still is. A form is settled after all forms it calls.
    let mut resolved: BTreeMap<ObjectId, (ObjectId, usize)> = BTreeMap::new();
    for &start in links.keys() {
        if resolved.contains_key(&start) {
            continue;
        }
        let mut path = vec![(start, 0)];
        while let Some((id, next)) = path.last_mut() {
            let id = *id;
            let link = &links[&id];
            if let Some(&child) = link.children.get(*next) {
                *next += 1;
                if path.iter().any(|&(open, _)| open == child) {
                    return Err(unreadable());
                }
                if links.contains_key(&child) && !resolved.contains_key(&child) {
                    path.push((child, 0));
                }
                continue;
            }
            path.pop();
            let settled = |child: &ObjectId| resolved.get(child).copied().unwrap_or((*child, 1));
            let deepest = link
                .children
                .iter()
                .map(settled)
                .max_by_key(|&(_, depth)| depth);
            let Some((mut target, mut depth)) = deepest else {
                continue;
            };
            let single = link.children.len() == 1;
            if single && link.plain {
                doc.objects.insert(id, Object::Reference(target));
            } else if single
                && depth == 1
                && let Some(bytes) = join_text(doc, id, target)
            {
                let stream = doc
                    .get_object_mut(id)
                    .and_then(Object::as_stream_mut)
                    .map_err(|_| unreadable())?;
                stream.set_plain_content(bytes);
                target = id;
            } else {
                depth += 1;
                target = id;
            }
            if depth > FORM_DEPTH {
                return Err(Message::new(
                    "Some PDF figures are nested too deeply to read all text. Flatten the figures and try again.",
                    "Не удалось прочитать весь текст во вложенных рисунках PDF. Упростите вложенные рисунки и повторите попытку.",
                ));
            }
            resolved.insert(id, (target, depth));
        }
    }
    Ok(())
}

// anymd-pdf-extract keeps glyph widths written as `first [w1 w2 ...]` but
// loses those written as `first last width`, the form Chromium uses. Text
// placed glyph by glyph then gets a space after every glyph. Rewrite ranges
// into lists and leave an array alone unless every entry of it is understood.
const WIDTH_RANGE: usize = 65_536;
const WIDTH_BUDGET: usize = 1_000_000;

// The new array and the number of widths in it. The font gets its own copy of
// the lists that were there already, so they count against the budget too.
fn expanded_widths(widths: &[Object], budget: usize) -> Option<(Vec<Object>, usize)> {
    let mut result = Vec::with_capacity(widths.len());
    let mut cost = 0usize;
    let mut expanded = false;
    let mut entries = widths.iter();
    while let Some(first) = entries.next() {
        let first = first.as_i64().ok()?;
        result.push(first.into());
        let count = match entries.next()? {
            Object::Array(list) => {
                result.push(list.clone().into());
                list.len()
            }
            last => {
                let width = entries.next()?;
                width.as_float().ok()?;
                let last = last.as_i64().ok()?;
                // A CID is a 16-bit code. The extractor would wrap a larger one
                // around and overwrite the widths of other glyphs.
                if first < 0 || last >= WIDTH_RANGE as i64 {
                    return None;
                }
                let count = usize::try_from(last.checked_sub(first)?.checked_add(1)?).ok()?;
                if count == 0 {
                    return None;
                }
                expanded = true;
                // Checked before the list is created.
                if count > budget.saturating_sub(cost) {
                    return None;
                }
                result.push(vec![width.clone(); count].into());
                count
            }
        };
        cost = cost.saturating_add(count);
        if cost > budget {
            return None;
        }
    }
    expanded.then_some((result, cost))
}

fn expand_width_ranges(doc: &mut Document) {
    let mut budget = WIDTH_BUDGET;
    let fonts: Vec<_> = doc
        .objects
        .iter()
        .filter_map(|(&id, object)| {
            let subtype = object
                .as_dict()
                .ok()?
                .get(b"Subtype")
                .ok()?
                .as_name()
                .ok()?;
            matches!(subtype, b"CIDFontType0" | b"CIDFontType2").then_some(id)
        })
        .collect();
    for id in fonts {
        let expanded = doc
            .get_dictionary(id)
            .and_then(|font| font.get_deref(b"W", doc))
            .and_then(Object::as_array)
            .ok()
            .and_then(|widths| expanded_widths(widths, budget));
        if let Some((widths, cost)) = expanded
            && let Ok(font) = doc.get_dictionary_mut(id)
        {
            font.set("W", widths);
            budget -= cost;
        }
    }
}

fn unreadable() -> Message {
    Message::new(
        "Could not read the PDF. Check for damage or password protection.",
        "Не удалось прочитать PDF. Проверьте целостность файла и пароль.",
    )
}

// Checking a page keeps all of its operations in memory at once: up to about
// 290 bytes for each byte of content made of one-letter operators. The reader
// process is stopped at 768 MiB, so larger content is left unchecked.
const CHECKED_PAGE_BYTES: usize = 1 << 20;

fn strict_check_applies(len: usize) -> bool {
    len <= CHECKED_PAGE_BYTES
}

// White space and delimiters end a token; `/` in front makes it a name.
fn regular(byte: u8) -> bool {
    !b"\0\t\n\x0c\r ()<>[]{}/%".contains(&byte)
}

// A comment counts as white space, but lopdf accepts one only in front of an
// operation. Blank the comments out, keeping every other byte in place. A
// percent sign inside a literal or hexadecimal string starts no comment.
// Returns None for content with an inline image: the length of its binary
// data is not known here, so nothing after `BI` can be told from a comment.
fn without_comments(content: &[u8]) -> Option<Vec<u8>> {
    let mut result = content.to_vec();
    let mut at = 0;
    while let Some(&byte) = content.get(at) {
        at += 1;
        match byte {
            b'%' => {
                at -= 1;
                while content.get(at).is_some_and(|&b| b != b'\n' && b != b'\r') {
                    result[at] = b' ';
                    at += 1;
                }
            }
            b'(' => {
                let mut depth = 1;
                while depth > 0 && at < content.len() {
                    match content[at] {
                        b'\\' => at += 1,
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {}
                    }
                    at += 1;
                }
            }
            // `<<` opens a dictionary, a single `<` a hexadecimal string.
            b'<' if content.get(at) == Some(&b'<') => at += 1,
            b'<' => {
                while content.get(at).is_some_and(|&b| b != b'>') {
                    at += 1;
                }
            }
            b'B' if content.get(at) == Some(&b'I')
                && !content.get(at + 1).is_some_and(|&b| regular(b))
                && (at < 2 || !regular(content[at - 2]) && content[at - 2] != b'/') =>
            {
                return None;
            }
            _ => {}
        }
    }
    Some(result)
}

// The extractor reads as many operations as it can parse and silently drops
// the rest of the page. A strict parse of the same bytes fails exactly then.
fn page_content_is_whole(content: &[u8]) -> bool {
    if !strict_check_applies(content.len()) || Content::decode_strict(content).is_ok() {
        return true;
    }
    match without_comments(content) {
        Some(plain) => plain != content && Content::decode_strict(&plain).is_ok(),
        None => true,
    }
}

fn inflates(mut data: impl Read) -> bool {
    io::copy(&mut data, &mut io::sink()).is_ok()
}

// A stream whose length could not be taken from the file where it stands is
// filled in after loading, and gets a direct `Length` then. Without one its
// content was never read: lopdf leaves it empty, and the page would look blank.
fn content_was_read(stream: &Stream) -> bool {
    stream.start_position.is_none() || matches!(stream.dict.get(b"Length"), Ok(Object::Integer(_)))
}

// lopdf keeps whatever a damaged Flate stream yields before the error, even
// nothing at all, and reports success. The page then looks blank or ends
// early. Decode the compressed data the way lopdf does: as zlib, and as raw
// deflate behind the two-byte header only if the zlib attempt gave it no byte
// at all. The stream is damaged when what lopdf keeps is not the whole of it.
// In front of the Flate stage only the two text encodings are followed;
// lopdf itself decodes them here, so the bytes are the ones it will inflate.
fn flate_data_is_whole(stream: &Stream) -> bool {
    let Ok(filters) = stream.filters() else {
        return true;
    };
    let Some(stage) = filters.iter().position(|&name| name == b"FlateDecode") else {
        return true;
    };
    let text = &filters[..stage];
    if !text
        .iter()
        .all(|&name| name == b"ASCII85Decode" || name == b"ASCIIHexDecode")
    {
        return true;
    }
    let decoded;
    let data = if text.is_empty() {
        &stream.content
    } else {
        let names: Vec<Object> = text
            .iter()
            .map(|&name| Object::Name(name.to_vec()))
            .collect();
        let encoded = Stream::new(dictionary! { "Filter" => names }, stream.content.clone());
        match encoded.decompressed_content() {
            Ok(bytes) => decoded = bytes,
            Err(_) => return true,
        }
        &decoded
    };
    if data.is_empty() || inflates(ZlibDecoder::new(&data[..])) {
        return true;
    }
    // Read the way lopdf reads, into a buffer of the size it reserves: a failed
    // read hands over nothing, so how much is kept depends on the reads made.
    let mut kept = Vec::with_capacity(data.len().saturating_mul(2));
    let _ = ZlibDecoder::new(&data[..]).read_to_end(&mut kept);
    kept.is_empty() && data.len() > 2 && inflates(DeflateDecoder::new(&data[2..]))
}

fn page_text(doc: &Document, id: ObjectId, number: u32) -> Option<String> {
    // A blank page may omit Contents. A broken reference would also appear
    // blank because lopdf silently skips missing streams when concatenating.
    let page = doc.get_dictionary(id).ok()?;
    if page.has(b"Contents") {
        match page.get_deref(b"Contents", doc).ok()? {
            Object::Stream(stream) if !content_was_read(stream) || !flate_data_is_whole(stream) => {
                return None;
            }
            Object::Stream(_) | Object::Null => {}
            Object::Array(streams) => {
                for stream in streams {
                    let stream = doc
                        .get_object(stream.as_reference().ok()?)
                        .ok()?
                        .as_stream()
                        .ok()?;
                    if !content_was_read(stream) || !flate_data_is_whole(stream) {
                        return None;
                    }
                }
            }
            _ => return None,
        }
    }
    if !page_content_is_whole(&doc.get_page_content(id)) {
        return None;
    }
    let mut text = String::new();
    output_doc_page(doc, &mut PlainTextOutput::new(&mut text), number).ok()?;
    Some(text)
}

fn read_pages(data: &[u8], language: Language) -> Result<(String, usize)> {
    let mut doc = Document::load_mem(data).map_err(|_| unreadable())?;
    if doc.is_encrypted() {
        doc.decrypt("").map_err(|_| unreadable())?;
    }
    expand_width_ranges(&mut doc);
    compact_forms(&mut doc)?;
    // The crate's convenience function treats a page error as end of file.
    // Check the page tree and read each page explicitly to avoid partial output.
    let pages = doc.get_pages();
    let declared = doc
        .catalog()
        .and_then(|catalog| catalog.get_deref(b"Pages", &doc))
        .and_then(Object::as_dict)
        .and_then(|tree| tree.get_deref(b"Count", &doc))
        .and_then(Object::as_i64)
        .map_err(|_| unreadable())?;
    if declared != pages.len() as i64 || pages.is_empty() {
        return Err(unreadable());
    }
    let mut content = String::new();
    let mut blank = 0;
    for (number, id) in pages {
        let page = page_text(&doc, id, number).ok_or_else(|| {
            Message::new(
                format!("Could not read page {number} of the PDF. Check the file for damage."),
                format!("Не удалось прочитать страницу {number} PDF. Проверьте целостность файла."),
            )
        })?;
        let text = page.trim();
        if text.is_empty() {
            blank += 1;
            continue;
        }
        if !content.is_empty() {
            content.push_str("\n\n");
        }
        if declared > 1 {
            let label = language.pick("Page", "Страница");
            content.push_str(&format!("## {label} {number}\n\n"));
        }
        content.push_str(&text.replace('\u{c}', "\n\n"));
        if content.len() > MAX_MARKDOWN {
            return Err(Message::new(
                "The result exceeds 6 MiB. Split the document into smaller parts.",
                "Результат больше 6 МиБ. Разделите документ на части.",
            )
            .help(Topic::Limits));
        }
    }
    Ok((content, blank))
}

pub(super) fn convert(
    data: &[u8],
    notices: &mut Vec<Message>,
    language: Language,
) -> Result<String> {
    // Some malformed page dictionaries cause the extractor to panic. Discard
    // the entire parser state before exposing any text to the caller.
    let (content, blank) =
        std::panic::catch_unwind(|| read_pages(data, language)).map_err(|_| unreadable())??;
    if content.is_empty() {
        return Err(Message::new(
            "No text was found in the PDF. For scans, run optical character recognition (OCR) first.",
            "В PDF не найден текст. Для скана сначала распознайте текст (OCR).",
        ));
    }
    if blank > 0 {
        notices.push(Message::new(
            format!("Pages without text: {blank}. Scans require OCR."),
            format!("Страниц без текста: {blank}. Для сканов требуется OCR."),
        ));
    }
    notices.push(Message::new(
        "Check the reading order in PDF columns and tables.",
        "Проверьте порядок строк в колонках и таблицах PDF.",
    ));
    Ok(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real(value: f32) -> Object {
        Object::Real(value)
    }

    #[test]
    fn width_ranges_become_lists() {
        let mixed: Vec<Object> = vec![
            1.into(),
            vec![500.into()].into(),
            2.into(),
            3.into(),
            500.into(),
            4.into(),
            5.into(),
            real(499.5),
        ];
        let lists: Vec<Object> = vec![
            1.into(),
            vec![500.into()].into(),
            2.into(),
            vec![500.into(), 500.into()].into(),
            4.into(),
            vec![real(499.5), real(499.5)].into(),
        ];
        // причина: изменилось требование. Раньше второе число было числом добавленных
        // ширин (4); теперь это все ширины нового массива вместе со списком, который
        // в нём уже был (5): шрифт получает свою копию и этого списка.
        assert_eq!(
            expanded_widths(&mixed, WIDTH_BUDGET),
            Some((lists.clone(), 5))
        );
        assert_eq!(expanded_widths(&mixed, 5), Some((lists, 5)));
        // A budget that is one value short leaves the whole array alone.
        assert_eq!(expanded_widths(&mixed, 4), None);

        let untouched: [Vec<Object>; 6] = [
            vec![
                1.into(),
                3.into(),
                500.into(),
                7.into(),
                Object::string_literal("x"),
            ],
            vec![5.into(), 1.into(), 500.into()],
            vec![0.into(), 70000.into(), 500.into()],
            vec![1.into(), 3.into()],
            vec![1.into(), 3.into(), Object::Reference((9, 0))],
            vec![1.into(), vec![500.into()].into()],
        ];
        for widths in untouched {
            assert_eq!(expanded_widths(&widths, WIDTH_BUDGET), None);
        }
        let widest: Vec<Object> = vec![0.into(), 65_535.into(), 500.into()];
        let (expanded, added) = expanded_widths(&widest, WIDTH_BUDGET).unwrap();
        assert_eq!(added, 65_536);
        assert_eq!(expanded[1].as_array().unwrap().len(), 65_536);
    }

    #[test]
    fn comments_are_blanked_outside_strings() {
        let plain = |content: &[u8]| without_comments(content).map(String::from_utf8);
        let text = |expected: &str| Some(Ok(expected.to_owned()));
        assert_eq!(plain(b"1 % width\nw"), text("1        \nw"));
        assert_eq!(plain(b"1 % width\r\nw % end"), text("1        \r\nw      "));
        assert_eq!(
            plain(b"(100% sure) Tj % note\nET"),
            text("(100% sure) Tj       \nET")
        );
        assert_eq!(plain(b"<25> Tj"), text("<25> Tj"));
        assert_eq!(plain(b"<41 % x\n42> Tj % y"), text("<41 % x\n42> Tj    "));
        assert_eq!(
            plain(b"/P << /A 1 % c\n/B <</C 2>> >> DP"),
            text("/P << /A 1    \n/B <</C 2>> >> DP")
        );
        assert_eq!(
            plain(b"(a \\) % b (c) % d) Tj"),
            text("(a \\) % b (c) % d) Tj")
        );
        assert_eq!(plain(b"<< /A (%) >> % x"), text("<< /A (%) >>    "));
        assert_eq!(
            plain(b"/BI gs (BI ) Tj % BI \nBIx xBI"),
            text("/BI gs (BI ) Tj      \nBIx xBI")
        );
        assert_eq!(plain(b"q BI /W 1 ID x EI Q"), None);
        assert_eq!(plain(b"BI\n/W 1 ID x EI"), None);
        assert_eq!(plain(b"q\nBI"), None);
        assert_eq!(plain(b"(x) Tj BI/W 1/H 1 ID x EI"), None);
        assert_eq!(plain(b"[(x)] TJ\rBI\r/W 1"), None);
    }

    #[test]
    fn only_pages_up_to_one_mebibyte_are_checked() {
        assert!(strict_check_applies(1024 * 1024));
        assert!(!strict_check_applies(1024 * 1024 + 1));
    }
}
