# Formatting safely

(authored by agents unless marked 🧑)

`fmtm` guarantees, for every input (`src/safe.rs`):

- the result means the same as the input
- formatting the result again returns it unchanged
- a fault of the formatter costs at most the formatting of one piece

## What "means the same" compares

Renderers disagree, so `src/meaning.rs` asks three times, and
each must see no difference in headings, lists, links, code, tables and
all other parts:

- `pulldown-cmark`, as in mdBook, with all extensions
- `pulldown-cmark` with the extensions of GitHub only
- `comrak`, a port of GitHub's parser

A renderer which reads some text like none of them may still show a difference.

Details:

- Ignored: where lines break, the width of spaces in ordinary text,
    the indentation of math and of HTML without `<pre>`, `<script>`, `<style>`
    or `<textarea>`, and the numbers of list items after the first.
- Code and front matter must be the same to the byte.
- All letters, digits, non-ASCII characters and
    most punctuation must be there, in the same order.
    The parser is silent about some text, e.g.
    a second definition of a link label or surplus table cells, but readers of
    the source would miss it.

## How

1. Format all of the text again and again until nothing changes.
    If the meaning is the same, this is the result.
1. Else do so for each outermost piece, e.g.
    a paragraph or a whole list, and leave those as they are for which
    it fails, crashes or never settles.
1. Pieces can be right alone and wrong together: lists with
    different markers next to each other become one list if
    both get the same marker.
    So compare the joined text, and find by halving which pieces to leave.
1. Run all of this on its own result until nothing changes.
    If that never happens, return the input.

`RUST_LOG=info fmtm FILE` tells which pieces were left as they are.

## Special input

- Windows line ends are kept: if any line ends so, all lines of
    a changed document do.
- Text with the characters U+0000 or U+0001 or
    lone carriage returns is returned as it is.
- A byte order mark is kept.

## Finding faults

A piece left as it is means a fault to fix in the formatter.
`cargo run --release --manifest-path audit/Cargo.toml -- --help` tells how to
look for them in a folder of documents or in generated ones.
`tests/safety.rs` checks the guarantees on generated documents.

## Limits

- Punctuation in surplus table cells and in definitions which
    nothing uses is kept by the formatter, but not checked.
- Lists and quotes nested over 100 levels deep are returned as they are.
- A list is one piece, so one fault in a long list leaves all of it.
- A stack overflow cannot be caught.
    `--staged` therefore formats in a child process.
