//! `fmtm --staged`, run by Git's pre-commit hook; design in `docs/staged.md`.
//!
//! 🧑 "we include this to all our projects."

use std::{
    env,
    ffi::OsString,
    fs::{self, File},
    io::{stderr, Write},
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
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
    new_hash: String,
}

struct Repo {
    git_dir: PathBuf,
    top: PathBuf,
    index: PathBuf,
}

/// Set by SIGINT, SIGTERM and SIGHUP.
type Caught = Arc<AtomicBool>;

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

    let repo = Repo {
        git_dir,
        top,
        index,
    };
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
    let caught = catch_signals()?;
    for change in repo.write_index(changes, &caught)? {
        if let Err(err) = repo.update_file(&change, &caught) {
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
        self.ensure_plain(&entry.path)?;
        let blob = self.git(&self.index, &["cat-file", "blob", &entry.hash], &[])?;
        let old = String::from_utf8(blob).context("not UTF-8")?;
        ensure!(!old.contains("\r\n"), "it has CRLF line ends");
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
        ensure!(
            letters_and_digits(&old).eq(letters_and_digits(&new)),
            "formatting would change its letters and digits"
        );
        let hash = self.git(
            &self.index,
            &["hash-object", "-w", "--stdin"],
            new.as_bytes(),
        )?;
        Ok(Some(Change {
            entry: entry.clone(),
            old,
            new,
            new_hash: String::from_utf8(hash)?.trim().into(),
        }))
    }

    /// Fail for an entry whose blob or flags writing it anew would not keep.
    fn ensure_plain(&self, path: &str) -> Result<()> {
        let args = ["--literal-pathspecs", "ls-files", "-v", "-z", "--", path];
        ensure!(
            self.git(&self.index, &args, &[])?.starts_with(b"H "),
            "it is marked skip-worktree or assume-unchanged"
        );
        let args = ["check-attr", "-z", "filter", "--", path];
        let attr = self.git(&self.index, &args, &[])?;
        let value = attr.split(|byte| *byte == 0).nth(2);
        ensure!(
            matches!(value, Some(b"unspecified" | b"unset")),
            "it has a `filter` attribute"
        );
        Ok(())
    }

    /// Put the formatted texts into the index while holding its lock as Git does,
    /// and return the changes written.
    fn write_index(&self, changes: Vec<Change>, caught: &Caught) -> Result<Vec<Change>> {
        let mut lock = self.index.clone().into_os_string();
        lock.push(".lock");
        let lock = PathBuf::from(lock);
        File::options()
            .write(true)
            .create_new(true)
            .open(&lock)
            .context("Cannot lock the index")?;
        let written = self.write_locked(&lock, changes, caught);
        match &written {
            Ok(changes) if !changes.is_empty() => {}
            _ => _ = fs::remove_file(&lock),
        }
        written
    }

    /// Build the new index in `lock` and rename it over the index,
    /// unless nothing is left to write.
    fn write_locked(
        &self,
        lock: &Path,
        mut changes: Vec<Change>,
        caught: &Caught,
    ) -> Result<Vec<Change>> {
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
        for Change {
            entry, new_hash, ..
        } in &changes
        {
            write!(info, "{} {new_hash}\t{}\0", entry.mode, entry.path)?;
        }
        self.git(lock, &["update-index", "-z", "--index-info"], &info)?;
        let args = [
            "diff",
            "--cached",
            "--name-only",
            "--ignore-submodules=none",
        ];
        // `commit --amend` compares with the parent of `HEAD`, which may not exist.
        let is_empty = self.git(lock, &args, &[])?.is_empty()
            || self
                .git(lock, &[&args[..], &["HEAD^"]].concat(), &[])
                .is_ok_and(|diff| diff.is_empty());
        if is_empty {
            note("formatting would leave nothing to commit: nothing formatted");
            return Ok(Vec::new());
        }
        ensure_uncaught(caught)?;
        fs::rename(lock, &self.index).context("Cannot replace the index")?;
        Ok(changes)
    }

    /// Replace the working file if it is byte for byte the text which was staged.
    /// The temporary file is in the Git directory, out of reach of `git add -A`;
    /// from another file system it cannot be renamed, and the working file stays.
    ///
    /// 🧑 agents commit often, several of them in the same folder, with unfinished edits
    fn update_file(
        &self,
        Change {
            entry, old, new, ..
        }: &Change,
        caught: &Caught,
    ) -> Result<()> {
        let path = self
            .top
            .canonicalize()?
            .join(entry.path.split('/').collect::<PathBuf>());
        let ensure_untouched = || -> Result<()> {
            ensure!(path.canonicalize()? == path, "its path has a symlink");
            ensure!(
                fs::read(&path)? == old.as_bytes(),
                "the working file differs from the staged text"
            );
            ensure_uncaught(caught)
        };
        ensure_untouched()?;
        let temp = self.git_dir.join(format!("fmtm-{}.tmp", process::id()));
        let mut file = File::options().write(true).create_new(true).open(&temp)?;
        let mut replace = || -> Result<()> {
            file.set_permissions(fs::metadata(&path)?.permissions())?;
            file.write_all(new.as_bytes())?;
            ensure_untouched()?;
            fs::rename(&temp, &path).context("Cannot move it in from the Git directory")
        };
        let replaced = replace();
        if replaced.is_err() {
            _ = fs::remove_file(&temp);
        }
        replaced
    }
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

/// From now on these signals only set the flag,
/// so that the lock and the temporary file are removed before `fmtm` ends.
fn catch_signals() -> Result<Caught> {
    let caught = Caught::default();
    #[cfg(unix)]
    {
        use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
        for signal in [SIGINT, SIGTERM, SIGHUP] {
            signal_hook::flag::register(signal, Arc::clone(&caught))?;
        }
    }
    Ok(caught)
}

fn ensure_uncaught(caught: &Caught) -> Result<()> {
    ensure!(!caught.load(Ordering::SeqCst), "interrupted by a signal");
    Ok(())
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

/// The letters, digits and other non-ASCII characters of `doc` in order, without the numbers of ordered list markers,
/// which formatting changes.
/// Unlike the parser, this sees text which the formatter drops without an event,
/// e.g. a second definition of a link label or surplus table cells.
fn letters_and_digits(doc: &str) -> impl Iterator<Item = char> + '_ {
    doc.lines()
        .flat_map(|line| without_list_number(line).chars())
        .filter(|char| char.is_alphanumeric() || !(char.is_ascii() || char.is_whitespace()))
}

/// `line`, from after the number of the ordered list marker which it starts with, if any.
fn without_list_number(line: &str) -> &str {
    let mut rest = line.trim_start_matches([' ', '\t', '>']);
    while let Some(item) = rest
        .strip_prefix(['-', '*', '+'])
        .filter(|item| item.starts_with([' ', '\t']))
    {
        rest = item.trim_start_matches([' ', '\t', '>']);
    }
    let after = rest.trim_start_matches(|char: char| char.is_ascii_digit());
    let is_marker = after.len() < rest.len()
        && after
            .strip_prefix(['.', ')'])
            .is_some_and(|next| next.is_empty() || next.starts_with(char::is_whitespace));
    match is_marker {
        true => after,
        false => line,
    }
}

/// A closed StdErr must not stop the commit, so write errors are ignored.
fn note(message: &str) {
    _ = writeln!(stderr(), "fmtm: {}", message.replace('\n', " "));
}
