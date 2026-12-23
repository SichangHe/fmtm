# resource usage

checked 2026-12-23 at `2db3006`, by reading the code, not by measuring

- formatting: one thread, one file at a time, held whole in memory
- `--all`: walks the `include` folders only, skipping excluded and Git-ignored
    ones; writes changed files only
- `--staged`: no folder walk
    - a few short `git` processes, plus two or so per staged Markdown file,
        one after another
    - one child `fmtm` per staged Markdown file, two if it would change
    - reads the staged blobs; writes changed ones, and one copy of the index
- tests: throwaway Git repositories in the temporary folder
- build: the release profile uses LTO, which costs CPU and RAM at link time
