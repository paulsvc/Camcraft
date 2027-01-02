//! Component-cached mouth check and dirty-end worklist for [`super`] (#10516).
//!
//! Walking the mouth surface once per connected component (and re-asking a
//! refused face only when its `end` changes) keeps the work per mouth face
//! bounded as the number of rings grows, with identical verdicts.

use std::collections::{HashMap, VecDeque};

use super::super::super::thread_bore::{ThreadBore, WALL_BAND};
use super::super::{PLANE_TOL, Vertex, key};
use super::{Grant, MOUTH_NZ, RING, ROUND_TOL, corners, heights, side_mean, sliver, upward};
use crate::geometry::{Point3, Triangle};

/// Cached verdict for one `(foot.0, foot.1 interval)` on a connected component.
struct Verdict {
    r0_bits: u64,
    r_lo: f64,
    r_hi: f64,
    top: f64,
    ok: bool,
}

/// One connected walkable component of the mouth surface, invariant for `foot.1`
/// in `[walk_lo, walk_hi]` (or exact `r0_bits`).
struct Comp {
    r0_bits: u64,
    walk_lo: f64,
    walk_hi: f64,
    level_z: f64,
    top_z: f64,
    seen: Vec<usize>,
    verdicts: HashMap<u64, Vec<Verdict>>,
}

/// Precomputed per-face geometry and connected-component cache for `opens`.
pub(super) struct MouthCache<'a> {
    facets: &'a [Triangle],
    links: &'a [Vec<usize>],
    bore: &'a ThreadBore,
    up: Vec<f64>,
    sliv: Vec<bool>,
    lo: Vec<f64>,
    hi: Vec<f64>,
    min_rho: Vec<f64>,
    gap: f64,
    stamp: u32,
    seen_stamp: Vec<u32>,
    comps: Vec<Comp>,
    by_face: Vec<Vec<usize>>,
}

fn admits(level: f64, top: f64, ok: bool, high: f64, is_sliver: bool, bore: &ThreadBore) -> bool {
    let small = if is_sliver { bore.major - bore.minor } else { WALL_BAND };
    (level <= small + PLANE_TOL && high <= level + PLANE_TOL)
        || (ok && high <= top + PLANE_TOL)
}

fn best_end(keys: [Option<Vertex>; 3], ends: &HashMap<Vertex, (f64, f64)>) -> (f64, f64) {
    keys.iter().flatten().filter_map(|k| ends.get(k)).copied()
        .fold((f64::INFINITY, 0.0), |a, b| if b.0 < a.0 { b } else { a })
}

impl<'a> MouthCache<'a> {
    pub(super) fn new(facets: &'a [Triangle], links: &'a [Vec<usize>], bore: &'a ThreadBore) -> Self {
        let n = facets.len();
        let (mut up, mut sliv, mut lo, mut hi, mut min_rho) = (
            Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n),
            Vec::with_capacity(n), Vec::with_capacity(n),
        );
        for t in facets {
            let (l, h) = heights(t);
            up.push(upward(t));
            sliv.push(sliver(t, bore));
            lo.push(l);
            hi.push(h);
            min_rho.push(corners(t).iter().map(|p| bore.rho(*p)).fold(f64::INFINITY, f64::min));
        }
        Self {
            facets, links, bore, up, sliv, lo, hi, min_rho,
            gap: 2.0 * (bore.major - bore.minor),
            stamp: 0,
            seen_stamp: vec![0; n],
            comps: Vec::new(),
            by_face: vec![Vec::new(); n],
        }
    }

    fn in_slope_range(&self, i: usize) -> bool {
        (0.02..1.0 - PLANE_TOL).contains(&self.up[i])
    }

    fn sloped(&self, i: usize, foot_r: f64) -> bool {
        self.in_slope_range(i) && self.min_rho[i] - foot_r <= self.gap
    }

    fn walkable(&self, i: usize, foot_r: f64) -> bool {
        self.sloped(i, foot_r) || self.sliv[i]
    }

    /// Return the id of the connected walkable component containing `seed`.
    fn comp_of(&mut self, seed: usize, foot_r: f64) -> usize {
        let r_bits = foot_r.to_bits();
        for &cid in &self.by_face[seed] {
            let c = &self.comps[cid];
            if c.r0_bits == r_bits || (foot_r >= c.walk_lo && foot_r <= c.walk_hi) {
                return cid;
            }
        }
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.seen_stamp.fill(0);
            self.stamp = 1;
        }
        let stamp = self.stamp;
        self.seen_stamp[seed] = stamp;
        let (mut seen, mut cursor) = (vec![seed], 0);
        let (mut level_z, mut top_z) = (f64::INFINITY, f64::INFINITY);
        let (mut walk_lo, mut walk_hi) = (f64::NEG_INFINITY, f64::INFINITY);
        let eps = 1e-12 * (1.0 + foot_r.abs());
        while let Some(&i) = seen.get(cursor) {
            cursor += 1;
            #[cfg(test)]
            super::OPENS_VISITS.with(|c| c.set(c.get() + 1));
            if self.in_slope_range(i) {
                let need = self.min_rho[i] - self.gap;
                if self.min_rho[i] - foot_r <= self.gap {
                    walk_lo = walk_lo.max(need + eps);
                    if self.up[i] >= MOUTH_NZ {
                        top_z = top_z.min(self.hi[i]);
                    }
                } else {
                    walk_hi = walk_hi.min(need - eps);
                }
            }
            for &k in &self.links[i] {
                if self.up[k] >= 1.0 - PLANE_TOL && !self.sliv[k] {
                    level_z = level_z.min(self.hi[k]);
                }
                if self.seen_stamp[k] == stamp {
                    continue;
                }
                if self.walkable(k, foot_r) {
                    self.seen_stamp[k] = stamp;
                    seen.push(k);
                } else if !self.sliv[k] && self.in_slope_range(k) {
                    walk_hi = walk_hi.min(self.min_rho[k] - self.gap - eps);
                }
            }
        }
        seen.sort_unstable();
        let cid = self.comps.len();
        for &i in &seen {
            self.by_face[i].push(cid);
        }
        self.comps.push(Comp {
            r0_bits: r_bits, walk_lo, walk_hi, level_z, top_z, seen,
            verdicts: HashMap::new(),
        });
        cid
    }

    /// Whether the mouth surface from `from` is the foot of a round ending at `foot`.
    fn opens(&mut self, from: usize, foot: (f64, f64)) -> bool {
        let z_bits = foot.0.to_bits();
        let r_bits = foot.1.to_bits();
        let high = self.hi[from] - foot.0;
        if self.walkable(from, foot.1) {
            let cid = self.comp_of(from, foot.1);
            let (level, top) = (self.comps[cid].level_z - foot.0, self.comps[cid].top_z - foot.0);
            let small = if self.sliv[from] { self.bore.major - self.bore.minor } else { WALL_BAND };
            if level <= small + PLANE_TOL && high <= level + PLANE_TOL {
                return true;
            }
            if let Some(vs) = self.comps[cid].verdicts.get(&z_bits)
                && let Some(v) = vs.iter().find(|v| v.r0_bits == r_bits || (foot.1 >= v.r_lo && foot.1 <= v.r_hi))
            {
                return admits(level, v.top, v.ok, high, self.sliv[from], self.bore);
            }
            if self.comps[cid].top_z.is_finite() && high > top + PLANE_TOL {
                return false;
            }
            let (mut r_lo, mut r_hi) = (self.comps[cid].walk_lo, self.comps[cid].walk_hi);
            let eps = 1e-12 * (1.0 + foot.1.abs());
            let (top, ok) = self.eval_piece(&self.comps[cid].seen, foot, level, self.comps[cid].top_z, &mut r_lo, &mut r_hi, eps);
            self.comps[cid].verdicts.entry(z_bits).or_default().push(Verdict { r0_bits: r_bits, r_lo, r_hi, top, ok });
            return admits(level, top, ok, high, self.sliv[from], self.bore);
        }
        // Non-walkable `from`: compose from its adjacent walkable components without re-walking them.
        #[cfg(test)]
        super::OPENS_VISITS.with(|c| c.set(c.get() + 1));
        let (mut level_z, mut top_z) = (f64::INFINITY, f64::INFINITY);
        let mut adj: Vec<usize> = Vec::new();
        for &k in &self.links[from] {
            if self.up[k] >= 1.0 - PLANE_TOL && !self.sliv[k] {
                level_z = level_z.min(self.hi[k]);
            }
            if self.walkable(k, foot.1) {
                let cid = self.comp_of(k, foot.1);
                if !adj.contains(&cid) {
                    level_z = level_z.min(self.comps[cid].level_z);
                    top_z = top_z.min(self.comps[cid].top_z);
                    adj.push(cid);
                }
            }
        }
        let (level, top) = (level_z - foot.0, top_z - foot.0);
        let small = if self.sliv[from] { self.bore.major - self.bore.minor } else { WALL_BAND };
        if level <= small + PLANE_TOL && high <= level + PLANE_TOL {
            return true;
        }
        if top_z.is_finite() && high > top + PLANE_TOL {
            return false;
        }
        let mut seen = vec![from];
        for cid in adj {
            seen.extend_from_slice(&self.comps[cid].seen);
        }
        seen.sort_unstable();
        seen.dedup();
        let (mut r_lo, mut r_hi) = (foot.1, foot.1);
        let (top, ok) = self.eval_piece(&seen, foot, level, top_z, &mut r_lo, &mut r_hi, 0.0);
        admits(level, top, ok, high, self.sliv[from], self.bore)
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_piece(&self, seen: &[usize], foot: (f64, f64), level: f64, top_z: f64, r_lo: &mut f64, r_hi: &mut f64, eps: f64) -> (f64, bool) {
        let bore = self.bore;
        // Each corner stands over its own foot: the mean of the foot corners on its side of the
        // hole. A record off the centre moves the two together, and the mean takes out the rounding.
        let side = |p: Point3| (((p.y - bore.xy.y).atan2(p.x - bore.xy.x) / std::f64::consts::TAU + 1.0) * 16.0) as usize % 16;
        let all = || seen.iter().flat_map(|&i| corners(&self.facets[i]));
        let tol = 2.0 * ROUND_TOL;
        let mut feet = Vec::new();
        for p in all().filter(|p| (p.z - foot.0).abs() <= PLANE_TOL) {
            let dp = bore.rho(p);
            if (dp - foot.1).abs() <= tol {
                *r_lo = r_lo.max(dp - tol + eps);
                *r_hi = r_hi.min(dp + tol - eps);
                feet.push((side(p), dp));
            } else if dp > foot.1 {
                *r_hi = r_hi.min(dp - tol - eps);
            } else {
                *r_lo = r_lo.max(dp + tol + eps);
            }
        }
        let under: [f64; 16] = std::array::from_fn(|s| match side_mean(feet.iter().copied(), s) {
            Some(m) => m,
            None => {
                *r_lo = foot.1;
                *r_hi = foot.1;
                foot.1
            }
        });
        let at: Vec<(f64, f64, usize)> = all().map(|p| (p.z - foot.0, bore.rho(p) - under[side(p)], side(p))).collect();
        let top = top_z - foot.0;
        // A round that ends in a level face before it is flat: a ring between its two ends
        // must show the circle, closer than a straight cone of that width comes to it.
        let ends_level = top.is_infinite() && at.iter().any(|p| p.0 > RING && p.0 < level - RING);
        let top = if ends_level { level } else { top };
        // The width of the round is the mean of its top ring, and not that of one corner.
        let (sum, n) = at.iter().filter(|p| (p.0 - top).abs() <= PLANE_TOL).fold((0.0, 0.0), |s, p| (s.0 + p.1, s.1 + 1.0));
        if n == 0.0 {
            return (top, false);
        }
        let wide: f64 = sum / n;
        let r = (wide * wide + top * top) / (2.0 * wide.max(PLANE_TOL));
        // What is under the foot is the wall, and it has its own grant.
        let mut arc: Vec<(f64, f64, usize)> = at.into_iter().filter(|p| (-PLANE_TOL..=top + PLANE_TOL).contains(&p.0)).collect();
        arc.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The rings must show the circle over its whole height: a long straight piece over a
        // small round stands off it between two rings (the rise of a chord is its square / 8 r).
        let shown = !ends_level || arc.windows(2).all(|w| (w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2) <= 0.8 * wide * r);
        let off = |p: &(f64, f64, usize)| (p.1 - r).hypot(p.0) - r;
        // To a tenth of the width, asked of each ring on each side: one rounded corner is further off.
        let close = !ends_level || arc.chunk_by(|a, b| b.0 - a.0 <= PLANE_TOL).all(|ring| {
            (0..16).filter_map(|s| side_mean(ring.iter().map(|p| (p.2, off(p))), s)).all(|m| m.abs() <= 0.1 * wide)
        });
        (top, shown && close && arc.iter().all(|p| off(p).abs() <= ROUND_TOL))
    }
}

/// The faces of the mouth of `bore`: at or over the entry, a corner on the
/// circle, and a corner on a wall of `own` or on a mouth face found before. It looks
/// up, and its grant ends where the face ends.
pub(super) fn own_mouth(facets: &[Triangle], links: &[Vec<usize>], hole: usize, bore: &ThreadBore, own: &[(usize, Grant)], joined_to: &[Option<f64>]) -> Vec<(usize, Grant)> {
    // The height and the radius at which the wall under each corner ends.
    let mut ends: HashMap<Vertex, (f64, f64)> = HashMap::new();
    for (i, g) in own {
        // A ring over the end of the wall stands on its own lowest corner.
        let t = corners(&facets[*i]);
        let base = t.into_iter().min_by(|a, b| a.z.total_cmp(&b.z)).filter(|p| p.z >= g.hi - PLANE_TOL);
        for p in t.into_iter().filter(|p| p.z <= g.hi + WALL_BAND) {
            let (Some(k), q) = (key(p), base.unwrap_or(p)) else { continue };
            let end = ends.entry(k).or_insert((q.z, bore.rho(q)));
            if q.z < end.0 {
                *end = (q.z, bore.rho(q));
            }
        }
    }
    let mut cache = MouthCache::new(facets, links, bore);
    // The first ring of a fine round is so steep that it reads as a wall (`foot`). It is
    // joined to the wall of the span over wall facets only. A wall over a chamfer is not.
    let open: Vec<(usize, f64, bool, [Option<Vertex>; 3])> = facets.iter().enumerate().filter_map(|(i, t)| {
        let foot = || bore.vertical_wall_reach(t).filter(|_| cache.lo[i] >= bore.top - WALL_BAND && joined_to[i].is_some_and(|end| cache.hi[i] > end + WALL_BAND));
        // A sliver of a rounded mouth can stand upright by chance, joined to no wall.
        let loose = || bore.vertical_wall_reach(t).filter(|_| cache.lo[i] >= bore.top - WALL_BAND && cache.sliv[i] && (bore.exit.is_none() || cache.lo[i] < bore.top + WALL_BAND));
        let (wall, is_foot) = bore.mouth_reach(t).map(|r| (r, false)).or_else(|| Some((foot().or_else(loose)?, true)))?;
        if cache.up[i] < -PLANE_TOL && !cache.sliv[i] { return None; }
        Some((i, wall, is_foot, corners(t).map(key)))
    }).collect();
    let mut by_vertex: HashMap<Vertex, Vec<usize>> = HashMap::new();
    for (idx, &(_, _, _, keys)) in open.iter().enumerate() {
        for k in keys.into_iter().flatten() { by_vertex.entry(k).or_default().push(idx); }
    }
    let (mut found, mut done, mut in_queue) = (Vec::new(), vec![false; open.len()], vec![false; open.len()]);
    let mut tried: Vec<Option<(u64, u64)>> = vec![None; open.len()];
    let mut queue = VecDeque::new();
    for (idx, &(_, _, _, keys)) in open.iter().enumerate() {
        if !best_end(keys, &ends).0.is_infinite() { in_queue[idx] = true; queue.push_back(idx); }
    }
    while let Some(idx) = queue.pop_front() {
        in_queue[idx] = false;
        let (i, wall, foot, keys) = open[idx];
        let end = best_end(keys, &ends);
        let end_bits = (end.0.to_bits(), end.1.to_bits());
        if done[idx] || end.0.is_infinite() || tried[idx] == Some(end_bits) { continue; }
        tried[idx] = Some(end_bits);
        let tall = cache.hi[i] > end.0 + bore.major - bore.minor + PLANE_TOL;
        if (foot || tall && cache.up[i] < MOUTH_NZ) && !cache.opens(i, end) { continue; }
        done[idx] = true;
        found.push((i, Grant { hole, wall, lo: cache.lo[i], hi: cache.hi[i] }));
        for k in keys.into_iter().flatten() {
            if ends.contains_key(&k) { continue; }
            ends.insert(k, end);
            for &next in by_vertex.get(&k).into_iter().flatten() {
                let next_end = best_end(open[next].3, &ends);
                if !done[next] && !in_queue[next] && !next_end.0.is_infinite() && tried[next] != Some((next_end.0.to_bits(), next_end.1.to_bits())) {
                    in_queue[next] = true;
                    queue.push_back(next);
                }
            }
        }
    }
    found
}
