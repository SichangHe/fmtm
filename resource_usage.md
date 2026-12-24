# resource usage

checked 2026-12-24 at the commit which added `docs/safety.md`, by
reading the code, and for the formatting time by measuring

- formatting: one thread, one file at a time, held whole in memory
    - each text is formatted 2 to 4 times and parsed about as often, to
        check the result; about 0.1 s for 300 KB, up to 3 s for
        text extracted from PDFs
- `--all`: walks the `include` folders only, skipping excluded and
    Git-ignored ones; writes changed files only
- `--staged`: no folder walk
    - a few short `git` processes, plus a few per staged Markdown file,
        one after another
    - one child `fmtm` per staged Markdown file
    - reads the staged blobs; writes changed ones, and one copy of the index
- tests: throwaway Git repositories in the temporary folder
- build: the release profile uses LTO, which costs CPU and RAM at link time
