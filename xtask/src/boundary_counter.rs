//! The counter of `cargo xtask boundary` (#6886): the production files of the front ends (crates/ui,
//! crates/app/src/mcp, crates/app/src/cli*.rs, crates/app/src/script/), their code without comments,
//! strings and test-only items, and the hits of the five bypass classes in that code.
//! Provenance: our own layering law (docs/process/code.md "Dependencies", "Everything Is a Command")
//! and the command audit #6875 (WP16); the lexer is `braces` (the Rust Reference's lexical structure).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use regex::Regex;

use crate::braces::{self, Lex};

/// One bypass class: its key in the baseline file and what it counts.
pub struct Class {
    pub key: &'static str,
    pub what: &'static str,
}

/// The five classes of #6886, in baseline order.
pub const CLASSES: [Class; 5] = [
    Class { key: "flecs_ecs_lines", what: "lines that name flecs_ecs" },
    Class { key: "deny_list_calls", what: "calls to a world-writing app function of DENY_LIST" },
    Class { key: "history_execute_sites", what: "history.execute( / execute_ephemeral( outside the dispatcher" },
    Class { key: "fs_writes", what: "fs::write( / File::create(" },
    Class { key: "raw_apply_invert", what: ".apply(& / .invert(& outside a commands/ directory" },
];

/// The world-writing app functions that a front end must reach through a command (#6875: the New and
/// Open flows of #6880/#6881 and the preference writes of #6893). A name that is generic alone keeps its
/// module; a definition (`fn name(`) and a method of the caller's own type (`.name(`) are not calls.
pub const DENY_LIST: &[&str] = &[
    r"model\s*::\s*clear_named",
    r"units\s*::\s*set",
    r"machine\s*::\s*set",
    r"post_source\s*::\s*reset",
    r"table_set",
    r"set_document_work_offset",
    r"theme_set",
    r"color_vision_set",
];

/// The one file that may call the history's `execute` (it is the dispatcher of #6875).
pub const DISPATCHER: &str = "crates/app/src/commands/mod.rs";

/// The scanned trees (a directory ends with `/`) and the top-level `cli*.rs` files of crates/app/src.
pub const TREES: &[&str] = &["crates/ui/src/", "crates/app/src/mcp/", "crates/app/src/script/"];
pub const CLI_DIR: &str = "crates/app/src/";

/// The hits of one file: for each class, the 1-based line of each hit (a line can repeat).
pub type Hits = [Vec<usize>; 5];

/// Compiled patterns of the five classes.
pub struct Patterns {
    test_attr: Regex,
    path_attr: Regex,
    mod_decl: Regex,
    flecs: Regex,
    deny: Regex,
    execute: Regex,
    fs_write: Regex,
    apply: Regex,
}

impl Patterns {
    pub fn new() -> Result<Patterns, String> {
        let re = crate::scan::re;
        let deny = re(&format!(r"(\bfn\s+|\.\s*)?\b(?:{})\s*\(", DENY_LIST.join("|")))?;
        Ok(Patterns {
            test_attr: re(r"#\[\s*(?:test\s*\]|cfg\s*\(\s*test\s*\)|cfg\s*\(\s*all\s*\([^\]]*\btest\b)")?,
            path_attr: re(r#"#\[\s*path\s*=\s*"([^"]+)"\s*\]"#)?,
            mod_decl: re(r"\bmod\s+(\w+)\s*;")?,
            flecs: re(r"\bflecs_ecs\b")?,
            deny,
            execute: re(r"\bhistory\w*\s*(?:\(\s*\))?\s*\.\s*execute\s*\(|\bexecute_ephemeral\s*\(")?,
            fs_write: re(r"\bfs\s*::\s*write\s*\(|\bFile\s*::\s*create\s*\(")?,
            apply: re(r"\.\s*(?:apply|invert)\s*\(\s*&")?,
        })
    }
}

/// A file read for the count: its production code (comments, strings and test-only items blanked, one
/// line for each source line) and the modules it declares (`(name, #[path], cfg(test))`).
pub struct Parsed {
    pub code: String,
    pub mods: Vec<(String, Option<String>, bool)>,
}

/// Lexes `text`, blanks each item under `#[test]` / `#[cfg(test)]` / `#[cfg(all(test, ..))]` (to its
/// closing brace, or its `;` when no brace comes first) and records the `mod x;` declarations.
pub fn parse(text: &str, p: &Patterns) -> Parsed {
    let raw: Vec<&str> = text.lines().collect();
    let mut st = Lex::default();
    let mut code: Vec<String> = raw.iter().map(|l| braces::code(l, &mut st)).collect();
    let mut mods = Vec::new();
    let mut i = 0;
    // The `#[path]` of a declaration on line `k`: on the attribute lines right above it, or on line `k`.
    let path_of = |from: usize, k: usize| -> Option<String> {
        let first = (0..from).rev().take_while(|&j| raw[j].trim_start().starts_with("#[")).last().unwrap_or(from);
        raw[first..=k].iter().find_map(|l| p.path_attr.captures(l)).map(|c| c[1].to_string())
    };
    while i < code.len() {
        let line = code[i].clone();
        let Some(attr) = p.test_attr.find(&line).filter(|_| !line.contains("not(test")) else {
            if let Some(m) = p.mod_decl.captures(&line) {
                mods.push((m[1].to_string(), path_of(i, i), false));
            }
            i += 1;
            continue;
        };
        let end = item_end(&code, i, attr.end());
        let span = code[i..=end].join("\n");
        // A file module only: a `mod x;` inside an inline `mod tests { .. }` is not one of this file.
        if let Some(m) = p.mod_decl.captures(&span).filter(|_| !span.contains('{')) {
            mods.push((m[1].to_string(), path_of(i, end), true));
        }
        for l in &mut code[i..=end] {
            l.clear();
        }
        i = end + 1;
    }
    Parsed { code: code.join("\n"), mods }
}

/// The last line of the item that starts on line `i` after column `from`: the line of its closing brace,
/// or of its `;` when that comes before any `{`; the last line when the file ends first.
fn item_end(code: &[String], i: usize, from: usize) -> usize {
    let mut depth = 0i64;
    let mut opened = false;
    for (k, line) in code.iter().enumerate().skip(i) {
        let tail = if k == i { line.get(from..).unwrap_or("") } else { line.as_str() };
        for c in tail.chars() {
            match c {
                '{' => {
                    depth += 1;
                    opened = true;
                }
                '}' => {
                    depth -= 1;
                    if opened && depth <= 0 {
                        return k;
                    }
                }
                ';' if !opened => return k,
                _ => {}
            }
        }
    }
    code.len().saturating_sub(1)
}

/// The hits of the five classes in the production code of the file `rel` (`/`-separated).
pub fn count(rel: &str, code: &str, p: &Patterns) -> Hits {
    let line_of = |at: usize| code.get(..at).map_or(0, |s| s.matches('\n').count()) + 1;
    let all = |r: &Regex| -> Vec<usize> { r.find_iter(code).map(|m| line_of(m.start())).collect() };
    let mut flecs = all(&p.flecs);
    flecs.dedup();
    let deny = p.deny.captures_iter(code).filter(|c| c.get(1).is_none()).filter_map(|c| c.get(0)).map(|m| line_of(m.start())).collect();
    let execute = if rel == DISPATCHER { Vec::new() } else { all(&p.execute) };
    let in_commands = rel.split('/').any(|c| c == "commands");
    let apply = if in_commands { Vec::new() } else { all(&p.apply) };
    [flecs, deny, execute, all(&p.fs_write), apply]
}

/// `rel` as a `/` path relative to `root`.
pub fn rel_of(root: &Path, f: &Path) -> String {
    let r = f.strip_prefix(root).unwrap_or(f);
    r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

/// The files of the scanned trees and the top-level `cli*.rs` files, relative to `root`.
pub fn candidates(root: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for t in TREES {
        out.extend(crate::scan::rs_files_recursive(&root.join(t)));
    }
    for f in crate::scan::rs_files(&root.join(CLI_DIR)) {
        if f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("cli")) {
            out.push(f);
        }
    }
    out
}

/// A file that is test-only by its name: `tests.rs`, `*_tests.rs` or a file under a `tests/` directory.
pub fn test_by_name(rel: &str) -> bool {
    let mut parts = rel.split('/').collect::<Vec<_>>();
    let name = parts.pop().unwrap_or("");
    name == "tests.rs" || name.ends_with("_tests.rs") || parts.contains(&"tests")
}

/// The file of module `name` declared in `file` (the Rust Reference, "Modules": a `mod.rs`/`lib.rs`/
/// `main.rs` owns its directory, any other `x.rs` owns `x/`; a `#[path]` is relative to the file's dir).
pub fn module_file(file: &Path, name: &str, path: Option<&str>) -> Vec<PathBuf> {
    let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
    if let Some(p) = path {
        return vec![normal(&dir.join(p))];
    }
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let own = if ["mod", "lib", "main"].contains(&stem.as_str()) { dir } else { dir.join(stem) };
    vec![own.join(format!("{name}.rs")), own.join(name).join("mod.rs")]
}

fn normal(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The test-only files among `files`: by name, as the target of a `#[cfg(test)] mod x;`, as any module
/// that a test-only file declares, and each file under the directory that a test-only `x.rs` owns.
pub fn test_only(files: &BTreeMap<PathBuf, Parsed>) -> BTreeSet<PathBuf> {
    let mut out: BTreeSet<PathBuf> =
        files.keys().filter(|f| test_by_name(&f.to_string_lossy().replace('\\', "/"))).cloned().collect();
    loop {
        let before = out.len();
        for (f, parsed) in files {
            let whole = out.contains(f);
            for (name, path, cfg) in &parsed.mods {
                if *cfg || whole {
                    out.extend(module_file(f, name, path.as_deref()).into_iter().filter(|t| files.contains_key(t)));
                }
            }
        }
        let dirs: Vec<PathBuf> = out.iter().filter_map(|f| owned_dir(f)).collect();
        out.extend(files.keys().filter(|f| dirs.iter().any(|d| f.starts_with(d))).cloned());
        if out.len() == before {
            return out;
        }
    }
}

/// The directory that the module file `f` owns (`x.rs` owns `x/`, `mod.rs` owns its own directory).
fn owned_dir(f: &Path) -> Option<PathBuf> {
    let stem = f.file_stem()?.to_string_lossy().into_owned();
    let dir = f.parent()?;
    Some(if stem == "mod" { dir.to_path_buf() } else { dir.join(stem) })
}
