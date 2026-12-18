use pulldown_cmark::{HeadingLevel, LinkType, Tag};

use std::collections::HashMap;

use super::super::codeblock::CodeBlockInfo;
use super::super::context::{RenderCxt, map_blockquote_kind, map_link_type};
use super::super::table::{TableMode, TableState, map_alignment};
use super::State;

impl<'t> State<'t> {
    pub(super) fn start_tag(&mut self, tag: Tag) -> anyhow::Result<()> {
        match tag {
            Tag::HtmlBlock => {}

            Tag::Paragraph => {
                self.enter(RenderCxt::Paragraph);
            }

            Tag::Heading {
                level,
                id,
                classes,
                attrs,
            } => {
                let level = match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                };

                let id = id.map(String::from);
                let classes = classes.into_iter().map(String::from).collect::<Vec<_>>();
                let attributes = attrs
                    .into_iter()
                    .map(|(k, v)| (String::from(k), v.map(String::from)))
                    .collect::<HashMap<_, _>>();

                self.heading_text = Some(String::new());

                self.enter(RenderCxt::Heading {
                    level,
                    id,
                    classes,
                    attributes,
                })
            }

            Tag::Table(alignments) => {
                let alignments = alignments
                    .into_iter()
                    .map(map_alignment)
                    .collect::<Vec<_>>();

                let state = TableState::new(alignments);
                self.enter(RenderCxt::Table { state });
            }

            Tag::TableHead => {
                let (writer, RenderCxt::Table { mut state }) = self.pop()? else {
                    return Err(anyhow::anyhow!("expected table context"));
                };

                if state.mode != TableMode::Begin {
                    return Err(anyhow::anyhow!(
                        "table context in invalid state {:?}; expected Begin",
                        state.mode
                    ));
                }

                state.mode = TableMode::Head;
                self.push(writer, RenderCxt::Table { state });
            }

            Tag::TableRow => {
                let (writer, RenderCxt::Table { mut state }) = self.pop()? else {
                    return Err(anyhow::anyhow!("expected table context"));
                };

                if state.mode != TableMode::Body {
                    return Err(anyhow::anyhow!(
                        "table context in invalid state {:?}; expected Body",
                        state.mode
                    ));
                }

                state.rows.push(Vec::new());
                self.push(writer, RenderCxt::Table { state });
            }

            Tag::TableCell => {
                let (writer, RenderCxt::Table { state }) = self.pop()? else {
                    return Err(anyhow::anyhow!("expected table context"));
                };

                if state.mode == TableMode::Begin {
                    return Err(anyhow::anyhow!(
                        "table context in invalid state {:?}; expected Head or Body",
                        state.mode
                    ));
                }

                self.push(writer, RenderCxt::Table { state });
            }

            Tag::BlockQuote(kind) => {
                let kind = map_blockquote_kind(kind);
                self.enter(RenderCxt::BlockQuote { kind });
            }

            Tag::CodeBlock(info) => {
                let info = CodeBlockInfo::try_from(info)?;
                self.in_code_block = true;
                self.enter(RenderCxt::CodeBlock { info });
            }

            Tag::List(start) => self.enter(RenderCxt::List {
                start,
                items: Vec::new(),
            }),

            Tag::Item => {
                let (_, RenderCxt::List { .. }) = self.peek()? else {
                    return Err(anyhow::anyhow!("expected list context"));
                };
            }

            Tag::DefinitionList => self.enter(RenderCxt::Definitions {
                definitions: Vec::new(),
            }),

            Tag::DefinitionListTitle | Tag::DefinitionListDefinition => {
                let (_, RenderCxt::Definitions { .. }) = self.peek()? else {
                    return Err(anyhow::anyhow!("expected definition list context"));
                };
            }

            Tag::Subscript => self.write("<sub>")?,
            Tag::Superscript => self.write("<sup>")?,
            Tag::Emphasis => self.write("<em>")?,
            Tag::Strong => self.write("<strong>")?,
            Tag::Strikethrough => self.write("<del>")?,

            Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            } => {
                let kind = map_link_type(link_type);
                let has_pothole = matches!(link_type, LinkType::WikiLink { has_pothole: true });
                let dest_url = String::from(dest_url);
                let title = String::from(title);
                let id = String::from(id);

                self.enter(RenderCxt::Link {
                    kind,
                    dest_url,
                    title,
                    id,
                    has_pothole,
                })
            }

            Tag::Image {
                dest_url, title, ..
            } => {
                let dest_url = String::from(dest_url);
                let title = String::from(title);

                let dest_url = self.process_image(dest_url)?;

                self.enter(RenderCxt::Image { dest_url, title })
            }

            Tag::FootnoteDefinition(name) => {
                let name = String::from(name);
                let next = 1 + self.footnotes.len();
                let index = *self.footnotes.entry(name.clone()).or_insert(next);
                self.enter(RenderCxt::FootnoteDefinition { name, index })
            }

            _ => {
                tracing::warn!("unhandled tag: {:?}", tag);
            }
        }

        Ok(())
    }
}
