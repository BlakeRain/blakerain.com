use std::collections::HashMap;

use minijinja::Value;
use pulldown_cmark::{BlockQuoteKind, LinkType};
use serde::Serialize;

use super::codeblock::CodeBlockInfo;
use super::table::TableState;
use super::{
    TEMPLATE_PATH_BLOCKQUOTE, TEMPLATE_PATH_CODEBLOCK, TEMPLATE_PATH_DEFINITIONS,
    TEMPLATE_PATH_FOOTNOTE, TEMPLATE_PATH_HEADING, TEMPLATE_PATH_IMAGE, TEMPLATE_PATH_LINK,
    TEMPLATE_PATH_LIST, TEMPLATE_PATH_PARAGRAPH, TEMPLATE_PATH_TABLE,
};

pub(super) fn map_blockquote_kind(kind: Option<BlockQuoteKind>) -> Value {
    let Some(kind) = kind else {
        return Value::UNDEFINED;
    };

    match kind {
        BlockQuoteKind::Note => Value::from("note"),
        BlockQuoteKind::Tip => Value::from("tip"),
        BlockQuoteKind::Important => Value::from("important"),
        BlockQuoteKind::Warning => Value::from("warning"),
        BlockQuoteKind::Caution => Value::from("caution"),
    }
}

pub(super) fn map_link_type(type_: LinkType) -> Value {
    match type_ {
        LinkType::Inline => Value::from("inline"),
        LinkType::Reference => Value::from("reference"),
        LinkType::ReferenceUnknown => Value::from("reference-unknown"),
        LinkType::Collapsed => Value::from("collapsed"),
        LinkType::CollapsedUnknown => Value::from("collapsed-unknown"),
        LinkType::Shortcut => Value::from("shortcut"),
        LinkType::ShortcutUnknown => Value::from("shortcut-unknown"),
        LinkType::Autolink => Value::from("autolink"),
        LinkType::Email => Value::from("email"),
        LinkType::WikiLink { .. } => Value::from("wikilink"),
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum RenderCxt {
    Paragraph,
    Heading {
        level: u32,
        id: Option<String>,
        classes: Vec<String>,
        attributes: HashMap<String, Option<String>>,
    },
    Table {
        #[serde(flatten)]
        state: TableState,
    },
    BlockQuote {
        kind: Value,
    },
    CodeBlock {
        #[serde(flatten)]
        info: CodeBlockInfo,
    },
    List {
        start: Option<u64>,
        items: Vec<String>,
    },
    Definitions {
        definitions: Vec<(String, String)>,
    },
    Link {
        kind: Value,
        dest_url: String,
        title: String,
        id: String,
        has_pothole: bool,
    },
    Image {
        dest_url: String,
        title: String,
    },
    FootnoteDefinition {
        name: String,
        index: usize,
    },
}

impl RenderCxt {
    pub(super) fn get_template_path(&self) -> &'static str {
        match self {
            Self::Paragraph => TEMPLATE_PATH_PARAGRAPH,
            Self::Heading { .. } => TEMPLATE_PATH_HEADING,
            Self::Table { .. } => TEMPLATE_PATH_TABLE,
            Self::BlockQuote { .. } => TEMPLATE_PATH_BLOCKQUOTE,
            Self::CodeBlock { .. } => TEMPLATE_PATH_CODEBLOCK,
            Self::List { .. } => TEMPLATE_PATH_LIST,
            Self::Definitions { .. } => TEMPLATE_PATH_DEFINITIONS,
            Self::Link { .. } => TEMPLATE_PATH_LINK,
            Self::Image { .. } => TEMPLATE_PATH_IMAGE,
            Self::FootnoteDefinition { .. } => TEMPLATE_PATH_FOOTNOTE,
        }
    }
}
