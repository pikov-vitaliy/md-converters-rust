//! Предпросмотр всегда пассивный. Документ не может открывать ссылки и загружать картинки.
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, html};

pub const MAX_PREVIEW: usize = 160_000;
/// Сколько вложенных цитат, списков и пунктов показывается разметкой; столько же –
/// вложенных выделений. Файл в 160 КБ может вложить 160 тысяч цитат или 20 тысяч
/// выделений, и окно с таким деревом перестаёт отвечать.
const MAX_NESTING: usize = 32;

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
    let mut nesting = Nesting::default();
    let events = Parser::new_ext(excerpt(markdown), options)
        .filter_map(|event| nesting.cap(event))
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

/// Цитаты, списки и выделения глубже [`MAX_NESTING`] показываются без своей разметки:
/// их текст остаётся на последнем показанном уровне. Сохранение и копирование берут исходный Markdown.
#[derive(Default)]
struct Nesting {
    /// Для каждой открытой цитаты, списка и пункта: показана ли разметка.
    shown: Vec<bool>,
    /// Сколько открыто выделений: курсив, полужирный, зачёркнутый.
    styles: usize,
    /// Последним выведен текст строки, а не граница блока.
    inline: bool,
}

impl Nesting {
    fn cap<'a>(&mut self, event: Event<'a>) -> Option<Event<'a>> {
        let hidden = match &event {
            Event::Start(tag @ (Tag::BlockQuote(_) | Tag::List(_) | Tag::Item)) => {
                // Список показывается только вместе со своими пунктами.
                let levels = if matches!(tag, Tag::List(_)) { 2 } else { 1 };
                let shown = self.shown.len() + levels <= MAX_NESTING;
                self.shown.push(shown);
                !shown
            }
            Event::End(TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item) => {
                self.shown.pop() == Some(false)
            }
            Event::Start(Tag::Emphasis | Tag::Strong | Tag::Strikethrough) => {
                self.styles += 1;
                self.styles > MAX_NESTING
            }
            Event::End(TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough) => {
                self.styles = self.styles.saturating_sub(1);
                self.styles >= MAX_NESTING
            }
            _ => false,
        };
        if hidden {
            // Пункты скрытого списка иначе склеились бы в одну строку.
            let split =
                matches!(event, Event::Start(Tag::Item)) && std::mem::take(&mut self.inline);
            return split.then_some(Event::HardBreak);
        }
        self.inline = match &event {
            Event::Text(_)
            | Event::Code(_)
            | Event::InlineHtml(_)
            | Event::FootnoteReference(_) => true,
            Event::Start(
                Tag::Emphasis
                | Tag::Strong
                | Tag::Strikethrough
                | Tag::Link { .. }
                | Tag::Image { .. },
            )
            | Event::End(
                TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::Strikethrough
                | TagEnd::Link
                | TagEnd::Image,
            )
            | Event::SoftBreak
            | Event::TaskListMarker(_) => self.inline,
            _ => false,
        };
        Some(event)
    }
}
