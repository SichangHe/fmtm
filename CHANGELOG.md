# Changelog
All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.0.9](https://github.com/SichangHe/fmtm/compare/v0.0.8...v0.0.9) - 2026-12-29

### Other

- the README says which program to download
- clearer documents

## [0.0.8](https://github.com/SichangHe/fmtm/compare/v0.0.7...v0.0.8) - 2026-12-29

### Fixed

- `fmtm --staged` also formats in `git commit -- PATHS`

## [0.0.7](https://github.com/SichangHe/fmtm/compare/v0.0.6...v0.0.7) - 2026-12-28

### Other

- `--help` says how much CPU, memory, and disk I/O the program takes
- the license is UPL 1.0 instead of MIT
- shorter README; details are in `docs/`

## [0.0.6](https://github.com/SichangHe/fmtm/compare/v0.0.5...v0.0.6) - 2026-12-26

### Fixed

- `--staged` says so if it formats nothing because the project has no `fmtm` table

### Other

- state the oldest Rust that works, 1.88

## [0.0.5](https://github.com/SichangHe/fmtm/compare/v0.0.4...v0.0.5) - 2026-12-26

### Added

- compare the result with the input and
    leave each paragraph, list item or table whose meaning would change
- keep the syntax of Pandoc, Quarto and mdBook;
    `--pandoc` and `pandoc = true` for what only Pandoc reads so
- `--staged` formats what is staged, for a Git pre-commit hook
- format whole projects, with settings in `Cargo.toml`
- programs to download for Linux, macOS and Windows

### Fixed

- the second run changes nothing
- no text lost and no crashes on odd documents

### Other

- [**breaking**] the package for pre-commit is replaced by a Git hook
- update to fmtt 0.9 and fmtm_ytmimi_markdown_fmt 0.0.5

## [0.0.4](https://github.com/SichangHe/fmtm/compare/v0.0.3...v0.0.4) - 2026-04-08

### Fixed

- *(ci)* don't use local patch
- *(ci)* bump sccache
- *(test)* patch markdown-fmt source and cover link-separator panic

### Other

- bump fmtm_ytmimi_markdown_fmt to v0.0.4
- add yaml-header HTML spacing snapshots
- increased whitespace after yaml header before HTML
- add panic regression snapshots for link before separator
- test of panicking link
- bump versions;fix cache
- format w/ new fmtm

## [0.0.3](https://github.com/SichangHe/fmtm/compare/v0.0.2...v0.0.3) - 2024-09-03

### Added
- [**breaking**] update to fmtt 0.8.0

### Fixed
- prevent checkboxes starts from being split off to their own lines

### Other
- fix incorrect mention of FMTT
- further describe

## [0.0.2](https://github.com/SichangHe/fmtm/compare/v0.0.1...v0.0.2) - 2024-05-29

### Added
- *(display math)* bump markdown-fmt;math test
- handle hard breaks

## [0.0.1](https://github.com/SichangHe/fmtm/compare/v0.0.0...v0.0.1) - 2024-05-28

### Fixed
- expose ways to set `None` arguments
- fix CI

### Other
- do git dependency instead of workspace&path
- depend on `markdown-fmt` fork;attempt to re-trigger release
- release
- good enough README
- emphasis&strong marker options
