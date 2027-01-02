//! Prepared contour band geometry (`PreparedBand`, `prepare_band`),
//! split out of `contour.rs` to keep source files under 400 lines.
//!
//! Provenance: standard 2D offset contouring region preparation
//! (see `contour.rs`); no vendor material consulted.

use crate::geo2d::{Loop, Point2, Region};

use super::contour::{ContourParams, Side};
use super::contour_comp;
use super::face::GenError;

/// Offset loops, programmed region and walking polylines prepared for one
/// contour band; shared with `contour_whole`.
pub(super) struct PreparedBand {
    pub center: Region,
    /// The radial allowance of `center` from the wall (mm).
    pub leave: f64,
    pub prog: Option<Region>,
    pub loops: Vec<Loop>,
    pub plan: Vec<Vec<Point2>>,
    /// The lead room's region when it is not `center`: `center` with the
    /// rings that another band cuts on a shared level fenced off (#2677).
    pub room: Option<Region>,
    /// #2562: the tabs of the bands below, which this band's cuts keep off (`tab_band`).
    pub below: Vec<super::tab_band::TabsBelow>,
    /// #8995: what the bands above left, which this band's cuts keep out of (`tab_above`).
    pub above: Vec<super::tab_above::BandAbove>,
    pub prior: Vec<crate::cl::Move>, // #7158: the moves of the bands cut before this one (`helix_onto` reads them)
}

pub(super) fn prepare_band(region: &Region, p: &ContourParams) -> Result<PreparedBand, GenError> {
    if region.is_empty() {
        return Err(GenError::Empty("empty footprint".into()));
    }
    let r = p.tool_diameter * 0.5;
    let inside = p.side == Side::Inside;
    let d = r + p.stock_to_leave;
    let center = region.offset(if inside { -d } else { d })?;
    if center.is_empty() {
        return Err(GenError::Empty(if inside {
            "the bore is narrower than the tool - pick a smaller tool (use Side: Outside only if this contour is an outer profile, not a hole)"
                .into()
        } else {
            "offset boundary collapsed".into()
        }));
    }
    // The contour the post programs under G41/G42 (M13.11): the part
    // at the stock to leave; `None` for every path cut in computer.
    let prog = contour_comp::programmed_region(region, p)?;
    let mut loops: Vec<Loop> = center.loops().to_vec();
    loops.sort_by(|a, b| b.area().abs().total_cmp(&a.area().abs()));
    // The rings every level plans to walk, as closed polylines - the
    // link chords of M8.1's plan law get proven against these. Tabbed
    // levels walk a subset, which errs conservative: an unproven chord
    // hops rather than dragging across a ring line.
    let plan = loops
        .iter()
        .map(|l| {
            let mut v: Vec<Point2> = super::ring::walked(l.points(), p.climb == inside, inside);
            if v.len() > 1 {
                let (first, last) = (v[0], v[v.len() - 1]);
                if first.x != last.x || first.y != last.y {
                    v.push(first);
                }
            }
            v
        })
        .collect();
    Ok(PreparedBand { center, leave: p.stock_to_leave, prog, loops, plan, room: None, below: Vec::new(), above: Vec::new(), prior: Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::Entry3D;
    use crate::machining2d::contour_params::Lead;

    /// #10581: a narrow bore refusal must recommend a smaller tool first and
    /// must not offer switching Side to Outside as an equal remedy.
    #[test]
    fn narrow_bore_refusal_recommends_smaller_tool_first() {
        let bore = Region::new(vec![
            Loop::new(vec![
                Point2::new(-1.5, -1.5),
                Point2::new(1.5, -1.5),
                Point2::new(1.5, 1.5),
                Point2::new(-1.5, 1.5),
            ])
            .expect("loop"),
        ])
        .expect("region");
        let params = ContourParams {
            tool_diameter: 4.0,
            stock_to_leave: 0.0,
            clearance_z: 30.0,
            retract_z: 20.0,
            top_z: 0.0,
            bottom_z: -6.0,
            stepdown: 2.0,
            feed: 800.0,
            plunge_feed: 300.0,
            climb: true,
            side: Side::Inside,
            lead: Lead::None,
            tolerance: 0.01,
            tab_count: 0,
            tab_width: 0.0,
            tab_height: 0.0,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            blend_turns: false,
            blend_radius: None,
            links: crate::links::Links::PLANAR,
            picks: Default::default(),
            stock_footprint: None,
            stock_solid: None,
        };

        let Err(GenError::Empty(msg)) = prepare_band(&bore, &params) else {
            panic!("expected narrow bore GenError::Empty refusal");
        };
        assert!(msg.contains("the bore is narrower than the tool"), "{msg}");
        assert!(msg.contains("pick a smaller tool"), "{msg}");
        assert!(!msg.contains("switch Side to Outside"), "{msg}");
        let tool_idx = msg.find("pick a smaller tool").expect("smaller tool");
        let outside_idx = msg.find("Outside").expect("Outside qualification");
        assert!(tool_idx < outside_idx, "smaller tool must precede Outside: {msg}");
        assert!(msg.contains("only if this contour is an outer profile, not a hole"), "{msg}");
    }
}
