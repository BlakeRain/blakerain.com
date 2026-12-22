use std::path::PathBuf;

use anyhow::Context;
use futures::{StreamExt, stream};
use tracing::Instrument;

use blakerain_com::page::Page;
use blakerain_com::parsing::load_frontmatter_and_source;
use blakerain_com::render::{RenderTarget, render};

use crate::builder::Builder;
use crate::cache::Dep;
use crate::files::DirEntry;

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
        tracing::debug!("directory has no page ('index.md' or 'index.html'); skipping");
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
        tracing::debug!(
            cache = %parsed.display(),
            "using cached page"
        );

        Page::read(parsed).context("failed to read page")?
    };

    Ok(Some(parsed))
}

/// Parse all pages in the content tree, returning the builder with the parsed pages attached.
pub(crate) async fn all(builder: Builder) -> anyhow::Result<Builder> {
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

                // Process the page for HTML, and keep the result.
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

    Ok(builder.with_pages(
        results
            .into_iter()
            .filter_map(Result::ok)
            .flatten()
            .collect(),
    ))
}
