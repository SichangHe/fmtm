# `fmtm --staged`

format what is about to be committed, from
Git's pre-commit hook (`.githooks/pre-commit`)

- assumption: several agents commit in one folder with unfinished edits, and
    programs run from it
    - so text which is not being committed is never changed
    - and a commit is never stopped: every problem is a one-line note,
        exit status 0 unless the command line is wrong

## which files

- needs the project's fmtm table at the repository root or `--config`;
    without one, nothing happens
- Markdown added or changed in the index, in `include`, outside `exclude`
- symlinks, submodules, unmerged entries, non-UTF-8 paths are skipped
- left alone, with a note
    - `filter` attribute (Git LFS and others): the blob is not the document
    - skip-worktree or assume-unchanged:
        writing the entry would clear the flag
    - CRLF line ends

## partial commits

- the hook's `GIT_INDEX_FILE` tells them apart; source: `prepare_index` in
    Git's `builtin/commit.c` (read at `v2.43.0`)
    - `git commit`: the repository's `index`
    - `-a`, `-i`, `-p`: `index.lock`, which becomes the index
    - `-- PATHS`: `next-index-<pid>.lock`, a temporary index
- only `index` and `index.lock` of the repository are formatted;
    a temporary index gets a note
    - formatting it would leave the real index with the unformatted text
    - cost: a `GIT_INDEX_FILE` which the user chose is not formatted either

## one file

- text and mode come from the index, never from the working file
- left alone, with a note, if
    - formatting fails
    - formatting twice differs from formatting once
    - the Markdown events differ, apart from line breaks and runs of
        spaces in ordinary text (parsed with GitHub-style footnotes)
    - the letters and digits, in order, differ, apart from the numbers of
        ordered list markers
        - the formatter drops some text about which the parser says nothing:
            a second definition of a link label, surplus table cells
        - markers are found line by line without the parser, so
            a wrapped line of a paragraph starting with e.g.
            `2023.` counts as one, and the file is left alone if
            formatting joins it to the line before
        - punctuation dropped this way goes unnoticed
- each formatting runs in a child `fmtm` reading StdIn
    - the release profile aborts on panic, and
        a stack overflow cannot be caught, so
        a crash must cost one process only
    - alternative: `panic = "unwind"` and `catch_unwind`, which
        would change how the other modes crash and miss stack overflows

## writing

- all slow work (formatting, `hash-object`) comes first
- index: take Git's `<index>.lock`, so
    no other Git process can stage between the comparison and the write
    - only entries still as they were read are written
    - the new index is built in the lock file,
        keeping the old modification time (Git's racy-file check), and
        renamed over the index
    - if it would then equal `HEAD` or `HEAD^`, the index is not touched, or
        Git would refuse the commit or the `--amend` as empty
    - a held lock means no formatting this time
- working file: replaced only if byte for byte the staged text, through
    a temporary file with the same permissions,
    compared again before the rename
    - else only the index is formatted, and `git status` shows the difference
    - the temporary file is in the Git directory, so `git add -A`
        cannot commit it; a document on another file system is not replaced
- SIGINT, SIGTERM, SIGHUP while writing: finish the running `git`,
    remove the lock and temporary file, stop
    - `signal-hook` only sets a flag; alternative: a handler which
        deletes the files itself, which needs `unsafe`, and a `git` child which
        outlives `fmtm` could write the lock anew

## limits

- an editor writing in the instant between the last comparison and
    the rename loses that write; so does a program appending through
    a file it keeps open
- a formatter which never returns holds up the commit
- SIGKILL while `fmtm` holds the lock leaves `index.lock` behind
