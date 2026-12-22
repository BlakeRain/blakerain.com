use std::collections::BTreeMap;
use std::path::PathBuf;

use clap::Parser;

#[derive(Parser)]
pub(crate) struct Args {
    /// Enable logging ('-v' for debug, '-vv' for tracing)
    #[clap(short = 'v', long, action = clap::ArgAction::Count, global = true, env)]
    pub verbose: u8,

    /// Enable ANSI formatting in output (i.e. colours)
    #[arg(long, env)]
    pub ansi: Option<bool>,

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
    pub(crate) fn collect_env(&self) -> anyhow::Result<BTreeMap<String, String>> {
        let mut extra_env = BTreeMap::new();

        for env in &self.env {
            let Some((key, value)) = env.split_once('=') else {
                anyhow::bail!("invalid environment variable {env:?}");
            };

            extra_env.insert(key.to_string(), value.to_string());
        }

        tracing::debug!("collected {} environment variables", extra_env.len());

        Ok(extra_env)
    }

    pub(crate) fn get_minify_cfg(&self) -> Option<minify_html::Cfg> {
        if self.minify {
            let mut minify_cfg = minify_html::Cfg::new();
            minify_cfg.keep_comments = true;
            Some(minify_cfg)
        } else {
            None
        }
    }
}
