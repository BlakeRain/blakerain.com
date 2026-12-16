use std::{
    collections::HashMap,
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
    fn collect_env(&self) -> anyhow::Result<HashMap<String, String>> {
        let mut extra_env = HashMap::new();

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

        for entry in entries {
            if entry.is_index() || entry.is_html() {
                return Some(entry);
            }
        }

        None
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
        let Some(next) = self.stack.pop() else {
            return None;
        };

        if let DirEntry::Dir { entries, .. } = next {
            for entry in entries.iter() {
                self.stack.push(entry);
            }
        }

        Some(next)
    }
}

struct Builder {
    inner: Arc<BuilderInner>,
}

#[derive(Clone)]
struct BuilderInner {
    site: Site,
    extra_env: HashMap<String, String>,
    minify_cfg: Option<minify_html::Cfg>,
    templates: Environment<'static>,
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
    fn new(
        site: Site,
        extra_env: HashMap<String, String>,
        minify_cfg: Option<minify_html::Cfg>,
        templates: Environment<'static>,
        files: DirEntry,
    ) -> Self {
        let pages = Vec::new();
        let inner = BuilderInner {
            site,
            extra_env,
            minify_cfg,
            templates,
            files,
            pages,
        };
        let inner = Arc::new(inner);
        Self { inner }
    }

    fn with_pages(mut self, pages: Vec<Page>) -> Self {
        Arc::make_mut(&mut self.inner).pages = pages;
        self
    }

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

    async fn render(
        &self,
        page: &Page,
        target: RenderTarget,
        context: minijinja::Value,
        template: String,
    ) -> anyhow::Result<String> {
        let builder = self.clone();
        let context = builder.render_context(page, target, context);

        let result = tokio::task::spawn_blocking(move || {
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
        .context("failed to join on task")?;

        result
    }

    async fn render_from(
        &self,
        page: &Page,
        target: RenderTarget,
        name: String,
        source: String,
    ) -> anyhow::Result<String> {
        let builder = self.clone();
        let context = builder.render_context(page, target, minijinja::context! {});

        let result = tokio::task::spawn_blocking(move || {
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
        .context("failed to join on task")?;

        result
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

async fn parse_markdown_page(
    builder: Builder,
    target: RenderTarget,
    entry: &DirEntry,
) -> anyhow::Result<Page> {
    let path = entry.path();

    let (frontmatter, source) = load_frontmatter_and_source(path)?;

    let path = path.strip_prefix("content").unwrap_or(path);
    let base = path
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(PathBuf::new);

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

async fn is_path_older<P: AsRef<Path>>(path: P, time: OffsetDateTime) -> std::io::Result<bool> {
    let metadata = tokio::fs::metadata(path).await?;
    let modified = metadata.modified()?;
    Ok(OffsetDateTime::from(modified) < time)
}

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
    let parsed = if !parsed.is_file()
        || is_path_older(&parsed, index.last_modified())
            .await
            .is_ok_and(|result| result)
    {
        parse_page(builder.clone(), target, index)
            .await
            .context("failed to parse page")?
    } else {
        Page::read(parsed).context("failed to read page")?
    };

    Ok(Some(parsed))
}

async fn write_rendered(
    builder: &Builder,
    rendered_path: PathBuf,
    rendered: String,
) -> anyhow::Result<()> {
    let result = if let Some(ref cfg) = builder.minify_cfg {
        minify_html::minify(rendered.as_bytes(), cfg)
    } else {
        rendered.as_bytes().to_vec()
    };

    if let Some(parent) = rendered_path.parent() {
        tokio::fs::create_dir_all(parent).await.with_context(|| {
            format!(
                "failed to create parent directory: {}",
                rendered_path.display()
            )
        })?;
    }

    tokio::fs::write(rendered_path, result)
        .await
        .context("failed to write rendered HTML")?;

    Ok(())
}

async fn render_page(builder: Builder, page: &Page) -> anyhow::Result<()> {
    let Some((dir, _)) = builder.files.find(&page.path) else {
        anyhow::bail!("cannot find entry for page {:?}", page.path);
    };

    let rendered_path = PathBuf::from("output").join(page.path.with_extension("html"));
    if rendered_path.is_file()
        && !is_path_older(&rendered_path, dir.last_modified())
            .await
            .is_ok_and(|result| result)
    {
        return Ok(());
    }

    let template = page
        .find_template()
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

    write_rendered(&builder, rendered_path, result).await
}

async fn process_special<S: Into<String>>(
    builder: &Builder,
    render_target: RenderTarget,
    target: PathBuf,
    template: S,
    context: minijinja::Value,
) -> anyhow::Result<()> {
    let rendered_path = PathBuf::from("output").join(&target);
    let result = builder
        .render(
            &Page::special(target),
            render_target,
            context,
            template.into(),
        )
        .await?;

    write_rendered(builder, rendered_path, result).await
}

async fn render_pagination(
    builder: &Builder,
    index: &Page,
    page_size: usize,
) -> anyhow::Result<()> {
    let base = index.base.clone();
    let template = index
        .find_template()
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

    let last_modified = builder
        .files
        .find(&base)
        .map(|(_, dir)| dir.last_modified());

    for page_number in 2..=total_pages {
        let output = PathBuf::from("output")
            .join(&base)
            .join("page")
            .join(page_number.to_string())
            .join("index.html");

        if let Some(last_modified) = last_modified {
            if output.is_file()
                && !is_path_older(&output, last_modified)
                    .await
                    .is_ok_and(|older| older)
            {
                continue;
            }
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

        write_rendered(builder, output, rendered).await?;
    }

    Ok(())
}

async fn render_themes() -> anyhow::Result<()> {
    let themes = two_face::theme::extra();

    // The theme stylesheets are `@import`ed by `assets/css/syntax.css`, so they have to be
    // written into `assets/css/themes` for postcss to resolve (and inline) them.
    let base = PathBuf::from("assets").join("css").join("themes");

    tokio::fs::create_dir_all(&base)
        .await
        .context("failed to create themes CSS directory")?;

    for theme in [
        EmbeddedThemeName::CatppuccinLatte,
        EmbeddedThemeName::CatppuccinMocha,
    ] {
        let name = theme.as_name().to_lowercase().replace(' ', "-");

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

        tokio::fs::write(base.join(name).with_extension("css"), css)
            .await
            .context("failed to write theme CSS")?;
    }

    Ok(())
}

async fn copy_static_files() -> anyhow::Result<()> {
    let static_files = DirEntry::collect("static")
        .await
        .context("failed to collect static files")?;

    for static_file in static_files.iter() {
        let DirEntry::File { path, metadata, .. } = static_file else {
            continue;
        };

        let target_path =
            PathBuf::from("output")
                .join(path.strip_prefix("static").with_context(|| {
                    format!("failed to strip 'static/' prefix from {:?}", path)
                })?);

        if !target_path.is_file()
            || is_path_older(&target_path, metadata.modified)
                .await
                .is_ok_and(|result| result)
        {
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
    }

    Ok(())
}

async fn render_css() -> anyhow::Result<()> {
    let base = PathBuf::from("output").join("css");

    tokio::fs::create_dir_all(&base)
        .await
        .context("failed to create CSS directory")?;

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

    Ok(())
}

async fn render_js(minify: bool) -> anyhow::Result<()> {
    let js = DirEntry::collect("assets/js")
        .await
        .context("failed to collect JavaScript files")?;

    for js in js.iter() {
        let DirEntry::File { path, metadata, .. } = js else {
            continue;
        };

        let target_path =
            PathBuf::from("output")
                .join(path.strip_prefix("assets").with_context(|| {
                    format!("failed to strip 'assets/' prefix from {:?}", path)
                })?);

        if !target_path.is_file()
            || is_path_older(&target_path, metadata.modified)
                .await
                .is_ok_and(|result| result)
        {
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
    }

    Ok(())
}

/// Copy the tool scripts (`content/tools/**/*.js`) verbatim into `output/tools`, where they are
/// loaded by the browser as ES modules.
async fn copy_tool_scripts() -> anyhow::Result<()> {
    let scripts = DirEntry::collect("content/tools")
        .await
        .context("failed to collect tool scripts")?;

    for script in scripts.iter() {
        let DirEntry::File { path, metadata, .. } = script else {
            continue;
        };

        if path.extension().and_then(|ext| ext.to_str()) != Some("js") {
            continue;
        }

        let target_path = PathBuf::from("output").join(
            path.strip_prefix("content")
                .with_context(|| format!("failed to strip 'content/' prefix from {:?}", path))?,
        );

        if !target_path.is_file()
            || is_path_older(&target_path, metadata.modified)
                .await
                .is_ok_and(|result| result)
        {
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

    let extra_env = args.collect_env()?;
    let minify_cfg = args.get_minify_cfg();

    let site = args.site.unwrap_or_else(|| PathBuf::from("site.yaml"));
    tracing::info!(path = ?site, "loading site configuration");
    let site = Site::load(site).context("failed to load site configuration")?;

    let templates = args.templates.unwrap_or_else(|| PathBuf::from("templates"));
    tracing::info!(path = ?templates, "loading templates");
    let templates = load_templates(templates).context("failed to load templates")?;

    let files = DirEntry::collect("content")
        .await
        .context("failed to collect content")?;

    let builder = Builder::new(site, extra_env, minify_cfg, templates, files);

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
            .filter_map(|page| page)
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

    copy_static_files()
        .await
        .context("failed to copy static files")?;

    render_themes()
        .await
        .context("failed to render syntax highlighting themes")?;

    render_css().await.context("failed to render site CSS")?;

    render_js(args.minify)
        .await
        .context("failed to render site JS")?;

    copy_tool_scripts()
        .await
        .context("failed to copy tool scripts")?;

    process_special(
        &builder,
        RenderTarget::Html,
        PathBuf::from("404.html"),
        "404.html",
        minijinja::context! { noindex => true },
    )
    .await
    .context("failed to render 404 page")?;

    process_special(
        &builder,
        RenderTarget::Html,
        PathBuf::from("sitemap.xml"),
        "sitemap.xml",
        minijinja::context! {},
    )
    .await
    .context("failed to render sitemap.xml")?;

    process_special(
        &builder,
        RenderTarget::Rss,
        PathBuf::from("blog/index.xml"),
        "rss.xml",
        minijinja::context! { target => "blog" },
    )
    .await
    .context("failed to render blog/index.xml")?;

    process_special(
        &builder,
        RenderTarget::Rss,
        PathBuf::from("index.xml"),
        "rss.xml",
        minijinja::context! {},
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
    )
    .await
    .context("failed to render tags/index.html")?;

    for tag_name in tags.tags.keys() {
        process_special(
            &builder,
            RenderTarget::Html,
            PathBuf::from("tags").join(&tag_name).join("index.html"),
            "tag.html",
            minijinja::context! {
                tag => tag_name
            },
        )
        .await
        .with_context(|| format!("failed to render tags/{}/index.html", tag_name))?;
    }

    Ok(())
}
