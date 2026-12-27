use std::{
    io::{stdin, stdout, BufReader, Read, Write},
    path::{Path, PathBuf},
};

use anyhow::{bail, Context, Result};
use clap::Parser;
use fmtm::{
    config::{FormatOverrides, ProjectConfig},
    format_with_config,
    project::{format_paths, format_project},
    silence_caught_panics,
};
use tracing_subscriber::EnvFilter;

mod staged;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    silence_caught_panics();

    let app = App::parse();
    let overrides = app.format_overrides();
    if app.staged {
        staged::run(app.config.as_deref(), &overrides);
        return Ok(());
    }
    if app.all {
        if !app.change_in_place && !app.check {
            bail!("`--all` requires `--change-in-place` or `--check`");
        }
        let project = app.required_project_config(Path::new("."))?;
        format_project(&project, &overrides, app.change_in_place, app.check)?;
        return Ok(());
    }

    let paths = app.input_paths()?;
    if !paths.is_empty() {
        if paths.len() != 1 && !app.change_in_place && !app.check {
            bail!("Multiple input files require `--change-in-place` or `--check`");
        }
        let project = app.optional_project_config(&paths[0])?;
        let settings = project
            .as_ref()
            .map(|project| project.settings.clone())
            .unwrap_or_default();
        let filter = match app.config_filter {
            true => project.as_ref(),
            false => None,
        };
        format_paths(
            &paths,
            &settings,
            filter,
            &overrides,
            app.change_in_place,
            app.check,
        )?;
        return Ok(());
    }

    let input = read_all(stdin()).context("Cannot read StdIn")?;
    let project = app.optional_project_config(Path::new("."))?;
    let settings = project
        .as_ref()
        .map(|project| project.settings.clone())
        .unwrap_or_default();
    let config = settings.format_config(&overrides);
    let formatted = format_with_config(&input, config).context("Cannot format")?;
    stdout()
        .write_all(formatted.as_bytes())
        .context("Cannot write to StdOut")?;
    Ok(())
}

fn read_all(from: impl Read) -> Result<String> {
    let mut input = Vec::with_capacity(4096);
    let mut from = BufReader::new(from);
    from.read_to_end(&mut input)?;
    Ok(String::from_utf8(input)?)
}

#[derive(Parser)]
#[command(
    version,
    about,
    long_about = r#"
ForMaT Markdown diff-friendly,
breaking lines on sensible punctuations and words to fit a line width.

Like FMTT,
FMTM formats its input to have lines shorter than the line width limit
(if possible).
It reads input files or StdIn and prints the formatted text to StdOut.
Like FMTT, FMTM only preserves leading spaces, not tabs.

FMTM takes very little CPU, memory, and disk I/O:
it uses one thread and holds one file at a time in memory.
Most files take a small part of a second;
a very large one takes up to 3 s and 60 MB of memory per MB of text.
`--all` reads every file that the project config includes.
`--staged` starts a few short `git` processes, and
for each staged Markdown file a few more and one `fmtm`, one after another.
"#
)]
struct App {
    #[arg(
        short = 'w',
        long,
        help = "Maximum line width limit. Preserve line lengths if set to 0. [default: 80]"
    )]
    line_width: Option<usize>,

    #[arg(short, long, help = "Name of input file; if omitted, read from StdIn.")]
    filename: Option<PathBuf>,

    #[arg(value_name = "FILE", help = "Input file paths.")]
    files: Vec<PathBuf>,

    #[arg(
        short,
        long,
        default_value = "false",
        help = "If input files are provided, write output to them."
    )]
    change_in_place: bool,

    #[arg(long, help = "Format files from the discovered fmtm project config.")]
    all: bool,

    #[arg(
        long,
        conflicts_with_all = ["filename", "files", "change_in_place", "all", "check", "config_filter"],
        help = "Format the Markdown about to be committed, for Git's pre-commit hook."
    )]
    staged: bool,

    #[arg(
        long,
        conflicts_with = "change_in_place",
        help = "Exit with an error if formatting would change files."
    )]
    check: bool,

    #[arg(
        long,
        help = "Path to Cargo.toml, pyproject.toml, or package.json containing fmtm config."
    )]
    config: Option<PathBuf>,

    #[arg(long, help = "Apply config include/exclude filters to input files.")]
    config_filter: bool,

    #[arg(
        short,
        long,
        help = r#"Marker for emphasis spans, or preserve the input if set to "". [default: *]"#
    )]
    emphasis_marker: Option<String>,

    #[arg(
        short,
        long,
        help = r#"Marker for strong spans, or preserve the input if set to "". [default: **]"#
    )]
    strong_marker: Option<String>,

    #[arg(
        short,
        long,
        help = r#"Fixed indentation string,
or calculate to align the beginning of content text in each list if set to "". [default: "    "]"#
    )]
    indentation: Option<String>,

    #[arg(
        long,
        help = "Take the input as Markdown for Pandoc, e.g. in Quarto; \
            without this, only if the input has syntax which only Pandoc knows."
    )]
    pandoc: bool,
}

impl App {
    fn input_paths(&self) -> Result<Vec<PathBuf>> {
        if self.filename.is_some() && !self.files.is_empty() {
            bail!("Use either `--filename` or positional input files, not both");
        }
        Ok(match &self.filename {
            Some(filename) => vec![filename.clone()],
            None => self.files.clone(),
        })
    }

    fn format_overrides(&self) -> FormatOverrides {
        FormatOverrides {
            line_width: self.line_width,
            emphasis_marker: self.emphasis_marker.clone(),
            strong_marker: self.strong_marker.clone(),
            indentation: self.indentation.clone(),
            pandoc: self.pandoc,
        }
    }

    fn optional_project_config(&self, start: &Path) -> Result<Option<ProjectConfig>> {
        match &self.config {
            Some(config) => ProjectConfig::from_path(config).map(Some),
            None => ProjectConfig::discover(start),
        }
    }

    fn required_project_config(&self, start: &Path) -> Result<ProjectConfig> {
        self.optional_project_config(start)?
            .context("No fmtm project config found")
    }
}
