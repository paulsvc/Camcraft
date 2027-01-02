//! #10522: unit test for Circular's Exit point row help text in
//! `offset_pick_rows.rs`: it names a path that cannot be reached without a
//! crossing cut, not only a lead-out.
//!
//! Provenance: our own UI text test; no vendor material consulted.

use camcraft_app::geo2d::Point2;
use camcraft_app::operation::KindInfo;
use camcraft_app::path_picks::PathPick;
use egui_kittest::kittest::Queryable;

use super::super::dialog_tests::{face, opened, page};
use super::super::op_tabs::SEC_LEADS;

#[test]
fn circular_exit_row_help_names_crossing_cut_not_only_lead_out() {
    let kind = KindInfo::ALL.iter().position(|k| k.label == "Circular").expect("Circular kind");
    let mut params = crate::operations::retype(&face(), kind);
    if let Some(picks) = params.path_picks_mut() {
        picks.exit = vec![PathPick::xy(Point2 { x: 5.0, y: 0.0 })];
    }
    let mut state = opened(params);
    state.op_tab = SEC_LEADS;
    let mut harness = page(state);
    harness.run();
    assert!(
        harness.query_by_label_contains("without a crossing cut").is_some(),
        "Circular Exit row help must name a path that cannot be reached without a crossing cut"
    );
}
