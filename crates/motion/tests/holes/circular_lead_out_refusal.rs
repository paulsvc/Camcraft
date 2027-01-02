//! #10474: a flat Circular whose perpendicular lead-out is longer than the
//! stepover crosses an earlier ring at the same depth even when the crossing
//! lands on an arc endpoint. Every case (no point, start point alone, exit
//! point alone, both) is refused by name before post, naming the lead-out.
//! The one-ring helix case from the #10474 review comment is also checked:
//! an exit line through an arc endpoint of the helix link arc must not slip
//! past the planner.
//!
//! Provenance: our own tests over polar angle about a centre and exact
//! line-arc / ring intersection geometry; no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (circular, circular_picks,
//! circular_exit, circular_flat).

use camcraft_motion::cl::{MoveKind, Toolpath, text::to_text};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{CircularParams, CircularPicks, Lead, PassStart, circular, circular_picked};
use camcraft_motion::verify::verify_crossed_pairs;

const C: Point2 = Point2 { x: 2.0, y: 3.0 };

fn region() -> Region {
    let sq = |x, y| Point2::new(C.x + x, C.y + y);
    Region::new(vec![Loop::new(vec![sq(-20.0, -20.0), sq(20.0, -20.0), sq(20.0, 20.0), sq(-20.0, 20.0)]).unwrap()]).unwrap()
}

fn params(climb: bool, lead_out: Option<Lead>) -> CircularParams {
    let mut links = camcraft_motion::links::Links::PLANAR;
    links.approach.lead_out = lead_out;
    CircularParams {
        pass_start: PassStart::Inside,
        links,
        center: C,
        radius: 10.0,
        vault: false,
        bottom_z: 2.0,
        top_z: 10.0,
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        stepover: 2.0,
        stepdown: 8.0,
        clearance_z: 25.0,
        retract_z: None,
        feed: 500.0,
        plunge_feed: 250.0,
        climb,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
    }
}

fn on_ray(deg: f64, rho: f64) -> Point2 {
    let t = deg.to_radians();
    Point2::new(C.x + rho * t.cos(), C.y + rho * t.sin())
}

fn picks(start: Option<Point2>, exit: Option<Point2>) -> CircularPicks {
    CircularPicks { start, exit, z_unread: false }
}

/// Do a straight segment `a -> b` and an arc `(from -> to, center, ccw)`
/// strictly cross (excluding tangencies and shared endpoints)?
fn line_strictly_crosses_arc(a: Point2, b: Point2, from: Point2, to: Point2, center: Point2, ccw: bool) -> bool {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let r = (from.x - center.x).hypot(from.y - center.y);
    if !(len2 > 1e-24 && r > 1e-12 && len2.is_finite() && r.is_finite()) {
        return false;
    }
    let (fx, fy) = (a.x - center.x, a.y - center.y);
    let hb = fx * dx + fy * dy;
    let c = fx * fx + fy * fy - r * r;
    let disc = hb * hb - len2 * c;
    if !disc.is_finite() || disc <= 1e-18 * len2 * r * r {
        return false;
    }
    let root = disc.sqrt();
    let tau = std::f64::consts::TAU;
    let a0 = (from.y - center.y).atan2(from.x - center.x);
    let a1 = (to.y - center.y).atan2(to.x - center.x);
    let sweep = if ccw { (a1 - a0).rem_euclid(tau) } else { (a0 - a1).rem_euclid(tau) };
    let sweep = if sweep < 1e-12 { tau } else { sweep };
    let tol = (1e-9 / r).min(1e-6);
    for t in [(-hb - root) / len2, (-hb + root) / len2] {
        if !(t > 1e-9 && t < 1.0 - 1e-9) {
            continue;
        }
        let q = Point2::new(a.x + t * dx, a.y + t * dy);
        let aq = (q.y - center.y).atan2(q.x - center.x);
        let rel = if ccw { (aq - a0).rem_euclid(tau) } else { (a0 - aq).rem_euclid(tau) };
        if rel > tol && rel < sweep - tol {
            return true;
        }
    }
    false
}

fn any_line_crosses_any_arc(t: &Toolpath) -> Vec<(usize, usize)> {
    let mut hits = Vec::new();
    for (i, ml) in t.moves.iter().enumerate() {
        if ml.kind != MoveKind::Feed || ml.arc.is_some() || ml.from.z != ml.to.z {
            continue;
        }
        let a = Point2::new(ml.from.x, ml.from.y);
        let b = Point2::new(ml.to.x, ml.to.y);
        for (j, ma) in t.moves.iter().enumerate() {
            if i == j || ma.kind != MoveKind::Feed || ma.from.z != ma.to.z || ma.from.z != ml.from.z {
                continue;
            }
            let Some(arc) = ma.arc else { continue };
            if line_strictly_crosses_arc(a, b, Point2::new(ma.from.x, ma.from.y), Point2::new(ma.to.x, ma.to.y), arc.center, arc.ccw) {
                hits.push((i, j));
            }
        }
    }
    hits
}

/// #10474: with a 3 mm perpendicular lead-out and 2 mm stepover (Inside
/// first), the no-point job and all 24 start rays are refused by name,
/// naming the lead-out and stepover.
#[test]
fn start_rays_and_no_point_refuse_lead_out_over_stepover() {
    let p = params(true, Some(Lead::Perpendicular { length: 3.0 }));
    let mut bad = Vec::new();
    for case in [None].into_iter().chain((0..24).map(|k| Some(on_ray(15.0 * f64::from(k), 5.0)))) {
        let label = match case {
            None => "no point".to_string(),
            Some(q) => format!("start ({:.2}, {:.2})", q.x, q.y),
        };
        match circular_picked(&region(), &p, &picks(case, None)) {
            Ok(_) => bad.push(format!("{label}: accepted")),
            Err(e) => {
                let s = e.to_string();
                if !(s.contains("lead-out") && s.contains("stepover")) {
                    bad.push(format!("{label}: wrong refusal: {s}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} bad cases:\n{}", bad.len(), bad.join("\n"));
}

/// #10474 (mkinney comment): conventional, exit point alone at 0, 90, 180,
/// 270 degrees (and all 24 rays), with 2.5 mm perpendicular lead-out and
/// 2 mm stepover, must be refused by name naming the lead-out.
#[test]
fn exit_rays_including_cardinals_refuse_lead_out_over_stepover() {
    let p = params(false, Some(Lead::Perpendicular { length: 2.5 }));
    let mut bad = Vec::new();
    for k in 0..24 {
        let deg = 15.0 * f64::from(k);
        match circular_picked(&region(), &p, &picks(None, Some(on_ray(deg, 5.0)))) {
            Ok(_) => bad.push(format!("exit {deg}: accepted")),
            Err(e) => {
                let s = e.to_string();
                if !(s.contains("lead-out") && s.contains("stepover")) {
                    bad.push(format!("exit {deg}: wrong refusal: {s}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} bad cases:\n{}", bad.len(), bad.join("\n"));
}

/// #10474: a 1.5 mm lead-out (shorter than the 2 mm stepover) accepts all
/// 24 start rays and the no-point job without crossing.
#[test]
fn short_lead_out_accepts_all_start_rays_without_crossing() {
    let p = params(true, Some(Lead::Perpendicular { length: 1.5 }));
    for case in [None].into_iter().chain((0..24).map(|k| Some(on_ray(15.0 * f64::from(k), 5.0)))) {
        let t = circular_picked(&region(), &p, &picks(case, None)).expect("short lead-out is legal");
        assert!(verify_crossed_pairs(&t, 0.01).is_empty(), "verifier crossing for {case:?}");
        assert!(any_line_crosses_any_arc(&t).is_empty(), "analytic line-arc crossing for {case:?}");
    }
    // No pick agrees with plain `circular`.
    let plain = circular(&region(), &p).expect("plain short lead-out");
    let picked = circular_picked(&region(), &p, &CircularPicks::default()).expect("default picked short lead-out");
    assert_eq!(to_text(&plain).unwrap(), to_text(&picked).unwrap());
}

/// #10474 (mkinney comment): one ring (radius 4.5, tool 6, rc = 1.5),
/// entry Helix radius 0.5, helix_cw false, conventional, start 0, exit 90.
/// No planar feed line may cross an arc at the same depth (through an arc
/// endpoint or otherwise): the planner must take the bow or refuse by name.
#[test]
fn one_ring_helix_exit_line_does_not_cross_helix_link_arc() {
    for climb in [false, true] {
        let mut p = params(climb, None);
        p.radius = 4.5;
        p.entry = Entry3D::Helix;
        p.helix_radius = 0.5;
        p.links.approach.helix_cw = climb;
        for k in 0..24 {
            let deg = 15.0 * f64::from(k);
            let res = circular_picked(&region(), &p, &picks(Some(on_ray(0.0, 2.0)), Some(on_ray(deg, 2.0))));
            match res {
                Ok(t) => {
                    assert!(verify_crossed_pairs(&t, 0.01).is_empty(), "climb {climb} exit {deg}: verifier crossing");
                    let hits = any_line_crosses_any_arc(&t);
                    assert!(hits.is_empty(), "climb {climb} exit {deg}: line crosses arc at {hits:?}");
                }
                Err(e) => {
                    let s = e.to_string();
                    assert!(s.contains("exit point"), "climb {climb} exit {deg}: refusal must name exit point: {s}");
                }
            }
        }
    }
}
