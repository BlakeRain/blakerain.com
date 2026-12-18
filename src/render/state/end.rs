use std::{collections::HashMap, path::PathBuf};

use anyhow::Context;
use base64::Engine as _;
use minijinja::{Value, value::Serde};
use pulldown_cmark::TagEnd;
use pulldown_cmark_escape::{FmtWriter, StrWrite, escape_html};
use sha2::{Digest, Sha256};

use crate::{pikchr, syntax};

use super::super::codeblock::CodeBlockInfo;
use super::super::context::RenderCxt;
use super::super::table::TableMode;
use super::super::{TEMPLATE_PATH_CODEBLOCK, TEMPLATE_PATH_PIKCHR};
use super::State;

impl<'t> State<'t> {
    pub(super) fn end_tag(&mut self, tag: TagEnd) -> anyhow::Result<()> {
        match tag {
            TagEnd::HtmlBlock => {}

            TagEnd::Paragraph => {
                self.finish_summary_text();

                let content = self
                    .leave()
                    .with_context(|| "failed to leave context for {tag:?}")?;

                if self.summary_html.is_none() {
                    self.summary_html = Some(content.trim().to_string());
                }

                self.writer.write_str(&content)?;
            }

            TagEnd::Heading(_) => {
                let (
                    mut writer,
                    RenderCxt::Heading {
                        level,
                        id,
                        classes,
                        attributes,
                    },
                ) = self.pop()?
                else {
                    return Err(anyhow::anyhow!("expected heading context"));
                };

                std::mem::swap(&mut self.writer, &mut writer);
                let content = writer.0;

                let id = if id.is_none() {
                    Some(
                        content
                            .trim()
                            .chars()
                            .flat_map(|c| c.to_lowercase())
                            .filter_map(|c| match c {
                                'a'..='z' | '0'..='9' | '-' | '_' => Some(c),
                                ' ' => Some('-'),
                                _ => None,
                            })
                            .collect::<String>(),
                    )
                } else {
                    id
                };

                let title = self.heading_text.take().unwrap_or_default();
                self.outline.add_heading(level, id.clone(), title);

                let context = RenderCxt::Heading {
                    level,
                    id,
                    classes,
                    attributes,
                };

                let template_path = context.get_template_path();
                let template = self
                    .get_template(template_path)
                    .with_context(|| format!("failed to load template {template_path:?}"))?;

                let output = template
                    .render(minijinja::context! {
                        content,
                        ..minijinja::context! {
                            ..&self.context,
                            ..Value::from(Serde(&context))
                        }
                    })
                    .with_context(|| format!("failed to render template {template_path:?}"))?;

                self.writer.write_str(&output)?;
            }

            TagEnd::TableHead => {
                let (writer, RenderCxt::Table { mut state }) = self.pop()? else {
                    return Err(anyhow::anyhow!("expected table context"));
                };

                if state.mode != TableMode::Head {
                    return Err(anyhow::anyhow!(
                        "table context in invalid state {:?}; expected Head",
                        state.mode
                    ));
                }

                state.mode = TableMode::Body;
                self.push(writer, RenderCxt::Table { state });
            }

            TagEnd::TableRow => {
                let (writer, RenderCxt::Table { state }) = self.pop()? else {
                    return Err(anyhow::anyhow!("expected table context"));
                };

                if state.mode != TableMode::Body {
                    return Err(anyhow::anyhow!(
                        "table context in invalid state {:?}; expected Body",
                        state.mode
                    ));
                }

                self.push(writer, RenderCxt::Table { state });
            }

            TagEnd::TableCell => {
                let (writer, RenderCxt::Table { mut state }) = self.pop()? else {
                    return Err(anyhow::anyhow!("expected table context"));
                };

                let content = self.take_content();

                match state.mode {
                    TableMode::Begin => {
                        anyhow::bail!(
                            "table cell in invalid state {:?}; expected Head or Body",
                            state.mode
                        );
                    }

                    TableMode::Head => {
                        state.headings.push(content);
                    }

                    TableMode::Body => {
                        let row = state.rows.last_mut().context("no row")?;
                        row.push(content);
                    }
                }

                self.push(writer, RenderCxt::Table { state });
            }

            TagEnd::Item => {
                let (writer, RenderCxt::List { start, mut items }) = self.pop()? else {
                    return Err(anyhow::anyhow!("expected list context"));
                };

                items.push(self.take_content());
                self.push(writer, RenderCxt::List { start, items });
            }

            TagEnd::DefinitionListTitle => {
                let (writer, RenderCxt::Definitions { mut definitions }) = self.pop()? else {
                    return Err(anyhow::anyhow!("expected definition list context"));
                };

                definitions.push((self.take_content(), String::new()));
                self.push(writer, RenderCxt::Definitions { definitions });
            }

            TagEnd::DefinitionListDefinition => {
                let (writer, RenderCxt::Definitions { mut definitions }) = self.pop()? else {
                    return Err(anyhow::anyhow!("expected definition list context"));
                };

                let definition = definitions
                    .last_mut()
                    .context("no definition title before definition")?;
                definition.1 = self.take_content();

                self.push(writer, RenderCxt::Definitions { definitions });
            }

            TagEnd::Subscript => self.write("</sub>")?,
            TagEnd::Superscript => self.write("</sup>")?,
            TagEnd::Emphasis => self.write("</em>")?,
            TagEnd::Strong => self.write("</strong>")?,
            TagEnd::Strikethrough => self.write("</del>")?,

            TagEnd::CodeBlock => {
                self.in_code_block = false;

                let (mut writer, context) = self.pop()?;
                let RenderCxt::CodeBlock { info } = context else {
                    return Err(anyhow::anyhow!("expected code block context"));
                };

                std::mem::swap(&mut self.writer, &mut writer);
                let raw = writer.0;

                if let CodeBlockInfo::Fenced {
                    language: Some(language),
                    attributes,
                    ..
                } = &info
                    && language == "pikchr"
                {
                    let light_image = pikchr::Image::render(&raw, None, pikchr::Options::default())
                        .context("failed to render pikchr image")?;

                    let dark_image = pikchr::Image::render(
                        &raw,
                        None,
                        pikchr::Options::default().set_dark_mode(true),
                    )
                    .context("failed to render pikchr image")?;

                    let mut hasher = Sha256::new();
                    hasher.update(raw.as_bytes());
                    let hash =
                        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(hasher.finalize());

                    let light_filename = format!("pikchr_{}_{}_light.svg", hash, light_image.width);
                    let dark_filename = format!("pikchr_{}_{}_dark.svg", hash, dark_image.width);

                    let light_url = format!("/{}/{}", self.base, light_filename);
                    let dark_url = format!("/{}/{}", self.base, dark_filename);

                    let light_path = PathBuf::from("output")
                        .join(&self.base)
                        .join(&light_filename);
                    let dark_path = PathBuf::from("output")
                        .join(&self.base)
                        .join(&dark_filename);

                    if !light_path.exists() {
                        if let Some(parent) = light_path.parent() {
                            std::fs::create_dir_all(parent).with_context(|| {
                                format!("failed to create output directory at {parent:?}")
                            })?;
                        }
                        std::fs::write(&light_path, light_image.as_bytes()).with_context(|| {
                            format!("failed to write pikchr SVG to {light_path:?}")
                        })?;
                    }

                    if !dark_path.exists() {
                        if let Some(parent) = dark_path.parent() {
                            std::fs::create_dir_all(parent).with_context(|| {
                                format!("failed to create output directory at {parent:?}")
                            })?;
                        }
                        std::fs::write(&dark_path, dark_image.as_bytes()).with_context(|| {
                            format!("failed to write pikchr SVG to {dark_path:?}")
                        })?;
                    }

                    let template = self
                        .get_template(TEMPLATE_PATH_PIKCHR)
                        .context("failed to load pikchr template")?;

                    let output = template
                        .render(minijinja::context! {
                            light_url => light_url,
                            dark_url => dark_url,
                            width => light_image.width,
                            height => light_image.height,
                            attributes => attributes,
                            ..minijinja::context! {
                                ..&self.context,
                                ..Value::from(Serde(&info))
                            }
                        })
                        .context("failed to render codeblock template")?;

                    self.writer.write_str(&output)?;
                } else {
                    let (content, attributes) = match &info {
                        CodeBlockInfo::Fenced { attributes, .. } if info.is_html() => {
                            (raw, attributes)
                        }

                        CodeBlockInfo::Fenced {
                            language: Some(language),
                            attributes,
                            ..
                        } => (syntax::highlight(&raw, language), attributes),

                        CodeBlockInfo::Fenced { .. } | CodeBlockInfo::Indented => {
                            let mut buf = FmtWriter(String::new());
                            escape_html(&mut buf, &raw)?;
                            (buf.0, &HashMap::new())
                        }
                    };

                    let template = self
                        .get_template(TEMPLATE_PATH_CODEBLOCK)
                        .context("failed to load codeblock template")?;

                    let output = template
                        .render(minijinja::context! {
                            content,
                            attributes,
                            ..minijinja::context! {
                                ..&self.context,
                                ..Value::from(Serde(&info))
                            }
                        })
                        .context("failed to render codeblock template")?;

                    self.writer.write_str(&output)?;
                }
            }

            TagEnd::Table
            | TagEnd::BlockQuote(_)
            | TagEnd::List(_)
            | TagEnd::DefinitionList
            | TagEnd::Link
            | TagEnd::Image
            | TagEnd::FootnoteDefinition => {
                let content = self
                    .leave()
                    .with_context(|| format!("failed to leave context for {tag:?}"))?;
                self.writer.write_str(&content)?;
            }

            _ => {
                tracing::warn!("unhandked end tag: {:?}", tag);
            }
        }

        Ok(())
    }
}
