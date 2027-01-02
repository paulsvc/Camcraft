//! #10480: flat Circular start and exit rays with a legal perpendicular
//! lead-out shorter than the stepover, one-ring Plunge and opposite-sense
//! Helix entries, multi-ring edge cases, and the notes from #10480.
//!
//! Provenance: our own tests over polar angle about a centre and standard
//! circular interpolation (RS-274 G2/G3); no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (circular, circular_picks,
//! circular_turn, circular_flat, descent_dive).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{CircularParams, CircularPicks, GenError, Lead, PassStart, circular_picked};
use camcraft_motion::verify::verify_crossed_pairs;

const C: Point2 = Point2 { x: 5.0, y: -3.0 };
const STEP: f64 = 360.0 / 512.0;

fn region() -> Region {
    let sq = |x, y| Point2::new(C.x + x, C.y + y);
    Region::new(vec![Loop::new(vec![sq(-12.0, -12.0), sq(12.0, -12.0), sq(12.0, 12.0), sq(-12.0, 12.0)]).unwrap()]).unwrap()
}

fn params(rc: f64, climb: bool) -> CircularParams {
    CircularParams {
        pass_start: PassStart::Inside,
        links: camcraft_motion::links::Links::PLANAR,
        center: C,
        radius: rc + 3.0,
        vault: false,
        bottom_z: -2.0,
        top_z: 0.0,
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        stepover: 2.0,
        stepdown: 2.0,
        clearance_z: 5.0,
        retract_z: None,
        feed: 500.0,
        plunge_feed: 250.0,
        climb,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
    }
}

fn at(deg: f64, rho: f64) -> Point2 {
    let t = deg.to_radians();
    Point2::new(C.x + rho * t.cos(), C.y + rho * t.sin())
}

fn way(p: &CircularParams, from: Option<f64>, to: f64) -> Result<Toolpath, GenError> {
    let r = 0.5 * p.radius;
    circular_picked(&region(), p, &CircularPicks { start: from.map(|d| at(d, r)), exit: Some(at(to, r)), z_unread: false })
}

fn off(x: f64, y: f64) -> f64 {
    (x - C.x).hypot(y - C.y)
}

fn angle(x: f64, y: f64) -> f64 {
    (y - C.y).atan2(x - C.x).to_degrees().rem_euclid(360.0)
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d) <= tol
}

fn last_feed(t: &Toolpath) -> Point2 {
    let m = t.moves.iter().rev().find(|m| m.kind == MoveKind::Feed).expect("a feed");
    Point2::new(m.to.x, m.to.y)
}

fn downs_on_the_wall(t: &Toolpath, rc: f64) -> usize {
    t.moves.iter().filter(|m| m.to.z < m.from.z - 1e-9 && m.to.z < 0.0 && (off(m.to.x, m.to.y) - rc).abs() < 1e-3).count()
}

/// #10480 case 1: one ring, entry Plunge, stepover 2, lead-out 0.9,
/// 64 start rays x 64 exit rays. Every job generates without crossings and
/// ends at the requested lead-out radius on the exit ray.
#[test]
fn one_ring_plunge_all_start_and_exit_rays_generate() {
    let mut bad = Vec::new();
    for climb in [true, false] {
        let mut p = params(1.5, climb);
        p.links.approach.lead_out = Some(Lead::Perpendicular { length: 0.9 });
        for s in 0..64 {
            let from = 8.0 * f64::from(s) * STEP;
            for e in 0..64 {
                let to = 8.0 * f64::from(e) * STEP;
                let what = format!("climb {climb} from {from:.2} to {to:.2}");
                match way(&p, Some(from), to) {
                    Ok(t) => {
                        if !verify_crossed_pairs(&t, 0.01).is_empty() {
                            bad.push(format!("{what}: crosses"));
                            continue;
                        }
                        let end = last_feed(&t);
                        if (off(end.x, end.y) - 0.6).abs() > 1e-5 {
                            bad.push(format!("{what}: ends at r={:.4}, want 0.6", off(end.x, end.y)));
                        }
                        if !near(angle(end.x, end.y), to, 0.5) {
                            bad.push(format!("{what}: ends at {:.2} deg", angle(end.x, end.y)));
                        }
                    }
                    Err(err) => bad.push(format!("{what}: {err}")),
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} failures:\n{}", bad.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}

/// #10480 case 2: one ring, helix winding against the cut, lead-out 0.5,
/// both ways of the cut, 64 start rays x 64 exit rays.
#[test]
fn one_ring_helix_against_cut_all_start_and_exit_rays_generate() {
    let mut bad = Vec::new();
    for climb in [true, false] {
        let mut p = params(1.5, climb);
        p.entry = Entry3D::Helix;
        p.helix_radius = 0.5;
        p.links.approach.helix_cw = climb;
        p.links.approach.lead_out = Some(Lead::Perpendicular { length: 0.5 });
        for s in 0..64 {
            let from = 8.0 * f64::from(s) * STEP;
            for e in 0..64 {
                let to = 8.0 * f64::from(e) * STEP;
                let what = format!("climb {climb} from {from:.2} to {to:.2}");
                match way(&p, Some(from), to) {
                    Ok(t) => {
                        if !verify_crossed_pairs(&t, 0.01).is_empty() {
                            bad.push(format!("{what}: crosses"));
                            continue;
                        }
                        let end = last_feed(&t);
                        if (off(end.x, end.y) - 1.0).abs() > 1e-5 {
                            bad.push(format!("{what}: ends at r={:.4}, want 1.0", off(end.x, end.y)));
                        }
                        if !near(angle(end.x, end.y), to, 0.5) {
                            bad.push(format!("{what}: ends at {:.2} deg", angle(end.x, end.y)));
                        }
                    }
                    Err(err) => bad.push(format!("{what}: {err}")),
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} failures:\n{}", bad.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}

/// #10480 case 3: multi-ring, Inside first, lead-outs 1.95..1.99 with
/// stepover 2.0, start ray 90 deg, 64 exit rays. Each job posts without a
/// wall-ring plunge, or is refused naming the exit point.
#[test]
fn multi_ring_lead_out_near_stepover_never_plunges_on_wall() {
    let (mut made, mut refused) = (0, 0);
    for climb in [true, false] {
        for length in [1.95, 1.96, 1.97, 1.98, 1.99] {
            let mut p = params(7.0, climb);
            p.links.approach.lead_out = Some(Lead::Perpendicular { length });
            for k in 0..64 {
                let to = 8.0 * f64::from(k) * STEP;
                let what = format!("climb {climb} lead {length} to {to:.2}");
                match way(&p, Some(90.0), to) {
                    Ok(t) => {
                        assert!(verify_crossed_pairs(&t, 0.01).is_empty(), "{what}: crosses");
                        assert_eq!(downs_on_the_wall(&t, 7.0), 0, "{what}: plunge on wall");
                        assert!((off(last_feed(&t).x, last_feed(&t).y) - (7.0 - length)).abs() < 1e-5, "{what}");
                        made += 1;
                    }
                    Err(e) => {
                        assert!(e.to_string().contains("the exit point ("), "{what}: {e}");
                        refused += 1;
                    }
                }
            }
        }
    }
    assert!(made > 0 && refused > 0, "made {made}, refused {refused}");
}

/// #10480 case 4: two rings, Inside first, 6 mm cutter, ring radius 3 mm,
/// stepover 2, no lead-out, helix radius 2.5 with the cut and Plunge, both
/// ways of the cut, 128 exit rays.
#[test]
fn two_rings_entry_in_way_never_plunges_on_wall() {
    let (mut made, mut refused) = (0, 0);
    for entry in [Entry3D::Helix, Entry3D::Plunge] {
        for climb in [true, false] {
            let mut p = params(3.0, climb);
            p.entry = entry;
            p.helix_radius = 2.5;
            p.links.approach.helix_cw = !climb;
            for k in 0..128 {
                let to = 4.0 * f64::from(k) * STEP;
                let what = format!("{entry:?} climb {climb} to {to:.2}");
                match way(&p, Some(0.0), to) {
                    Ok(t) => {
                        assert!(verify_crossed_pairs(&t, 0.01).is_empty(), "{what}: crosses");
                        assert_eq!(downs_on_the_wall(&t, 3.0), 0, "{what}: plunge on wall");
                        made += 1;
                    }
                    Err(e) => {
                        assert!(e.to_string().contains("the exit point ("), "{what}: {e}");
                        refused += 1;
                    }
                }
            }
        }
    }
    assert!(made > 0 && refused > 0, "made {made}, refused {refused}");
}

/// #10480 note 1: Inside first with stepover under 0.05 mm refuses
/// non-opposite exit rays when paired with a start point, while an exit
/// point alone still posts.
#[test]
fn stepover_under_min_gap_refuses_non_opposite_exit_only_with_start() {
    // 26 rings (rc = 1.04, stepover = 0.04): the last ring naturally sits on
    // the ray opposite the first ring's start (180 deg).
    let mut p = params(1.04, true);
    p.stepover = 0.04;
    let alone = way(&p, None, 90.0).expect("exit alone still posts");
    assert!(verify_crossed_pairs(&alone, 0.01).is_empty());
    let both = way(&p, Some(0.0), 90.0).expect_err("non-opposite ray with tiny stepover is refused");
    assert!(both.to_string().contains("the exit point ("), "{both}");
    let opp = way(&p, Some(0.0), 180.0).expect("opposite ray uses plain half circle");
    assert!(verify_crossed_pairs(&opp, 0.01).is_empty());
}

/// #10480 note 2: Outside first with uncut stock left in the middle
/// (6 mm cutter, ring radius 3.9, stepover 2, entry Plunge, start ray 90 deg)
/// makes every exit ray without crossings.
#[test]
fn outside_first_with_uncut_middle_makes_each_exit_ray() {
    for climb in [true, false] {
        let mut p = params(3.9, climb);
        p.pass_start = PassStart::Outside;
        for k in 0..128 {
            let to = 4.0 * f64::from(k) * STEP;
            let t = way(&p, Some(90.0), to).unwrap_or_else(|e| panic!("climb {climb} to {to:.2}: {e}"));
            assert!(verify_crossed_pairs(&t, 0.01).is_empty(), "climb {climb} to {to:.2}: crosses");
        }
    }
}
