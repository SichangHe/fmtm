# FMTM: ForMaT Markdown

FMTM formats Markdown so that small edits give small Git diffs.
It breaks lines at the ends of sentences, at commas and at words like `and`,
within a line width. Short sentences share a line if they fit.
Most formatters either leave long lines alone or fill every line, so that
one new word can move all the lines after it.

## Example

This input is one long line:

```md
* The server keeps each upload until the client confirms it, so a lost connection no longer loses data. Old clients work as before, but they cannot resume an upload. Update them when you can, and restart the server afterwards.
```

`fmtm notes.md` prints:

```md
- The server keeps each upload until the client confirms it, so
    a lost connection no longer loses data.
    Old clients work as before, but they cannot resume an upload.
    Update them when you can, and restart the server afterwards.
```

Now write "a very slow or lost connection" instead, and format again.
Only 1 line changes:

```diff
-    a lost connection no longer loses data.
+    a very slow or lost connection no longer loses data.
```

## Install

With Rust 1.88 or newer:

```sh
cargo install fmtm
```

Without Rust, download a program for Linux, macOS or Windows from
[the latest release](https://github.com/SichangHe/fmtm/releases/latest),
unpack it, and put `fmtm` in a folder on your `PATH`:

| computer            | file                                    |
| ------------------- | --------------------------------------- |
| Linux               | `fmtm-x86_64-unknown-linux-musl.tar.gz` |
| Mac with Apple chip | `fmtm-aarch64-apple-darwin.tar.gz`      |
| Mac with Intel chip | `fmtm-x86_64-apple-darwin.tar.gz`       |
| Windows             | `fmtm-x86_64-pc-windows-msvc.zip`       |

For Linux or Windows on ARM, take `aarch64` instead of `x86_64`.

## Use

```sh
fmtm notes.md                     # print the formatted text
fmtm --change-in-place notes.md   # write it to the file
fmtm --check notes.md             # only tell whether it is formatted
fmtm < notes.md                   # read from standard input, e.g. in an editor
```

`fmtm --help` lists all options, such as the line width and the markers for
emphasis.

To format a whole project, list its folders in `Cargo.toml`, `pyproject.toml`
or `package.json`, e.g.

```toml
[package.metadata.fmtm]
include = ["docs"]
```

and run `fmtm --all --change-in-place` in the folder with that file.
See [configuration](docs/configuration.md).

To format documents whenever you commit them, use
[the Git hook](docs/git-hook.md).

## What it keeps

- FMTM does not change what a document means to GitHub.
    It compares its result with the input using 2 Markdown parsers, and
    leaves a piece as it is if the meaning would change.
- Formatting twice gives the same as formatting once.
- Code blocks stay as they are.
- The syntax of Pandoc, Quarto and mdBook is kept.

[How FMTM formats safely](docs/safety.md) has the details and limits.

## More

- [FMTT](https://github.com/SichangHe/fmtt) does the same for plain text and
    LaTeX. FMTM uses it to break lines.
- [Changes in each version](CHANGELOG.md), and [how to
    release one](docs/release.md)
- [Past problems](docs/past-problems.md): read before you change, test or
    release FMTM
- [Ideas for later](docs/ideas.md).
    I wrote FMTM for myself; pull requests are welcome.

## Thanks and license

FMTM reads and writes Markdown with
[a fork](https://github.com/SichangHe/ytmimi--markdown-fmt) of
[`markdown-fmt`](https://github.com/ytmimi/markdown-fmt) by @ytmimi.
Thank you @ytmimi for all the hard work!

FMTM is under the [Universal Permissive License 1.0](LICENSE).
The fork is a separate package and stays under the MIT license, as does
[one test document](src/tests/pulldown_cmark_specs_math.LICENSE) from
`pulldown-cmark`.
