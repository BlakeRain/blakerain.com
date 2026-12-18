mod args;
mod assets;
mod builder;
mod cache;
mod files;
mod pages;
mod parse;
mod special;

use anyhow::Context;
use blakerain_com::tracing::setup_tracing;
use clap::Parser;

use crate::args::Args;
use crate::builder::Builder;
use crate::files::DirEntry;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    setup_tracing(args.ansi, Some(args.verbose));

    let files = DirEntry::collect("content")
        .await
        .context("failed to collect content")?;

    let builder = Builder::new(&args, files).await?;
    let builder = parse::all(builder).await?;

    pages::render_all(&builder).await?;
    assets::render_all(&builder, args.minify).await?;
    special::render_all(&builder).await?;

    builder.save_fingerprint().await?;

    Ok(())
}
