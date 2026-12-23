use std::{fs, process::Command};

use tempfile::tempdir;

#[test]
fn unchanged_file_still_prints_to_stdout() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(root.join("Cargo.toml"), config()).unwrap();
    fs::write(root.join("docs/ok.md"), "hello\n").unwrap();

    let output = fmtm().current_dir(root).arg("docs/ok.md").output().unwrap();

    assert!(output.status.success());
    assert_eq!(output.stdout, b"hello\n");
}

#[test]
fn config_filter_is_explicit_for_input_files() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(root.join("Cargo.toml"), config()).unwrap();
    fs::write(
        root.join("README.md"),
        "one two three four five six seven eight nine ten.\n",
    )
    .unwrap();

    let explicit = fmtm()
        .current_dir(root)
        .args(["--check", "README.md"])
        .output()
        .unwrap();
    let filtered = fmtm()
        .current_dir(root)
        .args(["--check", "--config-filter", "README.md"])
        .output()
        .unwrap();

    assert!(!explicit.status.success());
    assert!(filtered.status.success());
}

#[test]
fn include_may_start_with_the_current_folder() {
    for include in [".", "./docs"] {
        let temp = tempdir().unwrap();
        let root = temp.path();
        fs::create_dir(root.join("docs")).unwrap();
        let config = config().replace(r#"["docs"]"#, &format!(r#"["{include}"]"#));
        fs::write(root.join("Cargo.toml"), config).unwrap();
        fs::write(
            root.join("docs/long.md"),
            "one two three four five six seven eight nine ten.\n",
        )
        .unwrap();

        let output = fmtm()
            .current_dir(root)
            .args(["--all", "--check"])
            .output()
            .unwrap();

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("docs/long.md"), "{include}: {stderr}");
    }
}

fn fmtm() -> Command {
    Command::new(env!("CARGO_BIN_EXE_fmtm"))
}

fn config() -> &'static str {
    r#"
[package]
name = "demo"
version = "0.0.0"
edition = "2021"

[package.metadata.fmtm]
include = ["docs"]
line-width = 20
"#
}
