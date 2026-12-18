//! Предпросмотр всегда пассивный. Документ не может открывать ссылки и загружать картинки.
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, html};

pub const MAX_PREVIEW: usize = 160_000;

pub fn excerpt(markdown: &str) -> &str {
    &markdown[..markdown.floor_char_boundary(MAX_PREVIEW.min(markdown.len()))]
}

pub fn render(markdown: &str) -> String {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let events = Parser::new_ext(excerpt(markdown), options).filter_map(|event| match event {
        Event::Html(t) | Event::InlineHtml(t) => {
            if matches!(t.as_ref(), "<br>" | "<br/>" | "<br />") {
                Some(Event::HardBreak)
            } else {
                Some(Event::Text(t))
            }
        }
        Event::Start(Tag::Image { .. } | Tag::Link { .. })
        | Event::End(TagEnd::Image | TagEnd::Link) => None,
        other => Some(other),
    });
    let mut html = String::new();
    html::push_html(&mut html, events);
    html
}
