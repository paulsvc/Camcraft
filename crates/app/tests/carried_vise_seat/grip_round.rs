//! #9505: a lying bar that hangs off its block keeps its word. A proof of a round that
//! was tried took these two away (comment 8310292710): both bars tip off their block.
//! Provenance: our own fixtures; the numbers are those of seeds 242420 and 242032 of the
//! random comparison.

use super::super::own_stock::own;
use super::grip_material::{mesh_from, polar_prism};
use super::grip_sources::{round_ring, turned};
use super::*;

use camcraft_app::geometry::quat_from_axis_angle;

/// `ring` as a bar of `long` that lies along X, turned by `deg` about Z, from X `x0`,
/// with its lowest edge at the height `up`.
fn bar(ring: &[(f64, f64)], long: f64, deg: f64, (x0, up): (f64, f64)) -> Vec<Triangle> {
    let upright = polar_prism(ring, 0.0, long);
    let low = upright.facets.iter().flat_map(|t| [t.a, t.b, t.c]).map(|q| q.y).fold(f64::INFINITY, f64::min);
    let lay = |q: Point3| Point3::new(q.z, q.x, q.y - low);
    let lying = Mesh::from_facets(upright.facets.iter().map(|t| Triangle::new(lay(t.a), lay(t.b), lay(t.c))).collect::<Vec<_>>());
    let to = |q: Point3| Point3::new(q.x + x0, q.y, q.z + up);
    turned(&lying, deg, 0.0).facets.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect()
}

#[test]
fn a_lying_bar_that_tips_off_its_block_keeps_its_word() {
    // (diameter, turn of a facet, length), and the block: (length, width, X, Y, turn about
    // Z, how far its top is under the bar). The bar has 12 sides and lies along X.
    let rows = [
        (2.01, 0.5, 11.002_105_364_735_65, (20.0, 20.0, -14.303_317_376_759_28, -9.130_959_655_914_982, -3.622_156_541_050_157, 0.01), "only 0.608 mm"),
        (41.822_513_838_869_945, 0.498_114_456_066_597_1, 15.924_809_205_845_282, (120.0, 12.0, -66.905_423_850_366_49, 0.425_041_210_770_307_2, 0.0, 0.019), "only 0.721 mm"),
    ];
    let mut wrong = Vec::new();
    for (d, turn, long, (length, width, x, y, yaw, under), words) in rows {
        let mut j = own(false);
        mesh_from(&mut j, "billet", Mesh::from_facets(bar(&round_ring(d, 12, turn), long, 0.0, (-0.5 * long, 0.0))));
        let to = Location { pos: Point3::new(x, y, -20.0 - under), rot: quat_from_axis_angle(2, f64::to_radians(yaw)) };
        let block = Accessory::Block { length, width, height: 20.0 };
        let cmd = InsertAccessory::new(&j.0, &block, None, AccessoryPlacement::At(to)).expect("block");
        let name = cmd.name().to_owned();
        j.1.execute(&j.0, cmd);
        let all = seat_check::findings(&j.0);
        if !all.iter().any(|f| f.fixture == name && f.what.contains(words)) {
            wrong.push(format!("{d} mm: {all:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
