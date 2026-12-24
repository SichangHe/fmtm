//! Formatting keeps the meaning, settles and never fails; see `docs/safety.md`.

use fmtm::{config::FmtmConfig, format_with_config, meaning::difference};

mod generate;

fn formatted(doc: &str, line_width: usize, indentation: &str) -> String {
    let settings = FmtmConfig {
        line_width: Some(line_width),
        indentation: Some(indentation.into()),
        ..Default::default()
    };
    format_with_config(doc, settings.format_config(&Default::default())).unwrap()
}

fn assert_safe(doc: &str) {
    for (line_width, indentation) in [(80, "    "), (20, "    "), (1, ""), (0, "    ")] {
        let once = formatted(doc, line_width, indentation);
        assert_eq!(difference(doc, &once), None, "{doc}\n=== became\n{once}");
        let twice = formatted(&once, line_width, indentation);
        assert_eq!(once, twice, "from\n{doc}");
    }
}

#[test]
fn generated_documents_keep_their_meaning() {
    for seed in 0..150 {
        assert_safe(&generate::Random::new(seed).document());
    }
}

#[test]
fn odd_documents_keep_their_meaning() {
    for doc in [
        "",
        "\n",
        "   \n\t\n",
        "a",
        "a\0b c\n",
        "a\u{1}b `c\td`  e\n",
        "- [x] done\n\n- [ ] **not** yet\n",
        "a\u{c}\n\n\u{c}\n",
        "a\rb\r",
        "a\r\n\r\n- b\r\n    c\r\n",
        "a\r\nb\nc\n",
        "\u{feff}# a\n\n*  b\n",
        "[é  é]: /u\n\n[é  é]\n",
        "a\n\n[//]: # \"TODO: ask Bob\"\n[//]: # \"keep: ids 1,2\"\n\nb\n",
        "[a]: url1\n[A]: url2\n\nsee [a].\n",
        "| a |\n|---|\n| x | ✅ |\n",
        "| a |\n|---|\n| x | ?! |\n",
        "1. A\n    - B\n\n          $$\n          x = 1\n          $$\n",
        "* a\n\n- b\n\n1. c\n\n1) d\n",
        "4. a\n5. b\n",
        "---\ntitle:   a  b\n---\n",
        "Results:\na | b\n--|--\n1 | 2\n",
        "\n---\na:  1\n---\ntext\n",
        "\n\u{feff}# a\n",
        "- a\n  - b\n <b> \n\n  c\n",
    ] {
        assert_safe(doc);
    }
    assert_safe(&"> ".repeat(2000));
    assert_safe(&format!("{} a\n", ">".repeat(20_000)));
    assert_safe(&format!("{}a\n", "- ".repeat(300)));
    assert_safe(&format!("{}\n", "*a **b ".repeat(2000)));
    assert_safe(&format!("{}\n", "[".repeat(5000)));
}

#[test]
fn line_breaks_never_start_a_block_or_change_code() {
    let doc = "some words here and - more words then + more `code  with - spaces` and 1. more \
        words and # more and > more words and === more words \\ and --- more\n";
    for line_width in 1..100 {
        let once = formatted(doc, line_width, "    ");
        assert_eq!(difference(doc, &once), None, "{once}");
        assert!(line_width > 60 || once.lines().count() > 2, "{once}");
    }
}

/// One piece which cannot be formatted does not keep the others from it.
#[test]
fn only_the_unsafe_piece_is_left_as_it_is() {
    let bad = "| a |\n|---|\n| x | lost |\n";
    let doc = format!("*  one\n*  two\n\n{bad}\n*  three\n");
    let expected = format!("- one\n- two\n\n{bad}\n- three\n");
    assert_eq!(formatted(&doc, 80, "    "), expected);
}

#[test]
fn line_ends_and_byte_order_mark_are_kept() {
    assert_eq!(formatted("*  a\r\n*  b\r\n", 80, "    "), "- a\r\n- b\r\n");
    assert_eq!(formatted("\u{feff}*  a\n", 80, "    "), "\u{feff}- a\n");
}
