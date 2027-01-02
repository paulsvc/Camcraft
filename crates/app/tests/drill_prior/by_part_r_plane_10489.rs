//! #10489: with pattern order `ByPart`, all members cut at copy 1, then all
//! at copy 2. A cut of a later copy must not prove anything for an earlier
//! copy's Drill R plane check (neither in `r_plane_open`'s per-place read nor
//! in `whole_stock_grid`).
//!
//! Provenance: our own synthetic fixture (the 100 x 30 upright round of
//! #9337 / #9850); no vendor material.
//!
//! Gate map (#10489): covers app::rest (copies_world, copies, plan, highest),
//! app::operation (drill_reach, drill_top, drill_r_plane, drill_prior, generate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{
    AddTool, CreateOperation, CreatePatternFolder, EditPatternFolder, History, PatternEdit,
    SetPatternInstanceEnabled, SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::links::Links;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{current_stamp, Height, OpParams, SrcRef};
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::stock::StockShape;
use camcraft_app::verify::Warning;
use flecs_ecs::prelude::World;

use super::low_hop_beside_9001::catalog_tool;
use super::rim_hole_dive_9337::{add, drill_op, drill_tool, spot, FLOOR, R_PLANE, STOCK_R, STOCK_TOP};

fn circular(centre: Point2, radius: f64, floor: f64) -> OpParams {
    OpParams::Circular {
        center: centre,
        radius,
        vault: false,
        pass_start: Default::default(),
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(60.0),
        retract_z: None,
        top_z: Height::fixed(STOCK_TOP),
        bottom_z: Height::fixed(floor),
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        links: Links::PLANAR,
        tilt: None,
        picks: Default::default(),
    }
}

/// Build the #10489 upright-round job with a pilot hole (arming the R plane
/// law), a circular pocket `Circ1` and drill `Second` in a linear folder.
/// Earlier ops are regenerated after creating the folder so `Second` sees
/// the live world grid (`per_place = Some(...)`) rather than a stale prior.
#[allow(clippy::too_many_arguments)]
fn folder_job(
    order: PatternOrder,
    count: u32,
    disable_copy1: bool,
    pilot_at: Point2,
    circ1_center: Point2,
    circ1_r: f64,
    circ1_floor: f64,
    second_at: Point2,
    dir: [f64; 3],
    spacing: f64,
) -> Result<World, String> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Cylinder { diameter: 2.0 * STOCK_R, height: STOCK_TOP },
            Default::default(),
        )
        .expect("stock"),
    );
    h.execute(&world, AddTool::new(&world, "PilotBit", drill_tool(6.0)).expect("pilot tool"));
    add(
        &world,
        &mut h,
        "Hole1",
        "PilotBit",
        drill_op(pilot_at, 3.0, STOCK_TOP, 0.0, STOCK_TOP + 2.0),
    )
    .map_err(|e| format!("Hole1: {e}"))?;
    h.execute(&world, AddTool::new(&world, "Mill", catalog_tool("EM-1000-4FL")).expect("mill"));
    add(&world, &mut h, "Circ1", "Mill", circular(circ1_center, circ1_r, circ1_floor))
        .map_err(|e| format!("Circ1: {e}"))?;
    h.execute(&world, AddTool::new(&world, "Dive", drill_tool(6.0)).expect("second tool"));
    let op = CreateOperation::new(
        &world,
        "Second",
        "Dive",
        SrcRef::Stock,
        drill_op(second_at, 3.0, R_PLANE, FLOOR, R_PLANE),
    )
    .map_err(|e| format!("create Second: {e:?}"))?;
    h.execute(&world, op);
    let kind = PatternKind::Linear { dir, count, spacing };
    let members = ["Circ1".to_owned(), "Second".to_owned()];
    h.execute(
        &world,
        CreatePatternFolder::new(&world, &kind, order, &members).expect("folder"),
    );
    if disable_copy1 {
        let key = folder_of_member(&world, "Second").map(|(k, _)| k).expect("folder");
        h.execute(
            &world,
            SetPatternInstanceEnabled::new(&world, &key, 1, false).expect("disable copy 1"),
        );
    }
    super::generate(&world, &mut h, "Hole1").map_err(|e| format!("Hole1 regenerated: {e}"))?;
    super::generate(&world, &mut h, "Circ1").map_err(|e| format!("Circ1 regenerated: {e}"))?;
    super::generate(&world, &mut h, "Second")?;
    Ok(world)
}

fn assert_refused_at(name: &str, res: Result<World, String>, place: u32) {
    let want = format!("place {place}");
    match res {
        Err(e) if e.contains("R plane") && e.contains(&want) => {}
        Err(e) => panic!("{name}: expected R plane refusal at {want}, got: {e}"),
        Ok(_) => panic!("{name}: generated, but {want} stands on uncut stock before its pocket runs"),
    }
}

/// #10489: in order `ByPart`, Place 1 is in air (so the alone pass clears
/// and the folder pass reads the world grid), Place 2 stands at `spot(0.05)`
/// uncut, and only Copy 3 of `Circ1` opens `spot(0.05)`. Place 2 must be
/// refused by the R plane law.
#[test]
fn by_part_pocket_from_later_copy_refuses_place_2() {
    let p_rim = spot(0.05);
    // dir = [-1, 0, 0], spacing = 30:
    // - Second: copy 1 = rim+30 (air), copy 2 = rim (uncut), copy 3 = rim-30
    // - Circ1:  copy 1 = rim+60 (air), copy 2 = rim+30 (air), copy 3 = rim (too late for copy 2!)
    // Hole1 at (-40, 0) meets the stock AABB at all 3 copies (-40, -10, +20),
    // so `seen_by_each` returns `Some` and the live world grid (`per_place`) is built.
    let res = folder_job(
        PatternOrder::ByPart,
        3,
        false,
        Point2::new(-40.0, 0.0),
        Point2::new(p_rim.x + 60.0, p_rim.y),
        12.0,
        10.0,
        Point2::new(p_rim.x + 30.0, p_rim.y),
        [-1.0, 0.0, 0.0],
        30.0,
    );
    assert_refused_at("by_part rim pocket copy 3 opens copy 2", res, 2);
}

/// #10489: the exact same 3-place job in order `ByTool` cuts all copies of
/// `Circ1` (including copy 3 at `spot(0.05)`) before `Second` runs, so the
/// R plane law does not refuse place 2.
#[test]
fn by_tool_same_job_clears_place_2_r_plane() {
    let p_rim = spot(0.05);
    let world = folder_job(
        PatternOrder::ByTool,
        3,
        false,
        Point2::new(-40.0, 0.0),
        Point2::new(p_rim.x + 60.0, p_rim.y),
        12.0,
        10.0,
        Point2::new(p_rim.x + 30.0, p_rim.y),
        [-1.0, 0.0, 0.0],
        30.0,
    )
    .expect("ByTool cuts all copies of Circ1 before Second runs");
    assert!(model::toolpath_of(&world, &model::find_by_name(&world, "Second").expect("op")).is_some());
}

/// #10489: `whole_stock_grid` must not read a later copy of `Circ1` in order
/// `ByPart` either. Copy 1 and Copy 2 of `Circ1` cut air; Copy 3 faces the
/// whole round to Z10. Place 2 of `Second` stands on uncut rim stock.
#[test]
fn by_part_whole_stock_split_refuses_place_2() {
    let p_rim = spot(0.05);
    // dir = [0, 1, 0], spacing = 160:
    // - Second: copy 1 = (rim.x, rim.y - 160) (air), copy 2 = rim (uncut), copy 3 = (rim.x, rim.y + 160) (air)
    // - Circ1:  copy 1 = (0, -320) (air), copy 2 = (0, -160) (air), copy 3 = (0, 0) (whole round!)
    let res = folder_job(
        PatternOrder::ByPart,
        3,
        false,
        Point2::new(0.0, 0.0),
        Point2::new(0.0, -320.0),
        80.0,
        10.0,
        Point2::new(p_rim.x, p_rim.y - 160.0),
        [0.0, 1.0, 0.0],
        160.0,
    );
    assert_refused_at("by_part whole-stock split", res, 2);
}

/// #10489: positive control for sequential `ByPart` progression. Copy 1 is
/// wholly in air; copy 2 opens `spot(0.05)` with `Circ1` before `Second`
/// drills there, so place 2 is allowed by the R plane law.
#[test]
fn by_part_copy_2_sees_its_own_pocket_before_drilling() {
    let p_rim = spot(0.05);
    let air = Point2::new(p_rim.x + 30.0, p_rim.y);
    let world = folder_job(
        PatternOrder::ByPart,
        2,
        false,
        Point2::new(0.0, 0.0),
        air,
        12.0,
        10.0,
        air,
        [-1.0, 0.0, 0.0],
        30.0,
    )
    .expect("ByPart cuts copy 2 of Circ1 before copy 2 of Second");
    assert!(model::toolpath_of(&world, &model::find_by_name(&world, "Second").expect("op")).is_some());
}

/// #10489: with Copy 1 disabled in a 3-place `ByPart` folder, Copy 2 is the
/// first enabled copy. Neither disabled Copy 1 nor later Copy 3 of `Circ1`
/// may clear Copy 2 of `Second`.
#[test]
fn by_part_first_off_excludes_disabled_and_later_copies() {
    let p_rim = spot(0.05);
    // Copy 1 (off): Circ1 at rim+60, Second at rim+30 (air).
    // Copy 2 (on, k=0): Circ1 at rim+30 (air), Second at rim (uncut).
    // Copy 3 (on, k=1): Circ1 at rim (too late for Copy 2!).
    let res = folder_job(
        PatternOrder::ByPart,
        3,
        true,
        Point2::new(-40.0, 0.0),
        Point2::new(p_rim.x + 60.0, p_rim.y),
        12.0,
        10.0,
        Point2::new(p_rim.x + 30.0, p_rim.y),
        [-1.0, 0.0, 0.0],
        30.0,
    );
    assert_refused_at("by_part first_off copy 2", res, 2);
}

/// #10489: the literal 2-place job from the issue (Place 1 stands on uncut
/// `spot(0.05)`, where Copy 2 of `Circ1` will cut later). `operation::member`
/// stops at the held alone pass: `Second` carries `RapidInStock` and the post
/// gate blocks it (it never posts silently).
#[test]
fn by_part_2_place_on_rim_is_blocked_at_post() {
    let p_rim = spot(0.05);
    let world = folder_job(
        PatternOrder::ByPart,
        2,
        false,
        Point2::new(0.0, 0.0),
        Point2::new(p_rim.x - 30.0, p_rim.y),
        12.0,
        10.0,
        p_rim,
        [1.0, 0.0, 0.0],
        30.0,
    )
    .expect("alone pass returns held path");
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Second").expect("op")).expect("path");
    assert!(
        tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. })),
        "expected RapidInStock warning: {:?}",
        tp.warnings
    );
    assert!(
        camcraft_app::posting::post_setup_unwritten(&world).is_err(),
        "post gate must block the uncut rim rapid"
    );
}

/// #10489: switching a folder with a same-folder cutting op ahead between
/// `ByTool` and `ByPart` rotates the operation's generation stamp.
#[test]
fn by_part_stamp_differs_from_by_tool() {
    let p_rim = spot(0.05);
    let world = folder_job(
        PatternOrder::ByTool,
        2,
        false,
        Point2::new(0.0, 0.0),
        Point2::new(p_rim.x - 30.0, p_rim.y),
        12.0,
        10.0,
        p_rim,
        [1.0, 0.0, 0.0],
        30.0,
    )
    .expect("ByTool generates");
    let e = model::find_by_name(&world, "Second").expect("Second");
    let op = model::operation_of(&world, &e).expect("op");
    let stamp = || current_stamp(&world, &op.tool, &SrcRef::Stock, &op.params, "Second", op.setup.as_deref());
    let by_tool = stamp().expect("by_tool stamp");
    let key = folder_of_member(&world, "Second").map(|(k, _)| k).expect("folder");
    let mut h = History::default();
    h.execute(
        &world,
        EditPatternFolder::new(
            &world,
            &key,
            &PatternEdit { order_mode: Some(PatternOrder::ByPart), ..Default::default() },
        )
        .expect("switch to by_part"),
    );
    let by_part = stamp().expect("by_part stamp");
    assert_ne!(by_tool, by_part, "switching ByTool <-> ByPart must rotate the stamp");
}
