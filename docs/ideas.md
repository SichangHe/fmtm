# Ideas

<!-- authored by human unless marked 🤖 -->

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
