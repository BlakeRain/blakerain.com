use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use anyhow::Context;
use minijinja::{Environment, value::Serde};
use time::OffsetDateTime;

use blakerain_com::{page::Page, render::RenderTarget, site::Site, templates::load_templates};

use crate::args::Args;
use crate::cache::{Dep, Fingerprint, InputTimes};
use crate::files::DirEntry;

pub(crate) struct Builder {
    inner: Arc<BuilderInner>,
}

#[derive(Clone)]
pub(crate) struct BuilderInner {
    site: Site,
    extra_env: BTreeMap<String, String>,
    pub(crate) minify_cfg: Option<minify_html::Cfg>,
    pub(crate) templates: Environment<'static>,
    templates_path: PathBuf,
    inputs: InputTimes,
    fingerprint: Fingerprint,
    force_rebuild: bool,
    pub(crate) files: DirEntry,
    pub(crate) pages: Vec<Page>,
}

impl std::ops::Deref for Builder {
    type Target = BuilderInner;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl Clone for Builder {
    fn clone(&self) -> Self {
        let inner = Arc::clone(&self.inner);
        Self { inner }
    }
}

impl Builder {
    pub(crate) async fn new(args: &Args, files: DirEntry) -> anyhow::Result<Self> {
        let extra_env = args.collect_env()?;
        let minify_cfg = args.get_minify_cfg();

        // Establish the path to the `site.yaml` file, falling back to repo-root. Then read the site
        // configuration.
        let site_path = args
            .site
            .clone()
            .unwrap_or_else(|| PathBuf::from("site.yaml"));
        tracing::debug!(path = ?site_path, "loading site configuration");
        let site = Site::load(&site_path).context("failed to load site configuration")?;

        let templates_path = args
            .templates
            .clone()
            .unwrap_or_else(|| PathBuf::from("templates"));
        tracing::debug!(path = ?templates_path, "loading templates");
        let templates = load_templates(&templates_path).context("failed to load templates")?;

        tracing::debug!("building input times");
        let inputs = InputTimes::get(&site_path, &templates_path)
            .await
            .context("failed to build input times")?;

        let fingerprint = Fingerprint::new(args, &site_path, &templates_path, &extra_env);
        let old_fingerprint = Fingerprint::load().await;
        let force_rebuild = old_fingerprint.as_ref() != Some(&fingerprint);

        if force_rebuild {
            tracing::info!("build options changed; rebuilding everything");
        }

        let pages = Vec::new();
        let inner = BuilderInner {
            site,
            extra_env,
            minify_cfg,
            templates,
            templates_path,
            inputs,
            fingerprint,
            force_rebuild,
            files,
            pages,
        };
        let inner = Arc::new(inner);
        Ok(Self { inner })
    }

    pub(crate) fn with_pages(mut self, pages: Vec<Page>) -> Self {
        Arc::make_mut(&mut self.inner).pages = pages;
        self
    }

    /// Persist the build fingerprint if the build options changed.
    pub(crate) async fn save_fingerprint(&self) -> anyhow::Result<()> {
        if !self.force_rebuild {
            return Ok(());
        }

        self.fingerprint.save().await
    }

    /// Find the template that should be used to render a page.
    ///
    /// A page can name its template explicitly with the `template` frontmatter key; otherwise the
    /// closest `page.html` in the page's section is used.
    pub(crate) fn find_template(&self, page: &Page) -> anyhow::Result<PathBuf> {
        if let Some(value) = page.frontmatter.get("template") {
            let Some(value) = value.as_str() else {
                tracing::error!(
                    path = %page.path.display(),
                    "'template' field of frontmatter was not a string"
                );

                anyhow::bail!("'template' in frontmatter was not a string");
            };

            return Ok(PathBuf::from(value));
        }

        let mut dir = page.base.clone();

        loop {
            let template_path = dir.join("page.html");

            if self.templates_path.join(&template_path).is_file() {
                return Ok(template_path);
            }

            let Some(parent) = dir.parent() else {
                break;
            };

            dir = parent.to_path_buf();
        }

        Ok(PathBuf::from("page.html"))
    }

    /// Find an entry in the content tree.
    ///
    /// Paths may either be relative to the root of the content tree (such as `Page::path`) or
    /// include the root itself (such as `DirEntry::path`).
    pub(crate) fn find_entry<P: AsRef<Path>>(&self, path: P) -> Option<(&DirEntry, &DirEntry)> {
        let path = path.as_ref();
        let path = path.strip_prefix(self.files.path()).unwrap_or(path);
        self.files.find(path)
    }

    /// Find the top-level section of the content tree that an entry belongs to.
    ///
    /// For example, `content/blog/some-post/index.md` belongs to the `content/blog` section;
    /// entries at the root of the content tree belong to the whole tree.
    fn find_section(&self, source: &DirEntry) -> Option<&DirEntry> {
        let path = source.path();
        let path = path.strip_prefix(self.files.path()).unwrap_or(path);

        let mut components = path.components();
        let Component::Normal(first) = components.next()? else {
            return None;
        };

        if components.next().is_none() {
            return Some(&self.files);
        }

        self.files.find(Path::new(first)).map(|(_, entry)| entry)
    }

    /// Determine the most recent modification time of a dependency.
    ///
    /// Returning `None` indicates that the dependency could not be resolved, in which case the
    /// output should be rebuilt.
    async fn dependency_time(&self, source: &DirEntry, dep: Dep<'_>) -> Option<OffsetDateTime> {
        match dep {
            Dep::Source => Some(source.last_modified()),

            Dep::ContainingDir => {
                let (dir, _) = self.find_entry(source.path())?;
                Some(dir.last_modified())
            }

            Dep::Section => Some(self.find_section(source)?.last_modified()),

            Dep::Parsed(target) => {
                let path = source.parsed_path(target);
                let metadata = tokio::fs::metadata(path).await.ok()?;
                Some(OffsetDateTime::from(metadata.modified().ok()?))
            }

            Dep::AllContent => Some(self.files.last_modified()),
            Dep::Templates => Some(self.inputs.templates),
            Dep::Data => Some(self.inputs.data),
            Dep::Site => Some(self.inputs.site),

            Dep::Path(path) => {
                let entry = DirEntry::collect(path).await.ok()?;
                Some(entry.last_modified())
            }
        }
    }

    /// Determine whether the file at `output` should be rebuilt from `source`.
    ///
    /// The output is rebuilt when it does not exist, when it cannot be inspected, when any of its
    /// dependencies cannot be resolved, or when any dependency is more recent than the output.
    pub(crate) async fn should_rebuild(
        &self,
        output: impl AsRef<Path>,
        source: &DirEntry,
        deps: &[Dep<'_>],
    ) -> bool {
        let output = output.as_ref();

        if self.force_rebuild {
            tracing::debug!(
                output = %output.display(),
                "rebuilding because 'force_rebuild' is set"
            );

            return true;
        }

        let mut newest = None::<OffsetDateTime>;

        for dep in deps {
            let Some(modified) = self.dependency_time(source, *dep).await else {
                tracing::debug!(
                    output = %output.display(),
                    ?dep,
                    "cannot determine dependency time; rebuilding"
                );

                return true;
            };

            newest = Some(newest.map_or(modified, |current| current.max(modified)));
        }

        let Some(newest) = newest else {
            if !output.is_file() {
                tracing::debug!(
                    output = %output.display(),
                    "rebuilding because output is not a file"
                );

                return true;
            }

            return false;
        };

        let Ok(metadata) = tokio::fs::metadata(output).await else {
            tracing::debug!(
                output = %output.display(),
                "rebuilding because output metadata is unavailable"
            );

            return true;
        };

        let Ok(modified) = metadata.modified() else {
            tracing::debug!(
                output = %output.display(),
                "rebuilding because output modified time is invalid"
            );

            return true;
        };

        if OffsetDateTime::from(modified) < newest {
            tracing::debug!(
                path = %output.display(),
                "output is older than its dependencies; rebuilding"
            );

            return true;
        }

        false
    }

    /// Build the context for a render operation.
    pub(crate) fn render_context(
        &self,
        page: &Page,
        target: RenderTarget,
        context: minijinja::Value,
    ) -> minijinja::Value {
        minijinja::context! {
            context,
            site => Serde(&self.inner.site),
            page => Serde(page),
            env => minijinja::context! {
                now => Serde(OffsetDateTime::now_utc()),
                today => Serde(OffsetDateTime::now_utc().date()),
                profile => env!("CARGO_PROFILE"),
                version => env!("CARGO_PKG_VERSION"),
                render_target => Serde(target),
                ..&self.extra_env
            }
        }
    }

    /// Render a page using the specified template.
    ///
    /// This takes the page to render, along with the render target and the template to render.
    /// Additional context for injection into the global `context` can be specified, and is passed
    /// onto `Builder::render_context()`.
    pub(crate) async fn render(
        &self,
        page: &Page,
        target: RenderTarget,
        context: minijinja::Value,
        template: String,
    ) -> anyhow::Result<String> {
        let builder = self.clone();
        let context = builder.render_context(page, target, context);
        let path = page.path.clone();

        tokio::task::spawn_blocking(move || {
            let template = builder
                .templates
                .get_template(&template)
                .context("cannot find page template")?;
            let result = template
                .render(context)
                .inspect_err(|err| {
                    tracing::error!(
                        path = %path.display(),
                        error = ?err,
                        "failed to render page template"
                    );
                })
                .context("failed to render page template")?;

            Ok(result)
        })
        .await
        .context("failed to join on task")?
    }

    /// Render a page using a template built from source.
    ///
    /// This takes the page to render, along with the render target and the source of the template
    /// to render. Additional context for injection into the global `context` can be specified, and
    /// is passed onto `Builder::render_context()`.
    pub(crate) async fn render_from(
        &self,
        page: &Page,
        target: RenderTarget,
        name: String,
        source: String,
    ) -> anyhow::Result<String> {
        let builder = self.clone();
        let context = builder.render_context(page, target, minijinja::context! {});
        let path = page.path.clone();

        tokio::task::spawn_blocking(move || {
            let template = builder
                .templates
                .template_from_named_str(&name, &source)
                .inspect_err(|err| {
                    tracing::error!(
                        path = %path.display(),
                        error = ?err,
                        "failed to parse page as template"
                    );
                })
                .context("failed to create page template")?;

            let result = template
                .render(context)
                .inspect_err(|err| {
                    tracing::error!(
                        path = %path.display(),
                        error = ?err,
                        "failed to render page template"
                    );
                })
                .context("failed to render page template")?;

            Ok(result)
        })
        .await
        .context("failed to join on task")?
    }
}
