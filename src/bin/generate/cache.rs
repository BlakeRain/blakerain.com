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
        tracing::info!(path = ?Self::PATH, "loading fingerprint");

        let source = tokio::fs::read_to_string(Self::PATH)
            .await
            .inspect_err(|err| {
                tracing::warn!(
                    error = %err,
                    path = ?Self::PATH,
                    "failed to read fingerprint"
                );
            })
            .ok()?;

        serde_json::from_str(&source)
            .inspect_err(|err| {
                tracing::warn!(
                    error = %err,
                    path = ?Self::PATH,
                    "failed to parse fingerprint as JSON"
                );
            })
            .ok()
    }

    /// Persist the fingerprint for the next build.
    pub(crate) async fn save(&self) -> anyhow::Result<()> {
        if let Some(parent) = Path::new(Self::PATH).parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .inspect_err(|err| {
                    tracing::error!(
                        path = ?Self::PATH,
                        parent = ?parent,
                        error = %err,
                        "failed to create parent directory for metadata"
                    );
                })
                .context("failed to create build directory")?;
        }

        let source = serde_json::to_string_pretty(self)
            .inspect_err(|err| {
                tracing::error!(
                    error = ?err,
                    "failed to serialize fingerprint as JSON"
                );
            })
            .context("failed to serialize fingerprint")?;

        tracing::debug!(path = ?Self::PATH, "writing fingerprint");

        tokio::fs::write(Self::PATH, source)
            .await
            .inspect_err(|err| {
                tracing::error!(
                    path = ?Self::PATH,
                    error = %err,
                    "failed to write fingerprint"
                );
            })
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
            .map(OffsetDateTime::from)
            .context("failed to get modified time of site configuration")?;

        tracing::debug!("site last modified: {:?}", site_modified);

        let templates_modified = DirEntry::collect(templates_path)
            .await
            .context("failed to collect templates")?
            .last_modified();

        tracing::debug!("templates last modified: {:?}", templates_modified);

        let data_modified = DirEntry::collect("data")
            .await
            .context("failed to collect data files")?
            .last_modified();

        tracing::debug!("data last modified: {:?}", data_modified);

        Ok(Self {
            site: site_modified,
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
