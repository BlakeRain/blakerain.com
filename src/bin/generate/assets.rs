use std::path::{Path, PathBuf};

use anyhow::Context;

use two_face::theme::EmbeddedThemeName;

use crate::builder::Builder;
use crate::cache::Dep;
use crate::files::DirEntry;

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

/// Render and copy the site assets (CSS, JavaScript, static files and themes) into the output.
pub(crate) async fn render_all(builder: &Builder, minify: bool) -> anyhow::Result<()> {
    copy_static_files(builder)
        .await
        .context("failed to copy static files")?;

    render_themes()
        .await
        .context("failed to render syntax highlighting themes")?;

    render_css(builder)
        .await
        .context("failed to render site CSS")?;

    render_js(builder, minify)
        .await
        .context("failed to render site JS")?;

    copy_tool_scripts(builder)
        .await
        .context("failed to copy tool scripts")?;

    Ok(())
}
