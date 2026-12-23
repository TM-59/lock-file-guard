use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, ValueEnum};

use lock_file_guard::checks::{self, Config, Level};
use lock_file_guard::{discover, load, report};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum OutputFormat {
    Text,
    Json,
    Sarif,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum FailOn {
    Note,
    Warning,
    Error,
    Never,
}

/// Check lockfiles for dependencies from untrusted sources, insecure transport,
/// missing integrity hashes, unpinned git revisions and install scripts.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// Lockfiles or directories to scan (directories are searched recursively).
    #[arg(default_value = ".")]
    paths: Vec<PathBuf>,

    /// Output format.
    #[arg(long, value_enum, default_value = "text")]
    format: OutputFormat,

    /// Write the report to this file instead of standard output.
    #[arg(long, short)]
    output: Option<PathBuf>,

    /// Exit with status 1 when a finding at or above this level exists.
    #[arg(long, value_enum, default_value = "warning")]
    fail_on: FailOn,

    /// Additional trusted source URL prefix (repeatable), e.g. https://npm.example.com/
    #[arg(long = "allow-source", value_name = "URL_PREFIX")]
    allow_source: Vec<String>,

    /// Do not trust the public registries by default.
    #[arg(long)]
    no_default_sources: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli) {
        Ok(failed) => {
            if failed {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(e) => {
            eprintln!("lock-file-guard: {e}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: &Cli) -> Result<bool, String> {
    let mut config = if cli.no_default_sources {
        Config {
            allowed_sources: Vec::new(),
        }
    } else {
        Config::default()
    };
    config
        .allowed_sources
        .extend(cli.allow_source.iter().cloned());

    let mut lockfiles = Vec::new();
    for root in &cli.paths {
        for path in discover(root)? {
            lockfiles.push(load(&path)?);
        }
    }
    if lockfiles.is_empty() {
        eprintln!("lock-file-guard: no supported lockfile found");
    }
    let findings: Vec<_> = lockfiles
        .iter()
        .flat_map(|l| checks::check(l, &config))
        .collect();

    let rendered = match cli.format {
        OutputFormat::Text => report::text(&lockfiles, &findings),
        OutputFormat::Json => pretty(&report::json(&lockfiles, &findings))?,
        OutputFormat::Sarif => pretty(&report::sarif(&findings))?,
    };
    match &cli.output {
        Some(path) => fs::write(path, rendered).map_err(|e| format!("{}: {e}", path.display()))?,
        None => print!("{rendered}"),
    }

    let threshold = match cli.fail_on {
        FailOn::Note => Some(Level::Note),
        FailOn::Warning => Some(Level::Warning),
        FailOn::Error => Some(Level::Error),
        FailOn::Never => None,
    };
    Ok(threshold.is_some_and(|t| findings.iter().any(|f| f.rule.level >= t)))
}

fn pretty(value: &serde_json::Value) -> Result<String, String> {
    serde_json::to_string_pretty(value)
        .map(|s| s + "\n")
        .map_err(|e| e.to_string())
}
