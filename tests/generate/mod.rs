//! Random Markdown documents, the same for the same seed.

/// Xorshift random numbers.
pub struct Random(u64);

const WORDS: [&str; 64] = [
    "a",
    "the",
    "word",
    "sentence,",
    "ends.",
    "Dr.",
    "and",
    "of",
    "(which",
    "holds)",
    "-",
    "+",
    "*",
    "1.",
    "2)",
    "2026.",
    "#",
    "##",
    ">",
    "=",
    "===",
    "---",
    "--",
    "|",
    "a|b",
    ":",
    "::",
    "中文，标点。",
    "é😀",
    "\\",
    "\\*",
    "\\-",
    "`code`",
    "`a  b`",
    "``x ` y``",
    "`- a b c d`",
    "*em*",
    "**strong text**",
    "_a b_",
    "__c__",
    "***d e***",
    "~~gone~~",
    "[link](/u)",
    "[l m](</a b> \"t  u\")",
    "[ref][r]",
    "[r]",
    "[unknown]",
    "![pic](p.png 'q')",
    "<b>",
    "</b>",
    "<!-- c -->",
    "<https://x.y>",
    "&amp;",
    "$x + y$",
    "$5",
    "$$",
    "[^1]",
    "[ ]",
    "[x]",
    "https://e.org/a_b_c",
    "snake_case_*",
    "</div>",
    "~~~",
    "a\u{a0}b",
];

const BLOCKS: [&str; 45] = [
    "# Title #\n",
    "Set\next\n===\n",
    "Title\n---\n",
    "## A {#id .cls}\n",
    "###\n",
    "---\n",
    "***\n",
    "```rust\nfn  main() {\n\n    x\n}\n```\n",
    "~~~\n```\n~~~\n",
    "```\n   \n\ta\n```\n",
    "    indented  code\n\n    more\n",
    "<div>\n  <p>hi</p>\n</div>\n",
    "<pre>\n  a\n     b\n</pre>\n",
    "<!-- a\n   b -->\n",
    "| a | b |\n|:--|--:|\n| 1 | `x\\|y` |\n",
    "a | b\n--|--\n1 | 2 | 3\n4\n",
    "[r]: /url \"title\"\n",
    "[r]: <other>\n[R]: third\n",
    "[é  é]: /u\n",
    "[//]: # (note)\n",
    "[^1]: A note\n    with more\n\n    and more\n",
    "$$\n  x = 1\n    y\n$$\n",
    "$$a$$\n",
    "> [!NOTE]\n> take care\n",
    ">\n",
    "> > deep\n> lazy\nlazy\n",
    "-\n",
    "1.\n2. b\n",
    "- [ ] task\n- [X] done\n",
    "* * *\n",
    "- a\n* b\n+ c\n",
    "0. zero\n1. one\n",
    "7) seven\n8) eight\n",
    "+++\nt = 1\n+++\n",
    "::: {.note}\n",
    ":::\n",
    "Term\n:   Meaning\n: Other\n",
    "{{#include  a.md}}\n{{< include b.qmd >}}\n",
    " ----  ---\n a     b\n ----  ---\n",
    "+---+\n| a |\n+===+\n",
    "(@) one\n(@) two\n",
    "------- ---\n a      b\n c      d\n\n e      f\n------- ---\n",
    "a. one\n    i. two\n",
    "```{r}\nx\n```\n",
    "![i](u){.c alt=\"a  b\"}\n",
];

const MARKERS: [&str; 9] = [
    "- ", "* ", "+ ", "1. ", "2. ", "3) ", "10. ", "-   ", "- [ ] ",
];

impl Random {
    pub fn new(seed: u64) -> Self {
        Self((seed + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    pub fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % limit
    }

    fn pick<'a>(&mut self, choices: &[&'a str]) -> &'a str {
        choices[self.below(choices.len())]
    }

    pub fn document(&mut self) -> String {
        let n_blocks = 1 + self.below(5);
        let mut doc = self.blocks(n_blocks, 0);
        if self.below(8) == 0 {
            doc.insert_str(0, "---\ntitle:  x\n---\n");
        }
        if self.below(4) == 0 {
            doc.truncate(doc.trim_end().len());
        }
        doc
    }

    fn blocks(&mut self, n_blocks: usize, depth: usize) -> String {
        let mut result = String::new();
        for _ in 0..n_blocks {
            let block = match self.below(10) {
                0..=3 => self.paragraph(),
                4..=6 if depth < 3 => self.list(depth),
                7 if depth < 3 => self.quote(depth),
                _ => self.pick(&BLOCKS).into(),
            };
            result.push_str(&block);
            result.push_str(self.pick(&["\n", "\n", "\n", "\n\n\n", ""]));
        }
        result
    }

    fn paragraph(&mut self) -> String {
        let mut result = String::new();
        for _ in 0..1 + self.below(30) {
            let word = match self.below(3) {
                0 => self.pick(&WORDS),
                _ => self.pick(&WORDS[..10]),
            };
            result.push_str(word);
            let space = [
                " ", " ", " ", " ", " ", " ", "  ", "\n", "\n", "  \n", "\\\n", "\n   ", "\t",
            ];
            result.push_str(self.pick(&space));
        }
        result.push('\n');
        result
    }

    fn list(&mut self, depth: usize) -> String {
        let marker = self.pick(&MARKERS);
        let indent = " ".repeat(marker.trim_end_matches("[ ] ").len());
        let mut result = String::new();
        for _ in 0..1 + self.below(4) {
            let n_blocks = 1 + self.below(3);
            let content = self.blocks(n_blocks, depth + 1);
            result.push_str(marker);
            result.push_str(&prefixed(&content, &indent)[indent.len()..]);
            result.push_str(self.pick(&["", "", "\n"]));
        }
        result
    }

    fn quote(&mut self, depth: usize) -> String {
        let n_blocks = 1 + self.below(3);
        let content = self.blocks(n_blocks, depth + 1);
        let prefix = self.pick(&["> ", ">"]);
        prefixed(&content, prefix)
    }
}

/// `text` with `prefix` before its lines, also before the first if it is empty.
fn prefixed(text: &str, prefix: &str) -> String {
    let mut result = String::new();
    for (index, line) in text.lines().enumerate() {
        if index == 0 || !line.is_empty() || prefix.starts_with('>') {
            result.push_str(prefix);
        }
        result.push_str(line);
        result.push('\n');
    }
    result
}
