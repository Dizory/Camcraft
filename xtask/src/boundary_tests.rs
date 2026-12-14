//! Pins `cargo xtask boundary` (#6886): what counts (code only, production only), the five classes, the
//! baseline file, the verdict (a deliberate rise fails, a fall asks to lower) and its place in quick.
//! Provenance: our own layering law (docs/process/code.md "Dependencies"), #6886.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::counter::{self, Patterns};
use super::*;
use crate::quick::{self, Diff, Quick};

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Fixture {
    fn new() -> Fixture {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("xtask-boundary-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Fixture(root)
    }
    fn w(&self, rel: &str, text: &str) {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().expect("parent")).expect("fixture dir");
        std::fs::write(p, text).expect("fixture file");
    }
    fn baseline(&self) -> String {
        std::fs::read_to_string(self.0.join(BASELINE)).expect("baseline")
    }
}

fn counts(rel: &str, text: &str) -> [usize; 5] {
    let p = Patterns::new().expect("patterns");
    let h = counter::count(rel, &counter::parse(text, &p).code, &p);
    [h[0].len(), h[1].len(), h[2].len(), h[3].len(), h[4].len()]
}

/// A production tree with one hit of each class, and test code that names every class too.
fn tree(fx: &Fixture) {
    fx.w(
        "crates/ui/src/lib.rs",
        "use flecs_ecs::prelude::*;\nmod panel;\n#[cfg(test)]\nmod panel_check;\n#[cfg(test)]\n#[path = \"odd/where.rs\"]\nmod where_tests;\n",
    );
    fx.w("crates/ui/src/panel.rs", "pub fn f(s: &mut S) {\n    s.history.execute(&s.world, Cmd);\n    app::units::set(&s.world, U);\n}\n");
    fx.w("crates/ui/src/panel_check.rs", "fn t() { flecs_ecs::x(); s.history.execute(w, c); }\n");
    fx.w("crates/ui/src/panel_check/deep.rs", "use flecs_ecs::x;\n");
    fx.w("crates/ui/src/odd/where.rs", "use flecs_ecs::x;\n");
    fx.w("crates/ui/src/egui_app/tests/main.rs", "use flecs_ecs::x;\n");
    fx.w("crates/ui/src/save_tests.rs", "fn t() { std::fs::write(p, b); }\n");
    fx.w("crates/app/src/cli.rs", "fn save() { std::fs::write(p, b).ok(); }\n");
    fx.w("crates/app/src/client.rs", "fn other() { std::fs::write(p, b).ok(); }\n");
    fx.w("crates/app/src/posting_cli_opts.rs", "use flecs_ecs::x;\n");
    fx.w("crates/app/src/mcp/post.rs", "fn p(w: &World) { cmd.apply(&w); cmd.invert(&w); }\n");
    fx.w("crates/app/src/script/mod.rs", "fn s(h: &mut History) { h.execute_ephemeral(w, c); }\n");
    fx.w("crates/app/src/model.rs", "use flecs_ecs::x; // not a front end\n");
}

#[test]
fn comments_strings_and_test_items_do_not_count() {
    let text = "// flecs_ecs in a comment\n/* flecs_ecs\n block */ fn a() {}\nconst S: &str = \"flecs_ecs history.execute(\";\n\
                const R: &str = r#\"fs::write(\"#;\n#[cfg(test)]\nmod tests {\n    use flecs_ecs::x;\n    fn t() { std::fs::write(p, b); }\n}\n\
                #[test]\nfn one() {\n    history.execute(w, c);\n}\n#[cfg(all(test, unix))]\nuse flecs_ecs::y;\nfn real() { units::set(w, u); }\n";
    assert_eq!(counts("crates/ui/src/a.rs", text), [0, 1, 0, 0, 0]);
    // `cfg(not(test))` is production code.
    assert_eq!(counts("crates/ui/src/a.rs", "#[cfg(all(not(test), unix))]\nuse flecs_ecs::y;\n"), [1, 0, 0, 0, 0]);
}

#[test]
fn each_class_counts_its_own_sites() {
    let text = "use flecs_ecs::prelude::*; use flecs_ecs::World;\nfn f() {\n    self.history\n        .execute(&w, c);\n    history().execute(&w, c);\n\
                h.execute_ephemeral(&w, c);\n    runner.execute(&w);\n    model::clear_named(w, n);\n    app::machine::set(w, m);\n    theme_set(w, t);\n    self.set_document_work_offset(s);\n\
                set(w, x);\n    std::fs::write(p, b);\n    fs::write(p, b);\n    File::create(p);\n    cmd.apply(&w);\n    cmd.invert(&mut w);\n    v.apply(w);\n}\n\
                pub fn color_vision_set(w: &World) {}\n";
    // flecs_ecs is one line (two names); execute: chain over two lines, history(), ephemeral; not `runner.execute`.
    assert_eq!(counts("crates/ui/src/a.rs", text), [1, 3, 3, 3, 2]);
    // A commands/ directory may apply and invert; the dispatcher may execute.
    assert_eq!(counts("crates/ui/src/commands/a.rs", text)[4], 0);
    assert_eq!(counts(counter::DISPATCHER, text)[2], 0);
}

#[test]
fn test_only_files_are_found_by_name_declaration_path_and_directory() {
    let fx = Fixture::new();
    tree(&fx);
    let (now, hits) = measure(&fx.0).expect("measure");
    let files: Vec<&str> = hits.iter().map(|(f, _)| f.as_str()).collect();
    // Scanned: ui lib + panel, mcp, script, and each top-level `cli*.rs` (cli.rs, client.rs). Not: the
    // test files, posting_cli_opts.rs, model.rs.
    assert_eq!(files, ["crates/app/src/cli.rs", "crates/app/src/client.rs", "crates/app/src/mcp/post.rs", "crates/app/src/script/mod.rs", "crates/ui/src/lib.rs", "crates/ui/src/panel.rs"]);
    assert_eq!(now, [1, 1, 2, 2, 2]);
}

#[test]
fn baseline_parses_each_class_once() {
    let ok = render_baseline(&[1, 2, 3, 4, 5]);
    assert_eq!(parse_baseline(&ok), Ok([1, 2, 3, 4, 5]));
    let without_last = ok.replace("raw_apply_invert 5\n", "");
    assert!(parse_baseline(&without_last).unwrap_err().contains("raw_apply_invert is missing"));
    assert!(parse_baseline(&format!("{ok}fs_writes 4\n")).unwrap_err().contains("given twice"));
    assert!(parse_baseline(&format!("{ok}other 1\n")).unwrap_err().contains("unknown class"));
    assert!(parse_baseline(&ok.replace("fs_writes 4", "fs_writes four")).unwrap_err().contains("expected"));
}

#[test]
fn a_rise_fails_and_a_fall_asks_to_lower() {
    let (lines, code) = compare(&[1, 2, 3, 4, 5], &[1, 2, 3, 4, 5]);
    assert_eq!(code, 0);
    assert!(lines.iter().all(|l| l.ends_with(" ok")), "{lines:?}");
    let (lines, code) = compare(&[1, 2, 4, 3, 5], &[1, 2, 3, 4, 5]);
    assert_eq!(code, 1);
    assert!(lines[2].contains("RISE 3 -> 4: FAIL"), "{lines:?}");
    assert!(lines[3].contains("fell 4 -> 3: lower the baseline"), "{lines:?}");
}

#[test]
fn a_deliberate_rise_in_the_tree_fails_the_command() {
    let fx = Fixture::new();
    tree(&fx);
    fx.w(BASELINE, &render_baseline(&[1, 1, 2, 2, 2]));
    assert_eq!(run(&fx.0, &[]), Ok(0));
    // A new world write from a panel: the deny-list class rises.
    fx.w("crates/ui/src/panel2.rs", "fn g() { app::post_source::reset(w); }\n");
    assert_eq!(run(&fx.0, &[]), Ok(1));
    // --lower never writes a rise.
    let before = fx.baseline();
    assert_eq!(run(&fx.0, &["--lower".into()]), Ok(1));
    assert_eq!(fx.baseline(), before);
}

#[test]
fn a_fall_passes_and_lower_writes_only_the_fall() {
    let fx = Fixture::new();
    tree(&fx);
    fx.w(BASELINE, &render_baseline(&[1, 3, 2, 2, 2]));
    assert_eq!(run(&fx.0, &[]), Ok(0));
    assert!(fx.baseline().contains("deny_list_calls 3"));
    assert_eq!(run(&fx.0, &["--lower".into()]), Ok(0));
    assert_eq!(parse_baseline(&fx.baseline()), Ok([1, 1, 2, 2, 2]));
    assert!(run(&fx.0, &["--bogus".into()]).is_err());
    std::fs::remove_file(fx.0.join(BASELINE)).expect("rm");
    assert!(run(&fx.0, &[]).unwrap_err().contains("cannot read"));
}

#[test]
fn the_checked_in_baseline_matches_the_tree() {
    // The workspace itself: the baseline parses and no class is above it (the gate step's own check).
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("root");
    let base = parse_baseline(&std::fs::read_to_string(root.join(BASELINE)).expect("checked-in baseline")).expect("parse");
    let (now, _) = measure(root).expect("measure");
    assert_eq!(compare(&now, &base).1, 0, "{:?}", compare(&now, &base).0);
}

#[test]
fn quick_runs_the_step_when_a_count_can_move() {
    let s = |v: &[&str]| v.iter().map(|x| (*x).to_string()).collect::<Vec<_>>();
    for f in ["crates/ui/src/a.rs", "crates/app/src/mcp/x.rs", "crates/app/src/cli_ui.rs", "crates/app/src/script/a.rs", BASELINE, "xtask/src/boundary_counter.rs"] {
        assert!(touched(&s(&[f])).is_some(), "{f}");
    }
    for f in ["crates/app/src/model.rs", "crates/app/src/mcp_x.rs", "crates/app/src/cli/x.rs", "crates/ui/tests/a.rs", "AGENTS.md"] {
        assert!(touched(&s(&[f])).is_none(), "{f}");
    }
    let fx = Fixture::new();
    tree(&fx);
    let changed = s(&["crates/app/src/mcp/post.rs"]);
    let hunks = |_: &str| -> Vec<String> { Vec::new() };
    let before = |_: &str| -> Option<String> { None };
    let diff = Diff { changed: &changed, untracked: &[], hunks: &hunks, before: &before };
    let Ok(Quick::Plan(p)) = quick::plan(&fx.0, &diff, false) else { panic!("quick plan") };
    let last = p.steps.last().expect("a step");
    assert_eq!((last.name.as_str(), last.internal, last.args.len()), (NAME, true, 0));
    assert_eq!(with(crate::plan::Plan::default()).steps, vec![step()]);
}

#[test]
fn the_gate_step_runs_in_process_and_a_rise_is_a_fail_row() {
    let fx = Fixture::new();
    tree(&fx);
    fx.w(BASELINE, &render_baseline(&[1, 1, 2, 2, 2]));
    let logs = fx.0.join("logs");
    std::fs::create_dir_all(&logs).expect("logs");
    let s = step();
    let go = |dry: bool| not_cargo(&fx.0, &logs, dry, 1, &s).expect("not cargo").expect("done");
    assert!(go(true).ok);
    let green = go(false);
    assert!(green.ok, "{}", green.note);
    fx.w("crates/app/src/mcp/more.rs", "fn m() { let _ = std::fs::write(p, b); }\n");
    let red = go(false);
    assert!(!red.ok);
    assert_eq!(red.note, "rose: fs_writes");
    std::fs::remove_file(fx.0.join(BASELINE)).expect("rm");
    assert!(!go(false).ok, "a missing baseline is a FAIL row");
    // A cargo step is not this executor's.
    assert!(not_cargo(&fx.0, &logs, true, 1, &crate::plan::Step::new("x", &["test"], "")).is_none());
}
