//! #9989: earlier cutting operations conservatively carved out of the rotary
//! field before judging the current operation's shank, holder, and rapids.
//!
//! Matches the convex whole-cell slab proof of `rotary_ladder_carve` (#7511):
//! - Each earlier cutter is shrunk inward by `margin` on every free face
//!   ([`super::rotary_geom::prior_shapes`]).
//! - A cell `(iv, j)` is lowered from `M` to `m'` only when all 8 corners of
//!   the cell slab `[v_lo, v_hi] × [θ_lo, θ_hi] × [m', M / cos(dθ / 2)]` lie
//!   inside **one** straight non-turning swept prior motion. Two motions never
//!   join to prove one cell part, and cell-center rays never erase uncut fins.
//! - Everything else errs toward keeping stock:
//!   - rapids, non-finite moves, `arc` moves, and C-axis `rotary` moves carve
//!     nothing;
//!   - in a path that states a pose, nothing carves before the first pose;
//!   - any move that turns the tool (`!same_pose`), or does not start where
//!     the previous move ended (`m.from != at`), is NOT swept — only the tool
//!     standing still at its known ends counts.
//!
//! Provenance: our own composition over `rotary_field`, `rotary_geom`, and the
//! convexity rule of `rotary_ladder_carve`; no vendor source consulted.

use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;

use super::probe::Cutter;
use super::rotary_field::Field;
use super::rotary_geom::{add_s, dot, p3, prior_shapes, sub, unit, Shape, V3};

/// The least depth worth lowering a cell by (mm), matching `rotary_ladder_carve`.
const STEP: f64 = 1e-3;
/// Bisection halvings for a cell's new radius.
const HALVINGS: usize = 24;
/// Minimum pose difference to keep a second standing tool (unit vector distance, ~1°).
const APART_POSE: f64 = 0.02;
/// Two unit tool-axis vectors closer than this are treated as one pose.
const SAME_POSE: f64 = 1e-9;

/// One earlier cutting operation of the setup: its tip moves and its solid
/// milling cutter, shrunk by `margin` (mm) when carved into the rotary field.
pub struct PriorRotaryCut<'a> {
    pub moves: &'a [Move],
    pub cutter: &'a Cutter,
    /// Safety margin subtracted from every cutting face (mm), e.g.
    /// `3.0 * ARC_FIT_TOL` (0.03 mm). Non-finite or negative skips the cut.
    pub margin: f64,
}

/// Conservatively carve every valid move of `priors` into `f` using whole-cell
/// convex slab sweeps (one motion at a time).
pub(super) fn carve_all(f: &mut Field, priors: &[PriorRotaryCut<'_>], _step: f64) {
    let (_, _, nv, dth, nth) = f.slab_grid();
    if nv == 0 || nth == 0 {
        return;
    }
    let edges: Vec<[(f64, f64); 2]> = (0..nth)
        .map(|j| [j as f64 * dth - 1e-9, (j + 1) as f64 * dth + 1e-9].map(|th| th.sin_cos()))
        .collect();
    let bulge = 1.0 / (0.5 * dth + 1e-9).cos();
    for cut in priors {
        carve_one(f, cut, &edges, bulge);
    }
}

fn same_pose(a: V3, b: V3) -> bool {
    (a[0] - b[0]).abs().max((a[1] - b[1]).abs()).max((a[2] - b[2]).abs()) <= SAME_POSE
}

/// Narrows `t` to where `lo <= x - t*dx <= hi`; false when empty.
fn slab(t: &mut (f64, f64), x: f64, dx: f64, lo: f64, hi: f64) -> bool {
    if dx.abs() <= 1e-12 {
        return x >= lo && x <= hi;
    }
    let (p, q) = ((x - hi) / dx, (x - lo) / dx);
    *t = (t.0.max(p.min(q)), t.1.min(p.max(q)));
    t.0 <= t.1
}

/// Narrows `t` to where `|u - t*du| <= r`; false when empty.
fn disc(t: &mut (f64, f64), u: V3, du: V3, r: f64) -> bool {
    let (a, b, c) = (dot(du, du), dot(u, du), dot(u, u) - r * r);
    if a <= 1e-18 {
        return c <= 0.0;
    }
    let q = b * b - a * c;
    if q.is_nan() || q < 0.0 {
        return false;
    }
    let q = q.sqrt();
    *t = (t.0.max((b - q) / a), t.1.min((b + q) / a));
    t.0 <= t.1
}

/// Whether `p` lies inside the straight-line sweep of convex `s` by `d`.
fn shape_holds(s: &Shape, d: V3, p: V3) -> bool {
    let mut t = (0.0, 1.0);
    match *s {
        Shape::Cyl { p0, ax, len, r } => {
            let w = sub(p, p0);
            let (h, dh) = (dot(w, ax), dot(d, ax));
            let (u, du) = (add_s(w, ax, -h), add_s(d, ax, -dh));
            slab(&mut t, h, dh, 0.0, len) && disc(&mut t, u, du, r)
        }
        Shape::Sph { c, r } => disc(&mut t, sub(p, c), d, r),
        Shape::Nose { c, r, ax, top } => {
            let w = sub(p, c);
            let (h, dh) = (dot(w, ax), dot(d, ax));
            slab(&mut t, h, dh, f64::NEG_INFINITY, top) && disc(&mut t, w, d, r)
        }
    }
}

/// Extract straight non-turning motions `(from, to, unit_pose)` and known
/// standing endpoints from `moves`, matching `rotary_ladder_carve::motions`
/// (with `arc` and C-axis `rotary` moves carved as nothing).
fn motions(moves: &[Move], apart: f64) -> Vec<(V3, V3, V3)> {
    let mut out = Vec::new();
    let posed = moves.iter().any(|m| m.axis.is_some());
    let mut held: Option<V3> = (!posed).then_some([0.0, 0.0, 1.0]);
    let mut at: Option<Point3> = None;
    let mut last: Option<(V3, V3)> = None;
    let mut stand = |out: &mut Vec<(V3, V3, V3)>, p: V3, n: V3| {
        let far = |a: V3, b: V3, by: f64| {
            let d = sub(a, b);
            dot(d, d).sqrt() > by
        };
        if last.is_none_or(|(q, k)| far(p, q, apart) || far(n, k, APART_POSE)) {
            last = Some((p, n));
            out.push((p, p, n));
        }
    };
    for m in moves {
        if !(m.from.is_finite() && m.to.is_finite()) {
            held = m.axis.and_then(unit).or(held);
            at = None;
            continue;
        }
        let to = m.axis.and_then(unit).or(held);
        let start = at.filter(|p| *p == m.from).and(held);
        if m.kind != MoveKind::Rapid && m.arc.is_none() && m.rotary.is_none() {
            match (start, to) {
                (Some(a), Some(b)) if same_pose(a, b) => {
                    out.push((p3(m.from), p3(m.to), b));
                }
                (a, b) => {
                    if let Some(a) = a {
                        stand(&mut out, p3(m.from), a);
                    }
                    if let Some(b) = b {
                        stand(&mut out, p3(m.to), b);
                    }
                }
            }
        }
        (held, at) = (to, Some(m.to));
    }
    out
}

/// Minimum distance from origin to the convex hull of 2D points (returns 0 if inside).
fn min_radius(pts: &[(f64, f64)]) -> f64 {
    let n = pts.len();
    let mut best = f64::INFINITY;
    for i in 0..n {
        let (ax, ay) = pts[i];
        let (bx, by) = pts[(i + 1) % n];
        let (dx, dy) = (bx - ax, by - ay);
        let dd = dx * dx + dy * dy;
        let t = if dd > 1e-18 { (-(ax * dx + ay * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
        let (cx, cy) = (ax + t * dx, ay + t * dy);
        best = best.min((cx * cx + cy * cy).sqrt());
    }
    // Check if the origin lies inside the convex hull via all cross products of edges
    // around any reference centroid (conservative: if 0 is near hull, return 0).
    let (mut pos, mut neg) = (false, false);
    for i in 0..n {
        for j in (i + 1)..n {
            for k in (j + 1)..n {
                let (a, b, c) = (pts[i], pts[j], pts[k]);
                let s = |p: (f64, f64), q: (f64, f64)| p.0 * q.1 - p.1 * q.0;
                let (s1, s2, s3) = (s(a, b), s(b, c), s(c, a));
                if s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0 {
                    pos = true;
                }
                if s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0 {
                    neg = true;
                }
            }
        }
    }
    if pos || neg { 0.0 } else { best }
}

type Reach = ((usize, usize), Option<(isize, isize)>);

/// Rows and optional column span a swept motion `(a, b, n)` can reach.
fn reach_of(f: &Field, a: V3, b: V3, n: V3, r: f64, fl: f64) -> Option<Reach> {
    let (v0, dv, nv, dth, nth) = f.slab_grid();
    let ends = [a, b, add_s(a, n, fl), add_s(b, n, fl)];
    let (mut vl, mut vh) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut proj = [(0.0, 0.0); 4];
    for (i, q) in ends.into_iter().enumerate() {
        let w = sub(q, f.o);
        let v = dot(w, f.u);
        vl = vl.min(v);
        vh = vh.max(v);
        let perp = add_s(w, f.u, -v);
        proj[i] = (dot(perp, f.e1), dot(perp, f.e2));
    }
    let near = min_radius(&proj);
    if !near.is_finite() || near - r > f.top {
        return None;
    }
    if vh + r < v0 || vl - r > v0 + dv * nv as f64 {
        return None;
    }
    let rows = (f.row(vl - r), f.row(vh + r));
    let cols = if near <= r * 1.000_001 + 1e-9 {
        None
    } else {
        let mut angs: Vec<f64> = proj.iter().map(|&(x, y)| y.atan2(x)).collect();
        angs.sort_by(|x, y| x.total_cmp(y));
        // Find largest gap between consecutive angles on the circle.
        let mut best_gap = -1.0f64;
        let mut start = angs[0];
        let mut end = angs[0];
        for i in 0..angs.len() {
            let cur = angs[i];
            let next = if i + 1 < angs.len() { angs[i + 1] } else { angs[0] + std::f64::consts::TAU };
            let gap = next - cur;
            if gap > best_gap {
                best_gap = gap;
                start = next;
                end = cur + std::f64::consts::TAU;
            }
        }
        let half = (r / near).clamp(0.0, 1.0).asin() + dth;
        let (lo, hi) = (start - half, end + half);
        if hi - lo >= std::f64::consts::TAU {
            None
        } else {
            Some(((lo / dth).floor() as isize, (hi / dth).ceil() as isize))
        }
    };
    let _ = nth;
    Some((rows, cols))
}

/// Lower cells inside `rows` × `cols` (`None`: all columns) only where all 8
/// slab corners between `good` and `top * bulge` lie inside `holds` (#9989,
/// matching `rotary_ladder_carve::StockField::cut_row`).
fn carve_slab(
    f: &mut Field,
    rows: (usize, usize),
    cols: Option<(isize, isize)>,
    edges: &[[(f64, f64); 2]],
    bulge: f64,
    holds: impl Fn(V3) -> bool,
) {
    let (v0, dv, nv, _, nth) = f.slab_grid();
    if nv == 0 || nth == 0 {
        return;
    }
    let n = nth as isize;
    let (c0, c1) = cols.unwrap_or((0, n - 1));
    let (o, u, e1, e2) = (f.o, f.u, f.e1, f.e2);
    for iv in rows.0..=rows.1.min(nv - 1) {
        let vs = [v0 + iv as f64 * dv - 1e-9, v0 + (iv + 1) as f64 * dv + 1e-9];
        for cj in c0..=c1 {
            let col = cj.rem_euclid(n) as usize;
            let (top, low) = f.cell_mp(iv, col);
            if !(top.is_finite() && top - STEP > low) {
                continue;
            }
            let inside = |rho: f64| {
                edges[col].iter().all(|&(sin, cos)| {
                    vs.iter().all(|&v| holds(add_s(add_s(add_s(o, u, v), e1, rho * cos), e2, rho * sin)))
                })
            };
            let mut good = top - STEP;
            if !(inside(good) && inside(top * bulge)) {
                continue;
            }
            if inside(low) {
                good = low;
            } else {
                let mut bad = low;
                for _ in 0..HALVINGS {
                    let mid = 0.5 * (good + bad);
                    if inside(mid) { good = mid } else { bad = mid }
                }
            }
            f.set_cell_m(iv, col, good);
        }
    }
}

fn carve_one(f: &mut Field, cut: &PriorRotaryCut<'_>, edges: &[[(f64, f64); 2]], bulge: f64) {
    if !(cut.margin.is_finite() && cut.margin >= 0.0) {
        return;
    }
    let fl = cut.cutter.flute_len;
    if !(fl.is_finite() && fl > cut.margin) {
        return;
    }
    let r = cut.cutter.radius;
    if !(r.is_finite() && r > cut.margin) {
        return;
    }
    let atoms = cut.cutter.atoms();
    if atoms.is_empty() {
        return;
    }
    let pilot = cut.cutter.pilot_band();
    for (a, b, n) in motions(cut.moves, 0.125 * r) {
        let Some((rows, cols)) = reach_of(f, a, b, n, r, fl) else {
            continue;
        };
        let pieces = prior_shapes(&atoms, Point3::new(a[0], a[1], a[2]), n, fl, pilot, cut.margin);
        if pieces.is_empty() {
            continue;
        }
        let d = sub(b, a);
        carve_slab(f, rows, cols, edges, bulge, |p| pieces.iter().any(|s| shape_holds(s, d, p)));
    }
}

#[cfg(test)]
#[path = "rotary_prior_tests.rs"]
mod tests;
