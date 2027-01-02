## #10546 - Sloped earlier cuts are checked in law (c4) even when filed above `clear`

**Decided:** In `crates/sim/src/verify/kerf_left.rs`, `Left::stands` now falls back to `self.rest.index.near(q, end.max(floor)).find_map(top)` whenever `near_down(q, floor, end)` finds no bridging cut, removing the `(!self.stands_if_cut_whole(q, limit))` guard.

- `Rest::cut` files every sloped move (ramp or helix) at its shallower end `max(z0, z1)` so conservative readers like `surface_before` never assume the whole span reached the deeper end.
- That filing hid earlier sloped cuts from `near_down(q, floor, end)` whenever the second pass's `clear` height sat between the first pass's low end and its shallower end.
- The `(!self.stands_if_cut_whole(q, limit))` guard then blocked the fallback `near(q, end)` search whenever `surface_before` saw only that shallower end above `limit`, causing false `ShankHit` verdicts on a second helix or ramp beneath an earlier one with a short flute and a full-width shank.
- Each candidate cut checked by `near(q, end.max(floor))` still runs `top` (`m.from.z.min(m.to.z) <= clear`, `m.from.z.max(m.to.z) + more > clear`, `self.rest.clears(c, q)`, and `self.high_over(m, c, q, clear)`), so it credits only the Z span its own flutes actually swept across the column `q` (via `Move::segments3(self.tol)` and `starts_under`).
- Leaving out the first helix, shortening the flute below the vertical spacing, or making the shank wider than the cutter (judged by laws (c)/(c5)) all still keep their `ShankHit`.
- No stamp salt is added: this change only removes false `ShankHit` refusals on stock already swept by an earlier cut's flutes; it does not acquit any previously clean path or weaken real shank-hit detection.

**Why:** Issue #10546 reported 8 runs on `main` falsely held by `ShankHit` on the second half of a second helix/ramp in the same place (or right after it) with a short flute and a shank as wide as the cutter.

**Considered and dropped:**

- Changing `Rest::cut` / `move_cuts` to file sloped chords at their midpoint or low end: `Rest::cut` is shared by the rapid and gouge laws, which must keep the conservative shallower-Z bound over the whole span.
- Restricting the fallback to exact helix matches or adding a special-case turn check: removing the stale `stands_if_cut_whole` guard fixes both helixes and ramps uniformly through the existing `high_over` span proof.
- Keeping `stands_if_cut_whole` as a fast path for `Left::stands`: it was not only an optimization; it skipped valid flute-swept spans of earlier sloped cuts.

**Cost to change later:** one line in `crates/sim/src/verify/kerf_left.rs` and the corresponding assertion in `kerf_left_tests.rs`. No stored field, stamp, or file format changes.
