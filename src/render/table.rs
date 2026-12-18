use minijinja::Value;
use pulldown_cmark::Alignment;
use serde::Serialize;

pub(super) fn map_alignment(alignment: Alignment) -> Value {
    match alignment {
        Alignment::None => Value::UNDEFINED,
        Alignment::Left => Value::from("left"),
        Alignment::Center => Value::from("center"),
        Alignment::Right => Value::from("right"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TableMode {
    Begin,
    Head,
    Body,
}

#[derive(Debug, Serialize)]
pub(super) struct TableState {
    #[serde(skip)]
    pub(super) mode: TableMode,
    pub(super) alignments: Vec<Value>,
    pub(super) headings: Vec<String>,
    pub(super) rows: Vec<Vec<String>>,
}

impl TableState {
    pub(super) fn new(alignments: Vec<Value>) -> Self {
        Self {
            mode: TableMode::Begin,
            alignments,
            headings: Vec::new(),
            rows: Vec::new(),
        }
    }
}
