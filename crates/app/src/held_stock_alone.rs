//! Closed bodies of the surface of an uncut stock (#9505): what the proof of a lying
//! round reads from the model itself.
//! Provenance: our own design; two facets of one body share an edge that only these two
//! have (#8587), and the labelling is the union-find of the piece module.

use std::collections::BTreeMap;

use super::super::{Held, Uncut};
use super::root;
use crate::geometry::{Point3, Triangle};

type Corner = [u64; 3];

/// The bodies of `facets`, each as the facets of it; `None` when the surface is not
/// closed with all facets of a body turned the same way: each edge is then not of two
/// facets that run along it against each other. A facet with two corners in one place
/// has no side and is left out.
fn closed_bodies(facets: &[Triangle]) -> Option<Vec<Vec<usize>>> {
    let corner = |p: Point3| -> Corner { [p.x, p.y, p.z].map(|v| (v + 0.0).to_bits()) };
    let mut edges = BTreeMap::<(Corner, Corner), Vec<(usize, bool)>>::new();
    let mut real = Vec::new();
    for (k, t) in facets.iter().enumerate() {
        let [a, b, c] = [corner(t.a), corner(t.b), corner(t.c)];
        if a == b || b == c || c == a {
            continue;
        }
        real.push(k);
        for (p, q) in [(a, b), (b, c), (c, a)] {
            edges.entry((p.min(q), p.max(q))).or_default().push((k, p < q));
        }
    }
    let mut up: Vec<usize> = (0..facets.len()).collect();
    for two in edges.values() {
        let [(a, ahead), (b, back)] = two[..] else { return None };
        if ahead == back {
            return None;
        }
        let (a, b) = (root(&mut up, a), root(&mut up, b));
        if let Some(r) = up.get_mut(a.max(b)) {
            *r = a.min(b);
        }
    }
    let mut bodies = BTreeMap::<usize, Vec<usize>>::new();
    for k in real {
        bodies.entry(root(&mut up, k)).or_default().push(k);
    }
    (!bodies.is_empty()).then(|| bodies.into_values().collect())
}

/// Six times the volume that the facets enclose: under 0 when they look inward.
fn volume6(facets: &[Triangle]) -> f64 {
    let Some(o) = facets.first().map(|t| t.a) else { return 0.0 };
    let from = |p: Point3| (p.x - o.x, p.y - o.y, p.z - o.z);
    facets
        .iter()
        .map(|t| {
            let (a, b, c) = (from(t.a), from(t.b), from(t.c));
            a.0 * (b.1 * c.2 - b.2 * c.1) + a.1 * (b.2 * c.0 - b.0 * c.2) + a.2 * (b.0 * c.1 - b.1 * c.0)
        })
        .sum()
}

impl Held {
    /// The facets that the small grip reads of an uncut stock; `None` for a box, and
    /// where no surface is known.
    pub(crate) fn surface_facets(&self) -> Option<&[Triangle]> {
        match self.kept.whole.as_ref().or(self.kept.one_body.as_ref())? {
            Uncut::Mesh(all) => Some(all),
            Uncut::Box(_) => None,
        }
    }

    /// Is that surface one closed body with all facets turned outward? A model inside
    /// out is not: what it says of its grip stays.
    pub(crate) fn surface_is_one_body(&self) -> bool {
        let out = |f: &[Triangle]| volume6(f) > 0.0 && closed_bodies(f).is_some_and(|b| b.len() == 1);
        self.surface_facets().is_some_and(out)
    }
}
