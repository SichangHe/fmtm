//! Syntax of Pandoc, Quarto and mdBook which the parsers take for plain text,
//! but for which line breaks count; see `docs/safety.md`.

/// Whether joining or breaking the lines of the paragraph `text` could change
/// its meaning for Pandoc, Quarto or mdBook.
pub(crate) fn has_fixed_lines(text: &str) -> bool {
    if !text.contains('\n') {
        return false;
    }
    let mut lines = text.lines().map(str::trim);
    let Some(first) = lines.next() else {
        return false;
    };
    let mut rest = lines.clone();
    first.starts_with("| ")
        || (starts_list_item(first) && rest.any(starts_list_item))
        || (text.contains('%') && text.matches("$$").count() % 2 == 1)
        || std::iter::once(first).chain(lines).any(is_fixed_line)
}

/// Whether a line break must not come right before `line`.
pub(crate) fn starts_foreign_block(line: &str) -> bool {
    is_fence(line) || is_definition(line) || is_table_rule(line) || starts_list_item(line)
}

/// The start or end of a fenced div, e.g. `::: {.note}`.
pub(crate) fn is_fence(line: &str) -> bool {
    line.starts_with(":::")
}

/// Whether `line` tells the columns of a table, e.g. `----  ----`.
pub(crate) fn is_dashes_in_columns(line: &str) -> bool {
    let mut columns = line.split_ascii_whitespace();
    columns.clone().count() > 1
        && columns.all(|column| column.len() > 1 && column.bytes().all(|byte| byte == b'-'))
}

fn is_fixed_line(line: &str) -> bool {
    is_fence(line)
        || is_definition(line)
        || is_table_rule(line)
        || line.starts_with("\\begin{")
        || line.starts_with("\\end{")
        || (line.starts_with("{{") && line.ends_with("}}"))
}

/// E.g. `: Meaning` below a term, or a caption.
fn is_definition(line: &str) -> bool {
    line.strip_prefix([':', '~'])
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

fn is_table_rule(line: &str) -> bool {
    line.starts_with("+--") || line.starts_with("+==") || is_dashes_in_columns(line)
}

/// E.g. `(@) `, `#. `, `a. ` or `ii) `.
fn starts_list_item(line: &str) -> bool {
    let marker = line.split_whitespace().next().unwrap_or_default();
    if marker.len() == line.len() {
        return false;
    }
    if marker.starts_with("(@") && marker.ends_with(')') {
        return true;
    }
    let Some(label) = marker.strip_suffix(['.', ')']) else {
        return false;
    };
    let is_letter = label.len() == 1 && label.bytes().all(|byte| byte.is_ascii_lowercase());
    let is_roman = !label.is_empty() && label.bytes().all(|byte| b"ivx".contains(&byte));
    label == "#" || is_letter || is_roman
}
