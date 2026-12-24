//! What a document says, apart from its layout; see `docs/safety.md`.

use std::{collections::BTreeMap, ops::Range};

use pulldown_cmark::{BrokenLink, CowStr, Event, Options, Parser, Tag, TagEnd};

/// HTML elements in which spaces at line starts count.
const PREFORMATTED: [&str; 4] = ["<pre", "<script", "<style", "<textarea"];

/// ASCII punctuation and control characters which formatting never adds or removes.
const LITERAL_PUNCTUATION: &str = "\u{b}\u{c}!\"$%&'(,/;?@[]^{}";

/// Why two documents do not mean the same.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Difference {
    /// They would render differently.
    Rendering,
    /// They would render differently by GitHub's rules.
    GitHubRendering,
    /// Letters, digits or non-ASCII characters were lost, added or moved.
    /// Unlike the parser, this sees text which does not render,
    /// e.g. a second definition of a link label or surplus table cells.
    Characters,
}

/// Compare two documents, ignoring where lines break, the width of spaces in
/// ordinary text, and the numbers of list items after the first.
pub fn difference(old: &str, new: &str) -> Option<Difference> {
    if old == new {
        return None;
    }
    // `comrak` gives code its line ends, which browsers do not show.
    let (old, new) = (&old.replace("\r\n", "\n"), &new.replace("\r\n", "\n"));
    if !characters(old).eq(characters(new)) {
        return Some(Difference::Characters);
    }
    // Renderers disagree on extensions, so compare with all of them and with few.
    let options = [all_extensions(), github_extensions()];
    if options
        .into_iter()
        .any(|options| Rendering::of(old, options) != Rendering::of(new, options))
    {
        return Some(Difference::Rendering);
    }
    (github_html(old) != github_html(new)).then_some(Difference::GitHubRendering)
}

/// What `comrak`, a port of GitHub's parser, renders,
/// with every run of whitespace outside `<pre>` as one space.
#[doc(hidden)]
pub fn github_html(doc: &str) -> String {
    let mut options = comrak::Options::default();
    let extension = &mut options.extension;
    extension.table = true;
    extension.strikethrough = true;
    extension.tasklist = true;
    extension.footnotes = true;
    extension.autolink = true;
    extension.alerts = true;
    extension.math_dollars = true;
    extension.front_matter_delimiter = Some("---".into());
    options.render.r#unsafe = true;
    let html = comrak::markdown_to_html(doc, &options);
    let mut result = String::with_capacity(html.len());
    let mut rest = html.as_str();
    while !rest.is_empty() {
        let starts = [rest.find("<pre>"), rest.find("<pre ")];
        let start = starts.into_iter().flatten().min().unwrap_or(rest.len());
        let words = rest[..start].split([' ', '\t', '\n']);
        for word in words.filter(|word| !word.is_empty()) {
            result.push_str(word);
            result.push(' ');
        }
        rest = &rest[start..];
        let end = rest
            .find("</pre>")
            .map_or(rest.len(), |end| end + "</pre>".len());
        result.push_str(&rest[..end]);
        rest = &rest[end..];
    }
    // Spaces around display math do not show.
    result
        .replace("\"display\"> ", "\"display\">")
        .replace(" </span>", "</span>")
}

pub(crate) fn all_extensions() -> Options {
    (Options::all() - Options::ENABLE_SMART_PUNCTUATION - Options::ENABLE_OLD_FOOTNOTES)
        | Options::ENABLE_FOOTNOTES
}

fn github_extensions() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
}

#[derive(Debug, PartialEq)]
struct Rendering<'a> {
    events: Vec<Event<'a>>,
    /// Destination and title of each link label.
    definitions: BTreeMap<String, (String, Option<String>)>,
}

impl<'a> Rendering<'a> {
    fn of(doc: &'a str, options: Options) -> Self {
        let parser = Parser::new_ext(doc, options);
        let definitions = parser
            .reference_definitions()
            .iter()
            .map(|(label, definition)| {
                let title = definition.title.as_deref().map(one_space);
                let label = one_space(label).to_lowercase();
                (label, (definition.dest.to_string(), title))
            })
            .collect();
        let mut events = Vec::new();
        let mut text = Text::default();
        let mut quote_depth = 0;
        for (event, range) in parser.into_offset_iter() {
            match event {
                Event::Text(part) => text.push(TextKind::Plain, &part),
                Event::SoftBreak => text.push(TextKind::Plain, " "),
                Event::Html(part) => text.push(TextKind::Html, &part),
                event => {
                    text.flush(&mut events);
                    match event {
                        Event::Start(Tag::BlockQuote(_)) => quote_depth += 1,
                        Event::End(TagEnd::BlockQuote) => quote_depth -= 1,
                        Event::Start(Tag::CodeBlock(_) | Tag::MetadataBlock(_)) => {
                            text.is_verbatim = true
                        }
                        Event::End(TagEnd::CodeBlock | TagEnd::MetadataBlock(_)) => {
                            text.is_verbatim = false
                        }
                        _ => {}
                    }
                    events.push(match event {
                        Event::Code(_) => {
                            Event::Code(code_without_layout(&doc[range], quote_depth).into())
                        }
                        event => without_layout(event),
                    });
                }
            }
        }
        text.flush(&mut events);
        Self {
            events,
            definitions,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum TextKind {
    #[default]
    Plain,
    Html,
}

/// Collects neighboring pieces of text, which the parser splits arbitrarily.
#[derive(Default)]
struct Text {
    kind: TextKind,
    collected: String,
    /// In a code block or front matter.
    is_verbatim: bool,
}

impl Text {
    fn push(&mut self, kind: TextKind, part: &str) {
        self.kind = kind;
        self.collected.push_str(part);
    }

    fn flush(&mut self, events: &mut Vec<Event<'_>>) {
        if self.collected.is_empty() {
            return;
        }
        let text = std::mem::take(&mut self.collected);
        events.push(match self.kind {
            TextKind::Html => Event::Html(html_without_layout(text).into()),
            TextKind::Plain if self.is_verbatim => Event::Text(text.into()),
            TextKind::Plain => Event::Text(one_space(&text).into()),
        });
    }
}

fn html_without_layout(html: String) -> String {
    let lower = html.to_ascii_lowercase();
    match PREFORMATTED.iter().any(|tag| lower.contains(tag)) {
        true => html.trim_end().into(),
        false => trimmed_lines(&html),
    }
}

/// The content of a code span with each line break and the spaces around it as
/// one space, while other spaces stay exact.
/// The parser keeps the indentation of a second line, unlike the CommonMark rules.
fn code_without_layout(source: &str, quote_depth: usize) -> String {
    let lines = source
        .trim_matches('`')
        .split('\n')
        .enumerate()
        .map(|(index, line)| {
            if index == 0 {
                return line;
            }
            let mut line = line.trim_start();
            for _ in 0..quote_depth {
                line = line.strip_prefix('>').unwrap_or(line).trim_start();
            }
            line
        });
    let mut code = String::new();
    for (index, line) in lines.enumerate() {
        if index > 0 {
            code.truncate(code.trim_end().len());
            code.push(' ');
        }
        code.push_str(line);
    }
    let padded = code
        .strip_prefix(' ')
        .and_then(|code| code.strip_suffix(' '));
    match padded {
        Some(content) if !content.trim().is_empty() => content.into(),
        _ => code,
    }
}

fn without_layout(event: Event<'_>) -> Event<'_> {
    match event {
        Event::DisplayMath(math) => Event::DisplayMath(trimmed_lines(&math).into()),
        Event::InlineMath(math) => Event::InlineMath(one_space(&math).into()),
        Event::InlineHtml(html) => Event::InlineHtml(one_space(&html).into()),
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) => Event::Start(Tag::Link {
            link_type,
            dest_url,
            title: one_space(&title).into(),
            id: one_space(&id).into(),
        }),
        Event::Start(Tag::Image {
            link_type,
            dest_url,
            title,
            id,
        }) => Event::Start(Tag::Image {
            link_type,
            dest_url,
            title: one_space(&title).into(),
            id: one_space(&id).into(),
        }),
        event => event,
    }
}

/// `text` with every run of spaces and line breaks as one space.
fn one_space(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for char in text.chars() {
        match matches!(char, ' ' | '\t' | '\n') {
            true if result.ends_with(' ') => {}
            true => result.push(' '),
            false => result.push(char),
        }
    }
    result
}

fn trimmed_lines(text: &str) -> String {
    let lines: Vec<_> = text.trim().lines().map(str::trim).collect();
    lines.join("\n")
}

/// The characters of `doc` which formatting keeps, in order,
/// without the numbers of list items and the `x` of tasks,
/// which [`Rendering`] compares.
fn characters(doc: &str) -> impl Iterator<Item = char> + '_ {
    let mut markers = markers(doc).into_iter().peekable();
    doc.char_indices().filter_map(move |(index, char)| {
        while markers.next_if(|marker| marker.end <= index).is_some() {}
        let is_marker = markers.peek().is_some_and(|marker| marker.start <= index);
        let is_counted = match char.is_ascii() {
            true => char.is_ascii_alphanumeric() || LITERAL_PUNCTUATION.contains(char),
            false => !char.is_whitespace(),
        };
        (is_counted && !is_marker).then_some(char)
    })
}

/// Where the numbers of list items and the task markers are, in order.
fn markers(doc: &str) -> Vec<Range<usize>> {
    let mut broken = |_: BrokenLink<'_>| Some((CowStr::from(""), CowStr::from("")));
    let parser = Parser::new_with_broken_link_callback(doc, github_extensions(), Some(&mut broken));
    parser
        .into_offset_iter()
        .filter_map(|(event, range)| match event {
            Event::Start(Tag::Item) => {
                let item = &doc[range.clone()];
                let start = range.end - item.trim_start().len();
                let digits = doc[start..range.end]
                    .bytes()
                    .take_while(u8::is_ascii_digit)
                    .count();
                Some(start..start + digits)
            }
            Event::TaskListMarker(_) => Some(range),
            _ => None,
        })
        .collect()
}

/// The first difference, for finding faults of the formatter.
#[doc(hidden)]
pub fn explain(old: &str, new: &str) -> String {
    let old_characters: Vec<_> = characters(old).map(String::from).collect();
    let new_characters: Vec<_> = characters(new).map(String::from).collect();
    if old_characters != new_characters {
        return first_difference(&old_characters, &new_characters);
    }
    for options in [all_extensions(), github_extensions()] {
        let (old, new) = (Rendering::of(old, options), Rendering::of(new, options));
        if old.definitions != new.definitions {
            return format!("{:?}\n{:?}", old.definitions, new.definitions);
        }
        let texts = |events: &[Event<'_>]| -> Vec<_> {
            events.iter().map(|event| format!("{event:?} ")).collect()
        };
        if old.events != new.events {
            return first_difference(&texts(&old.events), &texts(&new.events));
        }
    }
    let words = |doc| -> Vec<_> {
        let html = github_html(doc);
        html.split_inclusive(' ').map(String::from).collect()
    };
    first_difference(&words(old), &words(new))
}

/// Empty if there is none, else up to 20 parts before and after the first difference.
fn first_difference(old: &[String], new: &[String]) -> String {
    if old == new {
        return String::new();
    }
    let n_same = old
        .iter()
        .zip(new)
        .take_while(|(old, new)| old == new)
        .count();
    let show = |parts: &[String]| {
        let end = parts.len().min(n_same + 20);
        parts[n_same.saturating_sub(20).min(end)..end].concat()
    };
    format!("{}\n{}", show(old), show(new))
}
