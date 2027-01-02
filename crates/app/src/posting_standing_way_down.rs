//! #10521: the way straight down to the first point of an operation beside a B
//! table that the post never turns. A post that writes A alone and declares
//! `rotariesBeforeTraverse = true` (Haas and Tormach scripts saved before
//! #9901) turns A at the safe Z, moves to X/Y, and then goes straight down to
//! the first point with the head still tilted. Neither `tilted_retract` (which
//! reads the way out) nor `fixture_pole_b` (which reads the moves of the path)
//! reads that straight-down descent.
//!
//! Only the fixtures (and the machine table) are read here, each box alone (and
//! its closed mesh when unique), so a refusal names the struck fixture(s).
//!
//! Provenance: our own reading of `xyFirst` / `startXY` in `assets/posts/haas.cps`
//! and `assets/posts/tormach.cps`, reusing `verify::WayOut` and
//! `fixture_struck::hits_beside_a_standing_table`; no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::Point3;
use crate::model;
use crate::schema::Operation;
use crate::verify::{FixturePart, InTheWay, Warning, WayOut};

/// Up on a machine whose table stands at zero.
const UP: [f64; 3] = [0.0, 0.0, 1.0];

enum Found {
    Struck { op: String, tilt_deg: f64, fixtures: Vec<String> },
    Unjudged { op: String, tilt_deg: f64, why: String },
}

impl Found {
    fn message(&self) -> String {
        match self {
            Self::Struck { op, tilt_deg, fixtures } => {
                let below = if *tilt_deg > 90.0 { ", past upright, so the tool comes from below" } else { "" };
                format!(
                    "{op}: the way straight down to the first point of the operation, with the head at {tilt_deg:.1} degrees{below}, strikes a fixture ({}): raise the first point or move the fixture clear",
                    fixtures.join(", ")
                )
            }
            Self::Unjudged { op, why, .. } => format!("{op}: the way straight down to the first point cannot be judged: {why}"),
        }
    }
}

/// The post warning text and structured finding for one operation's
/// straight-down descent to its first point (#10521), emitted beside
/// `tilted_retract` in `operation::first_traverse_live::post_warnings`.
pub(crate) fn finding_for(world: &World, op_name: &str, op: &Operation, path: &Toolpath, script: Option<&str>) -> Option<(String, Warning)> {
    let found = check_op(world, op_name, op, path, script)?;
    let warning = match &found {
        Found::Struck { .. } => Warning::FixtureHit { at: 0, fixture_part: FixturePart::Rapid },
        Found::Unjudged { tilt_deg, .. } => Warning::TiltedRetract { at: 0, what: InTheWay::NotJudged, tilt_deg: *tilt_deg, raise_clears: false },
    };
    Some((found.message(), warning))
}

/// Put the same verdicts into `fixture_findings` (`get_fixture_findings`), as
/// `posting_first_turn::add` does for #9993.
pub(super) fn add_findings(world: &World, hits: &mut Vec<(String, Warning)>, unjudged: &mut Vec<String>) {
    let mut struck = false;
    for (op_name, e) in super::program_ops(world).unwrap_or_default() {
        let (Some(op), Some(cache)) = (model::operation_of(world, &e), model::toolpath_of(world, &e)) else {
            continue;
        };
        let Some(found) = check_op(world, &op_name, &op, &cache.path, None) else {
            continue;
        };
        match found {
            Found::Struck { op, .. } => {
                let there = |(n, w): &(String, Warning)| *n == op && matches!(w, Warning::FixtureHit { at: 0, .. });
                if !hits.iter().any(there) {
                    hits.push((op, Warning::FixtureHit { at: 0, fixture_part: FixturePart::Rapid }));
                    struck = true;
                }
            }
            Found::Unjudged { op, why, .. } => unjudged.push(format!("{op}: {why}")),
        }
    }
    if struck {
        let order: Vec<String> = super::program_ops(world).unwrap_or_default().into_iter().map(|(name, _)| name).collect();
        let at = |w: &Warning| if let Warning::FixtureHit { at, .. } = w { *at } else { usize::MAX };
        hits.sort_by_key(|(name, w)| (order.iter().position(|n| n == name), at(w) != 0));
    }
}

fn check_op(world: &World, op_name: &str, op: &Operation, path: &Toolpath, script: Option<&str>) -> Option<Found> {
    let way = way_of(world, op, path, script)?;
    match struck_fixtures(world, op_name, op, &way) {
        Ok(fixtures) if fixtures.is_empty() => None,
        Ok(fixtures) => Some(Found::Struck { op: op_name.to_owned(), tilt_deg: way.tilt_deg(), fixtures }),
        Err(why) => Some(Found::Unjudged { op: op_name.to_owned(), tilt_deg: way.tilt_deg(), why }),
    }
}

/// Whether the post script writes A alone and declares `rotariesBeforeTraverse = true`.
fn turns_at_safe_z(world: &World, setup: Option<&str>, script: Option<&str>) -> bool {
    let loaded;
    let cps = match script {
        Some(text) => text,
        None => match super::script_of(&crate::setup_mount::post_of(world, setup)) {
            Ok((_, text)) => {
                loaded = text;
                &loaded
            }
            Err(_) => return false,
        },
    };
    !crate::post::dialect::solves_joints(cps) && crate::operation::declares_rotaries_first(cps)
}

/// The first point that the post goes straight down to and the head angle
/// there. `haas.cps` and `tormach.cps` traverse X/Y to `to` for a rapid and
/// to `from` (StartX/Y/Z) for a cutting move, then descend straight down.
fn first_position(path: &Toolpath) -> Option<(Point3, [f64; 3])> {
    let first = path.moves.first()?;
    let axis = first.axis.and_then(crate::cl::normalize_axis)?;
    let tip = if first.kind == MoveKind::Rapid { first.to } else { first.from };
    Some((tip, axis))
}

/// The straight-down sweep to the first point of `path`, when the post writes
/// A alone and turns the head at the safe Z over an A-head / B-table machine.
/// Applies at every tilted angle in the YZ plane (A 60, A 120, A 163), not only
/// past A 90.
fn way_of(world: &World, op: &Operation, path: &Toolpath, script: Option<&str>) -> Option<WayOut> {
    let setup = op.setup.as_deref();
    if !turns_at_safe_z(world, setup, script) {
        return None;
    }
    if crate::part_in_spindle::work_kind(world, setup) != crate::machine::Kind::Mill {
        return None;
    }
    let m = crate::machine::of_setup(world, setup).1.filter(crate::fixture_table_head::a_head_over_b_table)?;
    let (tip, axis) = first_position(path)?;
    // A post that writes A alone refuses any pose off the YZ plane by name.
    if crate::swing_pieces::angle_about_x(axis).is_none() || axis[2] >= crate::operation::ALONG_ITSELF {
        return None;
    }
    Some(WayOut { tip, axis, up: UP, nose: crate::fixture_struck::housing_of(Some(&m)) })
}

/// The fixtures (and the machine table) struck by the straight-down sweep, in
/// setup order. Each box is checked alone with its closed mesh when unique.
fn struck_fixtures(world: &World, op_name: &str, op: &Operation, way: &WayOut) -> Result<Vec<String>, String> {
    let setup = op.setup.as_deref();
    if let Some(name) = crate::fixture::unreadable_for(world, setup).first() {
        return Err(format!("fixture {name} has no body that can be read"));
    }
    let mut all = Vec::new();
    crate::fixture::for_each_workholding_box(world, setup, |name, b, _| all.push((name.to_owned(), b)));
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let cutter = crate::operation::tilted_retract_cutter(world, op)?;
    let meshes = crate::fixture::meshes_for(world, setup);
    let places = crate::rest::places(world, op_name);
    let mut struck = Vec::new();
    for (name, b) in &all {
        let twins = all.iter().filter(|(_, other)| other == b).count();
        let mut owners = meshes.iter().filter(|m| m.aabb == *b);
        let mesh = match (twins, owners.next(), owners.next()) {
            (1, Some(mesh), None) => std::slice::from_ref(mesh),
            _ => &[],
        };
        let rise = way.path(way.over([b.min, b.max].into_iter(), &cutter));
        let mut hit = false;
        for p in &places {
            let mut there = rise.clone();
            for m in &mut there.moves {
                (m.from, m.to) = (moved(m.from, *p), moved(m.to, *p));
            }
            if !crate::fixture_struck::hits_beside_a_standing_table(world, op, &there, std::slice::from_ref(b), mesh)?.is_empty() {
                hit = true;
                break;
            }
        }
        if hit && !struck.contains(name) {
            struck.push(name.clone());
        }
    }
    Ok(struck)
}

fn moved(p: Point3, v: [f64; 3]) -> Point3 {
    Point3::new(p.x + v[0], p.y + v[1], p.z + v[2])
}
