use std::path::PathBuf;

use anyhow::Context;
use blakerain_com::{tracing::setup_tracing, types::Page};
use clap::Parser;

#[derive(Parser)]
struct Args {
    /// Enable logging ('-v' for debug, '-vv' for tracing)
    #[clap(short = 'v', long, action = clap::ArgAction::Count, global = true, env)]
    pub verbose: u8,

    /// Enable ANSI formatting in output (i.e. colours)
    #[arg(long, env)]
    pub ansi: Option<bool>,

    /// The output path to write the JSON to
    #[arg(short, long, env)]
    pub output: Option<PathBuf>,

    /// The path to the HTML file to parse
    pub html: PathBuf,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    setup_tracing(args.ansi, Some(args.verbose));

    let page = Page::from_html(&args.html).context("failed to parse HTML page")?;

    if let Some(path) = args.output {
        std::fs::write(path, serde_json::to_string_pretty(&page)?)
            .context("failed to write JSON")?;
    } else {
        serde_json::to_writer_pretty(std::io::stdout(), &page).context("failed to write JSON")?;
    }

    Ok(())
}
