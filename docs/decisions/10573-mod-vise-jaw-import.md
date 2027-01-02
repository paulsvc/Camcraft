# Decision: #10573 — imported shapes over mod vise jaws and same-solid comparison

## Chosen

1. **Report reshaped mod vise jaws once in `seat_check_mod_jaw::judge`, and ignore their old sizes in `seat_check_other` and `seat_check_judged`.**
   - After checking `(accessory, mod_jaw)` pairs, any fixture with `mod_jaw.is_some() && reshaped` emits a single `Level::Unchecked` (`fixture_seat_not_checked`) finding unless `mod_jaw::judge` already reported `"'<jaw>' has an imported shape"` for that jaw.
   - `seat_check_other::mod_vise` excludes reshaped jaws from `block_gap`, `in_front`, `beside`, `tall`, `Refit` suggestions, and `hang` confirmation; `left_the_blocks` returns `false` when any jaw on the plate is reshaped; `seat_check_judged::touching_blocks` excludes reshaped jaws from `blocks_hold` and `blocks_grip`.
2. **Match solids in `accessory::mesh::same_facets` with an O(N) fast path and a winding-preserving O(N log N) sweep (`SAME_MM = 1e-4`).**
   - Unchanged or same-order meshes return in one zero-allocation pass.
   - Otherwise, facets are sorted by `centroid_x` and matched 1-to-1 within `SAME_MM` (covering IEEE 754 `f32` roundtrips as in STL) allowing cyclic vertex rotations `[a,b,c]`, `[b,c,a]`, `[c,a,b]`.
   - Reversed winding `[a,c,b]` and changed facet multiplicity are rejected as different solids.

## Why

- Matches the existing `mod_jaw` warning contract and avoids double-reporting when an accessory meets a reshaped jaw (`block_in_mod_vise/stocks_and_shapes.rs`).
- Stops reading stale `JawParams` after a model import replaces a jaw's geometry.
- Keeps the jaw hold when the exact same solid is re-imported (reordered facets, rotated triangle vertices, or `f32` STL rounding) without introducing O(N^2) cost on unchanged fixtures or ignoring winding/multiplicity.

## Dropped

- Unconditionally emitting a second `"imported shape"` warning on a jaw alongside the `(accessory, jaw)` warning (breaks the single-finding expectation of `a_shape_imported_over_a_jaw_or_a_block_is_said_and_not_held`).
- Ignoring triangle winding or matching facet sets without multiplicity (would accept inside-out or duplicated-facet meshes as the built-in solid).
