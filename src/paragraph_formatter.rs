use std::iter::once;

use fmtt::{format, Hanging};
use pulldown_cmark::{Event, Parser, TagEnd};

use super::*;

/// Stands for a space at which no line may break.
const FIXED_SPACE: char = '\0';
/// Stands for a tab in a code span.
const FIXED_TAB: char = '\u{1}';
/// Input must have none of these.
pub(crate) const PLACEHOLDERS: [char; 2] = [FIXED_SPACE, FIXED_TAB];
/// How often to wrap a paragraph again to avoid line breaks which
/// would change its meaning.
const MAX_WRAPS: usize = 64;

/// A [`ExternalFormatter`] that uses the FMTT to format Markdown paragraphs.
/// If the line width is not specified, do not format.
/// If `IS_PANDOC`, no line breaks in code spans and quoted attributes, because
/// Pandoc shows the indentation of the next line there.
pub struct FmttParagraph<const IS_PANDOC: bool = false> {
    line_width: Option<usize>,
    buffer: String,
    hard_break_points: Vec<usize>,
}

impl<const IS_PANDOC: bool> Write for FmttParagraph<IS_PANDOC> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        trace!(s, "FmttParagraph::write_str");
        match s {
            "\\\n" => {
                self.buffer.push_str(s);
                self.hard_break_points.push(self.buffer.len());
            }
            "[ ] " => self.push_with_fixed_space("[ ]"),
            "[x] " => self.push_with_fixed_space("[x]"),
            "[X] " => self.push_with_fixed_space("[X]"),
            _ if is_hard_break_of_spaces(s) => {
                self.buffer.push(FIXED_SPACE);
                self.buffer.push(FIXED_SPACE);
                self.buffer.push('\n');
                self.hard_break_points.push(self.buffer.len());
            }
            _ => self.buffer.push_str(s),
        };
        Ok(())
    }
}

impl<const IS_PANDOC: bool> FmttParagraph<IS_PANDOC> {
    fn push_with_fixed_space(&mut self, text: &str) {
        self.buffer.push_str(text);
        self.buffer.push(FIXED_SPACE);
    }
}

fn is_hard_break_of_spaces(text: &str) -> bool {
    text.strip_suffix('\n')
        .is_some_and(|spaces| spaces.len() >= 2 && spaces.bytes().all(|byte| byte == b' '))
}

impl<const IS_PANDOC: bool> ExternalFormatter for FmttParagraph<IS_PANDOC> {
    fn new(_buffer_type: BufferType, max_width: Option<usize>, capacity: usize) -> Self {
        Self {
            line_width: max_width,
            buffer: String::with_capacity(capacity),
            hard_break_points: Vec::new(),
        }
    }

    fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    fn context(&self) -> FormattingContext {
        FormattingContext::Paragraph
    }

    fn into_buffer(self) -> String {
        let Self {
            line_width,
            mut buffer,
            hard_break_points,
        } = self;
        let Some(line_width) = line_width else {
            return buffer.replace(FIXED_SPACE, " ");
        };
        if foreign::has_fixed_lines(&buffer.replace(FIXED_SPACE, " "), IS_PANDOC) {
            return buffer.replace(FIXED_SPACE, " ");
        }
        fix_spaces_in_code(&mut buffer, IS_PANDOC);
        if IS_PANDOC {
            fix_spaces_in_attributes(&mut buffer);
            fix_space_before_titles(&mut buffer);
        }
        fix_spaces_in_braces(&mut buffer);
        let chunk_border_indices = hard_break_points.iter().copied();
        once(0)
            .chain(chunk_border_indices.clone())
            .zip(chunk_border_indices.chain(once(buffer.len())))
            .map(|(start, end)| wrap(&buffer[start..end], line_width, IS_PANDOC))
            .collect::<String>()
            .replace(FIXED_SPACE, " ")
            .replace(FIXED_TAB, "\t")
    }
}

/// Wrap `text` without line breaks which would change its meaning,
/// e.g. before a `-`, which would start a list.
fn wrap(text: &str, line_width: usize, is_pandoc: bool) -> String {
    let paragraph_starts = Default::default();
    let mut text = text.to_owned();
    for _ in 0..MAX_WRAPS {
        let wrapped = format(&text, line_width, Hanging::Hang, &paragraph_starts).join("");
        let words = words_after_harmful_breaks(&wrapped, is_pandoc);
        if words.is_empty() {
            return wrapped;
        }
        fix_space_before(&mut text, &words);
    }
    text
}

/// Indices of the words which must not start their line.
fn words_after_harmful_breaks(wrapped: &str, is_pandoc: bool) -> Vec<usize> {
    let mut result = Vec::new();
    let mut n_words = 0;
    let mut previous: Option<&str> = None;
    for line in wrapped.lines() {
        let is_harmful = previous.is_some_and(|previous| {
            let line = line.trim_start_matches(' ');
            ends_with_hard_break(previous)
                || interrupts_paragraph(line)
                || foreign::starts_foreign_block(&line.replace(FIXED_SPACE, " "), is_pandoc)
        });
        if is_harmful {
            result.push(n_words);
        }
        n_words += line.split_ascii_whitespace().count();
        previous = Some(line);
    }
    result
}

fn ends_with_hard_break(line: &str) -> bool {
    line.bytes().rev().take_while(|byte| *byte == b'\\').count() % 2 == 1
}

/// Whether `line` below a line of text is more than another line of text.
fn interrupts_paragraph(line: &str) -> bool {
    if !line.starts_with(|char: char| char.is_ascii_punctuation() || char.is_ascii_digit()) {
        return false;
    }
    let doc = format!("a\n{}\n", line.replace(PLACEHOLDERS, " "));
    let first_end = Parser::new_ext(&doc, meaning::all_extensions())
        .into_offset_iter()
        .find(|(event, _)| matches!(event, Event::End(TagEnd::Paragraph)));
    first_end.is_none_or(|(_, range)| range.end + 1 < doc.len())
}

/// Replace the whitespace before each of the `words`, given by ascending index.
fn fix_space_before(text: &mut String, words: &[usize]) {
    let mut result = String::with_capacity(text.len());
    let mut words = words.iter().copied().peekable();
    let mut index = 0;
    let mut rest = text.as_str();
    while let Some(start) = rest.find(|char: char| !char.is_ascii_whitespace()) {
        let end = rest[start..]
            .find(|char: char| char.is_ascii_whitespace())
            .map_or(rest.len(), |length| start + length);
        match words.next_if_eq(&index) {
            Some(_) => result.push(FIXED_SPACE),
            None => result.push_str(&rest[..start]),
        }
        result.push_str(&rest[start..end]);
        rest = &rest[end..];
        index += 1;
    }
    result.push_str(rest);
    *text = result;
}

/// Keep runs of several spaces in code spans, where they count, or
/// `all_spaces`.
fn fix_spaces_in_code(text: &mut String, all_spaces: bool) {
    let mut result = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(start) = rest.find(['`', '\\']) {
        if rest[start..].starts_with('\\') {
            let next = rest[start + 1..].chars().next().map_or(0, char::len_utf8);
            let (done, left) = rest.split_at(start + 1 + next);
            result.push_str(done);
            rest = left;
            continue;
        }
        let n_ticks = count_ticks(&rest[start..]);
        let (before, left) = rest.split_at(start + n_ticks);
        result.push_str(before);
        rest = left;
        if let Some(end) = find_ticks(rest, n_ticks) {
            match all_spaces {
                true => push_fixed(&mut result, &rest[..end]),
                false => push_code(&mut result, &rest[..end]),
            }
            result.push_str(&rest[end..end + n_ticks]);
            rest = &rest[end + n_ticks..];
        }
    }
    result.push_str(rest);
    *text = result;
}

/// Keep e.g. `{{#include a.md}}` on one line, as mdBook and Quarto need.
fn fix_spaces_in_braces(text: &mut String) {
    let mut result = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(start) = rest.find("{{") {
        let line_end = rest[start..]
            .find('\n')
            .map_or(rest.len(), |length| start + length);
        let end = rest[start..line_end]
            .find("}}")
            .map_or(start + 2, |length| start + length);
        result.push_str(&rest[..start]);
        result.push_str(&rest[start..end].replace(' ', "\0"));
        rest = &rest[end..];
    }
    result.push_str(rest);
    *text = result;
}

/// Keep quoted attributes on one line, e.g. `{fig-alt="a b"}` after an image.
fn fix_spaces_in_attributes(text: &mut String) {
    let mut result = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(start) = rest.find('{') {
        let (before, left) = rest.split_at(start + 1);
        result.push_str(before);
        rest = left;
        if !before[..start].ends_with([')', ']', '`']) {
            continue;
        }
        while let Some(quote) = rest.find(['"', '}']) {
            let (before, left) = rest.split_at(quote + 1);
            result.push_str(before);
            rest = left;
            let Some(end) = find_quote(rest).filter(|_| before.ends_with('"')) else {
                break;
            };
            push_fixed(&mut result, &rest[..end]);
            result.push('"');
            rest = &rest[end + 1..];
        }
    }
    result.push_str(rest);
    *text = result;
}

/// Keep the title of a link on the line of its URL, e.g. `[a](/u "title")`.
fn fix_space_before_titles(text: &mut String) {
    let mut result = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(start) = rest.find("](") {
        let url_end = rest[start..]
            .find(|char: char| char.is_ascii_whitespace() || char == ')')
            .map_or(rest.len(), |length| start + length);
        let (before, left) = rest.split_at(url_end);
        result.push_str(before);
        rest = left;
        let title = rest.trim_start();
        if title.len() < rest.len() && title.starts_with(['"', '\'']) {
            result.push(FIXED_SPACE);
            rest = title;
        }
    }
    result.push_str(rest);
    *text = result;
}

/// Where the first `"` without a `\` before it is.
fn find_quote(text: &str) -> Option<usize> {
    let mut is_escaped = false;
    text.char_indices().find_map(|(index, char)| {
        let is_end = char == '"' && !is_escaped;
        is_escaped = char == '\\' && !is_escaped;
        is_end.then_some(index)
    })
}

/// Join the lines of `text`, and allow no line breaks in it.
fn push_fixed(result: &mut String, text: &str) {
    for (index, line) in text.split('\n').enumerate() {
        let line = match index {
            0 => line,
            _ => {
                result.push(FIXED_SPACE);
                line.trim_start_matches(' ')
            }
        };
        result.extend(line.chars().map(|char| match char {
            ' ' => FIXED_SPACE,
            '\t' => FIXED_TAB,
            _ => char,
        }));
    }
}

fn count_ticks(text: &str) -> usize {
    text.bytes().take_while(|byte| *byte == b'`').count()
}

/// Where the next run of exactly `n_ticks` backticks starts.
fn find_ticks(text: &str, n_ticks: usize) -> Option<usize> {
    let mut index = 0;
    while let Some(offset) = text[index..].find('`') {
        index += offset;
        let n_found = count_ticks(&text[index..]);
        if n_found == n_ticks {
            return Some(index);
        }
        index += n_found;
    }
    None
}

fn push_code(result: &mut String, code: &str) {
    for (index, line) in code.split('\n').enumerate() {
        let line = match index {
            0 => line,
            _ => {
                result.push('\n');
                line.trim_start_matches(' ')
            }
        };
        let mut spaces = 0;
        for char in line.chars().chain(once('\n')) {
            if char == ' ' {
                spaces += 1;
                continue;
            }
            match spaces {
                0 => {}
                1 => result.push(' '),
                _ => result.extend(std::iter::repeat_n(FIXED_SPACE, spaces)),
            }
            spaces = 0;
            match char {
                '\n' => {}
                '\t' => result.push(FIXED_TAB),
                _ => result.push(char),
            }
        }
    }
}
