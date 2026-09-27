use anyhow::Result;
use clap::Parser;

use curria::cli::{self, Cli};

fn main() -> Result<()> {
    cli::run(Cli::parse())
}
