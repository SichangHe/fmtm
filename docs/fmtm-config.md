# fmtm config

config lives in existing project manifests

- Rust projects use `Cargo.toml`
    - table: `package.metadata.fmtm`
- Python or mixed projects use `pyproject.toml`
    - table: `tool.fmtm`

project formatting uses explicit directories

- `include` lists directories relative to the manifest
- `exclude` lists root-relative glob patterns
- files outside `include` are skipped when file paths come from a hook

formatting rules mirror CLI flags

- `line-width`
- `emphasis-marker`
- `strong-marker`
- `indentation`

pre-commit integration formats only hook-provided Markdown paths

- local development runs
    `cargo run --quiet -- --change-in-place --config-filter`
- published hook users run `fmtm --change-in-place --config-filter`
