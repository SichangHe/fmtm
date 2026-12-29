//! Formatting keeps the meaning, settles and never fails; see `docs/safety.md`.

use fmtm::{config::FmtmConfig, format_unchecked, format_with_config, meaning::difference};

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
        "\u{feff}\n\n*  a\n===\n",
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

/// Without this, a test of what is left alone tests nothing once
/// a newer formatter gets its example right.
fn assert_damaged_without_the_guard(doc: &str) {
    let damaged = format_unchecked(doc, Default::default()).expect("Formatted.");
    assert!(
        difference(doc, &damaged).is_some(),
        "Take another example: {doc:?} is formatted well"
    );
}

/// One piece which cannot be formatted does not keep the others from it.
#[test]
fn only_the_unsafe_piece_is_left_as_it_is() {
    let bad = "- a\n  - b\n <b> \n\n  c\n";
    assert_damaged_without_the_guard(bad);
    let doc = format!("*  one\n\ntwo\n\n{bad}\nthree\n\n*  four\n");
    let expected = format!("- one\n\ntwo\n\n{bad}\nthree\n\n- four\n");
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
        "::: {.note}\nsome words and more\n* a\n* b\n:::\nlast words\n\n```\n::: a\n```\n";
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

#[test]
fn tables_of_pandoc_with_rows_of_several_lines_stay() {
    for doc in [
        "-------------\n A      B\n------ ------\n one    two\n three  four\n\n\
         five   six\n-------------\n",
        "------ ------\n one    two\n three  four\n\n five   six\n------ ------\n",
        "- a\n\n  ------ ------\n   one    two\n   three  four\n\n   five   six\n  \
         ------ ------\n- b\n",
    ] {
        assert_kept(doc);
        assert_safe(doc);
    }
    let after = format!("{}\n\nsome\nwords\n", "a b\n--- ---\n1 2");
    let expected = "a b\n--- ---\n1 2\n\nsome words\n";
    assert_eq!(formatted(&after, 80, "    "), expected);
}

#[test]
fn syntax_which_only_pandoc_knows_stays_there() {
    for doc in [
        "% Title\n% Author\n\ntext\n",
        "---\ntitle:  a\nb:\n- c\n...\n\ntext\n",
        "::: x\n:::\n\n- a\n  ```\n  b\n  ```\n",
        "::: x\n:::\n\n- how to:\n    a. b\n    B) c\n    (1) d\n",
        "::: x\n:::\n\n# C# #\n",
        "::: x\n:::\n\na. b\n\n    1. c\n\n    2. d\n\nb. e\n",
        "::: x\n:::\n\n> | a\n> | b\n>   c\n",
        "::: x\n:::\n\n> --- [a](b)\n",
        "::: x\n:::\n\n| a |\n| - |\n| 1 |\n: Caption\n",
        "::: x\n:::\n\n\\index{a}\n\\index{b}\n",
        "::: x\n:::\n\n_a *b* c_\n",
        "::: x\n:::\n\n`f`:\n1. a\n2. b\n",
        "::: x\n:::\n\nf:\n1. a\n\n   b\n2. c\n",
        "::: x\n:::\n\n*a _b_ c*\n",
        "::: x\n:::\n\na. b\n\n   1. c\n\n        A. d\n\n   2. e\n",
        "```{r, alt=\"`a`\"}\nb\nc +\n  d\n```\n",
        "- a\n\n  ```{r}\nb\nc\n  ```\n",
        "````\n```{r, alt=\"`a`\"}\nb\n```\n````\n",
        "::: x\n:::\n\n\\index{a}\ntext\n",
        "\\begin{align}\n  \\phi _{X} & = \\int _{0}\n  + 1 \\\\\n\\end{align}\n",
        "::: x\n:::\n\nA.  b\n    i.  c\n        #. d\n",
        "::: x\n:::\n\nsaid:\n> a\n> b\n",
        "<center>\n```{r}\nb\nc\n\nd\n```\n</center>\n",
        "::: x\n:::\n\n1. a\n(d) b\n",
        "::: x\n:::\n\n<b>\n````r\na\n\nb +\n  c\n````\n</b>\n\nd\n",
        "```{r}\na\n```\n<p>\nb\n</p>\n```{r}\nc +\n  d\n```\n",
        "::: x\n:::\n\n1.  a\n\n    ::: {.b}\n    -   c\n    :::\n    ::: {.d}\n    -   e\n    :::\n",
        "::: x\n:::\n\n\\vfill\n\\clearpage\n",
        "[\\hat{b}_1 = \\sum_{i=1}^n a}_i\n",
        "_a [b](c){target=\"_blank\"}._\n",
    ] {
        assert_eq!(formatted(doc, 80, "    "), doc);
        assert_safe(doc);
    }
    let doc = "::: x\n:::\n\n- as shown in @fig-a. More (1) words (ii) and @b.\n";
    for line_width in 1..40 {
        let once = formatted(doc, line_width, "    ");
        for start in ["@fig", "(1)", "(ii)", "@b"] {
            assert!(
                !once.lines().any(|line| line.trim().starts_with(start)),
                "{once}"
            );
        }
    }
}

/// Pandoc takes a list right below text for text.
#[test]
fn numbers_below_text_stay_for_pandoc_only() {
    let list = "Do\n1. a\n2. b\n\nor\n- c\n* d\n";
    assert_eq!(
        formatted(&format!("{list}\n::: x\n:::\n"), 80, "    "),
        format!("{list}\n::: x\n:::\n")
    );
    assert_eq!(
        formatted(list, 80, "    "),
        "Do\n1. a\n1. b\n\nor\n- c\n+ d\n"
    );
    assert_eq!(formatted("1) a\n2) b\n", 80, "    "), "1. a\n1. b\n");
    let doc = "::: x\n:::\n\n1) a\n2) b\n";
    assert_eq!(formatted(doc, 80, "    "), "::: x\n:::\n\n1) a\n1) b\n");
}

#[test]
fn code_and_quoted_attributes_are_not_broken_for_pandoc() {
    let doc = "::: x\n:::\n\n- some `code of words`{.r} ![i](u){fig-alt=\"a \\\" b c\" .d}\n";
    let once = formatted(doc, 1, "    ");
    assert!(once.contains("`code of words`"), "{once}");
    assert!(once.contains("\"a \\\" b c\""), "{once}");
    let doc = "::: x\n:::\n\n[a](/u \"b\")\n";
    assert_eq!(formatted(doc, 1, "    "), doc);
}

/// One item which cannot be formatted does not keep the others from it.
#[test]
fn only_the_unsafe_item_is_left_as_it_is() {
    let table = "\n  --- ---\n  1   2\n\n  3   4\n  --- ---\n";
    let doc = format!("*  one\n* two\n{table}*  three\n   words\n");
    let expected = format!("- one\n- two\n{table}- three words\n");
    assert_eq!(formatted(&doc, 80, "    "), expected);
}
