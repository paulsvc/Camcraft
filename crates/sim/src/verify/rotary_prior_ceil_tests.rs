//! Regression pins for #10555 review `8312542150`: per-cell upper bounds
//! (`ceil[k]`) on stepped/flanged, box, cross-axis `RoundBar`, and open mesh
//! stock, plus degenerate `m.axis`, direct-API special cutters, and tangential
//! `hull_dist`.
//!
//! Provenance: our own cylindrical/box fixtures; no vendor material.

use super::*;
use crate::cl::{angles_to_axis, Move, MoveKind, Toolpath};
use crate::geometry::Triangle;
use crate::verify::probe::Cutter;
use crate::verify::rotary::{rotary_hits_after, RotaryAxis, RotaryLaw};
use crate::verify::rotary_prior::{carve_all, PriorRotaryCut};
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

/// Closed stepped bar along X in [x0, x2], radius r1 for x < x1 and r2 for x >= x1.
fn stepped_bar(x0: f64, x1: f64, x2: f64, r1: f64, r2: f64, sides: usize) -> Vec<Triangle> {
    let ring = |x: f64, r: f64, k: usize| {
        let (s, c) = (std::f64::consts::TAU * (k % sides) as f64 / sides as f64 + std::f64::consts::PI / sides as f64).sin_cos();
        Point3::new(x, r * c, r * s)
    };
    let mut tris = Vec::new();
    for k in 0..sides {
        let (a0, a1) = (ring(x0, r1, k), ring(x0, r1, k + 1));
        let (b0, b1) = (ring(x1, r1, k), ring(x1, r1, k + 1));
        let (c0, c1) = (ring(x1, r2, k), ring(x1, r2, k + 1));
        let (d0, d1) = (ring(x2, r2, k), ring(x2, r2, k + 1));
        tris.push(Triangle::new(Point3::new(x0, 0.0, 0.0), a1, a0));
        tris.extend([Triangle::new(a0, a1, b1), Triangle::new(a0, b1, b0)]);
        tris.extend([Triangle::new(b0, b1, c1), Triangle::new(b0, c1, c0)]);
        tris.extend([Triangle::new(c0, c1, d1), Triangle::new(c0, d1, d0)]);
        tris.push(Triangle::new(Point3::new(x2, 0.0, 0.0), d0, d1));
    }
    tris
}

/// Closed axis-aligned box along X in [-len/2, len/2], Y/Z in [-half, half].
fn box_mesh(len: f64, half: f64) -> Vec<Triangle> {
    let hx = 0.5 * len;
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let quad = |a: Point3, b: Point3, c: Point3, d: Point3| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    [
        quad(p(-hx, -half, -half), p(-hx, -half, half), p(-hx, half, half), p(-hx, half, -half)),
        quad(p(hx, -half, -half), p(hx, half, -half), p(hx, half, half), p(hx, -half, half)),
        quad(p(-hx, -half, -half), p(hx, -half, -half), p(hx, -half, half), p(-hx, -half, half)),
        quad(p(-hx, half, -half), p(-hx, half, half), p(hx, half, half), p(hx, half, -half)),
        quad(p(-hx, -half, -half), p(-hx, half, -half), p(hx, half, -half), p(hx, -half, -half)),
        quad(p(-hx, -half, half), p(hx, -half, half), p(hx, half, half), p(-hx, half, half)),
    ]
    .into_iter()
    .flatten()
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

fn mv(kind: MoveKind, from: Point3, to: Point3, axis: [f64; 3]) -> Move {
    Move { kind, from, to, feed: (kind != MoveKind::Rapid).then_some(300.0), arc: None, axis: Some(axis), rotary: None }
}

fn rot_x(p: Point3, deg: f64) -> Point3 {
    let (s, c) = deg.to_radians().sin_cos();
    Point3::new(p.x, p.y * c - p.z * s, p.y * s + p.z * c)
}

fn rot_x_v(v: [f64; 3], deg: f64) -> [f64; 3] {
    let p = rot_x(Point3::new(v[0], v[1], v[2]), deg);
    [p.x, p.y, p.z]
}

#[test]
fn stepped_flange_and_open_mesh_keep_cell_upper_bounds_8312542150() {
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.1 };
    let part = bar(3.0, 20.0);
    let step_stock = stepped_bar(-10.0, -0.120, 10.0, 8.0, 20.0, 32);
    assert!(closed(&step_stock), "fixture stepped bar must be closed");
    let fin_c = cutter(3.0, 3.0, 2.0, 3.0, 20.0, 8.0);
    let finish = Toolpath {
        moves: vec![mv(MoveKind::Feed, Point3::new(-3.005, 0.0, 5.0), Point3::new(-3.005, 0.0, 5.0), [0.0, 0.0, 1.0])],
        ..Toolpath::default()
    };

    // 4-axis radial reduced-shank rough (D=8 flat, fl=5.0, shank_r=2.0).
    let rough_4ax = cutter(4.0, 0.0, 5.0, 2.0, 20.0, 8.0);
    let mut m_4ax = Vec::new();
    for deg in (-45..=45).step_by(2) {
        let a = rot_x_v([0.0, 0.0, 1.0], deg as f64);
        let p0 = rot_x(Point3::new(-8.0, 0.0, 3.2), deg as f64);
        let p1 = rot_x(Point3::new(-3.96, 0.0, 3.2), deg as f64);
        m_4ax.push(mv(MoveKind::Rapid, rot_x(Point3::new(-8.0, 0.0, 25.0), deg as f64), p0, a));
        m_4ax.push(mv(MoveKind::Feed, p0, p1, a));
    }
    let hit_4ax = rotary_hits_after(&finish, &ax, (Some(&step_stock), None), &part, &fin_c, &law, &[PriorRotaryCut { moves: &m_4ax, cutter: &rough_4ax, margin: 0.03 }]);
    assert!(matches!(hit_4ax.as_slice(), [Warning::ShankHit { part: false, .. }]), "stepped 4-axis must hold flange cell: {hit_4ax:?}");

    // 5-axis tilted full-shank rough (D=8 flat, fl=14.0, shank_r=4.0, B=-30 deg).
    let rough_5ax = cutter(4.0, 0.0, 14.0, 4.0, 20.0, 8.0);
    let tilt = angles_to_axis([0.0, -30.0, 0.0]).expect("axis");
    let (p_start, p_end) = (Point3::new(-8.0, 0.0, 3.5), Point3::new(-1.9572, 0.0, 3.5));
    let m_5ax = [mv(MoveKind::Rapid, Point3::new(-8.0, 0.0, 25.0), p_start, tilt), mv(MoveKind::Feed, p_start, p_end, tilt)];
    let hit_5ax = rotary_hits_after(&finish, &ax, (Some(&step_stock), None), &part, &fin_c, &law, &[PriorRotaryCut { moves: &m_5ax, cutter: &rough_5ax, margin: 0.03 }]);
    assert!(matches!(hit_5ax.as_slice(), [Warning::ShankHit { part: false, .. }]), "stepped 5-axis must hold flange cell: {hit_5ax:?}");

    // Open mesh stock must fail closed (never carve).
    let open_stock = step_stock[..step_stock.len() - 1].to_vec();
    let hit_open = rotary_hits_after(&finish, &ax, (Some(&open_stock), None), &part, &fin_c, &law, &[PriorRotaryCut { moves: &m_4ax, cutter: &rough_4ax, margin: 0.03 }]);
    assert!(matches!(hit_open.as_slice(), [Warning::ShankHit { part: false, .. }]), "open mesh must fail closed: {hit_open:?}");
}

#[test]
fn cross_axis_round_and_box_corner_keep_cell_upper_bounds_8312542150() {
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };

    // Cross-axis declared RoundBar (R=10, L=16 along Z, rotary axis X):
    // cell iv=79 (x in [9.75, 10.00], center 9.875, -Y) has M_0=1.576 vs true max 2.222.
    let cross_stock: Vec<Triangle> = bar(10.0, 16.0).iter().map(|t| Triangle::new(Point3::new(t.a.z, t.a.y, t.a.x), Point3::new(t.b.z, t.b.y, t.b.x), Point3::new(t.c.z, t.c.y, t.c.x))).collect();
    let cross_round = RoundBar::of(&cross_stock);
    assert!(cross_round.is_some());
    let cross_part = bar(0.5, 16.0);
    let rough_cross = cutter(4.0, 0.0, 1.50, 1.0, 20.0, 8.0);
    let a_ny = [0.0, -1.0, 0.0];
    let pc = Point3::new(12.0, -0.40, 0.0);
    let m_cross = [mv(MoveKind::Rapid, Point3::new(12.0, -12.0, 0.0), pc, a_ny), mv(MoveKind::Feed, pc, pc, a_ny)];
    let mut fc = Field::build(&ax, Some(&cross_stock), cross_round, &cross_part, 0.25).expect("cross field");
    let (_, _, nvc, _, nthc) = fc.slab_grid();
    let ivc = nvc - 1;
    let jc = (0..nthc).min_by(|&a, &b| fc.ray(ivc, a).1[1].total_cmp(&fc.ray(ivc, b).1[1])).expect("-Y cell");
    let (mc_before, _) = fc.cell_mp(ivc, jc);
    carve_all(&mut fc, (Some(&cross_stock), cross_round), &cross_part, &[PriorRotaryCut { moves: &m_cross, cutter: &rough_cross, margin: 0.03 }], 0.25);
    let (mc_after, _) = fc.cell_mp(ivc, jc);
    assert!((mc_after - mc_before).abs() < 1e-12, "cross-axis cell ({ivc}, {jc}) must not carve: before={mc_before}, after={mc_after}");

    // Box stock (20x20 along X): pick cell near 44 deg from +Y (M_0*bulge < flute_top < true cell max).
    let box_stock = box_mesh(16.0, 10.0);
    assert!(closed(&box_stock), "fixture box must be closed");
    let part = bar(3.0, 16.0);
    let mut f = Field::build(&ax, Some(&box_stock), None, &part, 0.25).expect("box field");
    let (_, _, _, dth, nth) = f.slab_grid();
    let bulge = 1.0 / (0.5 * dth + 1e-9).cos();
    let j = (0..nth)
        .find(|&col| {
            let (_, d) = f.ray(32, col);
            let phi = d[2].atan2(d[1]).to_degrees();
            (43.5..44.5).contains(&phi)
        })
        .expect("44 deg cell");
    let iv = 32;
    let (m_before, _) = f.cell_mp(iv, j);
    let (ray_o, dir) = f.ray(iv, j);
    // True box corner radius at cell boundary exceeds M_0 * bulge.
    let flute_top = m_before * bulge + 0.05;
    let tip = add_s(ray_o, dir, flute_top - 9.97);
    let rough_box = cutter(4.0, 0.0, 10.0, 1.0, 20.0, 8.0);
    let m_box = [
        mv(MoveKind::Rapid, Point3::new(ray_o[0], 20.0 * dir[1], 20.0 * dir[2]), Point3::new(tip[0], tip[1], tip[2]), dir),
        mv(MoveKind::Feed, Point3::new(tip[0], tip[1], tip[2]), Point3::new(tip[0], tip[1], tip[2]), dir),
    ];
    carve_all(&mut f, (Some(&box_stock), None), &part, &[PriorRotaryCut { moves: &m_box, cutter: &rough_box, margin: 0.03 }], 0.25);
    let (m_after, _) = f.cell_mp(iv, j);
    assert!((m_after - m_before).abs() < 1e-12, "box corner cell {j} must not carve: before={m_before}, after={m_after}, flute_top={flute_top}");
}

#[test]
fn degenerate_axis_special_cutters_and_hull_dist_edge_cases() {
    use camcraft_tools::form_mill::{settle, FormPreset, FormSpec};
    use camcraft_tools::tools::ToolKind;
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.1 };
    let (stock, part) = (bar(10.0, 16.0), bar(5.0, 16.0));
    let round = RoundBar::of(&stock);
    let a = [0.0, 0.0, 1.0];
    let fin_c = cutter(3.0, 3.0, 2.5, 3.0, 60.0, 8.0);
    let finish = Toolpath { moves: vec![mv(MoveKind::Feed, Point3::new(-2.0, 0.0, 6.0), Point3::new(2.0, 0.0, 6.0), a)], ..Toolpath::default() };
    let wide = cutter(4.0, 4.0, 20.0, 4.0, 60.0, 8.0);
    let ok = [mv(MoveKind::Rapid, Point3::new(-4.0, 0.0, 26.0), Point3::new(-4.0, 0.0, 6.0), a), mv(MoveKind::Feed, Point3::new(-4.0, 0.0, 6.0), Point3::new(4.0, 0.0, 6.0), a)];
    let run = |moves: &[Move], c: &Cutter| rotary_hits_after(&finish, &ax, (Some(&stock), round), &part, &fin_c, &law, &[PriorRotaryCut { moves, cutter: c, margin: 0.03 }]);
    assert!(run(&ok, &wide).is_empty(), "control must clear");

    // Degenerate zero / NaN m.axis must NOT fall back to held pose and sweep.
    for bad in [[0.0, 0.0, 0.0], [f64::NAN, 0.0, 1.0]] {
        let m = [mv(MoveKind::Rapid, Point3::new(-4.0, 0.0, 26.0), Point3::new(-4.0, 0.0, 6.0), a), mv(MoveKind::Feed, Point3::new(-4.0, 0.0, 6.0), Point3::new(4.0, 0.0, 6.0), bad)];
        assert!(!run(&m, &wide).is_empty(), "bad axis {bad:?} must not sweep");
    }

    // Non-convex / undercut / pilot cutters must fail closed in direct sim API.
    let mut with_pilot = wide;
    with_pilot.pilot = Some((1.0, 2.0));
    assert!(!run(&ok, &with_pilot).is_empty(), "pilot cutter must fail closed");
    let lolli = camcraft_tools::undercut::cutter(ToolKind::Lollipop, 8.0, 6.0, 3.0, 20.0, 0.0);
    let lolli_c = Cutter::of(&lolli);
    assert!(lolli_c.undercut.is_some());
    assert!(!run(&ok, &lolli_c).is_empty(), "undercut cutter must fail closed");
    let mut form = camcraft_tools::undercut::cutter(ToolKind::FormMill, 1.0, 1.0, 12.7, 30.0, 0.0);
    form.form = Some(FormSpec::from_preset(FormPreset::Roundover { radius: 6.35, pilot_radius: 3.0, height: 9.5 }, 3.0).expect("preset"));
    settle(&mut form);
    let form_c = Cutter::of(&form);
    assert!(form_c.outline.is_some());
    assert!(!run(&ok, &form_c).is_empty(), "outline cutter must fail closed");

    // Non-safety: tangential hull_dist must check all vertex pairs (not diagonals only).
    let d = hull_dist(&[(-10.0, 5.0), (-10.0, 6.0), (10.0, 5.0), (10.0, 6.0)]);
    assert!((d - 5.0).abs() < 1e-12, "tangential hull_dist must be 5.0, got {d}");
}
