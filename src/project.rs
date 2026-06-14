use std::{
    fs,
    io::{stdout, Write},
    path::{Path, PathBuf},
};

use anyhow::{bail, Context, Result};

use crate::{
    config::{FmtmConfig, FormatOverrides, ProjectConfig},
    format_with_config,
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
            collect_markdown(project, &dir, &mut paths)?;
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
        let formatted = format_with_config(&input, config.clone()).context("Cannot format")?;
        let changed = formatted != input;
        if check {
            if changed {
                report.n_changed += 1;
                eprintln!("{}", path.display());
            }
        } else if change_in_place {
            if changed {
                report.n_changed += 1;
                fs::write(path, formatted).with_context(|| format!("Cannot write {path:?}"))?;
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

fn collect_markdown(project: &ProjectConfig, dir: &Path, paths: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("Cannot read {dir:?}"))? {
        let entry = entry?;
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            if !project.excludes(path.strip_prefix(&project.root).unwrap_or(&path)) {
                collect_markdown(project, &path, paths)?;
            }
        } else if file_type.is_file() && is_markdown(&path) && project.accepts_path(&path)? {
            paths.push(path);
        }
    }
    Ok(())
}

fn is_markdown(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("md" | "markdown")
    )
}
