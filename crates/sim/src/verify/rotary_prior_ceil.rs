//! Per-cell upper-bound radii (`ceil[k]`) for prior-cut rotary slab carving
//! (#9989): prevents `carve_slab` from lowering a cell whose center ray sits
//! below uncut stock standing at the cell's boundary (stepped/flanged mesh
//! stock, box/hex stock, carried stock, or a cross-axis / off-axis `RoundBar`).
//!
//! Provenance: matches `rotary_ladder_field::StockField::stamp` and
//! `hull_dist` (#7574): every closed mesh triangle stamps its farthest vertex
//! radius over its `(station, azimuth)` cell footprint padded by one cell.

use std::collections::HashMap;

use crate::geometry::{Point3, Triangle};

use super::super::RoundBar;
use super::super::rotary_field::Field;
use super::super::rotary_geom::{add_s, dot, p3, sub};

/// Minimum distance from the origin to the convex hull of 2D points `q`
/// (0 when the hull contains it). Matches `rotary_ladder_field::hull_dist`.
pub(super) fn hull_dist(q: &[(f64, f64)]) -> f64 {
    let n = q.len();
    let side = |a: (f64, f64), b: (f64, f64)| a.0 * b.1 - a.1 * b.0;
    for i in 0..n {
        for j in (i + 1)..n {
            for k in (j + 1)..n {
                let (s1, s2, s3) = (side(q[i], q[j]), side(q[j], q[k]), side(q[k], q[i]));
                // A flat triple is a segment: the pairs below read it.
                let area = s1 + s2 + s3;
                if area.abs() <= 1e-12 * (1.0 + s1.abs() + s2.abs() + s3.abs()) {
                    continue;
                }
                if (s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0) {
                    return 0.0;
                }
            }
        }
    }
    let seg = |a: (f64, f64), b: (f64, f64)| {
        let d = (b.0 - a.0, b.1 - a.1);
        let dd = d.0 * d.0 + d.1 * d.1;
        let t = if dd > 0.0 { (-(a.0 * d.0 + a.1 * d.1) / dd).clamp(0.0, 1.0) } else { 0.0 };
        (a.0 + d.0 * t).hypot(a.1 + d.1 * t)
    };
    let mut best = q.iter().map(|p| p.0.hypot(p.1)).fold(f64::INFINITY, f64::min);
    for i in 0..n {
        for j in (i + 1)..n {
            best = best.min(seg(q[i], q[j]));
        }
    }
    best
}

/// Whether every edge of `tris` is shared by exactly two triangles with finite
/// non-degenerate vertices (the closed surface the envelope argument rests on).
fn closed(tris: &[Triangle]) -> bool {
    let key = |p: Point3| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
    let mut edges: HashMap<([u64; 3], [u64; 3]), u32> = HashMap::with_capacity(tris.len() * 3);
    for t in tris {
        if !(t.a.is_finite() && t.b.is_finite() && t.c.is_finite()) {
            return false;
        }
        for (p, q) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
            let (kp, kq) = (key(p), key(q));
            if kp == kq {
                return false;
            }
            *edges.entry(if kp < kq { (kp, kq) } else { (kq, kp) }).or_insert(0) += 1;
        }
    }
    !edges.is_empty() && edges.values().all(|&n| n == 2)
}

/// The columns `[c0, c1]` (unwrapped, padded by one cell; `None`: all columns)
/// spanned by the azimuths of 2D points `q`.
fn cols_of(q: &[(f64, f64)], dth: f64) -> Option<(isize, isize)> {
    let a0 = q.first()?.1.atan2(q[0].0);
    let pi = std::f64::consts::PI;
    let (mut lo, mut hi) = (0.0f64, 0.0f64);
    for p in q {
        let mut d = p.1.atan2(p.0) - a0;
        if d > pi {
            d -= std::f64::consts::TAU;
        } else if d < -pi {
            d += std::f64::consts::TAU;
        }
        lo = lo.min(d);
        hi = hi.max(d);
    }
    if !(a0.is_finite() && lo.is_finite() && hi.is_finite()) || hi - lo >= pi {
        return None;
    }
    Some((((a0 + lo) / dth).floor() as isize - 1, ((a0 + hi) / dth).ceil() as isize + 1))
}

/// Stamp every triangle's farthest vertex radius over its padded cell footprint.
/// Returns `false` if any triangle projects to a non-finite coordinate.
fn stamp_tris(f: &Field, tris: &[Triangle], ceil: &mut [f64]) -> bool {
    let (v0, dv, nv, dth, nth) = f.slab_grid();
    let last = nv.saturating_sub(1) as f64;
    let n = nth as isize;
    for t in tris {
        let mut q = [(0.0, 0.0); 3];
        let (mut vl, mut vh, mut r) = (f64::INFINITY, f64::NEG_INFINITY, 0.0f64);
        for (i, p) in [t.a, t.b, t.c].into_iter().enumerate() {
            let d = sub(p3(p), f.o);
            let v = dot(d, f.u);
            let perp = add_s(d, f.u, -v);
            let (x, y) = (dot(perp, f.e1), dot(perp, f.e2));
            if !(v.is_finite() && x.is_finite() && y.is_finite()) {
                return false;
            }
            q[i] = (x, y);
            vl = vl.min(v);
            vh = vh.max(v);
            r = r.max(x.hypot(y));
        }
        let raw_lo = ((vl - v0) / dv).floor();
        let raw_hi = ((vh - v0) / dv).floor();
        if !(raw_lo.is_finite() && raw_hi.is_finite()) {
            return false;
        }
        if raw_hi + 1.0 < 0.0 || raw_lo - 1.0 > last {
            continue;
        }
        let r0 = (raw_lo - 1.0).clamp(0.0, last) as usize;
        let r1 = (raw_hi + 1.0).clamp(0.0, last) as usize;
        let cols = if hull_dist(&q) <= 1e-9 * (1.0 + r) { None } else { cols_of(&q, dth) };
        let (c0, c1) = cols.map_or((0, n - 1), |(a, b)| (a, b.min(a + n - 1)));
        for row in r0..=r1 {
            let base = row * nth;
            for cj in c0..=c1 {
                let idx = base + cj.rem_euclid(n) as usize;
                ceil[idx] = ceil[idx].max(r);
            }
        }
    }
    true
}

/// Whether every vertex of `part` lies inside `[blo, bhi]` and radius `r_up`.
fn part_inside_round(f: &Field, part: &[Triangle], blo: f64, bhi: f64, r_up: f64) -> bool {
    part.iter().all(|t| {
        [t.a, t.b, t.c].into_iter().all(|p| {
            let d = sub(p3(p), f.o);
            let v = dot(d, f.u);
            let perp = add_s(d, f.u, -v);
            v.is_finite() && v >= blo - 1e-9 && v <= bhi + 1e-9 && dot(perp, perp).sqrt() <= r_up
        })
    })
}

/// Build an initial per-cell upper bound on standing radius for `f`.
/// Returns `None` when the stock/part cannot prove a sound upper bound (open
/// mesh, non-finite vertices, or no stock), so prior-cut carving fails closed.
pub(super) fn build_ceil(
    f: &Field,
    (stock, round): (Option<&[Triangle]>, Option<RoundBar>),
    part: &[Triangle],
) -> Option<Vec<f64>> {
    let (v0, dv, nv, _, nth) = f.slab_grid();
    if nv == 0 || nth == 0 {
        return None;
    }
    let mut ceil = vec![0.0; nv * nth];
    if let Some(bar) = round {
        if let Some(r_up) = bar.coaxial(f.o, f.u) {
            let (blo, bhi) = bar.along(f.o, f.u);
            if !(blo.is_finite() && bhi.is_finite() && r_up.is_finite()) {
                return None;
            }
            for iv in 0..nv {
                let (lo, hi) = (v0 + iv as f64 * dv, v0 + (iv + 1) as f64 * dv);
                if hi >= blo - 1e-9 && lo <= bhi + 1e-9 {
                    ceil[iv * nth..(iv + 1) * nth].fill(r_up);
                }
            }
            if part.is_empty() || part_inside_round(f, part, blo, bhi, r_up) {
                return Some(ceil);
            }
        } else {
            let solid = bar.solid();
            if !stamp_tris(f, &solid, &mut ceil) {
                return None;
            }
        }
    } else {
        let tris = stock?;
        if !closed(tris) || !stamp_tris(f, tris, &mut ceil) {
            return None;
        }
    }
    if !part.is_empty() && (!closed(part) || !stamp_tris(f, part, &mut ceil)) {
        return None;
    }
    Some(ceil)
}

#[cfg(test)]
#[path = "rotary_prior_ceil_tests.rs"]
mod tests;
