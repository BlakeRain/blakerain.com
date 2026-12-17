use std::{
    collections::{BTreeMap, HashMap},
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use anyhow::Context;
use blakerain_com::{
    parse::load_frontmatter_and_source,
    parsing::yaml::parse_yaml,
    render::render,
    templates::load_templates,
    tracing::setup_tracing,
    types::{FileType, Page, PageMetadata, RenderTarget, Site},
};
use clap::Parser;
use futures::{StreamExt, stream};
use minijinja::{Environment, value::Serde};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use tracing::Instrument;
use two_face::theme::EmbeddedThemeName;

#[derive(Parser)]
struct Args {
    /// Enable logging ('-v' for debug, '-vv' for tracing)
    #[clap(short = 'v', long, action = clap::ArgAction::Count, global = true, env)]
    pub verbose: u8,

    /// Enable ANSI formatting in output (i.e. colours)
    #[arg(long, env)]
    pub ansi: Option<bool>,

    /// Override the base URL from the site configuration
    #[arg(long, env)]
    pub base_url: Option<String>,

    /// The path to the site configuration file
    #[arg(long, env)]
    pub site: Option<PathBuf>,

    /// The path to the directory containing our templates
    #[arg(long, env)]
    pub templates: Option<PathBuf>,

    /// Whether to minify the output
    #[arg(long, env)]
    pub minify: bool,

    /// Various additional environment variables
    #[arg(long, env)]
    pub env: Vec<String>,
}

impl Args {
    fn collect_env(&self) -> anyhow::Result<BTreeMap<String, String>> {
        let mut extra_env = BTreeMap::new();

        for env in &self.env {
            let Some((key, value)) = env.split_once('=') else {
                anyhow::bail!("invalid environment variable {env:?}");
            };

            extra_env.insert(key.to_string(), value.to_string());
        }

        Ok(extra_env)
    }

    fn get_minify_cfg(&self) -> Option<minify_html::Cfg> {
        if self.minify {
            let mut minify_cfg = minify_html::Cfg::new();
            minify_cfg.keep_comments = true;
            Some(minify_cfg)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone)]
enum DirEntry {
    // An index file, named `index.md`
    Index {
        path: PathBuf,
        metadata: PageMetadata,
    },
    // A raw HTML page, named `index.html`
    Html {
        path: PathBuf,
        metadata: PageMetadata,
    },
    // A normal file
    File {
        path: PathBuf,
        metadata: PageMetadata,
    },
    // A directory, containing other entries.
    Dir {
        path: PathBuf,
        metadata: PageMetadata,
        entries: Vec<DirEntry>,
    },
}

impl DirEntry {
    /// Recursively collect the contents of the directory
    pub async fn collect<P: AsRef<Path>>(path: P) -> anyhow::Result<DirEntry> {
        let path = path.as_ref().to_path_buf();
        let metadata = path.metadata().context("failed to retrieve metadata")?;
        let metadata = PageMetadata::try_from(metadata).context("failed to process metadata")?;

        if metadata.file_type == FileType::File {
            if path.file_name().is_some_and(|name| name == "index.md") {
                Ok(DirEntry::Index { path, metadata })
            } else if path.file_name().is_some_and(|name| name == "index.html") {
                Ok(DirEntry::Html { path, metadata })
            } else {
                Ok(DirEntry::File { path, metadata })
            }
        } else {
            let mut read_dir = tokio::fs::read_dir(&path)
                .await
                .context("failed to read directory")?;

            let mut entries = Vec::new();

            while let Some(entry) = read_dir
                .next_entry()
                .await
                .context("failed to read directory entry")?
            {
                let entry = Box::pin(DirEntry::collect(entry.path())).await?;
                entries.push(entry);
            }

            Ok(DirEntry::Dir {
                path,
                metadata,
                entries,
            })
        }
    }

    /// Check if this is an index file.
    pub fn is_index(&self) -> bool {
        matches!(self, Self::Index { .. })
    }

    /// Check if this is a raw HTML page.
    pub fn is_html(&self) -> bool {
        matches!(self, Self::Html { .. })
    }

    /// Check if this is a directory.
    pub fn is_dir(&self) -> bool {
        matches!(self, Self::Dir { .. })
    }

    /// Return the path to this entry.
    pub fn path(&self) -> &PathBuf {
        match self {
            Self::Index { path, .. } => path,
            Self::Html { path, .. } => path,
            Self::File { path, .. } => path,
            Self::Dir { path, .. } => path,
        }
    }

    /// Return the metadata for this entry.
    pub fn metadata(&self) -> &PageMetadata {
        match self {
            Self::Index { metadata, .. } => metadata,
            Self::Html { metadata, .. } => metadata,
            Self::File { metadata, .. } => metadata,
            Self::Dir { metadata, .. } => metadata,
        }
    }

    /// Return the path to the parsed content
    pub fn parsed_path(&self, target: RenderTarget) -> PathBuf {
        let path = self.path();
        PathBuf::from("build").join(
            path.strip_prefix("content")
                .unwrap_or(path)
                .with_extension(format!("{}.json", target.to_path_component())),
        )
    }

    /// Return the most recent last modified time
    pub fn last_modified(&self) -> OffsetDateTime {
        match self {
            Self::Index { metadata, .. } => metadata.modified,
            Self::Html { metadata, .. } => metadata.modified,
            Self::File { metadata, .. } => metadata.modified,
            Self::Dir {
                metadata, entries, ..
            } => entries
                .iter()
                .map(DirEntry::last_modified)
                .max()
                .unwrap_or(metadata.modified)
                .max(metadata.modified),
        }
    }

    pub fn find<P: AsRef<Path>>(&self, path: P) -> Option<(&DirEntry, &DirEntry)> {
        let mut parent = self;
        let mut current = self;

        for component in path.as_ref().components() {
            let Component::Normal(name) = component else {
                panic!("use of '.', '..' or root prefix");
            };

            let DirEntry::Dir { entries, .. } = current else {
                return None;
            };

            let next = entries
                .iter()
                .find(|entry| entry.path().file_name() == Some(name))?;

            parent = current;
            current = next;
        }

        Some((parent, current))
    }

    /// Iterate over this entry (including the entry itself)
    pub fn iter(&self) -> DirEntryIter<'_> {
        DirEntryIter::new(self)
    }

    /// Find the page (a Markdown `index.md` or raw HTML `index.html`) in this directory.
    pub fn get_page(&self) -> Option<&DirEntry> {
        let DirEntry::Dir { entries, .. } = self else {
            return None;
        };

        entries
            .iter()
            .find(|entry| entry.is_index() || entry.is_html())
    }
}

struct DirEntryIter<'a> {
    stack: Vec<&'a DirEntry>,
}

impl<'a> DirEntryIter<'a> {
    fn new(entry: &'a DirEntry) -> Self {
        Self { stack: vec![entry] }
    }
}

impl<'a> Iterator for DirEntryIter<'a> {
    type Item = &'a DirEntry;

    fn next(&mut self) -> Option<Self::Item> {
        let next = self.stack.pop()?;

        if let DirEntry::Dir { entries, .. } = next {
            for entry in entries.iter() {
                self.stack.push(entry);
            }
        }

        Some(next)
    }
}

/// The build options that affect the contents of the generated output.
///
/// When this changes between runs, every output is considered stale, as the generator cannot know
/// which files were affected by the change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Fingerprint {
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

    fn new(args: &Args, site: &Path, templates: &Path, env: &BTreeMap<String, String>) -> Self {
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
    async fn load() -> Option<Self> {
        let source = tokio::fs::read_to_string(Self::PATH).await.ok()?;
        serde_json::from_str(&source).ok()
    }

    /// Persist the fingerprint for the next build.
    async fn save(&self) -> anyhow::Result<()> {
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
struct InputTimes {
    site: OffsetDateTime,
    templates: OffsetDateTime,
    data: OffsetDateTime,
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
enum Dep<'a> {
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

struct Builder {
    inner: Arc<BuilderInner>,
}

#[derive(Clone)]
struct BuilderInner {
    site: Site,
    extra_env: BTreeMap<String, String>,
    minify_cfg: Option<minify_html::Cfg>,
    templates: Environment<'static>,
    templates_path: PathBuf,
    inputs: InputTimes,
    fingerprint: Fingerprint,
    force_rebuild: bool,
    files: DirEntry,
    pages: Vec<Page>,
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
    async fn new(args: &Args, files: DirEntry) -> anyhow::Result<Self> {
        let extra_env = args.collect_env()?;
        let minify_cfg = args.get_minify_cfg();

        // Establish the path to the `site.yaml` file, falling back to repo-root. Then read the site
        // configuration.
        let site_path = args
            .site
            .clone()
            .unwrap_or_else(|| PathBuf::from("site.yaml"));
        tracing::info!(path = ?site_path, "loading site configuration");
        let site = Site::load(&site_path).context("failed to load site configuration")?;

        let templates_path = args
            .templates
            .clone()
            .unwrap_or_else(|| PathBuf::from("templates"));
        tracing::info!(path = ?templates_path, "loading templates");
        let templates = load_templates(&templates_path).context("failed to load templates")?;

        let inputs = InputTimes::get(&site_path, &templates_path)
            .await
            .context("failed to build input times")?;

        let fingerprint = Fingerprint::new(&args, &site_path, &templates_path, &extra_env);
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

    fn with_pages(mut self, pages: Vec<Page>) -> Self {
        Arc::make_mut(&mut self.inner).pages = pages;
        self
    }

    /// Find the template that should be used to render a page.
    ///
    /// A page can name its template explicitly with the `template` frontmatter key; otherwise the
    /// closest `page.html` in the page's section is used.
    fn find_template(&self, page: &Page) -> anyhow::Result<PathBuf> {
        if let Some(value) = page.frontmatter.get("template") {
            let Some(value) = value.as_str() else {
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
    fn find_entry<P: AsRef<Path>>(&self, path: P) -> Option<(&DirEntry, &DirEntry)> {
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
    async fn should_rebuild(
        &self,
        output: impl AsRef<Path>,
        source: &DirEntry,
        deps: &[Dep<'_>],
    ) -> bool {
        let output = output.as_ref();

        if self.force_rebuild {
            return true;
        }

        let mut newest = None::<OffsetDateTime>;

        for dep in deps {
            let Some(modified) = self.dependency_time(source, *dep).await else {
                tracing::debug!(?dep, "cannot determine dependency time; rebuilding");
                return true;
            };

            newest = Some(newest.map_or(modified, |current| current.max(modified)));
        }

        let Some(newest) = newest else {
            return !output.is_file();
        };

        let Ok(metadata) = tokio::fs::metadata(output).await else {
            return true;
        };

        let Ok(modified) = metadata.modified() else {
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
    fn render_context(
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
    async fn render(
        &self,
        page: &Page,
        target: RenderTarget,
        context: minijinja::Value,
        template: String,
    ) -> anyhow::Result<String> {
        let builder = self.clone();
        let context = builder.render_context(page, target, context);

        tokio::task::spawn_blocking(move || {
            let template = builder
                .templates
                .get_template(&template)
                .context("cannot find page template")?;
            let result = template
                .render(context)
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
    async fn render_from(
        &self,
        page: &Page,
        target: RenderTarget,
        name: String,
        source: String,
    ) -> anyhow::Result<String> {
        let builder = self.clone();
        let context = builder.render_context(page, target, minijinja::context! {});

        tokio::task::spawn_blocking(move || {
            let template = builder
                .templates
                .template_from_named_str(&name, &source)
                .context("failed to create page template")?;

            let result = template
                .render(context)
                .context("failed to render page template")?;

            Ok(result)
        })
        .await
        .context("failed to join on task")?
    }
}

/// Parse a page from its source, dispatching on whether it is Markdown or raw HTML.
async fn parse_page(
    builder: Builder,
    target: RenderTarget,
    entry: &DirEntry,
) -> anyhow::Result<Page> {
    if entry.is_html() {
        return parse_html_page(target, entry).await;
    }

    parse_markdown_page(builder, target, entry).await
}

/// Parse a raw HTML page (e.g. one of the tools): the front-matter is parsed and the body is kept
/// verbatim, rather than being rendered as a template or converted from Markdown.
async fn parse_html_page(target: RenderTarget, entry: &DirEntry) -> anyhow::Result<Page> {
    let path = entry.path();

    let page = Page::from_html(path)
        .with_context(|| format!("failed to parse HTML page: {}", path.display()))?;

    let output = entry.parsed_path(target);
    if let Some(parent) = output.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .with_context(|| format!("failed to create parent directory: {}", output.display()))?;
    }

    tracing::info!(?path, ?output, "Parsed HTML page");

    page.write(output).context("failed to write page JSON")?;

    Ok(page)
}

/// Parse a Markdown page (which is most of the pages in this site) and return a `Page`.
///
/// This function also stores the cache of the `Page` structure in the `build/` directory, where the
/// name of the file corresponds to the chosen `RenderTarget`. For example, HTML rendering writes to
/// `page.html.json`, whereas RSS rendering stores in `page.rss.json`.
///
/// The page itself is first rendered as a Minijinja template, with an empty `Page` containing only
/// the basic information. The output of this is then parsed as Markdown and then rendered to HTML.
async fn parse_markdown_page(
    builder: Builder,
    target: RenderTarget,
    entry: &DirEntry,
) -> anyhow::Result<Page> {
    let path = entry.path();

    let (frontmatter, source) = load_frontmatter_and_source(path)?;

    let path = path.strip_prefix("content").unwrap_or(path);
    let base = path.parent().map(PathBuf::from).unwrap_or_default();

    let mut page = Page {
        path: path.to_owned(),
        base: base.clone(),
        name: path
            .file_stem()
            .context("failed to get file stem")?
            .to_string_lossy()
            .to_string(),
        metadata: entry.metadata().clone(),
        frontmatter,
        summary: None,
        summary_text: None,
        toc: Vec::new(),
        content: String::new(),
        word_count: 0,
        reading_time: 0,
    };

    let source = builder
        .render_from(
            &page,
            target,
            path.file_name()
                .context("failed to get filename")?
                .to_string_lossy()
                .to_string(),
            source.join("\n"),
        )
        .await
        .context("failed to render page template")?;

    let options = pulldown_cmark::Options::all();
    let parser = pulldown_cmark::Parser::new_ext(&source, options);
    let parser = pulldown_cmark::utils::TextMergeWithOffset::new(parser.into_offset_iter());
    let rendered = render(
        &builder.templates,
        builder.render_context(&page, target, minijinja::context! {}),
        &page.base.to_string_lossy(),
        parser,
    )
    .context("failed to render page as markdown")?;

    page.expand_from_rendered(rendered);

    let output = entry.parsed_path(target);
    if let Some(parent) = output.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .with_context(|| format!("failed to create parent directory: {}", output.display()))?;
    }

    tracing::info!(?path, ?output, "Parsed page content");

    page.write(output).context("failed to write page JSON")?;

    Ok(page)
}

/// Process the `index.md` in the given directory, returning a `Page`.
///
/// If no `index.md` is found, then no `Page` is returned. Neither are raw HTML pages considered
/// when processing RSS.
///
/// If the cache of the parsed page (rendered Markdown) as stored by `parse_page()` is not
/// out-of-date, that cache is used instead. Otherwise, the `parse_page()` function is used to parse
/// and render the Markdown.
async fn process_dir(
    builder: Builder,
    target: RenderTarget,
    entry: &DirEntry,
) -> anyhow::Result<Option<Page>> {
    let Some(index) = entry.get_page() else {
        tracing::info!("directory has no page ('index.md' or 'index.html'); skipping");
        return Ok(None);
    };

    // Raw HTML pages (the tools) are not part of any feed.
    if index.is_html() && target == RenderTarget::Rss {
        return Ok(None);
    }

    let parsed = index.parsed_path(target);

    // Raw HTML pages are not rendered as templates, so they only depend on the source file.
    let deps: &[Dep<'_>] = if index.is_html() {
        &[Dep::Source]
    } else {
        &[
            Dep::Source,
            Dep::ContainingDir,
            Dep::Templates,
            Dep::Data,
            Dep::Site,
        ]
    };

    let parsed = if builder.should_rebuild(&parsed, index, deps).await {
        parse_page(builder.clone(), target, index)
            .await
            .context("failed to parse page")?
    } else {
        Page::read(parsed).context("failed to read page")?
    };

    Ok(Some(parsed))
}

/// Write HTML to the given location.
///
/// This will first make sure that the parent directories exist for the output path, and then will
/// optionally minify the HTML before writing it to the output.
async fn write_html(builder: &Builder, path: PathBuf, html: String) -> anyhow::Result<()> {
    let result = if let Some(ref cfg) = builder.minify_cfg {
        minify_html::minify(html.as_bytes(), cfg)
    } else {
        html.as_bytes().to_vec()
    };

    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .with_context(|| format!("failed to create parent directory: {}", path.display()))?;
    }

    tokio::fs::write(path, result)
        .await
        .context("failed to write rendered HTML")?;

    Ok(())
}

/// Render a page as HTML if it is out-of-date.
///
/// This function checks if the rendered HTML in the `output/` directory is out-of-date relative to
/// the parsed page (for HTML render target), the section in which the page resides (useful for
/// related articles), the templates, data, and site configuration.
///
/// If the HTML is out-of-date, a new HTML file is rendered using the inferred template for the page
/// (e.g. `blog/page.html`).
async fn render_page(builder: Builder, page: &Page) -> anyhow::Result<()> {
    let Some((_, entry)) = builder.find_entry(&page.path) else {
        anyhow::bail!("cannot find entry for page {:?}", page.path);
    };

    let rendered_path = PathBuf::from("output").join(page.path.with_extension("html"));

    if !builder
        .should_rebuild(
            &rendered_path,
            entry,
            &[
                Dep::Parsed(RenderTarget::Html),
                Dep::Section,
                Dep::Templates,
                Dep::Data,
                Dep::Site,
            ],
        )
        .await
    {
        return Ok(());
    }

    let template = builder
        .find_template(page)
        .context("cannot find template for page")?;
    let template = template.to_string_lossy().to_string();

    tracing::info!(
        page = %page.path.display(),
        template = ?template,
        "rendering page"
    );

    let result = builder
        .render(page, RenderTarget::Html, minijinja::context! {}, template)
        .await?;

    write_html(&builder, rendered_path, result).await
}

async fn process_special<S: Into<String>>(
    builder: &Builder,
    render_target: RenderTarget,
    target: PathBuf,
    template: S,
    context: minijinja::Value,
    deps: &[Dep<'_>],
) -> anyhow::Result<()> {
    let rendered_path = PathBuf::from("output").join(&target);

    if !builder
        .should_rebuild(&rendered_path, &builder.files, deps)
        .await
    {
        return Ok(());
    }

    let result = builder
        .render(
            &Page::special(target),
            render_target,
            context,
            template.into(),
        )
        .await?;

    write_html(builder, rendered_path, result).await
}

async fn render_pagination(
    builder: &Builder,
    index: &Page,
    page_size: usize,
) -> anyhow::Result<()> {
    let base = index.base.clone();
    let template = builder
        .find_template(index)
        .context("cannot find template for paginated section")?
        .to_string_lossy()
        .to_string();

    let count = builder
        .pages
        .iter()
        .filter(|page| page.path != index.path && page.path.starts_with(&base))
        .count();

    let page_size = page_size.max(1);
    let total_pages = count.div_ceil(page_size);

    if total_pages < 2 {
        return Ok(());
    }

    let Some((_, entry)) = builder.find_entry(&index.path) else {
        anyhow::bail!("cannot find entry for paginated page {:?}", index.path);
    };

    for page_number in 2..=total_pages {
        let output = PathBuf::from("output")
            .join(&base)
            .join("page")
            .join(page_number.to_string())
            .join("index.html");

        if !builder
            .should_rebuild(
                &output,
                entry,
                &[
                    Dep::Parsed(RenderTarget::Html),
                    Dep::Section,
                    Dep::Templates,
                    Dep::Data,
                    Dep::Site,
                ],
            )
            .await
        {
            continue;
        }

        tracing::info!(
            section = %base.display(),
            page = page_number,
            "rendering paginated page"
        );

        let rendered = builder
            .render(
                index,
                RenderTarget::Html,
                minijinja::context! { page_number => page_number },
                template.clone(),
            )
            .await?;

        write_html(builder, output, rendered).await?;
    }

    Ok(())
}

async fn render_themes() -> anyhow::Result<()> {
    let themes = two_face::theme::extra();

    // The theme stylesheets are `@import`ed by `assets/css/syntax.css`, so they have to be
    // written into `assets/css/themes` for PostCSS to resolve (and inline) them.
    let base = PathBuf::from("assets").join("css").join("themes");

    tokio::fs::create_dir_all(&base)
        .await
        .context("failed to create themes CSS directory")?;

    for theme in [
        EmbeddedThemeName::CatppuccinLatte,
        EmbeddedThemeName::CatppuccinMocha,
    ] {
        let name = theme.as_name().to_lowercase().replace(' ', "-");
        let path = base.join(&name).with_extension("css");

        if path.exists() {
            continue;
        }

        let css = two_face::re_exports::syntect::html::css_for_theme_with_class_style(
            themes.get(theme),
            two_face::re_exports::syntect::html::ClassStyle::SpacedPrefixed { prefix: "syn-" },
        )
        .context("failed to generate theme CSS")?;

        let css = if theme == EmbeddedThemeName::CatppuccinMocha {
            format!("@media (prefers-color-scheme: dark) {{\n{css}\n}}\n")
        } else {
            format!("{css}\n")
        };

        tracing::info!(
            path = %path.display(),
            theme = %name,
            "writing Catppuccin theme CSS file"
        );

        tokio::fs::write(&path, css)
            .await
            .context("failed to write theme CSS")?;
    }

    Ok(())
}

async fn copy_static_files(builder: &Builder) -> anyhow::Result<()> {
    let static_files = DirEntry::collect("static")
        .await
        .context("failed to collect static files")?;

    for static_file in static_files.iter() {
        let DirEntry::File { path, .. } = static_file else {
            continue;
        };

        let target_path =
            PathBuf::from("output")
                .join(path.strip_prefix("static").with_context(|| {
                    format!("failed to strip 'static/' prefix from {:?}", path)
                })?);

        if !builder
            .should_rebuild(&target_path, static_file, &[Dep::Source])
            .await
        {
            continue;
        }

        if let Some(parent) = target_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .context("failed to create parent directory")?;
        }

        tracing::info!(
            path = %path.display(),
            "copying static file"
        );

        tokio::fs::copy(path, target_path)
            .await
            .context("failed to copy static file")?;
    }

    Ok(())
}

async fn render_css(builder: &Builder) -> anyhow::Result<()> {
    let base = PathBuf::from("output").join("css");
    let output = base.join("main.css");

    if !builder
        .should_rebuild(
            &output,
            &builder.files,
            &[
                Dep::Path(Path::new("assets/css")),
                Dep::Path(Path::new("postcss.config.js")),
            ],
        )
        .await
    {
        return Ok(());
    }

    tokio::fs::create_dir_all(&base)
        .await
        .context("failed to create CSS directory")?;

    let previous = tokio::fs::metadata(&output)
        .await
        .ok()
        .and_then(|metadata| metadata.modified().ok());

    let status = tokio::process::Command::new("pnpm")
        .arg("postcss")
        .arg("assets/css/main.css")
        .arg("-o")
        .arg("output/css/main.css")
        .status()
        .await
        .context("failed to run pnpm postcss")?;

    if !status.success() {
        anyhow::bail!("failed to run pnpm postcss");
    }

    // `postcss-cli` does not write the output file if its contents are unchanged, which would
    // leave the output older than its inputs and cause us to rebuild the CSS on every run. In
    // that case, rewrite the file to refresh its modification time.
    let current = tokio::fs::metadata(&output)
        .await
        .ok()
        .and_then(|metadata| metadata.modified().ok());

    if current == previous && current.is_some() {
        let css = tokio::fs::read(&output)
            .await
            .context("failed to read generated CSS")?;

        tokio::fs::write(&output, css)
            .await
            .context("failed to refresh generated CSS")?;
    }

    Ok(())
}

async fn render_js(builder: &Builder, minify: bool) -> anyhow::Result<()> {
    let js = DirEntry::collect("assets/js")
        .await
        .context("failed to collect JavaScript files")?;

    for js in js.iter() {
        let DirEntry::File { path, .. } = js else {
            continue;
        };

        let target_path =
            PathBuf::from("output")
                .join(path.strip_prefix("assets").with_context(|| {
                    format!("failed to strip 'assets/' prefix from {:?}", path)
                })?);

        if !builder
            .should_rebuild(&target_path, js, &[Dep::Source])
            .await
        {
            continue;
        }

        if let Some(parent) = target_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .context("failed to create parent directory")?;
        }

        if minify {
            tracing::info!(
                path = %path.display(),
                "minifying JavaScript file"
            );

            let status = tokio::process::Command::new("pnpm")
                .arg("terser")
                .arg(js.path())
                .arg("-o")
                .arg(target_path)
                .status()
                .await
                .context("failed to run pnpm postcss")?;

            if !status.success() {
                anyhow::bail!("failed to run pnpm postcss");
            }
        } else {
            tracing::info!(
                path = %path.display(),
                "copying JavaScript file"
            );

            tokio::fs::copy(path, target_path)
                .await
                .context("failed to copy static file")?;
        }
    }

    Ok(())
}

/// Copy the tool scripts (`content/tools/**/*.js`) verbatim into `output/tools`, where they are
/// loaded by the browser as ES modules.
async fn copy_tool_scripts(builder: &Builder) -> anyhow::Result<()> {
    let scripts = DirEntry::collect("content/tools")
        .await
        .context("failed to collect tool scripts")?;

    for script in scripts.iter() {
        let DirEntry::File { path, .. } = script else {
            continue;
        };

        if path.extension().and_then(|ext| ext.to_str()) != Some("js") {
            continue;
        }

        let target_path = PathBuf::from("output").join(
            path.strip_prefix("content")
                .with_context(|| format!("failed to strip 'content/' prefix from {:?}", path))?,
        );

        if !builder
            .should_rebuild(&target_path, script, &[Dep::Source])
            .await
        {
            continue;
        }

        if let Some(parent) = target_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .context("failed to create parent directory")?;
        }

        tracing::info!(
            path = %path.display(),
            "copying tool script"
        );

        tokio::fs::copy(path, target_path)
            .await
            .context("failed to copy tool script")?;
    }

    Ok(())
}

#[derive(Debug, Serialize, Deserialize)]
struct Tags {
    tags: HashMap<String, Tag>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Tag {
    name: String,
    description: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    setup_tracing(args.ansi, Some(args.verbose));

    let files = DirEntry::collect("content")
        .await
        .context("failed to collect content")?;
    let builder = Builder::new(&args, files).await?;

    let results = stream::iter(builder.files.iter().filter(|entry| entry.is_dir()))
        .map(|dir| {
            let builder = builder.clone();
            async move {
                // Process the page for RSS; but we don't want that page for rendering.
                process_dir(builder.clone(), RenderTarget::Rss, dir)
                    .await
                    .inspect_err(|err| {
                        tracing::error!(error = ?err, "failed to process directory (for RSS)");
                    })?;

                // process the page for HTML, and keep the result.
                process_dir(builder, RenderTarget::Html, dir)
                    .await
                    .inspect_err(|err| {
                        tracing::error!(error = ?err, "failed to process directory");
                    })
            }
            .instrument(tracing::info_span!("parse", dir = %dir.path().display()))
        })
        .buffer_unordered(8)
        .collect::<Vec<_>>()
        .await;

    if results.iter().any(Result::is_err) {
        anyhow::bail!("error(s) encountered processing markdown");
    }

    let builder = builder.with_pages(
        results
            .into_iter()
            .filter_map(Result::ok)
            .flatten()
            .collect(),
    );

    let results = stream::iter(builder.pages.iter())
        .map(|page| {
            let builder = builder.clone();
            async move {
                render_page(builder, page).await.inspect_err(|err| {
                    tracing::error!(error = %err, "failed to render page");
                })
            }
            .instrument(tracing::info_span!("render", page = %page.path.display()))
        })
        .buffer_unordered(8)
        .collect::<Vec<_>>()
        .await;

    if results.iter().any(Result::is_err) {
        anyhow::bail!("error(s) encountered rendering pages");
    }

    for page in builder.pages.iter() {
        let Some(page_size) = page
            .frontmatter
            .get("paginate")
            .and_then(serde_json::Value::as_u64)
        else {
            continue;
        };

        render_pagination(&builder, page, page_size as usize)
            .await
            .with_context(|| format!("failed to render pagination for {:?}", page.path))?;
    }

    copy_static_files(&builder)
        .await
        .context("failed to copy static files")?;

    render_themes()
        .await
        .context("failed to render syntax highlighting themes")?;

    render_css(&builder)
        .await
        .context("failed to render site CSS")?;

    render_js(&builder, args.minify)
        .await
        .context("failed to render site JS")?;

    copy_tool_scripts(&builder)
        .await
        .context("failed to copy tool scripts")?;

    process_special(
        &builder,
        RenderTarget::Html,
        PathBuf::from("404.html"),
        "404.html",
        minijinja::context! { noindex => true },
        &[Dep::Templates, Dep::Data, Dep::Site],
    )
    .await
    .context("failed to render 404 page")?;

    process_special(
        &builder,
        RenderTarget::Html,
        PathBuf::from("sitemap.xml"),
        "sitemap.xml",
        minijinja::context! {},
        &[Dep::AllContent, Dep::Templates, Dep::Data, Dep::Site],
    )
    .await
    .context("failed to render sitemap.xml")?;

    process_special(
        &builder,
        RenderTarget::Rss,
        PathBuf::from("blog/index.xml"),
        "rss.xml",
        minijinja::context! { target => "blog" },
        &[Dep::AllContent, Dep::Templates, Dep::Data, Dep::Site],
    )
    .await
    .context("failed to render blog/index.xml")?;

    process_special(
        &builder,
        RenderTarget::Rss,
        PathBuf::from("index.xml"),
        "rss.xml",
        minijinja::context! {},
        &[Dep::AllContent, Dep::Templates, Dep::Data, Dep::Site],
    )
    .await
    .context("failed to render index.xml")?;

    let tags = tokio::fs::read_to_string("data/tags.yaml")
        .await
        .context("failed to read 'tags.yaml'")?;
    let tags = parse_yaml(&tags).context("failed to parse 'tags.yaml'")?;
    let tags = serde_json::from_value::<Tags>(tags).context("failed to parse 'tags.yaml'")?;

    process_special(
        &builder,
        RenderTarget::Html,
        PathBuf::from("tags/index.html"),
        "tags.html",
        minijinja::context! {
            ..Serde(&tags)
        },
        &[Dep::AllContent, Dep::Templates, Dep::Data, Dep::Site],
    )
    .await
    .context("failed to render tags/index.html")?;

    for tag_name in tags.tags.keys() {
        process_special(
            &builder,
            RenderTarget::Html,
            PathBuf::from("tags").join(tag_name).join("index.html"),
            "tag.html",
            minijinja::context! {
                tag => tag_name
            },
            &[Dep::AllContent, Dep::Templates, Dep::Data, Dep::Site],
        )
        .await
        .with_context(|| format!("failed to render tags/{}/index.html", tag_name))?;
    }

    if builder.force_rebuild {
        builder
            .fingerprint
            .save()
            .await
            .context("failed to save build fingerprint")?;
    }

    Ok(())
}
