use std::fmt::Write;

use markdown_fmt::*;
use tracing::*;

pub mod config;
mod foreign;
pub mod meaning;
pub mod paragraph_formatter;
pub mod project;
mod safe;

pub use crate::{paragraph_formatter::FmttParagraph, safe::silence_caught_panics};
pub use markdown_fmt::Config;

pub type FmttExternalFormatter =
    FormatterCombination<PreservingBuffer, TrimTo4Indent, TrimTo4Indent, FmttParagraph>;

type PandocExternalFormatter =
    FormatterCombination<PreservingBuffer, TrimTo4Indent, TrimTo4Indent, FmttParagraph<true>>;

/// Format a markdown string with the given line width and
/// default configuration.
pub fn format(input: &str, line_width: Option<usize>) -> Result<String, std::fmt::Error> {
    let config = Config {
        max_width: line_width,
        ..Config::sichanghe_opinion()
    };
    format_with_config(input, config)
}

/// Format a markdown string with the given configuration.
///
/// The result means the same as `input`, see [`meaning::difference`], and
/// formatting it again returns it unchanged.
pub fn format_with_config(input: &str, config: Config) -> Result<String, std::fmt::Error> {
    debug!(?config);
    Ok(safe::format_safely(input, &config))
}

/// Format without checking the result. For finding faults of the formatter.
#[doc(hidden)]
pub fn format_unchecked(input: &str, config: Config) -> Result<String, std::fmt::Error> {
    match config.is_pandoc {
        true => {
            <MarkdownFormatter<PandocExternalFormatter>>::with_config_and_external_formatter(config)
                .format(input)
        }
        false => {
            <MarkdownFormatter<FmttExternalFormatter>>::with_config_and_external_formatter(config)
                .format(input)
        }
    }
}

#[cfg(test)]
mod tests;
