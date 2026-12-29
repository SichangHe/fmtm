# Design of `fmtm --staged`

(authored by agents unless marked 🧑)

To set it up, see [the Git hook](git-hook.md).

format what is about to be committed, from
Git's pre-commit hook (`.githooks/pre-commit`)

- assumption: several agents commit in one folder with unfinished edits, and
    programs run from it
    - so text which is not being committed is never changed
    - and a commit is never stopped: every problem is a one-line note,
        exit status 0 unless the command line is wrong

## which files

- needs the project's fmtm table at the repository root or `--config`;
    without one, nothing is formatted, with a note if Markdown is staged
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
    - `-- PATHS`: `next-index-<pid>.lock`, which is committed and deleted;
        `index.lock` beside it becomes the index
- for `-- PATHS`, the formatted text goes into both files, or
    the real index would keep the unformatted text and
    the next commit would bring it back
    - agents who share a folder commit this way, to
        leave out what others have staged;
        until version 0.0.7 it was not formatted
- another `GIT_INDEX_FILE`, chosen by the user, is not formatted, with a note

## one file

- text and mode come from the index, never from the working file
- left alone, with a note, if
    - formatting fails
- pieces whose meaning formatting would change stay as they are;
    see [`safety.md`](safety.md)
- each formatting runs in a child `fmtm` reading StdIn
    - a stack overflow cannot be caught, so it must cost one process only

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
- `-- PATHS` with a `GIT_INDEX_FILE` which the user chose looks the same as
    without: if another Git process holds `index.lock` with
    the same staged text, that one gets the formatted text, and
    the chosen index keeps the old one
- if a later hook stops a `-- PATHS` commit, the working file stays formatted
- SIGKILL while `fmtm` holds the lock leaves `index.lock` behind
