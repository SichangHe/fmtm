use std::fs;

use tempfile::tempdir;

#[test]
fn cargo_metadata_filters_project_paths() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("docs")).unwrap();
    fs::create_dir(root.join("docs/tmp")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        r#"
[package]
name = "demo"
version = "0.0.0"
edition = "2021"

[package.metadata.fmtm]
include = ["docs"]
exclude = ["docs/tmp/**"]
"#,
    )
    .unwrap();
    fs::write(root.join("docs/keep.md"), "hello").unwrap();
    fs::write(root.join("docs/tmp/skip.md"), "hello").unwrap();
    fs::write(root.join("README.md"), "hello").unwrap();

    let project = crate::config::ProjectConfig::from_path(root.join("Cargo.toml")).unwrap();

    assert!(project.accepts_path(root.join("docs/keep.md")).unwrap());
    assert!(!project.accepts_path(root.join("docs/tmp/skip.md")).unwrap());
    assert!(!project.accepts_path(root.join("README.md")).unwrap());
}

#[test]
fn cargo_workspace_without_a_package_holds_config() {
    let temp = tempdir().unwrap();
    let manifest = temp.path().join("Cargo.toml");
    let workspace = "[workspace]\nmembers = []\n[workspace.metadata.fmtm]\ninclude = [\"docs\"]\n";
    let accepts = |path: &str| {
        crate::config::ProjectConfig::from_path(&manifest)
            .unwrap()
            .accepts_path(temp.path().join(path))
            .unwrap()
    };

    fs::write(&manifest, workspace).unwrap();
    assert!(accepts("docs/a.md"));
    assert!(!accepts("notes/a.md"));

    // With both tables, the package's own settings win.
    let both = format!("{workspace}[package.metadata.fmtm]\ninclude = [\"notes\"]\n");
    fs::write(&manifest, both).unwrap();
    assert!(accepts("notes/a.md"));
    assert!(!accepts("docs/a.md"));
}

#[test]
fn project_formatting_changes_only_included_markdown() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("docs")).unwrap();
    fs::create_dir(root.join("docs/tmp")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        r#"
[package]
name = "demo"
version = "0.0.0"
edition = "2021"

[package.metadata.fmtm]
include = ["docs"]
exclude = ["docs/tmp/**"]
line-width = 20
"#,
    )
    .unwrap();
    let long = "one two three four five six seven eight nine ten.\n";
    fs::write(root.join("docs/keep.md"), long).unwrap();
    fs::write(root.join("docs/tmp/skip.md"), long).unwrap();
    fs::write(root.join("README.md"), long).unwrap();

    let project = crate::config::ProjectConfig::from_path(root.join("Cargo.toml")).unwrap();
    let report = crate::project::format_project(
        &project,
        &crate::config::FormatOverrides::default(),
        true,
        false,
    )
    .unwrap();

    assert_eq!(report.n_files, 1);
    assert_eq!(report.n_changed, 1);
    assert_ne!(fs::read_to_string(root.join("docs/keep.md")).unwrap(), long);
    assert_eq!(
        fs::read_to_string(root.join("docs/tmp/skip.md")).unwrap(),
        long
    );
    assert_eq!(fs::read_to_string(root.join("README.md")).unwrap(), long);
}

#[test]
fn project_formatting_prunes_exact_excluded_directories() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    fs::create_dir_all(root.join("docs/tmp")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        r#"
[package]
name = "demo"
version = "0.0.0"
edition = "2021"

[package.metadata.fmtm]
include = ["docs"]
exclude = ["docs/tmp"]
line-width = 20
"#,
    )
    .unwrap();
    let long = "one two three four five six seven eight nine ten.\n";
    fs::write(root.join("docs/keep.md"), long).unwrap();
    fs::write(root.join("docs/tmp/skip.md"), long).unwrap();

    let project = crate::config::ProjectConfig::from_path(root.join("Cargo.toml")).unwrap();
    let report = crate::project::format_project(
        &project,
        &crate::config::FormatOverrides::default(),
        true,
        false,
    )
    .unwrap();

    assert_eq!(report.n_files, 1);
    assert_eq!(report.n_changed, 1);
    assert_ne!(fs::read_to_string(root.join("docs/keep.md")).unwrap(), long);
    assert_eq!(
        fs::read_to_string(root.join("docs/tmp/skip.md")).unwrap(),
        long
    );
}

#[test]
fn project_formatting_skips_gitignored_markdown() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(root.join(".gitignore"), "docs/generated.md\n").unwrap();
    fs::write(
        root.join("Cargo.toml"),
        r#"
[package]
name = "demo"
version = "0.0.0"
edition = "2021"

[package.metadata.fmtm]
include = ["docs"]
line-width = 20
"#,
    )
    .unwrap();
    let long = "one two three four five six seven eight nine ten.\n";
    fs::write(root.join("docs/keep.md"), long).unwrap();
    fs::write(root.join("docs/generated.md"), long).unwrap();

    let project = crate::config::ProjectConfig::from_path(root.join("Cargo.toml")).unwrap();
    let report = crate::project::format_project(
        &project,
        &crate::config::FormatOverrides::default(),
        true,
        false,
    )
    .unwrap();

    assert_eq!(report.n_files, 1);
    assert_eq!(report.n_changed, 1);
    assert_ne!(fs::read_to_string(root.join("docs/keep.md")).unwrap(), long);
    assert_eq!(
        fs::read_to_string(root.join("docs/generated.md")).unwrap(),
        long
    );
}

#[test]
fn package_json_can_host_project_config() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(
        root.join("package.json"),
        r#"
{
  "name": "demo",
  "fmtm": {
    "include": ["docs"],
    "line-width": 20
  }
}
"#,
    )
    .unwrap();
    fs::write(root.join("docs/keep.md"), "hello").unwrap();

    let project = crate::config::ProjectConfig::from_path(root.join("package.json")).unwrap();

    assert!(project.accepts_path(root.join("docs/keep.md")).unwrap());
}

#[test]
fn explicit_file_can_use_config_rules_outside_include() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        r#"
[package]
name = "demo"
version = "0.0.0"
edition = "2021"

[package.metadata.fmtm]
include = ["docs"]
line-width = 20
"#,
    )
    .unwrap();
    let long = "one two three four five six seven eight nine ten.\n";
    let readme = root.join("README.md");
    fs::write(&readme, long).unwrap();

    let project = crate::config::ProjectConfig::from_path(root.join("Cargo.toml")).unwrap();
    let paths = vec![readme.clone()];
    let report = crate::project::format_paths(
        &paths,
        &project.settings,
        None,
        &crate::config::FormatOverrides::default(),
        true,
        false,
    )
    .unwrap();

    assert_eq!(report.n_files, 1);
    assert_eq!(report.n_changed, 1);
    assert_ne!(fs::read_to_string(readme).unwrap(), long);
}
