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
    if text.contains(PLACEHOLDERS) {
        return input.into();
    }
    let has_crlf = text.contains("\r\n");
    let unix = text.replace("\r\n", "\n");
    if unix.contains('\r') {
        return input.into();
    }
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
    format!("{bom}{formatted}")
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
    let sources = split_blocks(input);
    if !sources.iter().any(|(_, is_fixed)| *is_fixed) {
        if let Some(formatted) = format_settled(input, config) {
            return formatted;
        }
    }
    let pieces: Vec<_> = sources
        .into_iter()
        .map(|(source, is_fixed)| {
            let body = source.trim_end();
            let formatted = match is_fixed || body.is_empty() {
                true => None,
                false => format_settled(body, config),
            };
            if formatted.is_none() && !is_fixed && !body.is_empty() {
                info!(body, "left as it is");
            }
            let gap = source[body.len()..].matches('\n');
            Piece {
                source,
                formatted: formatted.map(|text| text + &gap.collect::<String>()),
            }
        })
        .collect();
    combine(input, &pieces)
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

struct Piece<'a> {
    source: &'a str,
    formatted: Option<String>,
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
/// Also tell for each piece whether it must stay as it is.
fn split_blocks(input: &str) -> Vec<(&str, bool)> {
    let line_start = |index| {
        input[..index]
            .rfind('\n')
            .map_or(0, |newline: usize| newline + 1)
    };
    // Whether the piece from each index on must stay as it is.
    let mut starts = BTreeMap::from([(0, false)]);
    let mut verbatim = Vec::new();
    let mut was_paragraph = false;
    let mut depth = 0;
    for (event, range) in Parser::new_ext(input, all_extensions()).into_offset_iter() {
        if depth == 0 && !matches!(event, Event::End(_)) {
            // The formatter must see the text above a possible sign.
            let is_sign = input[range.start..].starts_with(['+', '*'])
                && matches!(event, Event::Start(Tag::List(None)))
                && was_paragraph
                && !input[..line_start(range.start)].ends_with("\n\n");
            if !is_sign {
                starts.insert(line_start(range.start), false);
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
    let mut start = 0;
    let mut table_start = 0;
    let mut has_columns = false;
    let mut verbatim = verbatim.into_iter().peekable();
    for line in input.split_inclusive('\n') {
        let end = start + line.len();
        while verbatim.next_if(|range| range.end <= start).is_some() {}
        let is_verbatim = verbatim.peek().is_some_and(|range| range.start <= start);
        if foreign::is_fence(line) && !is_verbatim {
            starts.insert(start, true);
            starts.entry(end).or_default();
        }
        has_columns |= foreign::is_dashes_in_columns(line) && !is_verbatim;
        let is_blank = line.trim().is_empty();
        if has_columns && (is_blank || end == input.len()) {
            starts.retain(|index, _| *index <= table_start || *index >= end);
            starts.insert(table_start, true);
            starts.entry(end).or_default();
        }
        if is_blank {
            table_start = end;
            has_columns = false;
        }
        start = end;
    }
    let ends = starts.keys().copied().skip(1).chain([input.len()]);
    starts
        .iter()
        .zip(ends)
        .map(|((start, is_fixed), end)| (&input[*start..end], *is_fixed))
        .filter(|(source, _)| !source.is_empty())
        .collect()
}
