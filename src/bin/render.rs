use std::{
    collections::HashMap,
    io::{Read, Write},
    path::PathBuf,
};

use anyhow::Context;
use blakerain_com::{
    parsing::yaml::parse_yaml, templates::load_templates, tracing::setup_tracing, types::Site,
};
use clap::Parser;
use minijinja::value::Serde;
use time::OffsetDateTime;

#[derive(Parser)]
struct Args {
    /// Enable logging ('-v' for debug, '-vv' for tracing)
    #[clap(short = 'v', long, action = clap::ArgAction::Count, global = true, env)]
    pub verbose: u8,

    /// Enable ANSI formatting in output (i.e. colours)
    #[arg(long, env)]
    pub ansi: Option<bool>,

    /// Parse the input as YAML (as opposed to JSON)
    #[arg(long, env)]
    pub yaml: bool,

    /// Override the base URL from the site configuration
    #[arg(long, env)]
    pub base_url: Option<String>,

    /// The output path to write the HTML
    #[arg(short, long, env)]
    pub output: Option<PathBuf>,

    /// Whether to minify the output
    #[arg(long, env)]
    pub minify: bool,

    /// Various additional environment variables
    #[arg(long, env)]
    pub env: Vec<String>,

    /// Path to the directory containing our templates
    #[arg(long, env)]
    pub templates: Option<PathBuf>,

    /// Path to the template to use for rendering
    pub template: String,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    setup_tracing(args.ansi, Some(args.verbose));

    let site = Site::load("site.yaml").context("failed to load site configuration")?;

    tracing::info!("loading template from {:?}", args.template);
    let templates = args.templates.unwrap_or_else(|| PathBuf::from("templates"));
    let templates = load_templates(templates).context("failed to load templates")?;
    let template = templates
        .get_template(&args.template)
        .context("failed to find template")?;

    let page = if args.yaml {
        let mut input = String::new();
        std::io::stdin()
            .read_to_string(&mut input)
            .context("failed to read from stdin")?;
        parse_yaml(&input).context("failed to parse input as YAML")?
    } else {
        serde_json::from_reader::<_, serde_json::Value>(std::io::stdin())
            .context("failed to parse input as JSON")?
    };

    let mut extra_env = HashMap::new();
    for env in args.env {
        let Some((key, value)) = env.split_once('=') else {
            anyhow::bail!("invalid environment variable {env:?}");
        };

        extra_env.insert(key.to_string(), value.to_string());
    }

    let result = template
        .render(minijinja::context! {
            site => Serde(&site),
            page => Serde(&page),
            env => minijinja::context! {
                now => Serde(OffsetDateTime::now_utc()),
                today => Serde(OffsetDateTime::now_utc().date()),
                profile => env!("CARGO_PROFILE"),
                version => env!("CARGO_PKG_VERSION"),
                ..extra_env
            }
        })
        .context("failed to render template")?;

    let result = if args.minify {
        let result = result.as_bytes();
        let mut cfg = minify_html::Cfg::new();
        cfg.keep_comments = true;
        minify_html::minify(result, &cfg)
    } else {
        result.as_bytes().to_vec()
    };

    if let Some(path) = args.output {
        std::fs::write(path, result).context("failed to write output to file")?;
    } else {
        std::io::stdout()
            .write_all(&result)
            .context("failed to write to standard output")?;
    }

    Ok(())
}
