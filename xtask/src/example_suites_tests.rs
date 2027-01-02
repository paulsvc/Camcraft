//! Pins the quick tier's shipped-example rule (#3521): a post script, machine file, shipped example or
//! engine change runs the suites that post the shipped examples; a docs-only change does not.
//! Provenance: our own build law (AGENTS.md "Test the change, not everything").

use std::path::{Path, PathBuf};

use crate::example_suites::{ROOTED_SUITES, SUITES};
use crate::quick::{self, Diff, Quick};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().map(Path::to_path_buf).unwrap_or_default()
}

/// The step names of the quick plan (`wide = false`) or wide plan (`wide = true`) for a diff of `files`.
fn step_names_with(files: &[&str], wide: bool) -> Vec<String> {
    let changed: Vec<String> = files.iter().map(|s| s.to_string()).collect();
    let hunks = |_: &str| -> Vec<String> { Vec::new() };
    let diff = Diff { changed: &changed, untracked: &[], hunks: &hunks, before: &|_| None };
    match quick::plan_with(&root(), &diff, false, wide) {
        Ok(Quick::Plan(p)) => p.steps.into_iter().map(|s| s.name).collect(),
        other => panic!("{files:?} did not plan: {other:?}"),
    }
}

/// The step names of the quick plan for a diff of `files` against the real tree.
fn step_names(files: &[&str]) -> Vec<String> {
    step_names_with(files, false)
}

const FOUR: [&str; 4] = [
    "app suites: example_catalog",
    "app suites: example_catalog_adaptive",
    "app suites: example_catalog_edge_work",
    "app suites: first_part_programs",
];

fn has_all(names: &[String], want: &[&str]) {
    for w in want {
        assert!(names.iter().any(|n| n == w), "{w} missing from {names:?}");
    }
}

#[test]
fn every_listed_example_suite_exists() {
    for bin in SUITES.into_iter().chain(ROOTED_SUITES) {
        assert!(root().join(format!("crates/app/tests/{bin}.rs")).is_file(), "{bin} is not an app test binary");
    }
}

#[test]
fn a_post_script_change_selects_the_shipped_example_suites() {
    has_all(&step_names(&["assets/posts/grblhal.cps"]), &FOUR);
}

#[test]
fn a_machine_file_change_selects_the_shipped_example_suites() {
    has_all(&step_names(&["assets/machines/3axis-vmc.mch"]), &FOUR);
}

#[test]
fn a_shipped_program_change_selects_first_part_programs() {
    let names = step_names(&["examples/first-router-part.nc"]);
    has_all(&names, &["app suites: first_part_programs", "app suites: first_router_part"]);
}

#[test]
fn a_catalog_case_change_selects_every_catalog_suite() {
    has_all(&step_names(&["examples/catalog/2d/first-part/case.toml"]), &FOUR);
}

#[test]
fn a_post_engine_change_selects_the_shipped_example_suites() {
    has_all(&step_names(&["crates/post/src/post/cnc.rs"]), &FOUR);
}

#[test]
fn an_operation_stamp_change_selects_saved_example_suites_in_quick_and_wide_plans() {
    let want: Vec<String> = SUITES
        .into_iter()
        .chain(ROOTED_SUITES)
        .map(|bin| format!("app suites: {bin}"))
        .collect();
    let want_refs: Vec<&str> = want.iter().map(String::as_str).collect();
    for wide in [false, true] {
        let names = step_names_with(&["crates/app/src/operation/stamp.rs"], wide);
        has_all(&names, &want_refs);
    }
    for file in [
        "crates/app/src/operation/stamp_8691.rs",
        "crates/app/src/operation/generate.rs",
    ] {
        let (mut whole, mut why, mut notes) = Default::default();
        crate::example_suites::map(&root(), &[file.to_string()], &mut whole, &mut why, &mut notes);
        assert!(notes.is_empty(), "{file}: {notes:?}");
        for bin in SUITES.into_iter().chain(ROOTED_SUITES) {
            assert!(whole.contains(&format!("app:{bin}")), "{file}: missing app:{bin} from {whole:?}");
        }
    }
    // Confirm `stock_material_in_force` runs under the `files_s` root target.
    let map = crate::roots::map(&root(), "app").expect("app test roots");
    assert_eq!(map.get("stock_material_in_force").map(String::as_str), Some("files_s"));
    let rewritten = crate::roots::rewrite(
        &root(),
        &[
            "test".to_string(),
            "-p".to_string(),
            "camcraft-app".to_string(),
            "--test".to_string(),
            "stock_material_in_force".to_string(),
        ],
    )
    .expect("rewrite rooted suite");
    assert_eq!(
        rewritten,
        [
            "test",
            "-p",
            "camcraft-app",
            "--test",
            "files_s",
            "--",
            "f0_stock_material_in_force::"
        ]
    );
}

#[test]
fn a_docs_only_change_selects_no_shipped_example_suite() {
    let names = step_names(&["docs/decisions/README.md"]);
    for bin in SUITES.into_iter().chain(ROOTED_SUITES) {
        let step = format!("app suites: {bin}");
        assert!(!names.contains(&step), "{step} selected for a docs-only change: {names:?}");
    }
}
