//! The way straight down to the first point beside a B table that a post never turns (#10521):
//! a saved Haas or Tormach script turns A at the safe Z, moves to X and Y, and then goes straight
//! down to the first point with the head still tilted.
//! Provenance: the rows of #10521 and job 2816 from the audit of #10326; the machines of the parent module.

use super::*;

/// A feed of 60 mm in X from `start` with the head held at `a`.
fn feed_from(start: Point3, a: f64) -> Toolpath {
    let end = Point3::new(start.x + 60.0, start.y, start.z);
    let axis = angles_to_axis([a, 0.0, 0.0]);
    Toolpath::new(vec![Move { axis, ..Move::new(MoveKind::Feed, start, end, Some(500.0)) }])
}

/// A 6 mm clamp centred 60 mm straight over `point`.
fn over(point: Point3) -> FixtureBox {
    let c = Point3::new(point.x, point.y, point.z + 60.0);
    FixtureBox { min: Point3::new(c.x - 3.0, c.y - 3.0, c.z - 3.0), max: Point3::new(c.x + 3.0, c.y + 3.0, c.z + 3.0) }
}

/// Post `world` through `script`.
fn post_with(world: &flecs_ecs::prelude::World, script: &str) -> Result<String, String> {
    let dir = tempfile::tempdir().expect("a folder");
    crate::posting::post_script(world, &dir.path().join("post.nc"), script).map(|p| p.program)
}

/// Build `job` with `clearance_z` set before generation so the op stamp is current and
/// `FirstTraverseLow` does not mask the way-down check.
fn job_with_clearance(post: &str, m: &Machine, path: Toolpath, steel: FixtureBox, clearance: f64) -> flecs_ecs::prelude::World {
    let world = job(post, m, path.clone(), steel);
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let mut op = crate::model::operation_of(&world, &e).expect("operation");
    if let crate::operation::OpParams::RotaryParallel { clearance_z, .. } = &mut op.params {
        *clearance_z = crate::operation::Height::fixed(clearance);
    }
    e.entity_view(&world).set(op);
    let mut h = crate::commands::History::default();
    h.execute(&world, crate::commands::GenerateOperation::new(&world, "OP").expect("generate"));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    e.entity_view(&world).set(crate::schema::Toolpath::new(path, Vec::new()));
    world
}

/// The rows of #10521: a ball nose D6 at A 60 and at A 120, first point X150 Y40 Z60, a 6 mm clamp
/// 60 mm straight over it, then a feed of 60 mm in X. On Haas and Tormach scripts saved before
/// #9901, the clamp over the first point refuses the post by name; 60 mm aside, it posts.
#[test]
fn a_clamp_over_the_way_down_to_the_first_point_is_held_by_name() {
    let start = Point3::new(150.0, 40.0, 60.0);
    let clamp = over(start);
    for (post, a) in ["Haas", "Tormach PathPilot"].into_iter().flat_map(|p| [60.0, 120.0].map(|a| (p, a))) {
        let what = format!("{post} A{a}");
        let world = job_with_clearance(post, &endless_b_table(), feed_from(start, a), clamp, 130.0);
        let why = post_with(&world, &saved_before_9901(post)).expect_err(&what);
        assert!(why.contains("straight down") && why.contains("clamp"), "{what}: {why}");
        let world = job_with_clearance(post, &endless_b_table(), feed_from(start, a), aside(clamp, -60.0), 130.0);
        let program = post_with(&world, &saved_before_9901(post)).unwrap_or_else(|why| panic!("{what}, 60 mm aside: {why}"));
        assert!(program.contains(&format!("G0 A{a}")), "{what}: {program}");
    }
}

/// A rapid first move goes straight down to `first.to`; a clamp over `first.to` refuses by name.
#[test]
fn a_rapid_first_move_with_a_clamp_over_its_end_is_held_by_name() {
    let start = Point3::new(150.0, 40.0, 80.0);
    let end = Point3::new(150.0, 40.0, 60.0);
    let clamp = over(end);
    let path = Toolpath::new(vec![Move { axis: angles_to_axis([60.0, 0.0, 0.0]), ..Move::new(MoveKind::Rapid, start, end, None) }]);
    let world = job_with_clearance("Haas", &endless_b_table(), path.clone(), clamp, 130.0);
    let why = post_with(&world, &saved_before_9901("Haas")).expect_err("rapid first move");
    assert!(why.contains("straight down") && why.contains("clamp"), "rapid first move: {why}");
    let world = job_with_clearance("Haas", &endless_b_table(), path, aside(clamp, 60.0), 130.0);
    post_with(&world, &saved_before_9901("Haas")).expect("rapid first move 60 mm aside");
}

/// The same job with the Fanuc post, which turns the head on the way down (writes joint angles
/// under tool tip control) and does not declare `rotariesBeforeTraverse`: unchanged by #10521.
#[test]
fn fanuc_turning_the_head_on_the_way_down_is_unchanged() {
    let start = Point3::new(150.0, 40.0, 60.0);
    let clamp = over(start);
    let fanuc = crate::posting::builtin_post_text("Fanuc").expect("built in");
    for a in [60.0, 120.0] {
        let world = job_with_clearance("Fanuc", &endless_b_table(), feed_from(start, a), clamp, 130.0);
        let res = post_with(&world, fanuc);
        if let Err(why) = res {
            assert!(!why.contains("way straight down"), "Fanuc A{a}: {why}");
        }
    }
}

/// Job 2816 from the audit of #10326: Haas saved before #9901, first pose A163, first point
/// X153.467 Y48.325 Z52.333, clamp X151.100..155.153 Y62.904..64.870 Z20.284..23.107.
/// The spindle nose (R45 x 110) passes through the clamp while the tip is 73.5 to 66.8 mm over
/// the first point. Refused naming the clamp; 900 mm aside, not held for the way down.
#[test]
fn job_2816_is_held_for_the_clamp_on_the_way_down() {
    let start = Point3::new(153.467, 48.325, 52.333);
    let clamp = FixtureBox { min: Point3::new(151.100, 62.904, 20.284), max: Point3::new(155.153, 64.870, 23.107) };
    let path = feed_from(start, 163.0);
    let script = saved_before_9901("Haas");
    let world = job("Haas", &table_under_a_wide_head(), path.clone(), clamp);
    let why = post_with(&world, &script).expect_err("job 2816");
    assert!(why.contains("straight down") && why.contains("clamp"), "job 2816: {why}");
    let world = job("Haas", &table_under_a_wide_head(), path, aside(clamp, 900.0));
    if let Err(why) = post_with(&world, &script) {
        assert!(!why.contains("straight down"), "job 2816, 900 mm aside: {why}");
    }
}
