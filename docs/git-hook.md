# Git hook

(authored by agents unless marked 🧑)

`fmtm --staged` formats the Markdown that you are about to commit.
It never stops a commit, and never touches text that you are not committing.

1. Add the [`fmtm` table](configuration.md) to the project file at the top of
    the repository. Only the folders in its `include` are formatted.
1. Put this in `.githooks/pre-commit`, and make it executable with
    `chmod +x .githooks/pre-commit`:

    ```sh
    #!/bin/sh
    command -v fmtm >/dev/null || { echo "fmtm is missing: documents not formatted (cargo install fmtm)" >&2; exit 0; }
    fmtm --staged || echo "fmtm failed: documents not formatted" >&2
    ```

1. Run this once per clone:

    ```sh
    git config core.hooksPath .githooks
    ```

    This switches off the hooks in `.git/hooks`.
    Move any that you need into `.githooks`.

Good to know:

- `git commit -- PATHS` formats nothing.
    Use `git add` and `git commit` instead.
- A document is updated by replacing the file, so a program that
    keeps it open for appending loses what it writes afterwards.

[The design of `--staged`](staged-design.md) says why, and which
other files are left alone.
