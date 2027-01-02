//! A cut of the program ahead moved to where a copy of a pattern folder has it, and the chain of the world frame
//! that the R plane law reads for each place (#9850, #10489). Split out of `copies.rs` for the 400-line limit.
//! Provenance: our own document model of the pattern folders (#3012).

use super::{Chain, MOST_COPIES, MOST_MOVES, Placing, ROUNDING, Segment, V, near, turned, turns_after};
use crate::cl::{Toolpath, transform::translate};
use crate::geo2d::Point2;
use crate::rest::ahead::Ahead;
use crate::rest::{PriorPlan, atoms, nose_tips};
use crate::stock_sim::{self, CarryTurn, Columns, Dexel, SimOp};

/// The direction that the turns take to `v`: they are rigid.
pub(in crate::rest) fn back(turns: &[CarryTurn], v: V) -> V {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|e| turned(turns, e).iter().zip(v).map(|(a, b)| a * b).sum())
}

/// The moves of `a` moved by `v`; none where they cannot be moved.
pub(in crate::rest) fn moved(a: &Ahead, v: V) -> Option<Ahead> {
    if near(v, [0.0; 3]) {
        return Some(a.clone());
    }
    let mut out = a.clone();
    out.moves = translate(&Toolpath::new(std::mem::take(&mut out.moves)), v).ok()?.moves;
    out.path = v.iter().fold(out.path, |h, v| h.rotate_left(17).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ v.to_bits());
    if out.radius > 0.0 {
        out.radius += ROUNDING;
    }
    Some(out)
}

/// The program ahead in the world frame (#9850, #10489).
///
/// - For order `"by tool"`, `first` holds every cutting op ahead at all
///   its enabled places and `later` is empty.
/// - For order `"by part"`, `first` holds other ops ahead at all their
///   enabled places plus same-folder ops ahead at the first enabled copy
///   only (so `whole_stock_grid` and copy 0 see no later copy's cut), and
///   `later[k]` holds the same-folder ops ahead moved to enabled copy
///   `k + 1` (so copy `k + 1` sees copies `0..=k+1`).
pub(in crate::rest) struct WorldChains {
    pub(in crate::rest) first: Chain,
    pub(in crate::rest) later: Vec<Vec<Ahead>>,
}

/// The staged form of [`WorldChains`] stored on [`PriorPlan`].
pub(in crate::rest) struct WorldPlan {
    pub(in crate::rest) first: PriorPlan,
    pub(in crate::rest) later: Vec<Vec<Ahead>>,
}

impl WorldPlan {
    pub(in crate::rest) fn leave(&self) -> f64 {
        let later = self.later.iter().flatten().filter(|a| a.cut).map(|a| a.leave).fold(0.0, f64::max);
        self.first.leave().max(later)
    }
}

/// The built world-frame grids for a pattern folder (#9850, #10489).
pub(crate) struct PlaceGrids {
    /// For `"by tool"`: all enabled copies of every op ahead.
    /// For `"by part"`: copy 0 only for same-folder ops ahead (and all enabled
    /// copies of other ops ahead) — also the grid `whole_stock_grid` reads.
    first: Dexel,
    /// For `"by part"`: same-folder cuts at enabled copies `1..m` in the
    /// unrotated setup frame. Empty for `"by tool"`.
    later: Vec<Vec<Ahead>>,
    /// Unrotated `first`, kept only when both `by_part` and `wcs_yaw` are active.
    unrotated: Option<Dexel>,
    /// Generation-frame XY rotation for `later` when `wcs_yaw` is active.
    yaw: Option<(Point2, f64)>,
}

impl PlaceGrids {
    pub(in crate::rest) fn new(first: Dexel, later: Vec<Vec<Ahead>>) -> Self {
        Self { first, later, unrotated: None, yaw: None }
    }

    /// The grid before the first enabled copy (all enabled copies for `"by tool"`).
    pub(crate) fn first(&self) -> &Dexel {
        &self.first
    }

    /// Rotate into the generation frame under a WCS yaw (#9850 BLOCKER 1).
    pub(crate) fn rotated_z(mut self, origin: Point2, angle_rad: f64) -> Result<Self, String> {
        let rotated = self.first.rotated_z_conservative(origin, angle_rad).map_err(|e| e.to_string())?;
        if !self.later.is_empty() {
            self.unrotated = Some(self.first);
            self.yaw = Some((origin, angle_rad));
        }
        self.first = rotated;
        Ok(self)
    }

    /// Surface height over (`q`, `r`) as enabled copy `copy` (0-indexed among
    /// enabled copies) sees it. For `"by part"`, `running` caches sequential
    /// progress so advancing from copy 0 through `m - 1` clones once.
    /// Returns `None` on an unreadable step (unknown material stays refused).
    pub(crate) fn surface_for(
        &self,
        copy: usize,
        q: Point2,
        r: f64,
        running: &mut Option<(usize, Dexel)>,
    ) -> Option<f64> {
        let read = |dex: &Dexel| {
            let pad = r + dex.cell.abs() * std::f64::consts::FRAC_1_SQRT_2;
            crate::verify::prior_surface(&Columns::of_grid(dex), q, pad)
        };
        if copy == 0 || self.later.is_empty() {
            return read(&self.first);
        }
        if copy > self.later.len() {
            return None;
        }
        let need_reset = running.as_ref().is_none_or(|(k, _)| *k > copy);
        if need_reset {
            let base = self.unrotated.as_ref().unwrap_or(&self.first).clone();
            *running = Some((0, base));
        }
        let (done, dex) = running.as_mut()?;
        while *done < copy {
            let step = self.later.get(*done)?;
            let tips = nose_tips(step);
            let ops: Vec<SimOp<'_>> = atoms(step, &tips).into_iter().map(|(op, _)| op).collect();
            stock_sim::simulate(dex, &ops).ok()?;
            *done += 1;
        }
        match self.yaw {
            Some((origin, angle_rad)) => {
                let turned = dex.rotated_z_conservative(origin, angle_rad).ok()?;
                read(&turned)
            }
            None => read(dex),
        }
    }
}

/// The program ahead in the world frame (#9850 review 6567953595
/// BLOCKER 2, #10489): every cutting operation at the places it has cut -
/// an operation of no folder at its own place, one of another folder at
/// the enabled copies' offsets it shows, and one of this folder at the
/// enabled copies' offsets (`numbered_places`). With pattern order
/// `"by part"`, later copies of same-folder operations are placed in
/// `later` rather than `first`, so an earlier copy's check (and
/// `whole_stock_grid`) never reads a cut that has not happened yet.
/// A copy that stands off posts no rapid, so its cut is not in this chain.
/// `None` for a carried chain, and where the work is too much: the law
/// then reads no per-place grid.
pub(super) fn unshifted(p: &Placing, chain: &Chain) -> Option<WorldChains> {
    if chain.crosses() || p.own.len() > MOST_COPIES {
        return None;
    }
    let turns = turns_after(chain);
    let on: Vec<V> = p.own.iter().skip(usize::from(p.first_off)).map(|(_, c)| *c).collect();
    let mut later: Vec<Vec<Ahead>> = if p.by_part && on.len() > 1 {
        vec![Vec::new(); on.len() - 1]
    } else {
        Vec::new()
    };
    let mut work = 0usize;
    let mut segments = Vec::with_capacity(chain.segments.len());
    for (s, t) in chain.segments.iter().zip(&turns) {
        let mut ops = Vec::new();
        for a in s.ops.iter().filter(|a| a.cut) {
            if p.with(a) && p.by_part {
                for (k, &place) in on.iter().enumerate() {
                    let Some(a) = moved(a, back(t, place)) else { continue };
                    work = work.saturating_add(a.moves.len());
                    if work > MOST_MOVES {
                        return None;
                    }
                    if k == 0 {
                        ops.push(a);
                    } else if let Some(slot) = later.get_mut(k - 1) {
                        slot.push(a);
                    }
                }
                continue;
            }
            let places: Vec<V> = if p.with(a) { on.clone() } else { p.places(a) };
            for place in places {
                let Some(a) = moved(a, back(t, place)) else { continue };
                work = work.saturating_add(a.moves.len());
                if work > MOST_MOVES {
                    return None;
                }
                ops.push(a);
            }
        }
        segments.push(Segment { setup: s.setup.clone(), turn: s.turn, ops });
    }
    Some(WorldChains { first: Chain { segments }, later })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::{Move, MoveKind};
    use crate::geometry::Point3;
    use crate::operation::OpType;
    use crate::rest::plate::Rounding;
    use std::collections::{HashMap, HashSet};

    fn dummy_ahead(name: &str, x: f64) -> Ahead {
        Ahead {
            name: name.to_owned(),
            kind: OpType::Circular,
            path: 1,
            radius: 5.0,
            lift: 0.0,
            ball: false,
            cone: None,
            drill: false,
            flat_bottom: false,
            corner: None,
            tip: None,
            nose: None,
            band: 0.0,
            leave: 0.0,
            cut: true,
            step: false,
            suppressed: false,
            moves: vec![Move::new(
                MoveKind::Feed,
                Point3::new(x, 0.0, 10.0),
                Point3::new(x + 1.0, 0.0, 10.0),
                Some(300.0),
            )],
            setup: None,
        }
    }

    fn placing(by_part: bool, first_off: bool) -> Placing {
        Placing {
            folder: "Pattern1".to_owned(),
            own: if first_off {
                vec![(1, [0.0; 3]), (2, [30.0, 0.0, 0.0]), (3, [60.0, 0.0, 0.0])]
            } else {
                vec![(1, [0.0; 3]), (2, [30.0, 0.0, 0.0])]
            },
            first_off,
            by_part,
            same: HashSet::from(["Circ1".to_owned()]),
            others: HashMap::new(),
            rounding: Rounding::of(std::iter::empty()),
        }
    }

    #[test]
    fn unshifted_keeps_only_first_enabled_copy_in_first_for_by_part() {
        let chain = Chain {
            segments: vec![Segment { setup: None, turn: None, ops: vec![dummy_ahead("Circ1", 0.0)] }],
        };
        let by_part = unshifted(&placing(true, false), &chain).expect("by_part");
        assert_eq!(by_part.first.segments[0].ops.len(), 1);
        assert_eq!(by_part.first.segments[0].ops[0].moves[0].from.x, 0.0);
        assert_eq!(by_part.later.len(), 1);
        assert_eq!(by_part.later[0][0].moves[0].from.x, 30.0);

        let first_off = unshifted(&placing(true, true), &chain).expect("first_off");
        assert_eq!(first_off.first.segments[0].ops.len(), 1);
        assert_eq!(first_off.first.segments[0].ops[0].moves[0].from.x, 30.0);
        assert_eq!(first_off.later.len(), 1);
        assert_eq!(first_off.later[0][0].moves[0].from.x, 60.0);

        let by_tool = unshifted(&placing(false, false), &chain).expect("by_tool");
        assert_eq!(by_tool.first.segments[0].ops.len(), 2);
        assert!(by_tool.later.is_empty());
    }
}
