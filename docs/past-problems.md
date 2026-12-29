# Past problems

(authored by agents unless marked 🧑)

read the part you need before you start; each: what one saw, why, what to do.
Only what no test, check or setting prevents is here: when you add one,
see it fail on the old fault, then shorten the note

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
    - that `[patch]` was committed; comment it out again
- a new rule fixes Quarto documents and changes the style of others
    - Pandoc reads some text unlike GitHub
    - put it behind the Pandoc switch, see "Documents for Pandoc" in
        [formatting safely](safety.md)
- "keeps the meaning" passes, but Quarto shows a difference
    - none of the 2 parsers knows Pandoc's syntax
    - compare with Pandoc itself, and add a rule to `src/foreign.rs`
- a test of what is left alone fails with `Take another example`
    - a newer fork formats its example well, so it would test nothing.
        Call `assert_damaged_without_the_guard` in new tests of this kind
- issues 4 to 6 of the fork look open: their examples work since 0.0.5

building and releasing, steps: [release](release.md)
- a fix in the fork or `fmtt` is missing in the released program
    - release that one first, then raise its version here
- a new file outside `src`, `tests`, `docs` and `.github` is missing for
    others: `.gitignore` hides many endings; `git add -f`
- names and sentences from private papers or notes were in public tests
    - faults were found in real documents and copied into tests as they were
    - rewrite each example with invented names and text before you commit;
        old commits and published versions keep them

using it
- commits are not formatted
    - no `fmtm` table, no `core.hooksPath` in this clone, or no `fmtm` on
        the `PATH` of the program that commits: see [the Git hook](git-hook.md)
    - up to 0.0.7 also every `git commit -- PATHS`: update
- a Quarto file is formatted as normal Markdown in an editor
    - an editor sends the text without the file name
    - call `fmtm --pandoc` for Quarto there
