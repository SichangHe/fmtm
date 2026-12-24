//! Formatting which keeps the meaning and settles; see `docs/safety.md`.

use std::{
    cell::Cell,
    collections::BTreeMap,
    panic::{self, catch_unwind, AssertUnwindSafe},
};

use pulldown_cmark::{Event, Parser, Tag};

use crate::{
    meaning::{all_extensions, difference},
    paragraph_formatter::PLACEHOLDERS,
    *,
};

/// How often to format the result again, for it to stop changing.
const MAX_ROUNDS: usize = 4;
/// How many combinations of formatted pieces to try when
/// they do not fit together.
const MAX_COMBINATIONS: usize = 64;
/// Lists and quotes nested deeper than any real ones take the parsers too long.
const MAX_DEPTH: usize = 100;

thread_local! {
    static IS_PANIC_CAUGHT: Cell<bool> = const { Cell::new(false) };
}

/// Print no message for panics which formatting recovers from.
pub fn silence_caught_panics() {
    let report = panic::take_hook();
    panic::set_hook(Box::new(move |info| match IS_PANIC_CAUGHT.get() {
        true => debug!("{info}"),
        false => report(info),
    }));
}

/// `None` if `run` panics.
fn catch_panic<T>(run: impl FnOnce() -> T) -> Option<T> {
    let was_caught = IS_PANIC_CAUGHT.replace(true);
    let result = catch_unwind(AssertUnwindSafe(run)).ok();
    IS_PANIC_CAUGHT.set(was_caught);
    result
}

/// Format `input`, leaving pieces as they are where formatting would
/// change their meaning, crash, or never settle.
///
/// For every `input`, the result means the same, and formatting it again
/// returns it unchanged.
pub(crate) fn format_safely(input: &str, config: &Config) -> String {
    // The parser and the formatter treat these differently from readers.
    let (bom, text) = match input.strip_prefix('\u{feff}') {
        Some(text) => ("\u{feff}", text),
        None => ("", input),
    };
    // Without the empty lines after the mark, it would join the text.
    let n_empty = match bom.is_empty() {
        true => 0,
        false => text.len() - text.trim_start_matches(['\r', '\n']).len(),
    };
    let (empty_lines, text) = text.split_at(n_empty);
    if text.contains(PLACEHOLDERS) {
        return input.into();
    }
    let has_crlf = text.contains("\r\n");
    let unix = text.replace("\r\n", "\n");
    if unix.contains('\r') {
        return input.into();
    }
    let config = &Config {
        is_pandoc: config.is_pandoc || foreign::is_pandoc(&unix),
        ..config.clone()
    };
    let formatted = catch_panic(|| match depth(&unix) > MAX_DEPTH {
        true => unix.clone(),
        false => format_unix(&unix, config),
    });
    let formatted = match formatted {
        Some(formatted) if formatted != unix => formatted,
        _ => return input.into(),
    };
    let formatted = match has_crlf {
        true => formatted.replace('\n', "\r\n"),
        false => formatted,
    };
    format!("{bom}{empty_lines}{formatted}")
}

fn format_unix(input: &str, config: &Config) -> String {
    let mut current = format_round(input, config);
    for _ in 0..MAX_ROUNDS {
        let next = format_round(&current, config);
        if next == current {
            return current;
        }
        if difference(input, &next).is_some() {
            break;
        }
        current = next;
    }
    info!("left as it is: formatting never settles");
    input.into()
}

/// Format as much of `input` as keeps its meaning.
fn format_round(input: &str, config: &Config) -> String {
    let sources = split_blocks(input, config.is_pandoc);
    if !sources
        .iter()
        .any(|(_, handling)| *handling != Handling::Format)
    {
        if let Some(formatted) = format_settled(input, config) {
            return formatted;
        }
    }
    let pieces: Vec<_> = sources
        .into_iter()
        .map(|(source, handling)| {
            Piece::new(source, |body| {
                let formatted = match handling {
                    Handling::Format => {
                        format_settled(body, config).or_else(|| format_items(body, config))
                    }
                    Handling::ItemByItem => format_items(body, config),
                    Handling::Keep => return None,
                };
                if formatted.is_none() {
                    info!(body, "left as it is");
                }
                formatted
            })
        })
        .collect();
    combine(input, &pieces)
}

/// Format the items of a list one by one, so a fault in one costs only that one.
/// `None` if `list` is no list or nothing changes.
fn format_items(list: &str, config: &Config) -> Option<String> {
    let mut starts = Vec::new();
    let mut depth = 0;
    let mut first_number = None;
    for (event, range) in Parser::new_ext(list, all_extensions()).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                match (depth, tag) {
                    (0, Tag::List(number)) if starts.is_empty() => first_number = number,
                    (0, _) => return None,
                    (1, Tag::Item) => starts.push(range.start),
                    _ => {}
                }
                depth += 1;
            }
            Event::End(_) => depth -= 1,
            _ if depth == 0 => return None,
            _ => {}
        }
    }
    // The first piece has the indentation too.
    *starts.first_mut()? = 0;
    let ends = starts.iter().copied().skip(1).chain([list.len()]);
    let pieces: Vec<_> = starts
        .iter()
        .zip(ends)
        .map(|(start, end)| {
            Piece::new(&list[*start..end], |body| {
                let item = with_marker(body, first_number, config);
                let has_block = !foreign::blocks_of_pandoc(body, |_| false).is_empty();
                let formatted = match has_block {
                    true => None,
                    false => format_settled(&item, config),
                };
                Some(formatted.unwrap_or(item))
            })
        })
        .collect();
    let formatted = combine(list, &pieces);
    (formatted != list).then_some(formatted)
}

/// Give the list `item` the marker which formatting its whole list would, if
/// that has the same width.
fn with_marker(item: &str, first_number: Option<u64>, config: &Config) -> String {
    let indentation = item.len() - item.trim_start().len();
    let (indentation, item) = item.split_at(indentation);
    let marker_width = item.find(char::is_whitespace).unwrap_or(item.len());
    let (marker, content) = item.split_at(marker_width);
    let new_marker = match first_number {
        None => "-".into(),
        Some(_) if config.is_pandoc => marker.into(),
        Some(number) => format!("{number}."),
    };
    match new_marker.len() == marker.len() {
        true => format!("{indentation}{new_marker}{content}"),
        false => format!("{indentation}{item}"),
    }
}

/// Format until nothing changes; `None` if that fails or changes the meaning.
fn format_settled(input: &str, config: &Config) -> Option<String> {
    let mut current = format_once(input, config)?;
    for _ in 0..MAX_ROUNDS {
        let next = format_once(&current, config)?;
        if next == current {
            return difference(input, &current).is_none().then_some(current);
        }
        current = next;
    }
    None
}

/// `None` if the formatter fails or panics.
fn format_once(input: &str, config: &Config) -> Option<String> {
    catch_panic(|| format_unchecked(input, config.clone()))?.ok()
}

fn depth(input: &str) -> usize {
    let mut depth = 0;
    let depths = Parser::new_ext(input, all_extensions()).map(|event| {
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
        depth
    });
    depths.max().unwrap_or(0)
}

/// How to format a piece.
#[derive(Clone, Copy, Default, PartialEq)]
enum Handling {
    #[default]
    Format,
    /// A list with an item which must stay as it is.
    ItemByItem,
    Keep,
}

struct Piece<'a> {
    source: &'a str,
    formatted: Option<String>,
}

impl<'a> Piece<'a> {
    /// `format` gets the `source` without the space at its end, which stays.
    fn new(source: &'a str, format: impl FnOnce(&str) -> Option<String>) -> Self {
        let body = source.trim_end();
        let formatted = match body.is_empty() {
            true => None,
            false => format(body),
        };
        let gap = source[body.len()..].matches('\n');
        Self {
            source,
            formatted: formatted.map(|text| text + &gap.collect::<String>()),
        }
    }
}

/// Join the pieces, formatted if that keeps the meaning of all of `input`:
/// e.g. two lists with different markers become one if both get the same.
fn combine(input: &str, pieces: &[Piece<'_>]) -> String {
    let mut use_formatted = vec![false; pieces.len()];
    let all = 0..pieces.len();
    let mut untried = vec![all];
    let mut best = input.to_owned();
    for _ in 0..MAX_COMBINATIONS {
        let Some(range) = untried.pop() else { break };
        use_formatted[range.clone()].fill(true);
        let joined: String = pieces
            .iter()
            .zip(&use_formatted)
            .map(|(piece, use_formatted)| match &piece.formatted {
                Some(formatted) if *use_formatted => formatted,
                _ => piece.source,
            })
            .collect();
        if difference(input, &joined).is_none() {
            best = joined;
            continue;
        }
        use_formatted[range.clone()].fill(false);
        if range.len() > 1 {
            let middle = range.start + range.len() / 2;
            untried.push(middle..range.end);
            untried.push(range.start..middle);
        }
    }
    best
}

/// Split before the first line of each outermost block, e.g. paragraph or list,
/// and around the fences of Pandoc's divs and its tables without `|`.
/// Also tell how to format each piece.
fn split_blocks(input: &str, is_pandoc: bool) -> Vec<(&str, Handling)> {
    let line_start = |index| {
        input[..index]
            .rfind('\n')
            .map_or(0, |newline: usize| newline + 1)
    };
    // How to format the piece from each index on.
    let mut starts = BTreeMap::from([(0, Handling::Format)]);
    let mut verbatim = Vec::new();
    let mut was_paragraph = false;
    let mut may_have_children = false;
    let mut paragraph_start = 0;
    let mut depth = 0;
    for (event, range) in Parser::new_ext(input, all_extensions()).into_offset_iter() {
        if depth == 0 && !matches!(event, Event::End(_)) {
            // The formatter must see the text above a possible sign.
            let is_sign = (is_pandoc || input[range.start..].starts_with(['+', '*']))
                && matches!(event, Event::Start(Tag::List(_)))
                && was_paragraph
                && !input[..line_start(range.start)].ends_with("\n\n");
            let source = &input[range.clone()];
            let is_child =
                may_have_children && input[line_start(range.start)..].starts_with([' ', '\t']);
            if !is_child {
                may_have_children = is_pandoc
                    && matches!(event, Event::Start(Tag::Paragraph))
                    && foreign::may_have_children(source);
            }
            // Pandoc takes a list right below text for text, but not its later paragraphs.
            if is_sign && is_pandoc && source.contains("\n\n") {
                starts.insert(paragraph_start, Handling::Keep);
            }
            paragraph_start = line_start(range.start);
            let is_fixed = is_child
                || is_pandoc
                    && match event {
                        // Pandoc takes a quote right below text for text.
                        Event::Start(Tag::BlockQuote(_)) => {
                            let above = &input[..line_start(range.start)];
                            (!above.is_empty() && !above.ends_with("\n\n"))
                                || foreign::has_nested_items(source)
                        }
                        Event::Start(Tag::Paragraph) => foreign::has_nested_items(source),
                        _ => false,
                    };
            if !is_sign {
                let handling = match is_fixed {
                    true => Handling::Keep,
                    false => Handling::Format,
                };
                starts.insert(line_start(range.start), handling);
            }
            was_paragraph = matches!(event, Event::Start(Tag::Paragraph));
        }
        match event {
            Event::Start(tag) => {
                depth += 1;
                if let Tag::CodeBlock(_) | Tag::HtmlBlock | Tag::MetadataBlock(_) = tag {
                    verbatim.push(range);
                }
            }
            Event::End(_) => depth -= 1,
            _ => {}
        }
    }
    let mut verbatim = verbatim.into_iter().peekable();
    let mut is_verbatim = move |start| {
        while verbatim.next_if(|range| range.end <= start).is_some() {}
        verbatim.peek().is_some_and(|range| range.start < start)
    };
    let blocks = foreign::blocks_of_pandoc(input, is_verbatim.clone());
    let mut start = 0;
    for line in input.split_inclusive('\n') {
        let end = start + line.len();
        if foreign::is_fence(line) && !is_verbatim(start) {
            starts.insert(start, Handling::Keep);
            starts.entry(end).or_default();
        }
        start = end;
    }
    if let Some(end) = foreign::title_block_end(input) {
        starts.retain(|index, _| *index >= end);
        starts.insert(0, Handling::Keep);
        starts.entry(end).or_default();
    }
    for block in blocks {
        let outer = starts.range(..=block.start).next_back();
        let outer_start = outer.map_or(0, |(start, _)| *start);
        // A block in a list stays with its list.
        let is_nested = !input[block.clone()].starts_with(['<', '`', '\\', '|', '-', '+'])
            && input[outer_start..block.start]
                .trim_start()
                .starts_with(|char: char| "-+*".contains(char) || char.is_ascii_digit());
        let (start, handling) = match is_nested {
            true => (outer_start, Handling::ItemByItem),
            false => (block.start, Handling::Keep),
        };
        starts.retain(|index, _| *index <= start || *index >= block.end);
        starts.insert(start, handling);
        if !is_nested {
            starts.entry(block.end).or_default();
        }
    }
    let ends = starts.keys().copied().skip(1).chain([input.len()]);
    starts
        .iter()
        .zip(ends)
        .map(|((start, handling), end)| (&input[*start..end], *handling))
        .filter(|(source, _)| !source.is_empty())
        .collect()
}
