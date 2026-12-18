use std::collections::{HashMap, VecDeque};

use anyhow::Context;
use minijinja::{Environment, Template, Value, value::Serde};
use pulldown_cmark::Event;
use pulldown_cmark_escape::{FmtWriter, StrWrite, escape_html, escape_html_body_text};

use super::context::RenderCxt;
use super::outline::OutlineBuilder;
use super::{Rendered, TEMPLATE_PATHS};

mod end;
mod start;

enum SummaryState {
    Writing(FmtWriter<String>),
    Finished(String),
}

pub(super) struct State<'t> {
    templates: &'t Environment<'t>,
    tcache: HashMap<&'static str, Template<'t, 't>>,
    stack: VecDeque<(FmtWriter<String>, RenderCxt)>,
    footnotes: HashMap<String, usize>,
    outline: OutlineBuilder,
    heading_text: Option<String>,
    in_code_block: bool,
    word_count: usize,
    summary_text: SummaryState,
    summary_html: Option<String>,
    context: Value,
    base: String,
    writer: FmtWriter<String>,
}

impl<'t> State<'t> {
    pub(super) fn new(
        templates: &'t Environment<'t>,
        context: Value,
        base: &str,
    ) -> anyhow::Result<Self> {
        let mut tcache = HashMap::new();
        for path in TEMPLATE_PATHS {
            tcache.insert(
                *path,
                templates
                    .get_template(path)
                    .context("failed to load template")?,
            );
        }

        Ok(Self {
            templates,
            tcache,
            stack: VecDeque::new(),
            outline: OutlineBuilder::default(),
            heading_text: None,
            in_code_block: false,
            word_count: 0,
            footnotes: HashMap::new(),
            summary_text: SummaryState::Writing(FmtWriter(String::new())),
            summary_html: None,
            context,
            base: String::from(base),
            writer: FmtWriter(String::new()),
        })
    }

    fn get_template(&self, path: &'static str) -> anyhow::Result<Template<'t, 't>> {
        if let Some(template) = self.tcache.get(path) {
            Ok(template.clone())
        } else {
            self.templates
                .get_template(path)
                .context("failed to load template")
        }
    }

    fn write(&mut self, text: &str) -> anyhow::Result<()> {
        self.writer.write_str(text)?;

        if let SummaryState::Writing(writer) = &mut self.summary_text {
            writer.write_str(text)?;
        }

        Ok(())
    }

    fn write_escaped(&mut self, text: &str) -> anyhow::Result<()> {
        escape_html(&mut self.writer, text)?;

        if let SummaryState::Writing(writer) = &mut self.summary_text {
            escape_html(writer, text)?;
        }

        Ok(())
    }

    fn write_escaped_body_text(&mut self, text: &str) -> anyhow::Result<()> {
        escape_html_body_text(&mut self.writer, text)?;

        if let SummaryState::Writing(writer) = &mut self.summary_text {
            escape_html_body_text(writer, text)?;
        }

        Ok(())
    }

    fn finish_summary_text(&mut self) {
        if let SummaryState::Writing(writer) = &mut self.summary_text {
            let content = writer.0.trim();
            self.summary_text = SummaryState::Finished(String::from(content));
        }
    }

    fn append_heading_text(&mut self, text: &str) {
        if let Some(heading) = &mut self.heading_text {
            heading.push_str(text);
        }
    }

    fn process_image(&self, dest_url: String) -> anyhow::Result<String> {
        if dest_url.starts_with("http://")
            || dest_url.starts_with("https://")
            || dest_url.starts_with('/')
            || dest_url.starts_with('#')
            || dest_url.starts_with("data:")
        {
            return Ok(dest_url);
        }

        crate::images::process(&self.base, &dest_url, &crate::images::ImageSpec::default())
    }

    fn take_summary_text(&mut self) -> Option<String> {
        let mut summary = SummaryState::Writing(FmtWriter(String::new()));
        std::mem::swap(&mut self.summary_text, &mut summary);

        let summary = match summary {
            SummaryState::Writing(writer) => writer.0,
            SummaryState::Finished(content) => content,
        };

        if summary.is_empty() {
            None
        } else {
            Some(summary)
        }
    }

    fn take_content(&mut self) -> String {
        let mut writer = FmtWriter(String::new());
        std::mem::swap(&mut self.writer, &mut writer);
        writer.0
    }

    fn push(&mut self, writer: FmtWriter<String>, cxt: RenderCxt) {
        self.stack.push_back((writer, cxt));
    }

    fn pop(&mut self) -> anyhow::Result<(FmtWriter<String>, RenderCxt)> {
        self.stack.pop_back().context("stack underflow")
    }

    fn peek(&mut self) -> anyhow::Result<&(FmtWriter<String>, RenderCxt)> {
        self.stack.back().context("stack underflow")
    }

    fn enter(&mut self, context: RenderCxt) {
        let mut writer = FmtWriter(String::new());
        std::mem::swap(&mut self.writer, &mut writer);
        self.stack.push_back((writer, context));
    }

    fn leave(&mut self) -> anyhow::Result<String> {
        let (mut writer, context) = self.stack.pop_back().context("stack underflow")?;

        let template_path = context.get_template_path();
        let template = self
            .get_template(template_path)
            .with_context(|| format!("failed to load template '{}'", template_path))?;

        std::mem::swap(&mut self.writer, &mut writer);

        template
            .render(minijinja::context! {
                content => writer.0,
                ..minijinja::context! {
                    ..&self.context,
                    ..Value::from(Serde(&context))
                }
            })
            .with_context(|| format!("failed to render template '{}'", template_path))
    }

    /// Finish the render, returning the rendered content and metadata.
    pub(super) fn finish(mut self) -> anyhow::Result<Rendered> {
        if !self.stack.is_empty() {
            tracing::error!(
                "stack is not empty; have {} states left on the stack",
                self.stack.len()
            );

            for (writer, context) in self.stack.iter() {
                tracing::error!("writer: {:?}", writer);
                tracing::error!("context: {:?}", context);
            }

            anyhow::bail!("stack is not empty");
        }

        let templates = self.templates;

        let mut content = self.take_content();
        let word_count = self.word_count;
        let summary_text = self.take_summary_text();
        let summary = self
            .summary_html
            .take()
            .filter(|summary| !summary.is_empty());
        let toc = self.outline.finish();

        let toc_html = crate::templates::render_toc_html(templates, &Value::from(Serde(&toc)))?;

        content = content.replace(TOC_MARKER, &toc_html);
        let summary_text = summary_text.map(|text| text.replace(TOC_MARKER, &toc_html));
        let summary = summary.map(|text| text.replace(TOC_MARKER, &toc_html));

        Ok(Rendered {
            summary,
            summary_text,
            content,
            toc,
            word_count,
        })
    }
}

pub(super) fn dispatch(state: &mut State, event: Event) -> anyhow::Result<()> {
    match event {
        Event::Start(tag) => state.start_tag(tag),
        Event::End(tag) => state.end_tag(tag),

        Event::Text(text) => {
            if state.in_code_block {
                state.write(&text)?;
            } else {
                state.word_count += text.split_whitespace().count();
                state.write_escaped_body_text(&text)?;
                state.append_heading_text(&text);
            }
            Ok(())
        }

        Event::Code(text) => {
            state.write("<code>")?;
            state.write_escaped(&text)?;
            state.write("</code>")?;
            state.append_heading_text(&text);
            Ok(())
        }

        Event::InlineMath(text) => {
            state.write(r#"<span class="math math-inline">"#)?;
            state.write_escaped(&text)?;
            state.write(r#"</span>"#)?;
            Ok(())
        }

        Event::DisplayMath(text) => {
            state.write(r#"<div class="math math-display">"#)?;
            state.write_escaped(&text)?;
            state.write(r#"</div>"#)?;
            Ok(())
        }

        Event::Html(html) | Event::InlineHtml(html) => {
            if html.trim() == "<!--more-->" {
                state.finish_summary_text();
                state.summary_html = Some(state.writer.0.trim().to_string());
                return Ok(());
            }

            state.write(&html)?;
            Ok(())
        }

        Event::SoftBreak => {
            state.write("\n")?;
            state.append_heading_text(" ");
            Ok(())
        }

        Event::HardBreak => {
            state.write("<br>")?;
            Ok(())
        }

        Event::Rule => {
            state.write("<hr>")?;
            Ok(())
        }

        Event::FootnoteReference(name) => {
            state.write(r#"<sup class="footnote-ref"><a href="\#"#)?;
            escape_html(&mut state.writer, &name)?;
            state.write(r#"">"#)?;

            let next = 1 + state.footnotes.len();
            let index = *state.footnotes.entry(String::from(name)).or_insert(next);
            state.write(&format!("{}", index))?;
            state.write(r#"</a></sup>"#)?;
            Ok(())
        }

        Event::TaskListMarker(checked) => {
            state.write(r#"<input type="checkbox" disabled"#)?;
            if checked {
                state.write(r#" checked"#)?;
            }

            state.write(r#">"#)?;
            Ok(())
        }
    }
}

const TOC_MARKER: &str = "<!--TOC-->";
