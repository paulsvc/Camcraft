//! Unit pins for `verify::rotary_prior` (#9989): whole-cell convex slab
//! carving, endpoints-only rule for turning/unposed/disconnected moves,
//! margin enforcement, and every concrete counterexample from #10555 review
//! (8309782445, 8310522428, and 8312542150).
//!
//! Provenance: our own cylindrical bar fixtures; no vendor material.

use super::*;
use crate::cl::{angles_to_axis, ArcMove, ArcPlane, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Triangle;
use crate::verify::probe::Cutter;
use crate::verify::rotary::{rotary_hits_after, RotaryAxis, RotaryLaw};
use crate::verify::{RoundBar, Warning};

fn bar(r: f64, len: f64) -> Vec<Triangle> {
    let at = |p: Point3| {
        let (s, c) = (std::f64::consts::PI / 32.0).sin_cos();
        Point3::new(p.z - 0.5 * len, p.x * c - p.y * s, p.x * s + p.y * c)
    };
    crate::geometry::cylinder(2.0 * r, len, 32)
        .facets
        .iter()
        .map(|t| Triangle::new(at(t.a), at(t.b), at(t.c)))
        .collect()
}

fn cutter(r: f64, corner_r: f64, fl: f64, shank_r: f64, shank_len: f64, holder_r: f64) -> Cutter {
    Cutter {
        radius: r,
        corner_r,
        tip_angle: 0.0,
        flute_len: fl,
        shank_radius: shank_r,
        shank_len,
        holder_radius: holder_r,
        holder_len: 20.0,
        body: None,
        neck: None,
        undercut: None,
        pilot: None,
        outline: None,
    }
}

fn ball(flute: f64) -> Cutter {
    cutter(3.0, 3.0, flute, 3.0, 60.0, 8.0)
}

fn mv(kind: MoveKind, from: Point3, to: Point3, axis: [f64; 3]) -> Move {
    Move { kind, from, to, feed: (kind != MoveKind::Rapid).then_some(300.0), arc: None, axis: Some(axis), rotary: None }
}

fn approach(to: Point3, axis: [f64; 3]) -> Move {
    mv(MoveKind::Rapid, Point3::new(to.x, to.y, to.z + 20.0), to, axis)
}

fn ax_ab(a: f64, b: f64) -> [f64; 3] {
    angles_to_axis([a, b, 0.0]).expect("axis")
}

fn feed_x(x0: f64, x1: f64, z: f64) -> [Move; 2] {
    let a = [0.0, 0.0, 1.0];
    let p0 = Point3::new(x0, 0.0, z);
    [approach(p0, a), mv(MoveKind::Feed, p0, Point3::new(x1, 0.0, z), a)]
}

fn rot_x(p: Point3, deg: f64) -> Point3 {
    let (s, c) = deg.to_radians().sin_cos();
    Point3::new(p.x, p.y * c - p.z * s, p.y * s + p.z * c)
}

fn rot_x_v(v: [f64; 3], deg: f64) -> [f64; 3] {
    let p = rot_x(Point3::new(v[0], v[1], v[2]), deg);
    [p.x, p.y, p.z]
}

fn judge_bar(stock_r: f64, part_r: f64, len: f64, finish: &[Move], fin_c: &Cutter, priors: &[PriorRotaryCut<'_>]) -> Vec<Warning> {
    let (stock, part) = (bar(stock_r, len), bar(part_r, len));
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.1 };
    let round = RoundBar::of(&stock);
    rotary_hits_after(&Toolpath { moves: finish.to_vec(), ..Toolpath::default() }, &ax, (Some(&stock), round), &part, fin_c, &law, priors)
}

fn judge(finish: &[Move], priors: &[PriorRotaryCut<'_>]) -> Vec<Warning> {
    judge_bar(10.0, 5.0, 16.0, finish, &ball(2.5), priors)
}

#[test]
fn prior_rough_clears_shank_hit_only_where_rough_actually_cut() {
    let finish_in = feed_x(-2.0, 2.0, 6.0);
    let finish_out = feed_x(-6.0, 6.0, 6.0);
    let rough_moves = feed_x(-4.0, 4.0, 6.0);
    let wide = cutter(4.0, 4.0, 20.0, 4.0, 60.0, 8.0);
    assert!(matches!(judge(&finish_in[1..], &[]).as_slice(), [Warning::ShankHit { part: false, .. }]));
    // Wide rough clearing x in [-4, 4] clears the finish shank inside [-2, 2].
    assert_eq!(judge(&finish_in[1..], &[PriorRotaryCut { moves: &rough_moves, cutter: &wide, margin: 0.03 }]), vec![]);
    // Finish extending past x=4 meets uncut R 10 stock and stays refused.
    assert!(matches!(judge(&finish_out[1..], &[PriorRotaryCut { moves: &rough_moves, cutter: &wide, margin: 0.03 }]).as_slice(), [Warning::ShankHit { part: false, .. }]));
    // Margin check: finish radius 3.0 + cell corner must NOT be cleared by a 3.02 mm rough with 0.03 margin (kills M1).
    let tight_rough = cutter(3.02, 3.02, 20.0, 3.02, 60.0, 8.0);
    assert!(!judge(&finish_in[1..], &[PriorRotaryCut { moves: &rough_moves, cutter: &tight_rough, margin: 0.03 }]).is_empty(), "margin must hold tight rough");
    // Same-width rough stays held.
    assert!(!judge(&finish_in[1..], &[PriorRotaryCut { moves: &rough_moves, cutter: &ball(20.0), margin: 0.03 }]).is_empty());
}

#[test]
fn prior_margin_rapids_arcs_rotary_and_invalid_margin_stay_conservative() {
    // Use a WIDE rough (r=4.0) so every guard test genuinely fails if removed (S1: kills M2, M6).
    let finish = [feed_x(-2.0, 2.0, 6.0)[1]];
    let wide = cutter(4.0, 4.0, 20.0, 4.0, 60.0, 8.0);
    let ok_rough = feed_x(-4.0, 4.0, 6.0);
    assert_eq!(judge(&finish, &[PriorRotaryCut { moves: &ok_rough, cutter: &wide, margin: 0.03 }]), vec![], "control must clear");

    // Rapid move never carves stock (kills M2).
    let mut rapid = ok_rough;
    rapid[1].kind = MoveKind::Rapid;
    assert!(!judge(&finish, &[PriorRotaryCut { moves: &rapid, cutter: &wide, margin: 0.03 }]).is_empty(), "rapid must not carve");

    // Arc move is skipped (kills M6).
    let mut arc = ok_rough;
    arc[1].arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
    assert!(!judge(&finish, &[PriorRotaryCut { moves: &arc, cutter: &wide, margin: 0.03 }]).is_empty(), "arc must not carve");

    // C-axis move is skipped (kills M6).
    let mut rot = ok_rough;
    rot[1].rotary = Some(15.0);
    assert!(!judge(&finish, &[PriorRotaryCut { moves: &rot, cutter: &wide, margin: 0.03 }]).is_empty(), "C-axis move must not carve");

    // Invalid (negative / NaN) margin skips the prior cut.
    assert!(!judge(&finish, &[PriorRotaryCut { moves: &ok_rough, cutter: &wide, margin: -0.01 }]).is_empty());
    assert!(!judge(&finish, &[PriorRotaryCut { moves: &ok_rough, cutter: &wide, margin: f64::NAN }]).is_empty());

    // Disconnected jump and unposed-to-posed first move must NOT sweep.
    let a = [0.0, 0.0, 1.0];
    let disconnected = [
        mv(MoveKind::Rapid, Point3::new(-4.0, 0.0, 26.0), Point3::new(-4.0, 0.0, 16.0), a),
        mv(MoveKind::Feed, Point3::new(-4.0, 0.0, 6.0), Point3::new(4.0, 0.0, 6.0), a),
    ];
    assert!(!judge(&finish, &[PriorRotaryCut { moves: &disconnected, cutter: &wide, margin: 0.03 }]).is_empty(), "disconnected move must not sweep");
    assert!(!judge(&finish, &[PriorRotaryCut { moves: &ok_rough[1..], cutter: &wide, margin: 0.03 }]).is_empty(), "first posed move must not sweep");
}

#[test]
fn counterexample_1a_axial_full_height_fin_stays_held_and_control_clears() {
    let rough_c = cutter(3.0, 0.0, 20.0, 3.0, 60.0, 8.0);
    let fin_c = cutter(3.0, 3.0, 3.0, 3.0, 2.0, 6.0);
    let make_rough = |inner: f64| {
        let mut moves = Vec::new();
        for deg in (-60..=60).step_by(2) {
            let ax = rot_x_v([0.0, 0.0, 1.0], deg as f64);
            for &x in &[-7.5, -5.0, -inner, inner, 5.0, 7.5] {
                let p0 = rot_x(Point3::new(x, 0.0, 5.5), deg as f64);
                moves.push(mv(MoveKind::Rapid, rot_x(Point3::new(x, 0.0, 18.0), deg as f64), p0, ax));
                moves.push(mv(MoveKind::Feed, p0, p0, ax));
            }
        }
        moves
    };
    let fin_radial = [mv(MoveKind::Feed, Point3::new(-0.5, 0.0, 5.5), Point3::new(0.5, 0.0, 5.5), [0.0, 0.0, 1.0])];
    let fin_rapid = [mv(MoveKind::Rapid, Point3::new(-0.5, 0.0, 7.0), Point3::new(0.5, 0.0, 7.0), [0.0, 0.0, 1.0])];
    let tilt_ax = ax_ab(0.0, 25.0);
    let fin_tilt = [mv(MoveKind::Feed, Point3::new(-2.0, 0.0, 5.5), Point3::new(-1.8, 0.0, 5.5), tilt_ax)];
    // Fin 0.170 mm thick at x=0 (passes at +-3.085): radial, tilted, and rapid MUST stay refused.
    let fin_moves = make_rough(3.085);
    let p_fin = [PriorRotaryCut { moves: &fin_moves, cutter: &rough_c, margin: 0.03 }];
    assert!(matches!(judge_bar(12.0, 5.0, 16.0, &fin_radial, &fin_c, &p_fin).as_slice(), [Warning::ShankHit { .. }]), "1a radial shank hit");
    assert!(matches!(judge_bar(12.0, 5.0, 16.0, &fin_tilt, &fin_c, &p_fin).as_slice(), [Warning::ShankHit { .. }]), "1a tilted shank hit");
    assert!(matches!(judge_bar(12.0, 5.0, 16.0, &fin_rapid, &fin_c, &p_fin).as_slice(), [Warning::RapidInStock { .. }]), "1a rapid in fin");
    // Control: overlapping passes at +-2.9 leave no fin (single wide pass covering x=0).
    let mut ctl = Vec::new();
    for deg in (-60..=60).step_by(2) {
        let ax = rot_x_v([0.0, 0.0, 1.0], deg as f64);
        let p0 = rot_x(Point3::new(-7.5, 0.0, 5.5), deg as f64);
        let p1 = rot_x(Point3::new(7.5, 0.0, 5.5), deg as f64);
        ctl.push(mv(MoveKind::Rapid, rot_x(Point3::new(-7.5, 0.0, 18.0), deg as f64), p0, ax));
        ctl.push(mv(MoveKind::Feed, p0, p1, ax));
    }
    assert_eq!(judge_bar(12.0, 5.0, 16.0, &fin_radial, &fin_c, &[PriorRotaryCut { moves: &ctl, cutter: &rough_c, margin: 0.03 }]), vec![], "1a control clears");
}

#[test]
fn counterexamples_1b_1c_1d_wedges_and_cusps_stay_held() {
    // 1b: angular radial-divergence wedge on R=20 bar, D=6 ball passes at 2*phi = 17.780 deg.
    let rough_b6 = cutter(3.0, 3.0, 20.0, 3.0, 60.0, 8.0);
    let mut m1b = Vec::new();
    for &deg in &[-8.89_f64, 8.89_f64] {
        let ax = rot_x_v([0.0, 0.0, 1.0], deg - 0.1789);
        let p0 = rot_x(Point3::new(-4.0, 0.0, 5.5), deg - 0.1789);
        let p1 = rot_x(Point3::new(4.0, 0.0, 5.5), deg - 0.1789);
        m1b.push(mv(MoveKind::Rapid, rot_x(Point3::new(-4.0, 0.0, 25.0), deg - 0.1789), p0, ax));
        m1b.push(mv(MoveKind::Feed, p0, p1, ax));
    }
    let fin_1b = cutter(3.0, 3.0, 3.0, 3.0, 14.0, 6.0);
    let f1b = [mv(MoveKind::Feed, Point3::new(-1.0, 0.0, 5.5), Point3::new(1.0, 0.0, 5.5), rot_x_v([0.0, 0.0, 1.0], -0.1789))];
    assert!(!judge_bar(20.0, 5.0, 16.0, &f1b, &fin_1b, &[PriorRotaryCut { moves: &m1b, cutter: &rough_b6, margin: 0.03 }]).is_empty(), "1b divergence wedge");

    // 1c: ball-nose cusp with stepover 5.70 and 5.95 mm straddling x=0 on R=12 bar.
    for (s, fl) in [(5.70_f64, 2.334_f64), (5.95_f64, 2.679_f64)] {
        let mut m1c = Vec::new();
        for &x in &[-0.5 * s, 0.5 * s] {
            let p0 = Point3::new(x, 0.0, 6.0);
            m1c.push(approach(p0, [0.0, 0.0, 1.0]));
            m1c.push(mv(MoveKind::Feed, p0, p0, [0.0, 0.0, 1.0]));
        }
        let fin_1c = cutter(3.0, 3.0, fl, 3.0, 20.0, 6.0);
        let f1c = [mv(MoveKind::Feed, Point3::new(-0.2, 0.0, 5.5), Point3::new(0.2, 0.0, 5.5), [0.0, 0.0, 1.0])];
        assert!(!judge_bar(12.0, 5.0, 16.0, &f1c, &fin_1c, &[PriorRotaryCut { moves: &m1c, cutter: &rough_b6, margin: 0.03 }]).is_empty(), "1c cusp s={s}");
    }

    // 1d: oppositely tilted rough cuts (B = +-20 deg) leaving a V-wedge on R=15 bar.
    let rough_f8 = cutter(4.0, 0.0, 25.0, 4.0, 60.0, 8.0);
    let mut m1d = Vec::new();
    for (x, b) in [(-0.891_f64, -20.0_f64), (0.891_f64, 20.0_f64)] {
        let ax = ax_ab(0.0, b);
        let p0 = Point3::new(x, -2.0, 5.5);
        let p1 = Point3::new(x, 2.0, 5.5);
        m1d.push(mv(MoveKind::Rapid, Point3::new(x, -2.0, 25.0), p0, ax));
        m1d.push(mv(MoveKind::Feed, p0, p1, ax));
    }
    let fin_1d = cutter(3.0, 3.0, 3.0, 3.0, 6.0, 10.0);
    let f1d = [mv(MoveKind::Feed, Point3::new(-1.0, 0.0, 5.5), Point3::new(1.0, 0.0, 5.5), [0.0, 0.0, 1.0])];
    assert!(!judge_bar(15.0, 5.0, 16.0, &f1d, &fin_1d, &[PriorRotaryCut { moves: &m1d, cutter: &rough_f8, margin: 0.03 }]).is_empty(), "1d tilted V-wedge");
}

#[test]
fn counterexample_2_turning_moves_and_tiny_corner_bull_stay_conservative() {
    // Case 2: lone-A rough turning 80 -> 100 deg at X=0, r_tip=0.01 (kills M5).
    // Finish D=2 ball at x=4.0 along -Y MUST stay refused (100% uncut stock).
    let rough_f6 = cutter(3.0, 0.0, 20.0, 3.0, 60.0, 8.0);
    let a0 = ax_ab(80.0, 0.0);
    let a1 = ax_ab(100.0, 0.0);
    let p0 = rot_x(Point3::new(0.0, 0.0, 0.01), 80.0);
    let p1 = rot_x(Point3::new(0.0, 0.0, 0.01), 100.0);
    let m2 = [mv(MoveKind::Rapid, rot_x(Point3::new(0.0, 0.0, 18.0), 80.0), p0, a0), mv(MoveKind::Feed, p0, p1, a1)];
    let fin_d2 = cutter(1.0, 1.0, 3.0, 1.0, 20.0, 1.5);
    let f2 = [mv(MoveKind::Feed, Point3::new(4.0, -9.0, 0.0), Point3::new(4.0, -9.0, 0.0), [0.0, -1.0, 0.0])];
    assert!(!judge_bar(15.0, 2.0, 20.0, &f2, &fin_d2, &[PriorRotaryCut { moves: &m2, cutter: &rough_f6, margin: 0.03 }]).is_empty(), "2 pole-flip turn must stay held");

    // Case 2b: -Z seam 350 deg move at r_tip=0.005 must NOT sweep across +Z.
    let s0 = ax_ab(0.0, 175.0);
    let s1 = ax_ab(0.0, -175.0);
    let mz = [mv(MoveKind::Rapid, Point3::new(0.0, 0.0, -18.0), Point3::new(0.0, 0.0, -0.005), s0), mv(MoveKind::Feed, Point3::new(0.0, 0.0, -0.005), Point3::new(0.0, 0.0, -0.005), s1)];
    let fz = [mv(MoveKind::Feed, Point3::new(0.0, 0.0, 9.0), Point3::new(0.0, 0.0, 9.0), [0.0, 0.0, 1.0])];
    assert!(!judge_bar(15.0, 2.0, 20.0, &fz, &fin_d2, &[PriorRotaryCut { moves: &mz, cutter: &rough_f6, margin: 0.03 }]).is_empty(), "2b -Z seam must not sweep +Z");

    // Tiny-corner BullNose (corner_r=0.005 < margin=0.03) must keep full 0.03 mm bottom margin.
    let tiny = cutter(3.0, 0.005, 10.0, 3.0, 60.0, 8.0);
    let ps = prior_shapes(&tiny.atoms(), Point3::ZERO, [0.0, 0.0, 1.0], 10.0, 0.0, 0.03);
    assert!(!ps.is_empty(), "tiny-corner bull keeps upper cylinder");
    for s in ps {
        assert!(s.foot([0.0, 0.0, 1.0]) >= 0.03 - 1e-12, "tiny-corner bull foot must stay >= margin (0.03), got {}", s.foot([0.0, 0.0, 1.0]));
    }
}
