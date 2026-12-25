//! The assistant's markdown as blocks of styled runs, for the chat panel to draw as text:
//! paragraphs, headings, list items, code blocks and rules; bold, italic and inline code within
//! them. Links keep their text; anything else (tables, HTML) reads as plain text.

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// A piece of text with one style.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
}

/// A block of the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Paragraph(Vec<Run>),
    /// Level 1 (largest) to 6.
    Heading(u8, Vec<Run>),
    /// A list item: its depth (0 at the top), its marker ("•" or "3."), its runs.
    Item(u8, String, Vec<Run>),
    Code(String),
    Rule,
}

#[derive(Default)]
struct State {
    blocks: Vec<Block>,
    runs: Vec<Run>,
    bold: u32,
    italic: u32,
    /// Ordered lists' next numbers (None: bulleted), innermost last.
    lists: Vec<Option<u64>>,
    item_marker: Option<String>,
    heading: Option<u8>,
    code: Option<String>,
}

impl State {
    fn push_text(&mut self, text: &str, code: bool) {
        if let Some(c) = &mut self.code {
            c.push_str(text);
            return;
        }
        let style = (self.bold > 0, self.italic > 0, code);
        match self.runs.last_mut() {
            Some(r) if (r.bold, r.italic, r.code) == style => r.text.push_str(text),
            _ => self.runs.push(Run {
                text: text.to_string(),
                bold: style.0,
                italic: style.1,
                code,
            }),
        }
    }

    fn flush(&mut self) {
        if self.runs.iter().all(|r| r.text.trim().is_empty()) {
            self.runs.clear();
            return;
        }
        let runs = std::mem::take(&mut self.runs);
        let block = if let Some(level) = self.heading {
            Block::Heading(level, runs)
        } else if let Some(marker) = self.item_marker.take() {
            Block::Item(self.lists.len().saturating_sub(1) as u8, marker, runs)
        } else if !self.lists.is_empty() {
            // A list item's second paragraph: indented, without a marker.
            Block::Item(
                self.lists.len().saturating_sub(1) as u8,
                String::new(),
                runs,
            )
        } else {
            Block::Paragraph(runs)
        };
        self.blocks.push(block);
    }
}

fn level(h: HeadingLevel) -> u8 {
    match h {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// Parses `md` into blocks. Text still streaming in parses too (an open code fence runs to the
/// end).
pub fn parse(md: &str) -> Vec<Block> {
    let mut s = State::default();
    for ev in Parser::new_ext(md, Options::ENABLE_STRIKETHROUGH) {
        match ev {
            Event::Start(Tag::Paragraph) => {}
            Event::End(TagEnd::Paragraph) => s.flush(),
            Event::Start(Tag::Heading { level: l, .. }) => s.heading = Some(level(l)),
            Event::End(TagEnd::Heading(_)) => {
                s.flush();
                s.heading = None;
            }
            Event::Start(Tag::List(first)) => {
                // A nested list starts inside an item whose text is not yet a block.
                s.flush();
                s.lists.push(first);
            }
            Event::End(TagEnd::List(_)) => {
                s.flush();
                s.lists.pop();
            }
            Event::Start(Tag::Item) => {
                s.flush();
                let marker = match s.lists.last_mut() {
                    Some(Some(n)) => {
                        let m = format!("{n}.");
                        *n += 1;
                        m
                    }
                    _ => "•".to_string(),
                };
                s.item_marker = Some(marker);
            }
            Event::End(TagEnd::Item) => s.flush(),
            Event::Start(Tag::CodeBlock(_)) => {
                s.flush();
                s.code = Some(String::new());
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(c) = s.code.take() {
                    s.blocks
                        .push(Block::Code(c.trim_end_matches('\n').to_string()));
                }
            }
            Event::Start(Tag::Strong) => s.bold += 1,
            Event::End(TagEnd::Strong) => s.bold = s.bold.saturating_sub(1),
            Event::Start(Tag::Emphasis) => s.italic += 1,
            Event::End(TagEnd::Emphasis) => s.italic = s.italic.saturating_sub(1),
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => s.push_text(&t, false),
            Event::Code(t) => s.push_text(&t, true),
            Event::SoftBreak => s.push_text(" ", false),
            Event::HardBreak => s.push_text("\n", false),
            Event::Rule => {
                s.flush();
                s.blocks.push(Block::Rule);
            }
            _ => {}
        }
    }
    // Streaming: what is still open.
    if let Some(c) = s.code.take() {
        s.blocks
            .push(Block::Code(c.trim_end_matches('\n').to_string()));
    }
    s.flush();
    s.blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(t: &str) -> Run {
        Run {
            text: t.into(),
            ..Run::default()
        }
    }

    #[test]
    fn paragraphs_carry_bold_italic_and_code_runs() {
        let b = parse("Make it **40 mm** with `extrude`, *then* fillet.");
        assert_eq!(
            b,
            vec![Block::Paragraph(vec![
                plain("Make it "),
                Run {
                    text: "40 mm".into(),
                    bold: true,
                    ..Run::default()
                },
                plain(" with "),
                Run {
                    text: "extrude".into(),
                    code: true,
                    ..Run::default()
                },
                plain(", "),
                Run {
                    text: "then".into(),
                    italic: true,
                    ..Run::default()
                },
                plain(" fillet."),
            ])]
        );
    }

    #[test]
    fn lists_number_and_nest() {
        let b = parse("1. one\n2. two\n   - inner\n");
        assert_eq!(
            b,
            vec![
                Block::Item(0, "1.".into(), vec![plain("one")]),
                Block::Item(0, "2.".into(), vec![plain("two")]),
                Block::Item(1, "•".into(), vec![plain("inner")]),
            ]
        );
    }

    #[test]
    fn headings_code_blocks_and_rules() {
        let b = parse("# Title\n\n```\nlet x = 1;\n```\n\n---\n");
        assert_eq!(
            b,
            vec![
                Block::Heading(1, vec![plain("Title")]),
                Block::Code("let x = 1;".into()),
                Block::Rule,
            ]
        );
    }

    #[test]
    fn an_open_fence_still_streaming_shows_its_code() {
        assert_eq!(
            parse("Here:\n```\nfn a()"),
            vec![
                Block::Paragraph(vec![plain("Here:")]),
                Block::Code("fn a()".into()),
            ]
        );
    }
}
