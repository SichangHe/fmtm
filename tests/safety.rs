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

fn assert_kept(doc: &str) {
    for line_width in [80, 20, 1] {
        assert_eq!(formatted(doc, line_width, "    "), doc);
    }
}

#[test]
fn syntax_of_pandoc_quarto_and_mdbook_keeps_its_lines() {
    for doc in [
        "::: {.note}\nText.\n:::\n",
        "::: {.callout-tip}\n## Tip\n- one\n- two\n:::\nText.\n",
        ":::: {.columns}\n::: {.column width=\"50%\"}\nleft\n:::\n::::\n",
        "::: {.column}\n| a   |\n| --- |\n| 1   |\n:::\n\n::::\n",
        "- a\n\n  ::: {.note}\n  b\n  :::\n",
        "- a\n\n  +-----+\n  | ``` |\n  | b   |\n  | ``` |\n  +-----+\n",
        "Term 1\n:   Meaning one\n\nTerm 2\n: Meaning A\n: Meaning B\n\nTerm\n~ Meaning\n",
        "+-----+-----+\n| a   | b   |\n+=====+=====+\n| c   | d   |\n+-----+-----+\n",
        "| Line block\n|   indented line\n| another\n",
        "  -------     ------\n  Simple      Table\n  -------     ------\n   12         34\n",
        "  Simple      Table\n  -------     ------\n   12         34\n",
        "(@) One\n(@good) Two\n\ni) one\nii) two\n\na. one\nb. two\n\n#. one\n#. two\n",
        "{{#include a.md}}\n{{#include b.md}}\n\n{{< include _a.qmd >}}\n{{< include _b.qmd >}}\n",
        "\\begin{center}\nHi % c\n\\end{center}\n",
    ] {
        assert_kept(doc);
        assert_safe(doc);
    }
    for sum in [
        "The offset is\n+ 5 degrees.\n",
        "The offset is\n+ 5 degrees.\n\n::: {.note}\na\n+ b\n:::\n",
        "$$\na = 1 % first\n+ b $$\n",
    ] {
        assert_eq!(formatted(sum, 80, "    "), sum);
    }
}

#[test]
fn text_in_and_around_divs_is_formatted() {
    let doc =
        "::: {.note}\nsome words\nand more\n*  a\n*  b\n:::\nlast\nwords\n\n```\n::: a\n```\n";
    let expected =
        "::: {.note}\nsome words and more\n- a\n- b\n:::\nlast words\n\n```\n::: a\n```\n";
    assert_eq!(formatted(doc, 80, "    "), expected);
}

#[test]
fn line_breaks_never_start_foreign_syntax() {
    let doc = "words here : more words ::: more {{< video a b c >}} words ~ more a. words +-- \
        more (@) words -- --- more | words {{ unclosed words\n";
    for line_width in 1..100 {
        let once = formatted(doc, line_width, "    ");
        assert!(once.contains("{{< video a b c >}}"), "{once}");
        for start in [":", "~", "a. ", "+--", "(@) ", "-- ---"] {
            assert!(
                !once.lines().any(|line| line.trim().starts_with(start)),
                "{once}"
            );
        }
        assert_eq!(formatted(&once, line_width, "    "), once);
    }
}
