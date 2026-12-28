# Configuration

(authored by agents unless marked 🧑)

FMTM reads the settings of a project from one of these files:

| file             | table                                                                                 |
| ---------------- | ------------------------------------------------------------------------------------- |
| `Cargo.toml`     | `[package.metadata.fmtm]`, or `[workspace.metadata.fmtm]` if there is no root package |
| `pyproject.toml` | `[tool.fmtm]`                                                                         |
| `package.json`   | `"fmtm"`                                                                              |

All settings, here for `Cargo.toml`:

```toml
[package.metadata.fmtm]
include = ["docs"]          # folders to format
exclude = ["docs/tmp/**"]   # patterns to skip, from the project's root
line-width = 80             # 0 keeps the lines as they are
emphasis-marker = "*"       # "" keeps the marker of the input
strong-marker = "**"        # "" keeps the marker of the input
indentation = "    "        # "" aligns with the text of each list item
pandoc = false              # true: read all files as Pandoc does
```

Options on the command line override these settings.
The settings also hold for `fmtm FILE` and standard input inside the project.
Files that end in `.qmd` or `.Rmd` are always read as Pandoc does.

`include` and `exclude` only matter for:

- `fmtm --all --change-in-place`, which formats the project, and
    `fmtm --all --check`, which only checks it.
    Run them in the folder with the project file.
    Both skip files that Git ignores.
- `fmtm --staged`, for [the Git hook](git-hook.md)
- `fmtm --config-filter --check FILE...` or
    `fmtm --config-filter --change-in-place FILE...`, which skip the files that
    are not chosen

`--all` and `--staged` only format files that end in `.md` or `.markdown`.
Name `.qmd` and `.Rmd` files yourself: `fmtm --change-in-place page.qmd`.
