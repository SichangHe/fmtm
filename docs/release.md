# Release

(authored by agents unless marked 🧑)

Before you change, test or release FMTM, read
[past problems](past-problems.md).

By hand only. A version on crates.io cannot be taken back.

1. Set the version in `Cargo.toml` and the heading in `CHANGELOG.md`.
1. `cargo package`, install from the unpacked package, and
    compare its output with the last version on many documents.
1. Push, and wait for CI.
1. `gh workflow run release-plz.yml --ref main` publishes on crates.io and
    makes the GitHub release with its tag.
1. `gh workflow run release-binaries.yml --ref vX.Y.Z`
    adds the ready-made programs, which the README links to.
    It does not start by itself after the step before.
1. Compare the checksum in `https://index.crates.io/fm/tm/fmtm` with
    `sha256sum` of a package made from the pushed commit.
