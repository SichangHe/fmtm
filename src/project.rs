use std::{
    fs,
    io::{stdout, Write},
    path::{Path, PathBuf},
};

use anyhow::{bail, Context, Result};
use ignore::WalkBuilder;

use crate::{
    config::{path_key, FmtmConfig, FormatOverrides, ProjectConfig},
    format_with_config, Config,
};

#[derive(Debug, Default)]
pub struct FormatReport {
    pub n_files: usize,
    pub n_changed: usize,
}

pub fn format_project(
    project: &ProjectConfig,
    overrides: &FormatOverrides,
    change_in_place: bool,
    check: bool,
) -> Result<FormatReport> {
    let mut paths = Vec::new();
    for include in &project.settings.include {
        let dir = project.root.join(include);
        if dir.exists() {
            collect_markdown(project, dir, &mut paths)?;
        }
    }
    format_paths(
        &paths,
        &project.settings,
        Some(project),
        overrides,
        change_in_place,
        check,
    )
}

pub fn format_paths(
    paths: &[PathBuf],
    settings: &FmtmConfig,
    filter: Option<&ProjectConfig>,
    overrides: &FormatOverrides,
    change_in_place: bool,
    check: bool,
) -> Result<FormatReport> {
    let config = settings.format_config(overrides);
    let mut report = FormatReport::default();
    for path in paths {
        if let Some(project) = filter {
            if !project.accepts_path(path)? {
                continue;
            }
        }
        report.n_files += 1;
        let input = fs::read_to_string(path).with_context(|| format!("Cannot read {path:?}"))?;
        let formatted =
            format_with_config(&input, config_for(path, &config)).context("Cannot format")?;
        let changed = formatted != input;
        if check {
            if changed {
                report.n_changed += 1;
                eprintln!("{}", path.display());
            }
        } else if change_in_place {
            if changed {
                report.n_changed += 1;
                rewrite(path, &input, &formatted)?;
            }
        } else {
            if changed {
                report.n_changed += 1;
            }
            stdout()
                .write_all(formatted.as_bytes())
                .context("Cannot write to StdOut")?;
        }
    }
    if check && report.n_changed != 0 {
        bail!("{} file(s) need formatting", report.n_changed);
    }
    Ok(report)
}

/// Quarto and R Markdown always use Pandoc.
fn config_for(path: &Path, config: &Config) -> Config {
    let extension = path.extension().and_then(|extension| extension.to_str());
    Config {
        is_pandoc: config.is_pandoc || matches!(extension, Some("qmd" | "Rmd" | "rmd")),
        ..config.clone()
    }
}

/// Write in place, which keeps links and permissions.
/// If that fails, e.g. on a full disk, put the old text back.
fn rewrite(path: &Path, old: &str, new: &str) -> Result<()> {
    let Err(err) = fs::write(path, new) else {
        return Ok(());
    };
    let restored = match fs::write(path, old) {
        Ok(()) => "it is as before".into(),
        Err(err) => format!("restoring it failed too: {err}"),
    };
    Err(err).with_context(|| format!("Cannot write {path:?}; {restored}"))
}

fn collect_markdown(project: &ProjectConfig, dir: PathBuf, paths: &mut Vec<PathBuf>) -> Result<()> {
    let mut builder = WalkBuilder::new(&dir);
    builder
        .parents(true)
        .ignore(true)
        .git_ignore(true)
        .git_exclude(true)
        .git_global(true)
        .require_git(false);
    let root = project.root.clone();
    let exclude_set = project.exclude_set();
    let walker = builder
        .filter_entry(move |entry| {
            let rel_path = entry.path().strip_prefix(&root).unwrap_or(entry.path());
            !exclude_set.is_match(path_key(rel_path))
        })
        .build();
    for entry in walker {
        let entry = entry.with_context(|| format!("Cannot read {dir:?}"))?;
        let path = entry.path();
        if entry
            .file_type()
            .is_some_and(|file_type| file_type.is_file())
            && is_markdown(path)
            && project.accepts_path(path)?
        {
            paths.push(path.to_path_buf());
        }
    }
    Ok(())
}

pub fn is_markdown(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("md" | "markdown")
    )
}
