# ForMaT Markdown

A diff-friendly Markdown formatter that breaks lines on
sensible punctuations and words to fit a line width.

This is more useful to use with Git than formatters like Prettier because
the formatting is more consistent, resulting in smaller diffs.

FMTM uses [FMTT][fmtt] to format Markdown paragraphs:

- Respect line width limit.
- Prioritize splitting on
    1. sentence ends like `.`, then
    1. sub-sentence ends like `,`, sub-sentence starts like `(`, and
        sentence-connection words like `and`.
- Limited support for abbreviations using heuristics.

FMTM preserves code blocks, and trims leading spaces to a multiple of 4 for
display math and HTML blocks.

FMTM never changes what a document means to GitHub, and
formatting twice gives the same as formatting once.
It checks each result with a Markdown parser, and leaves pieces as
they are where it would fail; see [`docs/safety.md`](/docs/safety.md).

## Installation

With Rust 1.88 or newer:

```sh
cargo install fmtm
```

Without Rust, download a program for Linux, macOS or Windows from
[the latest release](https://github.com/SichangHe/fmtm/releases/latest).

## Usage

```sh
$ fmtm --help
ForMaT Markdown diff-friendly,
breaking lines on sensible punctuations and words to fit a line width.

Like FMTT,
FMTM formats its input to have lines shorter than the line width limit
(if possible).
It reads input files or StdIn and prints the formatted text to StdOut.
Like FMTT, FMTM only preserves leading spaces, not tabs.

FMTM takes very little CPU, memory, and disk I/O:
it uses one thread and holds one file at a time in memory.
Most files take a small part of a second;
a very large one takes up to 3 s and 60 MB of memory per MB of text.
`--all` reads every file that the project config includes.
`--staged` starts a few short `git` processes, and
for each staged Markdown file a few more and one `fmtm`, one after another.


Usage: fmtm [OPTIONS] [FILE]...

Arguments:
  [FILE]...
          Input file paths.

Options:
  -w, --line-width <LINE_WIDTH>
          Maximum line width limit. Preserve line lengths if set to 0. [default: 80]

  -f, --filename <FILENAME>
          Name of input file; if omitted, read from StdIn.

  -c, --change-in-place
          If input files are provided, write output to them.

      --all
          Format files from the discovered fmtm project config.

      --staged
          Format the Markdown about to be committed, for Git's pre-commit hook.

      --check
          Exit with an error if formatting would change files.

      --config <CONFIG>
          Path to Cargo.toml, pyproject.toml, or package.json containing fmtm config.

      --config-filter
          Apply config include/exclude filters to input files.

  -e, --emphasis-marker <EMPHASIS_MARKER>
          Marker for emphasis spans, or preserve the input if set to "". [default: *]

  -s, --strong-marker <STRONG_MARKER>
          Marker for strong spans, or preserve the input if set to "". [default: **]

  -i, --indentation <INDENTATION>
          Fixed indentation string,
          or calculate to align the beginning of content text in each list if set to "". [default: "    "]

      --pandoc
          Take the input as Markdown for Pandoc, e.g. in Quarto; without this, only if the input has syntax which only Pandoc knows.

  -h, --help
          Print help (see a summary with '-h')

  -V, --version
          Print version
```

## Configuration

FMTM reads per-project configuration from `Cargo.toml`
under `[package.metadata.fmtm]` (`[workspace.metadata.fmtm]` if
there is no root package), from `pyproject.toml` under `[tool.fmtm]`, or from
`package.json` under `"fmtm"`.

```toml
[package.metadata.fmtm]
include = ["docs"]
exclude = ["docs/tmp/**"]
line-width = 80
emphasis-marker = "*"
strong-marker = "**"
indentation = "    "
```

The formatting rule names match CLI flags.
`pandoc = true` is for Quarto and R Markdown whose files do not end in `.qmd`
or `.Rmd`.
`include` lists directories to format in project mode, and `exclude`
lists project-root-relative globs.
Project mode walks whole included directories and ignores files matched by
Git ignore rules.

```sh
fmtm --all --change-in-place
fmtm --all --check
```

## Git hook

`fmtm --staged` formats the Markdown about to be committed.
It needs the `fmtm` table [above](#configuration) at the top of the repository,
and only formats the folders which `include` lists there.
It never touches text which is not being committed, and never stops a commit;
see [`docs/staged.md`](/docs/staged.md).

Put this in `.githooks/pre-commit`, make it executable,

```sh
#!/bin/sh
command -v fmtm >/dev/null || { echo "fmtm is missing: documents not formatted (cargo install fmtm)" >&2; exit 0; }
fmtm --staged || echo "fmtm failed: documents not formatted" >&2
```

and run once per clone:

```sh
git config core.hooksPath .githooks
```

This switches off the hooks in `.git/hooks`;
move any you need into `.githooks`.

A document is updated by replacing the file, so a program which
keeps it open for appending loses what it writes afterwards.

## Examples

See [`src/tests/**.md`](/src/tests/) for test inputs and
their formatted output in [`src/tests/snapshots/`](/src/tests/snapshots/).

This documentation itself is also formatted with FMTM.

## Thanks

A fork of @ytmimi's [`markdown-fmt`](https://github.com/ytmimi/markdown-fmt)
powers this formatter's Markdown handling; it is a proof of concept for
`rustfmt`. Thank you @ytmimi for all the hard work!

## Future work

This formatter is for myself. If you want extra features, feel free to fork.
Pull Requests are welcome, but I will try to keep high code quality.

Items with 🌹 are the ones I want.

## Unexposed configurations

I have implemented these options in the `markdown-fmt` fork, but
have not exposed them in the CLI.

- [ ] Customize unordered list style.
    Currently, it is fixed to `-`, but can be `*` or preserved.
- [ ] Customize ordered list style.
    Currently, it is fixed to `1.`, but can have leading `0`s or be preserved.

## Near-term extensions

These extensions can be implemented simply by adding `struct`s that
implement traits in my `markdown-fmt` fork.
I lean towards calling external CLI applications (shell out) for
formatting these blocks of other languages.

- [ ] Format code blocks.
- [ ] Format HTML blocks 🌹.
- [ ] Format math expressions 🌹.
- [ ] Customize ordered list numbers to auto-increment. @ytmimi wanted this.

## Markdownlint compliance

These functionalities require further tweaking `markdown-fmt` itself.

- [ ] Only use fenced code blocks 🌹.
- [ ] Add `<` `>` around bare URLs 🌹.
- [ ] One blank line around each heading 🌹.
- [ ] One blank line around each code block 🌹.

Functionalities that alter the content would, in principle, not be implemented.
Examples include fixing reversed links and incrementing header levels.

Currently, it is perfectly fine to format a Markdown document with
both FMTM and Markdownlint, similar to running isort and black, except
the order does not matter.

[fmtt]: https://github.com/SichangHe/fmtt
