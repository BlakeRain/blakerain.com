use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::Context;
use minijinja::value::Serde;
use serde::{Deserialize, Serialize};

use blakerain_com::parsing::yaml::parse_yaml;
use blakerain_com::render::RenderTarget;

use crate::builder::Builder;
use crate::cache::Dep;
use crate::pages::process_special;

#[derive(Debug, Serialize, Deserialize)]
struct Tags {
    tags: HashMap<String, Tag>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Tag {
    name: String,
    description: String,
}

/// Render the special pages (404, sitemap, feeds and tags) into the output.
pub(crate) async fn render_all(builder: &Builder) -> anyhow::Result<()> {
    process_special(
        builder,
        RenderTarget::Html,
        PathBuf::from("404.html"),
        "404.html",
        minijinja::context! { noindex => true },
        &[Dep::Templates, Dep::Data, Dep::Site],
    )
    .await
    .context("failed to render 404 page")?;

    process_special(
        builder,
        RenderTarget::Html,
        PathBuf::from("sitemap.xml"),
        "sitemap.xml",
        minijinja::context! {},
        &[Dep::AllContent, Dep::Templates, Dep::Data, Dep::Site],
    )
    .await
    .context("failed to render sitemap.xml")?;

    process_special(
        builder,
        RenderTarget::Rss,
        PathBuf::from("blog/index.xml"),
        "rss.xml",
        minijinja::context! { target => "blog" },
        &[Dep::AllContent, Dep::Templates, Dep::Data, Dep::Site],
    )
    .await
    .context("failed to render blog/index.xml")?;

    process_special(
        builder,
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
        builder,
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
            builder,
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

    Ok(())
}
