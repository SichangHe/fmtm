//! Look for faults of the formatter in many documents; see `HELP`.

use std::{
    collections::BTreeMap,
    env, fs,
    panic::{catch_unwind, set_hook, AssertUnwindSafe},
    path::{Path, PathBuf},
    process::exit,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    },
    thread,
};

use fmtm::{
    config::FmtmConfig,
    format_unchecked, format_with_config,
    meaning::{difference, explain, github_html, Difference},
};

#[path = "../../tests/generate/mod.rs"]
mod generate;

const HELP: &str = "\
Look for faults of the formatter. Writes nothing but its report.

audit files WIDTH PATH...      the Markdown files in these folders
audit generated WIDTH FROM TO  random documents with these seeds
audit show WIDTH FILE|SEED     input, outputs and the first difference

Each fault has a name:
  raw-*   without the check of the result, so a piece will be left unformatted
  safe-*  in what `fmtm` returns, so its guarantee is broken
    panic, unstable (a second run differs), characters, rendering
    github: only GitHub's rules, by comrak, see a difference
    slow: over 1 s
  as-it-was: `fmtm` returns the input";

const N_THREADS: usize = 8;

type Fault = &'static str;

fn main() {
    set_hook(Box::new(|_| {}));
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let docs = match args[..] {
        ["files", _, ref dirs @ ..] if !dirs.is_empty() => {
            let mut paths = Vec::new();
            for dir in dirs {
                collect_markdown(Path::new(dir), &mut paths);
            }
            Docs::Files(paths)
        }
        ["generated", _, from, to] => Docs::Generated(number(from), number(to)),
        ["show", width, doc] => return show(&doc_of(doc), number(width)),
        _ => {
            eprintln!("{HELP}");
            exit(2);
        }
    };
    audit(&docs, number(args[1]));
}

enum Docs {
    Files(Vec<PathBuf>),
    Generated(usize, usize),
}

impl Docs {
    fn get(&self, index: usize) -> Option<(String, String)> {
        match self {
            Self::Files(paths) => {
                let path = paths.get(index)?;
                let doc = fs::read_to_string(path).unwrap_or_default();
                Some((path.display().to_string(), doc))
            }
            Self::Generated(from, to) => {
                let seed = from + index;
                (seed < *to).then(|| (seed.to_string(), generated(seed)))
            }
        }
    }
}

/// Print one line for each document with faults, then how often each occurred.
fn audit(docs: &Docs, line_width: usize) {
    let next = AtomicUsize::new(0);
    let counts = Mutex::new(BTreeMap::<Fault, usize>::new());
    thread::scope(|scope| {
        for _ in 0..N_THREADS {
            scope.spawn(|| {
                while let Some((name, doc)) = docs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let faults = faults(&doc, line_width);
                    if !faults.is_empty() {
                        println!("{}\t{name}", faults.join(","));
                    }
                    let mut counts = counts.lock().expect("no thread panics");
                    for fault in faults {
                        *counts.entry(fault).or_default() += 1;
                    }
                }
            });
        }
    });
    for (fault, count) in counts.into_inner().expect("no thread panics") {
        eprintln!("{count:6} {fault}");
    }
}

fn faults(doc: &str, line_width: usize) -> Vec<Fault> {
    let mut faults = Vec::new();
    let raw = Names {
        panic: "raw-panic",
        unstable: "raw-unstable",
        characters: "raw-characters",
        rendering: "raw-rendering",
        github: "raw-github",
    };
    compare(doc, |doc| format_raw(doc, line_width), raw, &mut faults);
    let safe = Names {
        panic: "safe-panic",
        unstable: "safe-unstable",
        characters: "safe-characters",
        rendering: "safe-rendering",
        github: "safe-github",
    };
    let start = std::time::Instant::now();
    let formatted = format_safe(doc, line_width);
    if start.elapsed().as_secs() >= 1 {
        faults.push("safe-slow");
    }
    if formatted.as_deref() == Some(doc) {
        faults.push("as-it-was");
    }
    compare(doc, |doc| format_safe(doc, line_width), safe, &mut faults);
    faults
}

struct Names {
    panic: Fault,
    unstable: Fault,
    characters: Fault,
    rendering: Fault,
    github: Fault,
}

fn compare(
    doc: &str,
    format: impl Fn(&str) -> Option<String>,
    names: Names,
    faults: &mut Vec<Fault>,
) {
    let Some(formatted) = format(doc) else {
        faults.push(names.panic);
        return;
    };
    match difference(doc, &formatted) {
        Some(Difference::Characters) => faults.push(names.characters),
        Some(Difference::Rendering) => faults.push(names.rendering),
        Some(Difference::GitHubRendering) => faults.push(names.github),
        None => {}
    }
    if format(&formatted).as_ref() != Some(&formatted) {
        faults.push(names.unstable);
    }
}

fn show(doc: &str, line_width: usize) {
    println!("=== input\n{doc}");
    let raw = format_raw(doc, line_width).unwrap_or_else(|| "(panic)".into());
    println!(
        "=== raw\n{raw}\n=== first difference\n{}",
        explain(doc, &raw)
    );
    if github_html(doc) != github_html(&raw) {
        println!(
            "=== HTML\n{}\n=== HTML of raw\n{}",
            github_html(doc),
            github_html(&raw)
        );
    }
    let safe = format_safe(doc, line_width).unwrap_or_else(|| "(panic)".into());
    println!("=== safe\n{safe}");
}

fn doc_of(name: &str) -> String {
    match name.parse() {
        Ok(seed) => generated(seed),
        Err(_) => fs::read_to_string(name).expect("a readable file or a seed"),
    }
}

fn generated(seed: usize) -> String {
    generate::Random::new(seed as u64).document()
}

fn format_raw(doc: &str, line_width: usize) -> Option<String> {
    catch_unwind(|| format_unchecked(doc, config(line_width)))
        .ok()?
        .ok()
}

fn format_safe(doc: &str, line_width: usize) -> Option<String> {
    catch_unwind(AssertUnwindSafe(|| {
        format_with_config(doc, config(line_width))
    }))
    .ok()?
    .ok()
}

fn config(line_width: usize) -> fmtm::Config {
    let settings = FmtmConfig {
        line_width: Some(line_width),
        ..Default::default()
    };
    settings.format_config(&Default::default())
}

fn collect_markdown(path: &Path, paths: &mut Vec<PathBuf>) {
    if path.is_file() {
        paths.push(path.into());
        return;
    }
    let Ok(entries) = fs::read_dir(path) else {
        eprintln!("Cannot read {path:?}");
        return;
    };
    let mut entries: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
    entries.sort();
    for entry in entries {
        if entry.is_dir() || fmtm::project::is_markdown(&entry) {
            collect_markdown(&entry, paths);
        }
    }
}

fn number(text: &str) -> usize {
    text.parse().unwrap_or_else(|_| {
        eprintln!("not a number: {text}\n\n{HELP}");
        exit(2)
    })
}
