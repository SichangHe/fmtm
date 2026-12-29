# Formatting safely

(authored by agents unless marked 🧑)

Before you change, test or release FMTM, read
[past problems](past-problems.md).

`fmtm` guarantees, for every input (`src/safe.rs`):

- the result means the same as the input
- formatting the result again returns it unchanged
- a fault of the formatter costs at most the formatting of one piece

## What "means the same" compares

Renderers disagree, so `src/meaning.rs` asks three times, and
each must see no difference in headings, lists, links, code, tables and
all other parts:

- `pulldown-cmark`, the parser of mdBook, with all extensions
- `pulldown-cmark` with the extensions of GitHub only
- `comrak`, a port of GitHub's parser

A renderer which reads some text like none of them may still show a difference;
for three of these see below.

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
    a paragraph or a list, and if that fails, crashes or never settles for
    a list, for each of its outermost items.
    Leave those as they are for which it still fails.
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
- A byte order mark is kept, with empty lines right after it.

## Syntax of Pandoc, Quarto and mdBook

The parsers take this for plain text, so
the comparison above would not see it break.
The formatter keeps it by rules of its own (`src/foreign.rs`):

- `:::` lines outside code stay as they are, and
    the text between them is formatted.
- Paragraphs with these keep their lines: definitions (`: Meaning`),
    captions, grid tables, simple tables, line blocks, several list items which
    only Pandoc knows (`(@)`, `#.`, `a.`, `i)`), `\begin{…}` or `\end{…}`, and
    lines which are only `{{…}}`.
- No line breaks within `{{…}}`, nor before text which would start one of
    the above.
- LaTeX from `\begin{…}` to `\end{…}`, a title in lines after `%` or
    above `...`, and tables of Pandoc without `|` stay as they are, with
    all empty lines.
- A `+` right below text stays `+`, as it may be a sign and not a list.
- In a list item, divs and grid tables are indented by the width of
    the list marker, as Pandoc needs, not by the usual indentation.

### Documents for Pandoc

Pandoc reads some text unlike all other parsers, so
following it everywhere would change the style of other documents.
These rules hold only if a file ends in `.qmd` or `.Rmd`, `--pandoc` or
`pandoc = true` is given, or the text has signs of Pandoc: `:::`, `{{< … >}}`,
notebook cells such as `{r}`, attributes such as `){.class}`, a title in
lines after `%`, or `format`, `output` or `bibliography` in its front matter.

- A list right below text is text to Pandoc.
    Its markers and numbers stay, and if it has empty lines, all of it.
    So does a quote right below text.
- `1)` stays, and wide tables keep their source, as it sets the widths of
    the columns.
- No line breaks in code spans, quoted attributes and before link titles.
- No new line starts with `(1)`, `B)` or `@label.`, which could start a list.
- Code right below text in a list item is indented by the width of
    the list marker.
- Emphasis in emphasis keeps its marker.
- Code right below HTML stays as it is.
- Blocks indented below an item which only Pandoc knows, notebook cells with
    odd fences, and lines of LaTeX commands stay as they are.

`tests/safety.rs` has an example of each.

## Finding faults

A piece left as it is means a fault to fix in the formatter.
`cargo run --release --manifest-path audit/Cargo.toml -- --help` tells how to
look for them in a folder of documents or in generated ones.
`tests/safety.rs` checks the guarantees on generated documents.

## Limits

- Punctuation in surplus table cells and in definitions which
    nothing uses is kept by the formatter, but not checked.
- Lists and quotes nested over 100 levels deep are returned as they are.
- One fault in an outermost list item leaves all of that item.
- A hard line break at the end of a list item, which only Pandoc shows, goes.
- A stack overflow cannot be caught.
    `--staged` therefore formats in a child process.
