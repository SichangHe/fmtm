//! `fmtm --staged` on real Git repositories, mostly through the hook in `.githooks`.
#![cfg(unix)]

use std::{
    env, fs,
    io::Write,
    os::unix::fs::{symlink, PermissionsExt},
    path::Path,
    process::{Command, Output, Stdio},
};

use tempfile::{tempdir, TempDir};

const LONG: &str = "one two three four five six seven eight nine ten.\n";
const HOOK: &str = include_str!("../.githooks/pre-commit");
const CONFIG: &str = r#"
[package]
name = "demo"
version = "0.0.0"

[package.metadata.fmtm]
include = ["docs"]
exclude = ["docs/tmp"]
line-width = 20
"#;

struct Repo(TempDir);

impl Repo {
    fn new() -> Self {
        let repo = Self(tempdir().unwrap());
        repo.git(&["init", "-q"]);
        repo.git(&["config", "user.name", "test"]);
        repo.git(&["config", "user.email", "test@example.com"]);
        repo.git(&["config", "core.hooksPath", ".githooks"]);
        repo.write("Cargo.toml", CONFIG);
        repo.write(".githooks/pre-commit", HOOK);
        repo.chmod(".githooks/pre-commit", 0o755);
        repo
    }

    fn root(&self) -> &Path {
        self.0.path()
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root().join(path)).unwrap()
    }

    fn chmod(&self, path: &str, mode: u32) {
        let permissions = fs::Permissions::from_mode(mode);
        fs::set_permissions(self.root().join(path), permissions).unwrap();
    }

    fn mode(&self, path: &str) -> u32 {
        let metadata = fs::metadata(self.root().join(path)).unwrap();
        metadata.permissions().mode() & 0o777
    }

    /// A command in the repository which sees the built `fmtm` first and no user settings.
    fn command(&self, program: &str) -> Command {
        let bin = Path::new(env!("CARGO_BIN_EXE_fmtm")).parent().unwrap();
        let path = format!("{}:{}", bin.display(), env::var("PATH").unwrap());
        let mut command = Command::new(program);
        command
            .current_dir(self.root())
            .env("PATH", path)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        command
    }

    fn git(&self, args: &[&str]) -> String {
        let output = self.command("git").args(args).output().unwrap();
        succeeded(&output);
        String::from_utf8(output.stdout).unwrap()
    }

    /// Commit through the hook and return what was printed to StdErr.
    fn commit(&self, args: &[&str]) -> String {
        let mut command = self.command("git");
        command.args(["commit", "-qm", "c"]).args(args);
        succeeded(&command.output().unwrap())
    }

    fn fmtm_staged(&self) -> String {
        let mut command = self.command(env!("CARGO_BIN_EXE_fmtm"));
        succeeded(&command.arg("--staged").output().unwrap())
    }

    fn head(&self, path: &str) -> String {
        self.git(&["show", &format!("HEAD:{path}")])
    }

    fn index(&self, path: &str) -> String {
        self.git(&["show", &format!(":{path}")])
    }

    /// What the formatter alone makes of `text`.
    fn formatted(&self, text: &str) -> String {
        let mut child = self
            .command(env!("CARGO_BIN_EXE_fmtm"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(text.as_bytes()).unwrap();
        drop(stdin);
        let output = child.wait_with_output().unwrap();
        succeeded(&output);
        String::from_utf8(output.stdout).unwrap()
    }

    /// Run `fmtm --staged` while `script` runs just before its first `git <at>`,
    /// as another agent in the same folder would.
    fn fmtm_staged_raced(&self, at: &str, script: &str) -> String {
        let shim = tempdir().unwrap();
        let git = shim.path().join("git");
        let shim_script = format!(
            "#!/bin/sh\nPATH=${{PATH#*:}}\n\
            if [ \"$1\" = {at} ] && [ ! -e .git/raced ]; then : >.git/raced; {script}; fi\n\
            exec git \"$@\"\n"
        );
        fs::write(&git, shim_script).unwrap();
        fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
        let mut command = self.command(env!("CARGO_BIN_EXE_fmtm"));
        let path = format!("{}:{}", shim.path().display(), env::var("PATH").unwrap());
        let output = command.arg("--staged").env("PATH", path).output().unwrap();
        assert!(self.root().join(".git/raced").exists());
        succeeded(&output)
    }
}

fn succeeded(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(output.status.success(), "{stderr}");
    stderr
}

#[test]
fn plain_commit_formats_included_documents_only() {
    let repo = Repo::new();
    for path in ["docs/a b.md", "docs/tmp/c.md", "README.md"] {
        repo.write(path, LONG);
    }
    repo.chmod("docs/a b.md", 0o700);
    symlink("../README.md", repo.root().join("docs/link.md")).unwrap();
    repo.git(&["add", "-A"]);

    let stderr = repo.commit(&[]);

    let formatted = repo.formatted(LONG);
    assert_ne!(formatted, LONG);
    assert_eq!(repo.head("docs/a b.md"), formatted, "{stderr}");
    assert_eq!(repo.read("docs/a b.md"), formatted);
    assert_eq!(repo.mode("docs/a b.md"), 0o700);
    assert!(repo
        .git(&["ls-files", "-s", "docs/a b.md"])
        .starts_with("100755"));
    for path in ["docs/tmp/c.md", "README.md"] {
        assert_eq!(repo.head(path), LONG);
        assert_eq!(repo.read(path), LONG);
    }
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
}

#[test]
fn commit_all_and_commit_paths_format() {
    let repo = Repo::new();
    repo.write("docs/a.md", "a\n");
    repo.git(&["add", "-A"]);
    repo.commit(&[]);

    repo.write("docs/a.md", LONG);
    repo.commit(&["-a"]);
    assert_eq!(repo.head("docs/a.md"), repo.formatted(LONG));
    assert_eq!(repo.git(&["status", "--porcelain"]), "");

    let other = format!("Again, {LONG}");
    repo.write("docs/a.md", &other);
    let stderr = repo.commit(&["--", "docs/a.md"]);
    assert_eq!(stderr, "");
    assert_eq!(repo.head("docs/a.md"), repo.formatted(&other));
    assert_eq!(repo.read("docs/a.md"), repo.formatted(&other));
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
}

#[test]
fn commit_paths_leaves_what_others_staged_or_edited() {
    let repo = Repo::new();
    for path in ["mine", "staged", "edited"] {
        repo.write(&format!("docs/{path}.md"), "a\n");
    }
    repo.git(&["add", "-A"]);
    repo.commit(&[]);
    for path in ["mine", "staged", "edited"] {
        repo.write(&format!("docs/{path}.md"), LONG);
    }
    repo.git(&["add", "docs/staged.md"]);

    let stderr = repo.commit(&["--", "docs/mine.md"]);

    assert_eq!(stderr, "");
    assert_eq!(repo.head("docs/mine.md"), repo.formatted(LONG));
    for path in ["docs/staged.md", "docs/edited.md"] {
        assert_eq!(repo.head(path), "a\n");
        assert_eq!(repo.read(path), LONG);
    }
    assert_eq!(repo.index("docs/staged.md"), LONG);
    let status = " M docs/edited.md\nM  docs/staged.md\n";
    assert_eq!(repo.git(&["status", "--porcelain"]), status);

    // A later commit of everything does not bring the unformatted text back.
    repo.commit(&["--amend", "--", "docs/mine.md"]);
    repo.commit(&["-a"]);
    assert_eq!(repo.head("docs/mine.md"), repo.formatted(LONG));
    let files = fs::read_dir(repo.root().join(".git")).unwrap();
    for file in files {
        let name = file.unwrap().file_name().into_string().unwrap();
        assert!(
            !name.ends_with(".lock") && !name.ends_with(".tmp"),
            "{name}"
        );
    }
}

#[test]
fn commit_paths_of_line_breaks_only_still_goes_through() {
    let repo = Repo::new();
    repo.write("docs/a.md", LONG);
    repo.git(&["add", "-A"]);
    repo.commit(&[]);
    repo.write("docs/a.md", LONG);

    let stderr = repo.commit(&["--", "docs/a.md"]);

    assert!(stderr.contains("nothing to commit"), "{stderr}");
    assert_eq!(repo.head("docs/a.md"), LONG);
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
}

#[test]
fn an_index_that_the_user_chose_is_left_alone() {
    let repo = Repo::new();
    repo.write("docs/a.md", LONG);
    repo.git(&["add", "-A"]);
    fs::copy(
        repo.root().join(".git/index"),
        repo.root().join(".git/other"),
    )
    .unwrap();
    let mut command = repo.command(env!("CARGO_BIN_EXE_fmtm"));
    command.arg("--staged").env("GIT_INDEX_FILE", ".git/other");

    let stderr = succeeded(&command.output().unwrap());

    assert!(stderr.contains("own index"), "{stderr}");
    assert_eq!(repo.index("docs/a.md"), LONG);
    assert_eq!(repo.read("docs/a.md"), LONG);
}

#[test]
fn commit_patch_keeps_unstaged_edits() {
    let repo = Repo::new();
    let middle = "\n\nb\n\nc\n\nd\n\ne\n\nf\n\n";
    repo.write("docs/a.md", &format!("a{middle}g\n"));
    repo.git(&["add", "-A"]);
    repo.commit(&[]);
    let working = format!("{LONG}{}Last, {LONG}", &middle[1..]);
    repo.write("docs/a.md", &working);

    let mut command = repo.command("git");
    command
        .args(["commit", "-qm", "c", "-p"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"y\nn\n").unwrap();
    let stderr = succeeded(&child.wait_with_output().unwrap());

    let staged = format!("{LONG}{}g\n", &middle[1..]);
    assert_eq!(repo.head("docs/a.md"), repo.formatted(&staged), "{stderr}");
    assert_eq!(repo.read("docs/a.md"), working);
}

#[test]
fn entries_that_cannot_be_written_back_safely_are_left_alone() {
    let repo = Repo::new();
    let crlf = LONG.replace('\n', "\r\n");
    repo.write("docs/crlf.md", &crlf);
    repo.write(".gitattributes", "docs/filtered.md filter=none\n");
    for path in ["filtered", "skipped", "assumed", "good"] {
        repo.write(&format!("docs/{path}.md"), LONG);
    }
    repo.git(&["add", "-A"]);
    repo.git(&["update-index", "--skip-worktree", "docs/skipped.md"]);
    repo.git(&["update-index", "--assume-unchanged", "docs/assumed.md"]);

    let stderr = repo.commit(&[]);

    for (path, text, reason) in [
        ("docs/crlf.md", crlf.as_str(), "CRLF"),
        ("docs/filtered.md", LONG, "`filter` attribute"),
        ("docs/skipped.md", LONG, "skip-worktree"),
        ("docs/assumed.md", LONG, "assume-unchanged"),
    ] {
        let note = format!("fmtm: {path} left as it is: ");
        let line = stderr.lines().find(|line| line.starts_with(&note));
        assert!(line.is_some_and(|line| line.contains(reason)), "{stderr}");
        assert_eq!(repo.head(path), text);
        assert_eq!(repo.read(path), text);
    }
    assert_eq!(repo.head("docs/good.md"), repo.formatted(LONG), "{stderr}");
    let flags = repo.git(&["ls-files", "-v", "docs/assumed.md", "docs/skipped.md"]);
    assert_eq!(flags, "h docs/assumed.md\nS docs/skipped.md\n");
}

#[test]
fn a_file_changed_while_fmtm_runs_survives() {
    let repo = Repo::new();
    repo.write("docs/a.md", LONG);
    repo.git(&["add", "-A"]);

    let stderr = repo.fmtm_staged_raced("hash-object", "echo mine >docs/a.md");

    assert!(stderr.contains("the working file differs"), "{stderr}");
    assert_eq!(repo.read("docs/a.md"), "mine\n");
    assert_eq!(repo.index("docs/a.md"), repo.formatted(LONG));
}

#[test]
fn an_entry_staged_while_fmtm_runs_survives() {
    let repo = Repo::new();
    repo.write("docs/a.md", LONG);
    repo.git(&["add", "-A"]);

    let stderr = repo.fmtm_staged_raced("cat-file", "echo mine >docs/a.md; git add docs/a.md");

    assert!(stderr.contains("changed meanwhile"), "{stderr}");
    assert_eq!(repo.read("docs/a.md"), "mine\n");
    assert_eq!(repo.index("docs/a.md"), "mine\n");
    assert!(!repo.root().join(".git/index.lock").exists());
}

#[test]
fn a_git_that_died_does_not_get_its_locks_back() {
    let repo = Repo::new();
    repo.write("docs/a.md", LONG);
    repo.git(&["add", "-A"]);
    let shim = tempdir().unwrap();
    let git = shim.path().join("git");
    // As when Git gets SIGTERM alone, once `fmtm` has built the new indexes.
    let script = "#!/bin/sh\nPATH=${PATH#*:}\n\
        [ \"$1 $5\" != 'diff HEAD^' ] || rm -f .git/index.lock .git/next-index-1.lock\n\
        exec git \"$@\"\n";
    fs::write(&git, script).unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    for name in ["index.lock", "next-index-1.lock"] {
        let index = repo.root().join(".git/index");
        fs::copy(index, repo.root().join(".git").join(name)).unwrap();
    }
    let mut command = repo.command(env!("CARGO_BIN_EXE_fmtm"));
    let path = format!("{}:{}", shim.path().display(), env::var("PATH").unwrap());
    command
        .arg("--staged")
        .env("PATH", path)
        .env("GIT_INDEX_FILE", ".git/next-index-1.lock");

    let stderr = succeeded(&command.output().unwrap());

    assert!(stderr.contains("the commit was stopped"), "{stderr}");
    assert_eq!(repo.read("docs/a.md"), LONG);
    for file in fs::read_dir(repo.root().join(".git")).unwrap() {
        let name = file.unwrap().file_name().into_string().unwrap();
        assert!(!name.ends_with(".lock"), "{name}");
    }
}

#[test]
fn a_locked_index_is_left_locked_and_unchanged() {
    let repo = Repo::new();
    repo.write("docs/a.md", LONG);
    repo.git(&["add", "-A"]);
    repo.write(".git/index.lock", "");

    let stderr = repo.fmtm_staged();

    assert!(stderr.contains("Cannot lock the index"), "{stderr}");
    assert!(repo.root().join(".git/index.lock").exists());
    assert_eq!(repo.index("docs/a.md"), LONG);
    assert_eq!(repo.read("docs/a.md"), LONG);
}

#[test]
fn a_commit_of_line_breaks_only_still_goes_through() {
    let repo = Repo::new();
    repo.write("docs/a.md", LONG);
    repo.git(&["add", "-A"]);
    repo.commit(&[]);
    repo.write("docs/a.md", LONG);
    repo.git(&["add", "-A"]);

    let stderr = repo.commit(&[]);

    assert!(stderr.contains("nothing to commit"), "{stderr}");
    assert_eq!(repo.head("docs/a.md"), LONG);
    assert_eq!(repo.read("docs/a.md"), LONG);
}

#[test]
fn an_amend_which_formatting_would_empty_goes_through() {
    let repo = Repo::new();
    for text in [LONG, "a\n"] {
        repo.write("docs/a.md", text);
        repo.git(&["add", "-A"]);
        repo.commit(&[]);
    }
    repo.write("docs/a.md", LONG);
    repo.git(&["add", "-A"]);

    let stderr = repo.commit(&["--amend"]);

    assert!(stderr.contains("nothing to commit"), "{stderr}");
    assert_eq!(repo.head("docs/a.md"), LONG);
}

#[test]
fn killing_fmtm_leaves_no_lock() {
    for signal in ["INT", "TERM", "HUP"] {
        let repo = Repo::new();
        repo.write("docs/a.md", LONG);
        repo.git(&["add", "-A"]);

        // `update-index` runs while `fmtm` holds the lock.
        let script = format!("kill -{signal} $PPID");
        let stderr = repo.fmtm_staged_raced("update-index", &script);

        assert!(stderr.contains("interrupted by a signal"), "{stderr}");
        assert!(!repo.root().join(".git/index.lock").exists());
        assert_eq!(repo.index("docs/a.md"), LONG);
        assert_eq!(repo.read("docs/a.md"), LONG);
    }
}

#[test]
fn a_closed_stderr_does_not_fail() {
    let repo = Repo::new();
    repo.write("docs/a.md", LONG);
    repo.git(&["add", "-A"]);
    repo.write(".git/index.lock", "");
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);

    let mut command = repo.command(env!("CARGO_BIN_EXE_fmtm"));
    let status = command.arg("--staged").stderr(writer).status().unwrap();

    assert!(status.success());
}

/// `/dev/shm` is a file system of its own.
#[cfg(target_os = "linux")]
#[test]
fn a_git_directory_on_another_file_system_leaves_the_working_file() {
    let repo = Repo::new();
    let elsewhere = tempfile::tempdir_in("/dev/shm").unwrap();
    let git_dir = elsewhere.path().join("git");
    // Git cannot move a directory across file systems, so start it over.
    fs::remove_dir_all(repo.root().join(".git")).unwrap();
    repo.git(&[
        "init",
        "-q",
        "--separate-git-dir",
        git_dir.to_str().unwrap(),
    ]);
    repo.write("docs/a.md", LONG);
    repo.git(&["add", "-A"]);

    let stderr = repo.fmtm_staged();

    assert!(stderr.contains("formatted in the index only"), "{stderr}");
    assert_eq!(repo.index("docs/a.md"), repo.formatted(LONG));
    assert_eq!(repo.read("docs/a.md"), LONG);
    let strays = repo.git(&["ls-files", "--others"]);
    assert_eq!(strays, "");
    assert_eq!(fs::read_dir(&git_dir).unwrap().filter(is_temp).count(), 0);
}

#[cfg(target_os = "linux")]
fn is_temp(entry: &std::io::Result<fs::DirEntry>) -> bool {
    let name = entry.as_ref().unwrap().file_name();
    name.to_string_lossy().ends_with(".tmp")
}

#[test]
fn a_linked_worktree_is_formatted() {
    let repo = Repo::new();
    repo.git(&["add", "-A"]);
    repo.commit(&[]);
    repo.git(&["worktree", "add", "-q", "tree"]);
    repo.write("tree/docs/a.md", LONG);
    repo.git(&["-C", "tree", "add", "-A"]);

    let mut command = repo.command("git");
    command.args(["-C", "tree", "commit", "-qm", "c"]);
    let stderr = succeeded(&command.output().unwrap());

    assert_eq!(
        repo.read("tree/docs/a.md"),
        repo.formatted(LONG),
        "{stderr}"
    );
    assert_eq!(repo.git(&["-C", "tree", "status", "--porcelain"]), "");
}

#[test]
fn unmerged_entries_are_skipped() {
    let repo = Repo::new();
    repo.write("docs/a.md", "a\n");
    repo.git(&["add", "-A"]);
    repo.commit(&[]);
    repo.git(&["checkout", "-qb", "other"]);
    repo.write("docs/a.md", LONG);
    repo.commit(&["-a", "--no-verify"]);
    repo.git(&["checkout", "-q", "-"]);
    repo.write("docs/a.md", "b\n");
    repo.commit(&["-a"]);
    let merge = repo
        .command("git")
        .args(["merge", "other"])
        .output()
        .unwrap();
    assert!(!merge.status.success());
    let conflicted = repo.read("docs/a.md");

    assert_eq!(repo.fmtm_staged(), "");
    assert_eq!(repo.read("docs/a.md"), conflicted);
}

#[test]
fn a_missing_or_old_fmtm_does_not_stop_a_commit() {
    let repo = Repo::new();
    repo.write("docs/a.md", LONG);
    repo.git(&["add", "-A"]);
    let mut command = repo.command("git");
    command
        .args(["commit", "-qm", "c"])
        .env("PATH", "/usr/bin:/bin");
    let stderr = succeeded(&command.output().unwrap());
    assert!(stderr.contains("fmtm is missing"), "{stderr}");

    // An `fmtm` without `--staged` rejects the command line with status 2.
    let old = tempdir().unwrap();
    fs::write(old.path().join("fmtm"), "#!/bin/sh\nexit 2\n").unwrap();
    let permissions = fs::Permissions::from_mode(0o755);
    fs::set_permissions(old.path().join("fmtm"), permissions).unwrap();
    repo.write("docs/b.md", LONG);
    repo.git(&["add", "-A"]);
    let mut command = repo.command("git");
    let path = format!("{}:/usr/bin:/bin", old.path().display());
    command.args(["commit", "-qm", "c"]).env("PATH", path);
    let stderr = succeeded(&command.output().unwrap());
    assert!(stderr.contains("fmtm failed"), "{stderr}");
    assert_eq!(repo.head("docs/b.md"), LONG);
}

#[test]
fn only_a_wrong_command_line_fails() {
    let repo = Repo::new();
    let mut wrong = repo.command(env!("CARGO_BIN_EXE_fmtm"));
    let output = wrong.args(["--staged", "docs/a.md"]).output().unwrap();
    assert!(!output.status.success());

    let outside = tempdir().unwrap();
    let mut command = repo.command(env!("CARGO_BIN_EXE_fmtm"));
    command.current_dir(outside.path()).arg("--staged");
    let stderr = succeeded(&command.output().unwrap());
    assert!(stderr.contains("nothing more formatted"), "{stderr}");
}

/// A missing `fmtm` table is told, but only when there is Markdown to format.
#[test]
fn a_missing_table_is_noted() {
    let repo = Repo::new();
    repo.write(
        "Cargo.toml",
        "[package]\nname = \"demo\"\nversion = \"0.0.0\"\n",
    );
    repo.git(&["add", "Cargo.toml"]);
    assert_eq!(repo.commit(&[]), "");
    repo.write("docs/a.md", LONG);
    repo.git(&["add", "docs"]);
    let stderr = repo.commit(&[]);
    assert!(stderr.contains("needs an `fmtm` table"), "{stderr}");
    assert_eq!(repo.head("docs/a.md"), LONG);
}
