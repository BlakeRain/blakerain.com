use std::path::PathBuf;

use anyhow::Context;
use futures::{StreamExt, stream};
use tracing::Instrument;

use blakerain_com::page::Page;
use blakerain_com::render::RenderTarget;

use crate::builder::Builder;
use crate::cache::Dep;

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
        tracing::debug!(
            output = %rendered_path.display(),
            "skipping already rendered output"
        );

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

pub(crate) async fn process_special<S: Into<String>>(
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

/// Render all parsed pages, along with any pagination.
pub(crate) async fn render_all(builder: &Builder) -> anyhow::Result<()> {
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

        render_pagination(builder, page, page_size as usize)
            .await
            .with_context(|| format!("failed to render pagination for {:?}", page.path))?;
    }

    Ok(())
}
