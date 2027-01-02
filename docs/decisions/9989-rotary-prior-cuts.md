## #9989 point 1 - rotary shank/holder law reads credited earlier cuts conservatively

**Decided.** Wire `rest::prior_cuts`'s credited operations into `verify::rotary_hits_after`
(`crates/sim/src/verify/rotary_prior.rs`) via `rotary_law::rotary_into_after`.

Before judging the current rotary operation, each credited earlier operation in the same setup
is carved conservatively into the radial field (`Field::m`, never below `Field::p`) using the
same convex whole-cell slab proof as `rotary_ladder_carve` (#7511):
- Only operations passing `rest::prior_cuts`'s `credited()` filter are read: same setup, solid
  `EndMill`/`BullNose`/`BallNose` (non-indexable), unsuppressed, uncompensated (`comps.is_empty()`),
  no pattern folders, nothing ahead of an active `Probe { set_wcs: Some(_) }`, and only under an
  exact-path post (`posted_exact`).
- Each prior cutting solid is shrunk inward on every free face by `PRIOR_MARGIN = 3.0 * ARC_FIT_TOL`
  (0.03 mm, matching `rotary_ladder_carve::SURE`) via `rotary_geom::prior_shapes`. For cylinders,
  `z_lo = z0.max(margin)` so a bull nose whose corner radius is smaller than `margin` still keeps
  the full bottom margin (matching `rotary_ladder_carve::pieces`).
- A cell `(iv, j)` is lowered from `M` to `m'` only when all 8 corners of the cell slab
  `[v_lo, v_hi] × [θ_lo, θ_hi] × [m', top.max(ceil[k]) / cos(dθ / 2)]` lie inside **one** straight,
  non-turning swept prior motion. Two motions never join to prove one cell part, and cell-center
  rays never erase thin uncut fins, wedges, or cusps left between two rough cuts.
- `ceil[k]` (`crates/sim/src/verify/rotary_prior_ceil.rs`) is an initial per-cell upper bound on
  standing radius: exact `R` (+ float drift `<= 1e-6`) for a coaxial declared `RoundBar` (with
  `part` inside it), and stamped from every triangle's farthest vertex over its padded cell
  footprint (matching `rotary_ladder_field::StockField::stamp`) for closed mesh stock (stepped,
  flanged, box, hex, or carried stock) and non-coaxial `RoundBar::solid()`. Open meshes, missing
  stock, and non-finite coordinates fail closed (no prior-cut carving).
- Rapids, non-finite moves, `arc` moves, C-axis `rotary` moves, moves before the first pose in
  a posed path, and direct `sim` cutters with `outline`, `undercut`, or `pilot` carve nothing.
- Any move that states a degenerate axis (`Some([0, 0, 0])` or non-finite), turns the tool
  (comparing normalized unit tool-axis vectors with `SAME_POSE = 1e-9`, never canonical `[A, B]`
  letters), or does not start where the previous move ended (`m.from != at`) is **not** swept: only
  the tool standing still at its known ends counts.
- `stepdown_digest` digests every credited predecessor's tool (`corner`, `flute_len`, `pose`, and
  `digest_of`) and `posted_exact::term` under the scoped salt `rotary-verify-prior-cuts-9989` for
  rotary kinds other than `RotaryFlow { stepdown: Some(_) }` (which keeps its existing
  `rotary-flow-prior-cuts-7511` salt). **Migration note:** a saved project with a rotary operation
  behind a credited cut opens `Stale` once after this change, also when nothing was credited, and
  must be regenerated before posting.
- `posted_exact::posted` refuses posting a rotary op that actually relied on earlier cuts
  (marked by `ROTARY_PRIOR_NOTE` only when raw stock reported a stock hit that the prior cuts
  cleared, matching #8152's `FACE_FLOOR_NOTE`) under a blending post or with smoothing enabled.
  A rotary op whose flute clears the raw stock alone is not marked and posts on any post.

**Why.** In Job 2 of #9852, a short-flute ball finish (3.18 mm) following a 20 mm-flute rough
(0.4 mm left) had 0 real metal in the shank/holder yet received 15 false `ShankHit` findings
because the radial field always started from the whole setup stock. Cell-center-only ray carving
and turning-move sweeps (found in #10555 review: `8309782445`, `8310522428`, and `8312542150`) let
thin fins, wedges, cusps, turning over-carves, and non-round/non-coaxial cell-boundary overhangs
slip past the check; the 8-corner single-motion slab rule, per-cell upper bound `ceil[k]`, and
endpoints-only turning rule eliminate that entire class.

**Not changed.** `rotary_turn_law` (rapid turn check) and `rotary_first_law` (first traverse)
still read the whole setup stock on the safe side. `rotary_flute` reads the finished part `P` and
is unaffected. `rotary_hits` and `rotary_hits_in` keep their signatures.

**Cost to change later.** `crates/sim/src/verify/rotary_prior.rs`,
`crates/sim/src/verify/rotary_prior_ceil.rs`, `carve_slab` in `rotary_prior.rs`, `prior_shapes` in
`rotary_geom.rs`, `rotary_verify_cuts` in `crates/app/src/rest/prior_cuts.rs`, and the single call
site in `crates/app/src/operation/generate.rs`.
