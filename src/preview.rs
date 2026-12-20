//! Предпросмотр всегда пассивный. Документ не может открывать ссылки и загружать картинки.
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, html};

pub const MAX_PREVIEW: usize = 160_000;

pub fn excerpt(markdown: &str) -> &str {
    &markdown[..markdown.floor_char_boundary(MAX_PREVIEW.min(markdown.len()))]
}

pub fn render(markdown: &str) -> String {
    // Без сносок разбор принимает короткое определение `[^1]: текст` за определение
    // ссылки и не показывает его.
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES;
    let events = Parser::new_ext(excerpt(markdown), options)
        .flat_map(|event| {
            let one = |event| [Some(event), None, None];
            match event {
                Event::Html(t) | Event::InlineHtml(t) => {
                    if matches!(t.as_ref(), "<br>" | "<br/>" | "<br />") {
                        one(Event::HardBreak)
                    } else {
                        one(Event::Text(t))
                    }
                }
                Event::Start(Tag::Image { .. } | Tag::Link { .. })
                | Event::End(TagEnd::Image | TagEnd::Link) => [None, None, None],
                // Сноски показываются так, как записаны в Markdown. Штатная разметка
                // ставит метку из документа в атрибут id, а страница окна ищет свои
                // элементы по id; кроме того, она нумерует определения по порядку
                // появления, а не по метке.
                Event::FootnoteReference(label) => one(Event::Text(format!("[^{label}]").into())),
                Event::Start(Tag::FootnoteDefinition(label)) => [
                    Some(Event::Html(
                        r#"<div class="footnote-definition"><span class="footnote-definition-label">"#
                            .into(),
                    )),
                    Some(Event::Text(format!("[^{label}]").into())),
                    Some(Event::Html("</span>".into())),
                ],
                Event::End(TagEnd::FootnoteDefinition) => one(Event::Html("</div>\n".into())),
                other => one(other),
            }
        })
        .flatten();
    let mut html = String::new();
    html::push_html(&mut html, events);
    html
}
