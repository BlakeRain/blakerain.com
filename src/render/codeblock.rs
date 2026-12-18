use std::collections::HashMap;

use serde::Serialize;

use crate::parsing::{AttributeValue, CodeBlockSpec};

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum CodeBlockInfo {
    Indented,
    Fenced {
        info: String,
        language: Option<String>,
        attributes: HashMap<String, AttributeValue>,
    },
}

impl CodeBlockInfo {
    pub(super) fn is_html(&self) -> bool {
        matches!(self, Self::Fenced { language: Some(language), .. } if language == "html")
    }
}

impl TryFrom<pulldown_cmark::CodeBlockKind<'_>> for CodeBlockInfo {
    type Error = anyhow::Error;

    fn try_from(kind: pulldown_cmark::CodeBlockKind) -> Result<Self, Self::Error> {
        match kind {
            pulldown_cmark::CodeBlockKind::Indented => Ok(Self::Indented),
            pulldown_cmark::CodeBlockKind::Fenced(info) => {
                let info = String::from(info);
                let (
                    _,
                    CodeBlockSpec {
                        language,
                        attributes,
                    },
                ) = CodeBlockSpec::parse(&info).map_err(|err| {
                    tracing::error!(
                        ?err,
                        "failed to parse code block attributes in fenced code block"
                    );

                    anyhow::anyhow!("failed to parse code block attributes")
                })?;

                Ok(Self::Fenced {
                    info,
                    language,
                    attributes,
                })
            }
        }
    }
}
