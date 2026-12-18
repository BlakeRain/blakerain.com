use std::path::Path;

use anyhow::Context;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Site {
    pub title: String,
    pub base_url: String,
}

impl Site {
    pub fn load<P: AsRef<Path>>(path: P) -> anyhow::Result<Self> {
        let value = crate::parsing::yaml::load_yaml(path)?;
        serde_json::from_value(value).context("failed to parse site configuration")
    }
}
