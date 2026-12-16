use std::{
    fs::Metadata,
    path::{Path, PathBuf},
};

use anyhow::Context;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::{
    parse::load_frontmatter_and_source,
    render::{Outline, Rendered},
};

/// Estimated reading speed used to compute a page's reading time.
const WORDS_PER_MINUTE: usize = 200;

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

    pub fn to_file_extension(self) -> &'static str {
        match self {
            Self::Html => "html",
            Self::Rss => "xml",
        }
    }
}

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    pub path: PathBuf,
    pub base: PathBuf,
    pub name: String,
    pub metadata: PageMetadata,
    pub frontmatter: serde_json::Value,
    pub summary: Option<String>,
    pub summary_text: Option<String>,
    pub toc: Vec<Outline>,
    pub content: String,
    pub word_count: usize,
    pub reading_time: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileType {
    File,
    Directory,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageMetadata {
    pub file_type: FileType,
    pub size: u64,
    pub modified: OffsetDateTime,
    pub created: OffsetDateTime,
}

impl TryFrom<Metadata> for PageMetadata {
    type Error = anyhow::Error;

    fn try_from(metadata: Metadata) -> Result<Self, Self::Error> {
        let file_type = metadata.file_type();
        let file_type = if file_type.is_dir() {
            FileType::Directory
        } else {
            FileType::File
        };

        let size = metadata.len();
        let modified =
            OffsetDateTime::from(metadata.modified().context("failed to get modified time")?);
        let created =
            OffsetDateTime::from(metadata.created().context("failed to get created time")?);

        Ok(Self {
            file_type,
            size,
            modified,
            created,
        })
    }
}

impl Page {
    pub fn special(path: PathBuf) -> Self {
        let base = path
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(PathBuf::new);
        let name = path
            .file_stem()
            .expect("to get file stem")
            .to_string_lossy()
            .to_string();

        Self {
            path,
            base,
            name,
            metadata: PageMetadata {
                file_type: FileType::File,
                size: 0,
                modified: OffsetDateTime::now_utc(),
                created: OffsetDateTime::now_utc(),
            },
            frontmatter: serde_json::Value::Null,
            summary: None,
            summary_text: None,
            toc: Vec::new(),
            content: String::new(),
            word_count: 0,
            reading_time: 0,
        }
    }

    pub fn read<P: AsRef<Path>>(path: P) -> anyhow::Result<Self> {
        let source = std::fs::read_to_string(path).context("failed to read source file")?;
        serde_json::from_str(&source).context("failed to parse frontmatter")
    }

    /// Parse a raw HTML page (such as those under `content/tools`). The front-matter is parsed
    /// and the remaining lines are kept verbatim as the page content.
    pub fn from_html<P: AsRef<Path>>(path: P) -> anyhow::Result<Self> {
        let path = path.as_ref();

        let metadata = std::fs::metadata(path).context("failed to stat HTML file")?;
        let (frontmatter, source) = load_frontmatter_and_source(path)?;

        let stripped = path.strip_prefix("content").unwrap_or(path);
        let base = stripped
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(PathBuf::new);

        let summary_text = frontmatter
            .get("summary")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        let summary_text = summary_text.as_str().map(String::from);

        Ok(Self {
            path: stripped.to_path_buf(),
            base,
            name: stripped
                .file_stem()
                .context("failed to get file stem")?
                .to_string_lossy()
                .to_string(),
            metadata: PageMetadata::try_from(metadata).context("failed to get page metadata")?,
            frontmatter,
            summary: None,
            summary_text,
            toc: Vec::new(),
            content: source.join("\n"),
            word_count: 0,
            reading_time: 0,
        })
    }

    pub fn write<P: AsRef<Path>>(&self, path: P) -> anyhow::Result<()> {
        let source = serde_json::to_string_pretty(self).context("failed to render JSON")?;
        std::fs::write(path, source).context("failed to write file")
    }

    pub fn expand_from_rendered(&mut self, rendered: Rendered) {
        self.summary = rendered.summary;
        self.summary_text = rendered.summary_text;
        self.content = rendered.content;
        self.toc = rendered.toc;
        self.word_count = rendered.word_count;
        self.reading_time = rendered.word_count.div_ceil(WORDS_PER_MINUTE);
    }

    pub fn load<P: AsRef<Path>>(path: P, target: RenderTarget) -> anyhow::Result<Self> {
        let path = path
            .as_ref()
            .with_file_name(format!("index.{}.json", target.to_path_component()));
        Self::read(path)
    }

    pub fn load_all<P: AsRef<Path>>(path: P, target: RenderTarget) -> anyhow::Result<Vec<Self>> {
        let path = path.as_ref();

        if !path.is_dir() {
            tracing::error!(?path, "pages path is not a directory");
            anyhow::bail!("path {:?} is not a directory", path);
        }

        let suffix = format!(".{}.json", target.to_path_component());
        let mut pages = Vec::new();
        for entry in walkdir::WalkDir::new(path)
            .into_iter()
            .filter_map(|entry| entry.ok())
        {
            let entry_path = entry.path();
            if !entry_path.is_file() {
                continue;
            }

            if !entry_path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(suffix.as_str()))
            {
                continue;
            }

            tracing::debug!(?entry_path, "loading page");

            let page = Page::read(entry_path)
                .with_context(|| format!("failed to load page at {entry_path:?}"))?;

            pages.push(page);
        }

        Ok(pages)
    }

    pub fn get_tags(&self) -> Vec<String> {
        let Some(tags) = self.frontmatter.get("tags") else {
            return Vec::new();
        };

        let Some(tags) = tags.as_array() else {
            return Vec::new();
        };

        tags.iter()
            .filter_map(|tag| tag.as_str().map(String::from))
            .collect()
    }

    pub fn get_date(&self) -> Option<String> {
        let date = self.frontmatter.get("date")?;
        let date = date.as_str()?;
        Some(String::from(date))
    }

    pub fn find_template(&self) -> anyhow::Result<PathBuf> {
        if let Some(value) = self.frontmatter.get("template") {
            let Some(value) = value.as_str() else {
                anyhow::bail!("'template' in frontmatter was not a string");
            };

            Ok(PathBuf::from(value))
        } else {
            let mut dir = self.base.clone();

            loop {
                let template_path = dir.join("page.html");

                if PathBuf::from("templates").join(&template_path).is_file() {
                    return Ok(template_path);
                }

                let Some(parent) = dir.parent() else {
                    break;
                };

                dir = parent.to_path_buf();
            }

            return Ok(PathBuf::from("page.html"));
        }
    }
}
