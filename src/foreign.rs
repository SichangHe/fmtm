//! Syntax of Pandoc, Quarto and mdBook which the parsers take for plain text,
//! but for which line breaks count; see `docs/safety.md`.

use std::ops::Range;

/// Whether joining or breaking the lines of the paragraph `text` could change
/// its meaning for Pandoc, Quarto or mdBook.
pub(crate) fn has_fixed_lines(text: &str, is_pandoc: bool) -> bool {
    if !text.contains('\n') {
        return false;
    }
    let mut lines = text.lines().map(str::trim);
    let Some(first) = lines.next() else {
        return false;
    };
    let mut rest = lines.clone();
    first.starts_with("| ")
        || ((is_pandoc || starts_list_item(first, false))
            && rest.any(|line| starts_list_item(line, is_pandoc)))
        || (is_pandoc && is_tex_command(first))
        || (text.contains('%') && text.matches("$$").count() % 2 == 1)
        || std::iter::once(first).chain(lines).any(is_fixed_line)
}

/// Whether the document is surely for Pandoc, Quarto or R Markdown.
pub(crate) fn is_pandoc(input: &str) -> bool {
    if title_block_end(input).is_some() {
        return true;
    }
    let front_matter = input
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---"))
        .map_or("", |(front_matter, _)| front_matter);
    let mut keys = front_matter.lines().map(|line| line.split(':').next());
    keys.any(|key| matches!(key, Some("format" | "output" | "bibliography")))
        || (input.contains("{{< ") && input.contains(" >}}"))
        || input.lines().any(|line| {
            let line = line.trim_start();
            let has_attributes = ["]{.", "){.", "){#", "){width=", "){fig-"]
                .iter()
                .any(|start| line.contains(start));
            has_attributes || is_fence(line) || is_cell(line)
        })
}

/// Where a title of Pandoc ends which other parsers take for text:
/// lines after `%`, or YAML up to `...`.
pub(crate) fn title_block_end(input: &str) -> Option<usize> {
    let mut end = 0;
    if input.starts_with("% ") {
        for line in input.split_inclusive('\n') {
            if !line.starts_with(['%', ' ']) {
                break;
            }
            end += line.len();
        }
        return Some(end);
    }
    let mut lines = input.split_inclusive('\n');
    if lines.next()? != "---\n" {
        return None;
    }
    end = "---\n".len();
    for line in lines {
        end += line.len();
        match line.trim_end() {
            "..." => return Some(end),
            "---" => return None,
            _ => {}
        }
    }
    None
}

/// Tables of Pandoc which have no `|`, environments of LaTeX, and odd cells of notebooks.
/// The columns of these tables are below dashes, and rows may have several lines, with
/// empty lines between.
/// `is_verbatim` tells whether the line from an index on is code or such.
pub(crate) fn blocks_of_pandoc(
    input: &str,
    mut is_verbatim: impl FnMut(usize) -> bool,
) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut end = 0;
    for line in input.split_inclusive('\n') {
        let start = end;
        end += line.len();
        lines.push((start..end, line.trim()));
    }
    let is_blank = |index: usize| lines.get(index).is_none_or(|(_, line)| line.is_empty());
    let mut result = Vec::new();
    let mut block_start = 0;
    let mut is_html = false;
    let mut is_below_list = false;
    let mut index = 0;
    while index < lines.len() {
        let (range, line) = &lines[index];
        if line.is_empty() {
            block_start = index + 1;
        } else if line.starts_with('<') && index > 0 && lines[index - 1].1.starts_with("```") {
            block_start = index;
        }
        if index == block_start {
            is_below_list = false;
            is_html = line.starts_with('<') && !is_verbatim(range.start);
        }
        // Parsers of Markdown take code right below HTML for more HTML, up to an empty line.
        let is_below_html = is_html && index > block_start;
        if (is_below_html && line.starts_with("```"))
            || (is_cell(line) && !is_verbatim(range.start))
        {
            let fence = &line[..line.len() - line.trim_start_matches('`').len()];
            let end = (index + 1..lines.len()).find(|end| lines[*end].1 == fence);
            if let Some(end) = end
                .filter(|end| is_below_html || is_odd_cell(&input[range.start..lines[*end].0.end]))
            {
                let start = match is_below_html {
                    true => &lines[block_start].0,
                    false => range,
                };
                result.push(start.start..lines[end].0.end);
                index = end + 1;
                block_start = index;
                continue;
            }
        }
        let is_item = is_common_item(line);
        // Text right below a list item is in that item, but not if Pandoc sees
        // a fence or an item of another list there.
        if is_below_list
            && !is_item
            && match input[range.clone()].starts_with([' ', '\t']) {
                true => is_fence(line),
                false => starts_list_item(line, true),
            }
            && !is_verbatim(range.start)
        {
            result.push(range.clone());
            index += 1;
            continue;
        }
        is_below_list |= is_item;
        // LaTeX, where e.g. `+` at a line start is no list.
        let environment = match index == block_start && !is_verbatim(range.start) {
            true => line
                .strip_prefix("\\begin{")
                .and_then(|rest| rest.split_once('}')),
            false => None,
        };
        if let Some((name, _)) = environment {
            let last_line = format!("\\end{{{name}}}");
            if let Some(end) = (index..lines.len()).find(|end| lines[*end].1.contains(&last_line)) {
                result.push(range.start..lines[end].0.end);
                index = end + 1;
                block_start = index;
                continue;
            }
        }
        if !is_dashes_in_columns(line) || is_verbatim(range.start) {
            index += 1;
            continue;
        }
        let block_end = (index..).find(|index| is_blank(*index)).unwrap_or(index);
        let is_simple = block_start < index && !is_dashes(lines[block_start].1);
        let table_end = match is_simple {
            true => None,
            false => (index + 1..lines.len())
                .take_while(|index| !lines[*index].1.starts_with(['#', '`', '~', ':']))
                .find(|index| {
                    let line = lines[*index].1;
                    (is_dashes(line) || is_dashes_in_columns(line)) && is_blank(index + 1)
                })
                .map(|index| index + 1),
        };
        let table_end = table_end.unwrap_or(block_end);
        result.push(lines[block_start].0.start..lines[table_end - 1].0.end);
        index = table_end;
        block_start = table_end;
    }
    result
}

/// Whether `line` starts a list item for all parsers of Markdown.
fn is_common_item(line: &str) -> bool {
    let marker = line.split_whitespace().next().unwrap_or_default();
    let number = marker.strip_suffix(['.', ')']).unwrap_or_default();
    matches!(marker, "-" | "*" | "+")
        || (!number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
}

fn is_dashes(line: &str) -> bool {
    line.len() > 2 && line.bytes().all(|byte| byte == b'-')
}

/// Whether `text` has items in lists of Pandoc, or line blocks, whose indentation counts.
pub(crate) fn has_nested_items(text: &str) -> bool {
    let lines = text.lines().map(|line| line.trim_start_matches("> "));
    let is_indented = |line: &str| line.starts_with([' ', '\t']);
    lines
        .clone()
        .any(|line| is_indented(line) && starts_list_item(line.trim(), true))
        || lines
            .clone()
            .zip(lines.skip(1))
            .any(|(above, line)| above.starts_with("| ") && is_indented(line))
}

/// Whether indented blocks below `text` may be in its last list item or definition.
pub(crate) fn may_have_children(text: &str) -> bool {
    text.lines()
        .any(|line| is_definition(line) || starts_list_item(line, true))
}

/// Whether a line break must not come right before `line`.
pub(crate) fn starts_foreign_block(line: &str, is_pandoc: bool) -> bool {
    is_fence(line)
        || is_definition(line)
        || is_table_rule(line)
        || starts_list_item(line, is_pandoc)
}

/// The start of a cell of a notebook, e.g. "```{r}" or "```{python}".
fn is_cell(line: &str) -> bool {
    line.strip_prefix("```{")
        .is_some_and(|rest| rest.starts_with(char::is_alphabetic))
}

/// Whether parsers of Markdown take the notebook's `cell` for text or end it too soon,
/// because of a "`" in its first line or a line with less indentation.
fn is_odd_cell(cell: &str) -> bool {
    let indentation = cell.len() - cell.trim_start().len();
    let (first, code) = cell.split_once('\n').unwrap_or((cell, ""));
    first.trim_start().trim_start_matches('`').contains('`')
        || code.lines().any(|line| {
            !line.trim().is_empty() && line.len() - line.trim_start().len() < indentation
        })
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

/// E.g. `\index{word}` or `\clearpage`.
fn is_tex_command(line: &str) -> bool {
    let line = line.trim();
    line.strip_prefix('\\').is_some_and(|rest| {
        rest.starts_with(|char: char| char.is_ascii_alphabetic())
            && (rest.ends_with('}') || rest.bytes().all(|byte| byte.is_ascii_alphabetic()))
    })
}

/// E.g. `: Meaning` below a term, or a caption.
fn is_definition(line: &str) -> bool {
    line.strip_prefix([':', '~'])
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

fn is_table_rule(line: &str) -> bool {
    line.starts_with("+--") || line.starts_with("+==") || is_dashes_in_columns(line)
}

/// E.g. `(@) `, `#. `, `a. ` or `ii) `, or with `all_markers` also
/// `(1) `, `(a) `, `B) ` or `@label. `.
fn starts_list_item(line: &str, all_markers: bool) -> bool {
    let marker = line.split_whitespace().next().unwrap_or_default();
    if marker.len() == line.len() && !all_markers {
        return false;
    }
    if marker.starts_with("(@") && marker.ends_with(')') {
        return true;
    }
    let Some(label) = marker.strip_suffix(['.', ')']) else {
        return false;
    };
    let (label, roman_digits) = match all_markers {
        true => (label.trim_start_matches('('), "ivxlcdmIVXLCDM"),
        false => (label, "ivx"),
    };
    let is_letter = label.len() == 1
        && label
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || (all_markers && byte.is_ascii_alphabetic()));
    let is_number = all_markers && label.bytes().all(|byte| byte.is_ascii_digit());
    let is_roman = label.chars().all(|char| roman_digits.contains(char));
    label == "#"
        || is_letter
        || (!label.is_empty() && (is_roman || is_number))
        || (all_markers && label.starts_with('@'))
}
