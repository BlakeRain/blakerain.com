use std::ops::Range;

use anyhow::Context;
use minijinja::{Environment, Value};
use pulldown_cmark::Event;
use serde::{Deserialize, Serialize};

mod codeblock;
mod context;
mod outline;
mod state;
mod table;

pub use outline::Outline;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderTarget {
    #[default]
    Html,
    Rss,
}

impl RenderTarget {
    pub fn to_path_component(self) -> &'static str {
        match self {
            Self::Html => "html",
            Self::Rss => "rss",
        }
    }
}

const TEMPLATE_PATH_PARAGRAPH: &str = "markdown/paragraph.html";
const TEMPLATE_PATH_HEADING: &str = "markdown/heading.html";
const TEMPLATE_PATH_TABLE: &str = "markdown/table.html";
const TEMPLATE_PATH_BLOCKQUOTE: &str = "markdown/blockquote.html";
const TEMPLATE_PATH_CODEBLOCK: &str = "markdown/codeblock.html";
const TEMPLATE_PATH_LIST: &str = "markdown/list.html";
const TEMPLATE_PATH_DEFINITIONS: &str = "markdown/definitions.html";
const TEMPLATE_PATH_LINK: &str = "markdown/link.html";
const TEMPLATE_PATH_IMAGE: &str = "markdown/image.html";
const TEMPLATE_PATH_FOOTNOTE: &str = "markdown/footnote.html";
const TEMPLATE_PATH_PIKCHR: &str = "markdown/pikchr.html";

const TEMPLATE_PATHS: &[&str] = &[
    TEMPLATE_PATH_PARAGRAPH,
    TEMPLATE_PATH_HEADING,
    TEMPLATE_PATH_TABLE,
    TEMPLATE_PATH_BLOCKQUOTE,
    TEMPLATE_PATH_CODEBLOCK,
    TEMPLATE_PATH_LIST,
    TEMPLATE_PATH_DEFINITIONS,
    TEMPLATE_PATH_LINK,
    TEMPLATE_PATH_IMAGE,
    TEMPLATE_PATH_FOOTNOTE,
    TEMPLATE_PATH_PIKCHR,
];

pub struct Rendered {
    pub summary: Option<String>,
    pub summary_text: Option<String>,
    pub content: String,
    pub toc: Vec<Outline>,
    pub word_count: usize,
}

pub fn render<'a, I>(
    templates: &Environment<'static>,
    context: Value,
    base: &str,
    events: I,
) -> anyhow::Result<Rendered>
where
    I: Iterator<Item = (Event<'a>, Range<usize>)>,
{
    let mut state = state::State::new(templates, context, base)?;

    for (event, range) in events {
        state::dispatch(&mut state, event)
            .with_context(|| format!("error at {}:{}", range.start, range.end))?;
    }

    state.finish()
}
