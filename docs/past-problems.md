# Past problems

(authored by agents unless marked 🧑)

read the part you need before you start; each: what one saw, why, what to do

FMTM is built from 3 repositories
- `fmtt` breaks lines,
    [the fork](https://github.com/SichangHe/fmtm_ytmimi_markdown_fmt) of
    `markdown-fmt` writes Markdown, `fmtm` checks that the meaning stays

changing how Markdown is written
- text looks wrong, lost or unstable, but `src/` has no code for it
    - most such faults are in the fork; a few in `fmtt`
    - reproduce it in the fork's `tests/meaning.rs` and fix it there
- the output is safe, but a piece is never formatted
    - `src/safe.rs` hides a fault of the fork by keeping the source
    - `RUST_LOG=info fmtm FILE` names the piece; fix the fork,
        NEVER loosen `src/meaning.rs`
- a change in a local copy of the fork or `fmtt` has no effect
    - a `[patch]` with a GitHub address does nothing: both come from
        crates.io
    - use `[patch.crates-io]`, as shown in `Cargo.toml`; Cargo warns
        `was not used in the crate graph` if it is wrong
- CI fails with a missing `../fmtm_ytmimi_markdown_fmt`
    - that `[patch]` was committed; comment it out before each commit
- a new rule fixes Quarto documents and changes the style of others
    - Pandoc reads some text unlike GitHub
    - put it behind the Pandoc switch, see "Documents for Pandoc" in
        [formatting safely](safety.md)
- "keeps the meaning" passes, but Quarto shows a difference
    - none of the 2 parsers knows Pandoc's syntax
    - compare with Pandoc itself, and add a rule to `src/foreign.rs`
- a test for documents that cannot be formatted safely passes, but
    tests nothing any more
    - a newer fork formats its example well
    - after each update of the fork, check that the example of
        `entries_that_cannot_be_written_back_safely_are_left_alone`
        still fails without the guard; else take another
- issues 4 to 6 of the fork look open: their examples work since 0.0.5

building and releasing, steps: [release](release.md)
- a fix in the fork or `fmtt` is missing in the released program
    - release that one first, then raise its version here
- a new file is missing in CI or for others, `git status` shows nothing
    - outside the test folders, `.gitignore` hides many endings, such as
        `.html`, `.txt`, `.pdf`, `.lock`, and folders `build/`, `dist/`
    - check with `git status --ignored`; add with `git add -f`
- CI fails in all jobs before anything compiles
    - the pinned `sccache-action` was too old for GitHub's cache, twice
    - raise its version in `.github/workflows/rust.yml`
- names and sentences from private papers or notes were in public tests
    - faults were found in real documents and copied into tests as they were
    - rewrite each example with invented names and text before you commit;
        old commits and published versions keep them
- CI never starts for a commit: it runs only if `.rs` files, `Cargo.toml` or
    its workflow changed; do not wait for it
- a push published a version or opened a release branch
    - `release-plz` ran on push; keep it `workflow_dispatch` only

using it
- commits are not formatted
    - no `fmtm` table, no `core.hooksPath` in this clone, or no `fmtm` on
        the `PATH` of the program that commits: see [the Git hook](git-hook.md)
    - up to 0.0.7 also every `git commit -- PATHS`: update
- a Quarto file is formatted as normal Markdown in an editor
    - an editor sends the text without the file name
    - call `fmtm --pandoc` for Quarto there
