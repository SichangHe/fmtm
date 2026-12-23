//! `fmtm --staged`, run by Git's pre-commit hook; design in `docs/staged.md`.
//!
//! 🧑 "we include this to all our projects."

use std::{
    env,
    ffi::OsString,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
};

use anyhow::{bail, ensure, Context, Result};
use fmtm::{
    config::{FormatOverrides, ProjectConfig},
    project::is_markdown,
};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// A regular file as the index has it.
#[derive(Clone, PartialEq)]
struct Entry {
    mode: String,
    hash: String,
    path: String,
}

struct Change {
    entry: Entry,
    old: String,
    new: String,
}

struct Repo {
    top: PathBuf,
    index: PathBuf,
}

/// Report every problem as a note and never fail, so that the commit goes on.
pub fn run(config: Option<&Path>, overrides: &FormatOverrides) {
    if let Err(err) = format_staged(config, overrides) {
        note(&format!("nothing more formatted: {err:#}"));
    }
}

fn format_staged(config: Option<&Path>, overrides: &FormatOverrides) -> Result<()> {
    let git_dir = rev_parse("--absolute-git-dir")?;
    let top = rev_parse("--show-toplevel")?;
    let project = match config {
        Some(config) => ProjectConfig::from_path(config)?,
        None => match ProjectConfig::discover(&top)?.filter(|project| project.root == top) {
            Some(project) => project,
            None => return Ok(()),
        },
    };
    let index = match env::var_os("GIT_INDEX_FILE") {
        Some(index) => env::current_dir()?.join(index),
        None => git_dir.join("index"),
    };
    if !is_own_index(&index, &git_dir) {
        note("`git commit -- PATHS` or another temporary index: nothing formatted");
        return Ok(());
    }

    let repo = Repo { top, index };
    let args = child_args(&project.source, overrides);
    let mut changes = Vec::new();
    for entry in repo.staged()? {
        if !is_selected(&project, &repo.top.join(&entry.path))? {
            continue;
        }
        match repo.change(&entry, &args) {
            Ok(Some(change)) => changes.push(change),
            Ok(None) => {}
            Err(err) => note(&format!("{} left as it is: {err:#}", entry.path)),
        }
    }
    if changes.is_empty() {
        return Ok(());
    }
    for change in repo.write_index(changes)? {
        if let Err(err) = update_file(&repo.top, &change) {
            let path = &change.entry.path;
            note(&format!("{path} formatted in the index only: {err:#}"));
        }
    }
    Ok(())
}

impl Repo {
    fn git(&self, index: &Path, args: &[&str], input: &[u8]) -> Result<Vec<u8>> {
        let mut git = Command::new("git");
        git.args(args)
            .current_dir(&self.top)
            .env("GIT_INDEX_FILE", index);
        output_of(&mut git, input)
    }

    /// Regular files added or changed in the index.
    /// Their modes leave out deletions, symlinks, submodules and unmerged entries.
    fn staged(&self) -> Result<Vec<Entry>> {
        let args = [
            "diff",
            "--cached",
            "--raw",
            "-z",
            "--no-renames",
            "--no-abbrev",
        ];
        let raw = self.git(&self.index, &args, &[])?;
        let mut fields = raw.split(|byte| *byte == 0);
        let mut entries = Vec::new();
        while let (Some(meta), Some(path)) = (fields.next(), fields.next()) {
            let mut words = std::str::from_utf8(meta)?.split(' ').skip(1);
            let (Some(mode), Some(_), Some(hash)) = (words.next(), words.next(), words.next())
            else {
                bail!("Unexpected `git diff` output");
            };
            if let (true, Ok(path)) = (mode.starts_with("100"), std::str::from_utf8(path)) {
                entries.push(Entry {
                    mode: mode.into(),
                    hash: hash.into(),
                    path: path.into(),
                });
            }
        }
        Ok(entries)
    }

    /// The formatted text of a staged file, if it differs and is safe to use.
    fn change(&self, entry: &Entry, args: &[OsString]) -> Result<Option<Change>> {
        let blob = self.git(&self.index, &["cat-file", "blob", &entry.hash], &[])?;
        let old = String::from_utf8(blob).context("not UTF-8")?;
        let new = format_apart(args, &old)?;
        if new == old {
            return Ok(None);
        }
        ensure!(
            format_apart(args, &new)? == new,
            "formatting twice differs from formatting once"
        );
        ensure!(
            rendered(&old) == rendered(&new),
            "the formatted text would render differently"
        );
        let entry = entry.clone();
        Ok(Some(Change { entry, old, new }))
    }

    /// Put the formatted texts into the index while holding its lock as Git does,
    /// and return the changes written.
    fn write_index(&self, changes: Vec<Change>) -> Result<Vec<Change>> {
        let mut lock = self.index.clone().into_os_string();
        lock.push(".lock");
        let lock = PathBuf::from(lock);
        File::options()
            .write(true)
            .create_new(true)
            .open(&lock)
            .context("Cannot lock the index")?;
        let written = self.write_locked(&lock, changes);
        match &written {
            Ok(changes) if !changes.is_empty() => {}
            _ => _ = fs::remove_file(&lock),
        }
        written
    }

    /// Build the new index in `lock` and rename it over the index,
    /// unless nothing is left to write.
    fn write_locked(&self, lock: &Path, mut changes: Vec<Change>) -> Result<Vec<Change>> {
        let staged = self.staged()?;
        changes.retain(|change| {
            let same = staged.contains(&change.entry);
            if !same {
                let path = &change.entry.path;
                note(&format!(
                    "{path} left as it is: its index entry changed meanwhile"
                ));
            }
            same
        });
        if changes.is_empty() {
            return Ok(changes);
        }
        fs::copy(&self.index, lock)?;
        // Git compares file times with the index's to find racy edits.
        let modified = fs::metadata(&self.index)?.modified()?;
        File::options()
            .write(true)
            .open(lock)?
            .set_modified(modified)?;
        let mut info = Vec::new();
        for Change { entry, new, .. } in &changes {
            let hash = self.git(lock, &["hash-object", "-w", "--stdin"], new.as_bytes())?;
            let hash = String::from_utf8(hash)?;
            write!(info, "{} {}\t{}\0", entry.mode, hash.trim(), entry.path)?;
        }
        self.git(lock, &["update-index", "-z", "--index-info"], &info)?;
        let args = [
            "diff",
            "--cached",
            "--name-only",
            "--ignore-submodules=none",
        ];
        if self.git(lock, &args, &[])?.is_empty() {
            note("formatting would leave nothing to commit: nothing formatted");
            return Ok(Vec::new());
        }
        fs::rename(lock, &self.index).context("Cannot replace the index")?;
        Ok(changes)
    }
}

/// Replace the working file if it is byte for byte the text which was staged.
///
/// 🧑 agents commit often, several of them in the same folder, with unfinished edits
fn update_file(top: &Path, Change { entry, old, new }: &Change) -> Result<()> {
    let path = top
        .canonicalize()?
        .join(entry.path.split('/').collect::<PathBuf>());
    let ensure_untouched = || -> Result<()> {
        ensure!(path.canonicalize()? == path, "its path has a symlink");
        ensure!(
            fs::read(&path)? == old.as_bytes(),
            "the working file differs from the staged text"
        );
        Ok(())
    };
    ensure_untouched()?;
    let temp = path.with_file_name(format!(".fmtm-{}.tmp", process::id()));
    let mut file = File::options().write(true).create_new(true).open(&temp)?;
    let mut replace = || -> Result<()> {
        file.set_permissions(fs::metadata(&path)?.permissions())?;
        file.write_all(new.as_bytes())?;
        ensure_untouched()?;
        Ok(fs::rename(&temp, &path)?)
    };
    let replaced = replace();
    if replaced.is_err() {
        _ = fs::remove_file(&temp);
    }
    replaced
}

/// Format in a child `fmtm` reading StdIn:
/// a panic, which aborts in the release profile, then loses one file only.
fn format_apart(args: &[OsString], input: &str) -> Result<String> {
    let mut fmtm = Command::new(env::current_exe()?);
    let output = output_of(fmtm.args(args), input.as_bytes())
        .ok()
        .context("formatting failed")?;
    Ok(String::from_utf8(output)?)
}

fn child_args(config: &Path, overrides: &FormatOverrides) -> Vec<OsString> {
    let mut args = vec!["--config".into(), config.into()];
    let line_width = overrides.line_width.map(|width| width.to_string());
    for (flag, value) in [
        ("--line-width", &line_width),
        ("--emphasis-marker", &overrides.emphasis_marker),
        ("--strong-marker", &overrides.strong_marker),
        ("--indentation", &overrides.indentation),
    ] {
        if let Some(value) = value {
            args.push(format!("{flag}={value}").into());
        }
    }
    args
}

/// Run `command` on `input` and return its StdOut.
fn output_of(command: &mut Command, input: &[u8]) -> Result<Vec<u8>> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("Cannot run {command:?}"))?;
    let written = child.stdin.take().context("No StdIn")?.write_all(input);
    let output = child.wait_with_output()?;
    ensure!(
        output.status.success(),
        "{command:?} failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    written?;
    Ok(output.stdout)
}

fn rev_parse(what: &str) -> Result<PathBuf> {
    let mut git = Command::new("git");
    let output = output_of(git.args(["rev-parse", what]), &[])?;
    Ok(String::from_utf8(output)?.trim_end_matches('\n').into())
}

/// Whether `index` is the repository's own index, or the lock which
/// `git commit -a`, `-i` and `-p` turn into it.
/// `git commit -- PATHS` uses `next-index-<pid>.lock`.
fn is_own_index(index: &Path, git_dir: &Path) -> bool {
    let name = index.file_name().and_then(|name| name.to_str());
    matches!(name, Some("index" | "index.lock"))
        && index.parent().and_then(|dir| dir.canonicalize().ok()) == git_dir.canonicalize().ok()
}

/// Markdown in the `include` folders, outside `exclude`d files and folders.
fn is_selected(project: &ProjectConfig, path: &Path) -> Result<bool> {
    if !is_markdown(path) || !project.accepts_path(path)? {
        return Ok(false);
    }
    let rel = path.strip_prefix(&project.root)?;
    Ok(!rel
        .ancestors()
        .any(|part| !part.as_os_str().is_empty() && project.excludes(part)))
}

/// What a document renders to: line breaks and runs of spaces in ordinary text count as
/// one space, while code, HTML, math and front matter stay exact.
fn rendered(doc: &str) -> Vec<Event<'_>> {
    let options =
        (Options::all() - Options::ENABLE_SMART_PUNCTUATION - Options::ENABLE_OLD_FOOTNOTES)
            | Options::ENABLE_FOOTNOTES;
    let mut events = Vec::new();
    let mut text = String::new();
    let mut is_verbatim = false;
    for event in Parser::new_ext(doc, options) {
        match event {
            Event::Text(part) => text.push_str(&part),
            Event::SoftBreak => text.push(' '),
            event => {
                push_text(&mut events, &mut text, is_verbatim);
                match event {
                    Event::Start(Tag::CodeBlock(_) | Tag::MetadataBlock(_)) => is_verbatim = true,
                    Event::End(TagEnd::CodeBlock | TagEnd::MetadataBlock(_)) => is_verbatim = false,
                    _ => {}
                }
                events.push(event);
            }
        }
    }
    push_text(&mut events, &mut text, is_verbatim);
    events
}

/// Move the collected `text` into `events` as one event.
fn push_text(events: &mut Vec<Event<'_>>, text: &mut String, is_verbatim: bool) {
    if text.is_empty() {
        return;
    }
    let mut text = std::mem::take(text);
    if !is_verbatim {
        let mut after_space = false;
        text.retain(|char| {
            let is_extra = char == ' ' && after_space;
            after_space = char == ' ';
            !is_extra
        });
    }
    events.push(Event::Text(text.into()));
}

fn note(message: &str) {
    eprintln!("fmtm: {}", message.replace('\n', " "));
}
