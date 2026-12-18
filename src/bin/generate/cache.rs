use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use anyhow::Context;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use blakerain_com::render::RenderTarget;

use crate::args::Args;
use crate::files::DirEntry;

/// The build options that affect the contents of the generated output.
///
/// When this changes between runs, every output is considered stale, as the generator cannot know
/// which files were affected by the change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Fingerprint {
    profile: String,
    version: String,
    minify: bool,
    site: PathBuf,
    templates: PathBuf,
    env: BTreeMap<String, String>,
}

impl Fingerprint {
    /// The path used to persist the fingerprint between builds.
    const PATH: &'static str = "build/fingerprint.json";

    pub(crate) fn new(
        args: &Args,
        site: &Path,
        templates: &Path,
        env: &BTreeMap<String, String>,
    ) -> Self {
        Self {
            profile: env!("CARGO_PROFILE").to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            minify: args.minify,
            site: site.to_path_buf(),
            templates: templates.to_path_buf(),
            env: env.clone(),
        }
    }

    /// Load the fingerprint from the previous build, if there was one.
    pub(crate) async fn load() -> Option<Self> {
        let source = tokio::fs::read_to_string(Self::PATH).await.ok()?;
        serde_json::from_str(&source).ok()
    }

    /// Persist the fingerprint for the next build.
    pub(crate) async fn save(&self) -> anyhow::Result<()> {
        if let Some(parent) = Path::new(Self::PATH).parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .context("failed to create build directory")?;
        }

        let source =
            serde_json::to_string_pretty(self).context("failed to serialize fingerprint")?;

        tokio::fs::write(Self::PATH, source)
            .await
            .context("failed to write fingerprint")
    }
}

/// Modification times for inputs that are not part of the content tree.
#[derive(Debug, Clone, Copy)]
pub(crate) struct InputTimes {
    pub(crate) site: OffsetDateTime,
    pub(crate) templates: OffsetDateTime,
    pub(crate) data: OffsetDateTime,
}

impl InputTimes {
    /// Get the latest times at which the content of the various paths has been modified.
    pub async fn get(
        site_path: impl AsRef<Path>,
        templates_path: impl AsRef<Path>,
    ) -> anyhow::Result<Self> {
        let site_modified = tokio::fs::metadata(site_path)
            .await
            .context("failed to inspect site configuration")?
            .modified()
            .context("failed to get modified time of site configuration")?;

        let templates_modified = DirEntry::collect(templates_path)
            .await
            .context("failed to collect templates")?
            .last_modified();

        let data_modified = DirEntry::collect("data")
            .await
            .context("failed to collect data files")?
            .last_modified();

        Ok(Self {
            site: OffsetDateTime::from(site_modified),
            templates: templates_modified,
            data: data_modified,
        })
    }
}

/// A dependency that can cause an output to be rebuilt.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Dep<'a> {
    /// The source entry itself.
    Source,
    /// The directory containing the source entry.
    ContainingDir,
    /// The top-level section of the content tree the source entry belongs to.
    Section,
    /// The parsed representation of the source for the given render target.
    Parsed(RenderTarget),
    /// Every file in the content tree.
    AllContent,
    /// Every template.
    Templates,
    /// Every file in the `data` directory.
    Data,
    /// The site configuration file.
    Site,
    /// An arbitrary input file or directory.
    Path(&'a Path),
}
