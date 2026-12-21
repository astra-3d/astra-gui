//! Translate Markdown events into plain text and UTF-8 style ranges. No HTML execution.
use astra_style::DocumentStyle;
use astra_text::TextSpan;
use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};

#[derive(Default, Clone)]
pub(super) struct Block {
    pub text: String,
    pub spans: Vec<TextSpan>,
    pub links: Vec<(std::ops::Range<usize>, String)>,
    pub language: Option<String>,
    pub heading: bool,
}
impl Block {
    pub fn append(&mut self, text: &str, mut span: TextSpan) {
        let start = self.text.len();
        self.text.push_str(text);
        span.range = start..self.text.len();
        self.spans.push(span);
    }
    pub fn link(&mut self, start: usize, target: String) {
        self.links.push((start..self.text.len(), target));
    }
    pub fn style(&mut self, s: &DocumentStyle) {
        if let Some(lang) = &self.language {
            self.spans = highlight(&self.text, lang, s);
        }
        for (range, _) in &self.links {
            self.spans.push(TextSpan {
                range: range.clone(),
                color: Some(s.link),
                ..Default::default()
            });
        }
    }
}

pub(super) fn markdown(source: &str, s: &DocumentStyle) -> Vec<Block> {
    let mut out = Vec::new();
    let mut b = Block::default();
    let flush = |b: &mut Block, out: &mut Vec<Block>| {
        if !b.text.is_empty() || b.language.is_some() {
            out.push(std::mem::take(b));
        }
    };
    let (mut bold, mut italic) = (0usize, 0usize);
    let mut link = None;
    let mut lists = Vec::new();
    for event in Parser::new(source) {
        match event {
            Event::Start(Tag::Heading { .. }) => b.heading = true,
            Event::Start(Tag::List(start)) => {
                flush(&mut b, &mut out);
                lists.push(start);
            }
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                b.text
                    .push_str(&"    ".repeat(lists.len().saturating_sub(1)));
                if let Some(Some(n)) = lists.last_mut() {
                    b.text.push_str(&format!("{n}. "));
                    *n = n.saturating_add(1);
                } else {
                    b.text.push_str("• ")
                }
            }
            Event::Start(Tag::BlockQuote(_)) => b.text.push_str("│  "),
            Event::Start(Tag::CodeBlock(kind)) => {
                flush(&mut b, &mut out);
                b.language = Some(match kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split_whitespace().next().unwrap_or("").to_owned()
                    }
                    CodeBlockKind::Indented => String::new(),
                });
            }
            Event::Start(Tag::Strong) => bold += 1,
            Event::End(TagEnd::Strong) => bold -= 1,
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic -= 1,
            Event::Start(Tag::Link { dest_url, .. }) => {
                link = Some((b.text.len(), dest_url.into_string()))
            }
            Event::End(TagEnd::Link) => {
                if let Some((start, url)) = link.take() {
                    b.link(start, url);
                }
            }
            Event::Text(text) if bold > 0 || italic > 0 => b.append(
                &text,
                TextSpan {
                    bold: bold > 0,
                    italic: italic > 0,
                    ..Default::default()
                },
            ),
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => {
                b.text.push_str(&text)
            }
            Event::Code(text) => b.append(
                &text,
                TextSpan {
                    monospace: true,
                    color: Some(s.literal),
                    ..Default::default()
                },
            ),
            Event::SoftBreak => b.text.push(' '),
            Event::HardBreak => b.text.push('\n'),
            Event::End(
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::Item
                | TagEnd::CodeBlock
                | TagEnd::HtmlBlock,
            ) => flush(&mut b, &mut out),
            _ => {}
        }
    }
    flush(&mut b, &mut out);
    out
}

// A small lexical highlighter for common C-like languages and Python. Keep
// the source untouched so copying preserves whitespace and punctuation.
fn highlight(text: &str, lang: &str, s: &DocumentStyle) -> Vec<TextSpan> {
    let mut spans = Vec::new();
    let mut chars = text.char_indices().peekable();
    let hash = matches!(
        lang,
        "sh" | "bash" | "py" | "python" | "ruby" | "toml" | "yaml"
    );
    while let Some((start, c)) = chars.next() {
        let color = match c {
            '#' if hash => {
                while chars.next_if(|(_, c)| *c != '\n').is_some() {}
                s.muted
            }
            '/' if !hash && chars.next_if(|(_, c)| *c == '/').is_some() => {
                while chars.next_if(|(_, c)| *c != '\n').is_some() {}
                s.muted
            }
            '"' | '\'' | '\u{60}' => {
                while let Some((_, x)) = chars.next() {
                    if x == c || x == '\n' {
                        break;
                    }
                    if x == '\\' {
                        chars.next();
                    }
                }
                s.literal
            }
            '0'..='9' => {
                while chars
                    .next_if(|(_, c)| c.is_ascii_digit() || *c == '.')
                    .is_some()
                {}
                s.number
            }
            x if x.is_alphabetic() || x == '_' => {
                while chars
                    .next_if(|(_, c)| c.is_alphanumeric() || *c == '_')
                    .is_some()
                {}
                let end = chars.peek().map_or(text.len(), |p| p.0);
                match &text[start..end] {
                    "fn" | "pub" | "use" | "impl" | "struct" | "enum" | "match" | "let" | "mut"
                    | "mod" | "self" | "as" | "if" | "else" | "while" | "loop" | "for" | "in"
                    | "return" | "break" | "true" | "false" | "null" | "None" | "Some"
                    | "const" | "var" | "function" | "class" | "import" | "from" | "def"
                    | "async" | "await" | "type" | "new" | "void" | "int" => s.keyword,
                    _ if chars.peek().is_some_and(|(_, c)| matches!(c, '(' | '!')) => s.link,
                    _ => continue,
                }
            }
            _ => continue,
        };
        spans.push(TextSpan {
            range: start..chars.peek().map_or(text.len(), |p| p.0),
            color: Some(color),
            ..Default::default()
        });
    }
    spans
}
