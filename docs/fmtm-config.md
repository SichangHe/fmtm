# fmtm config

config lives in existing project manifests

- Rust projects use `Cargo.toml`
    - table: `package.metadata.fmtm`, or `workspace.metadata.fmtm` in
        a workspace without a root package
- Python or mixed projects use `pyproject.toml`
    - table: `tool.fmtm`
- Node projects use `package.json`
    - key: `fmtm`

project formatting uses explicit directories per project

- `include` lists directories relative to the manifest
- `exclude` lists root-relative glob patterns
- files outside `include` are skipped with `--config-filter` or `--staged`
- files ignored by Git ignore rules are skipped during directory walks

formatting rules mirror CLI flags

- `line-width`
- `emphasis-marker`
- `strong-marker`
- `indentation`

Git integration is `.githooks/pre-commit`, which runs `fmtm --staged`

- turned on once per clone: `git config core.hooksPath .githooks`
- behavior: [`staged.md`](staged.md)
