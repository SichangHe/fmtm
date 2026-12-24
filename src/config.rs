use std::{
    borrow::Cow,
    fs,
    path::{Component, Path, PathBuf},
};

use anyhow::{bail, Context, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use markdown_fmt::Config;
use serde::Deserialize;

const DEFAULT_LINE_WIDTH: usize = 80;
const DEFAULT_EMPHASIS_MARKER: &str = "*";
const DEFAULT_STRONG_MARKER: &str = "**";
const DEFAULT_INDENTATION: &str = "    ";

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct FmtmConfig {
    pub include: Vec<PathBuf>,
    pub exclude: Vec<String>,
    pub line_width: Option<usize>,
    pub emphasis_marker: Option<String>,
    pub strong_marker: Option<String>,
    pub indentation: Option<String>,
    /// Whether the documents are for Pandoc; if not set, those with its syntax are.
    pub pandoc: bool,
}

#[derive(Clone, Debug, Default)]
pub struct FormatOverrides {
    pub line_width: Option<usize>,
    pub emphasis_marker: Option<String>,
    pub strong_marker: Option<String>,
    pub indentation: Option<String>,
    pub pandoc: bool,
}

#[derive(Debug)]
pub struct ProjectConfig {
    pub root: PathBuf,
    pub source: PathBuf,
    pub settings: FmtmConfig,
    exclude_set: GlobSet,
}

impl FmtmConfig {
    pub fn format_config(&self, overrides: &FormatOverrides) -> Config {
        let line_width = overrides
            .line_width
            .or(self.line_width)
            .unwrap_or(DEFAULT_LINE_WIDTH);
        let emphasis_marker = overrides
            .emphasis_marker
            .as_deref()
            .or(self.emphasis_marker.as_deref())
            .unwrap_or(DEFAULT_EMPHASIS_MARKER);
        let strong_marker = overrides
            .strong_marker
            .as_deref()
            .or(self.strong_marker.as_deref())
            .unwrap_or(DEFAULT_STRONG_MARKER);
        let indentation = overrides
            .indentation
            .as_deref()
            .or(self.indentation.as_deref())
            .unwrap_or(DEFAULT_INDENTATION);

        Config {
            max_width: match line_width {
                0 => None,
                width => Some(width),
            },
            fixed_emphasis_marker: static_marker(emphasis_marker),
            fixed_strong_marker: static_marker(strong_marker),
            fixed_indentation: match indentation.is_empty() {
                true => None,
                false => Some(Cow::Owned(indentation.to_owned())),
            },
            is_pandoc: overrides.pandoc || self.pandoc,
            ..Config::sichanghe_opinion()
        }
    }

    fn validate(&self) -> Result<()> {
        for include in &self.include {
            validate_rel_path(include, "include")?;
        }
        for exclude in &self.exclude {
            validate_rel_glob(exclude)?;
        }
        Ok(())
    }
}

impl ProjectConfig {
    pub fn discover(start: &Path) -> Result<Option<Self>> {
        let start = match start.is_file() {
            true => start.parent().unwrap_or(start),
            false => start,
        };
        for dir in start.ancestors() {
            for name in ["Cargo.toml", "pyproject.toml"] {
                let path = dir.join(name);
                if path.exists() {
                    if let Some(config) = Self::read(&path)? {
                        return Ok(Some(config));
                    }
                }
            }
            let path = dir.join("package.json");
            if path.exists() {
                if let Some(config) = Self::read(&path)? {
                    return Ok(Some(config));
                }
            }
        }
        Ok(None)
    }

    pub fn from_path(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        Self::read(path)?.with_context(|| format!("No fmtm config in {path:?}"))
    }

    pub fn accepts_path(&self, path: impl AsRef<Path>) -> Result<bool> {
        let path = absolute_path(path.as_ref())?;
        let Ok(rel) = path.strip_prefix(&self.root) else {
            return Ok(false);
        };
        Ok(self.includes(rel) && !self.excludes(rel))
    }

    pub fn excludes(&self, rel_path: &Path) -> bool {
        self.exclude_set.is_match(path_key(rel_path))
    }

    pub fn exclude_set(&self) -> GlobSet {
        self.exclude_set.clone()
    }

    fn read(path: &Path) -> Result<Option<Self>> {
        let doc = fs::read_to_string(path).with_context(|| format!("Cannot read {path:?}"))?;
        let Some(settings) = read_settings(path, &doc)? else {
            return Ok(None);
        };
        settings.validate()?;
        let source = absolute_path(path)?;
        let root = source
            .parent()
            .with_context(|| format!("No parent directory for {source:?}"))?
            .to_path_buf();
        let exclude_set = build_excludes(&settings.exclude)?;
        Ok(Some(Self {
            root,
            source,
            settings,
            exclude_set,
        }))
    }

    fn includes(&self, rel_path: &Path) -> bool {
        self.settings.include.iter().any(|include| {
            // `.` and `./docs` name the same folders as the empty path and `docs`.
            let parts = include
                .components()
                .filter(|part| *part != Component::CurDir);
            rel_path.starts_with(parts.collect::<PathBuf>())
        })
    }
}

fn read_settings(path: &Path, doc: &str) -> Result<Option<FmtmConfig>> {
    match path.file_name().and_then(|name| name.to_str()) {
        Some("package.json") => {
            let doc: serde_json::Value =
                serde_json::from_str(doc).with_context(|| format!("Cannot parse {path:?}"))?;
            let Some(config) = doc.get("fmtm") else {
                return Ok(None);
            };
            Ok(Some(serde_json::from_value(config.clone()).with_context(
                || format!("Cannot read fmtm config in {path:?}"),
            )?))
        }
        Some("Cargo.toml") | Some("pyproject.toml") => {
            let doc: toml::Value =
                toml::from_str(doc).with_context(|| format!("Cannot parse {path:?}"))?;
            let Some(table) = config_table(path, &doc)? else {
                return Ok(None);
            };
            Ok(Some(table.clone().try_into().with_context(|| {
                format!("Cannot read fmtm config in {path:?}")
            })?))
        }
        Some(name) => bail!("Unsupported fmtm config file name `{name}`"),
        None => bail!("Unsupported fmtm config path {path:?}"),
    }
}

fn config_table<'a>(path: &Path, doc: &'a toml::Value) -> Result<Option<&'a toml::Value>> {
    match path.file_name().and_then(|name| name.to_str()) {
        // A workspace without a root package can only hold `workspace.metadata`.
        Some("Cargo.toml") => Ok(["package", "workspace"]
            .iter()
            .find_map(|table| doc.get(table)?.get("metadata")?.get("fmtm"))),
        Some("pyproject.toml") => Ok(doc.get("tool").and_then(|tool| tool.get("fmtm"))),
        Some(name) => bail!("Unsupported fmtm config file name `{name}`"),
        None => bail!("Unsupported fmtm config path {path:?}"),
    }
}

fn build_excludes(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let pattern = pattern.replace('\\', "/");
        builder
            .add(Glob::new(&pattern).with_context(|| format!("Invalid exclude glob `{pattern}`"))?);
    }
    Ok(builder.build()?)
}

fn validate_rel_path(path: &Path, field: &str) -> Result<()> {
    if path.is_absolute() {
        bail!("fmtm `{field}` paths must be relative: {path:?}");
    }
    for component in path.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                bail!("fmtm `{field}` paths must stay inside the project root: {path:?}");
            }
        }
    }
    Ok(())
}

fn validate_rel_glob(pattern: &str) -> Result<()> {
    if pattern.starts_with('/') || pattern.contains("..") {
        bail!("fmtm `exclude` globs must stay inside the project root: {pattern:?}");
    }
    Ok(())
}

fn absolute_path(path: &Path) -> Result<PathBuf> {
    match path.is_absolute() {
        true => Ok(path.to_path_buf()),
        false => Ok(std::env::current_dir()?.join(path)),
    }
}

pub(crate) fn path_key(path: &Path) -> String {
    let mut key = String::new();
    for component in path.components() {
        if let Component::Normal(part) = component {
            if !key.is_empty() {
                key.push('/');
            }
            key.push_str(&part.to_string_lossy());
        }
    }
    key
}

fn static_marker(marker: &str) -> Option<&'static str> {
    match marker {
        "" => None,
        DEFAULT_EMPHASIS_MARKER => Some(DEFAULT_EMPHASIS_MARKER),
        DEFAULT_STRONG_MARKER => Some(DEFAULT_STRONG_MARKER),
        other => Some(Box::leak(other.to_owned().into_boxed_str())),
    }
}
