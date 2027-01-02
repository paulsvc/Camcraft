# #10588: a cut part standing on one edge on a top is never silent

Refs #10588, #9505.

## #10588 - Sharp edge on a top uses `is_round` for cut stock too, and held shadows always check the region

- **Root cause (proven on `52576405f9` across the 40-row square-bar table from #9505 comment 8312628162):**
  1. `Held::on_a_line` samples only 16 directions (11.25° apart) over the dexel grid columns, so at yaw 5°, 7°, 15°, 30°, and 40° it returns `false` on a cut 20 mm square bar lying on one edge (whereas at 3°, 10°, 12°, 20°, and 45° it returns `true`).
  2. When `on_a_line` returns `false`, `Contact::grip` (`seat_check_grip.rs`) gated `scan::is_round` behind `edges && self.top.is_some()`. On a cut stock (`!has_surface()`), it fell through to `scan::draws_back`, which returns `true` for a 90° sharp edge. That silenced 9 of the 11 rows (whenever `of_region` hit the edge on both `reach` and `one`). The 5 rows that happened to say `"only 0.020 / 0.024 / 0.016 mm"` only did so because `reach` missed the 0.016–0.024 mm edge on the 0.03125 mm lattice and returned `Grip::Unread`.
  3. On the remaining 2 rows (`yaw=15°, under=0.015 mm` and `yaw=40°, under=0.015 mm`), the 0.010 mm wide diagonal edge fell short of `ENOUGH` along Y (`on1 = 0.5694` and `0.8914`), so `wide` was `false`. Meanwhile `deep(1, u, d)` projected the diagonal edge across the sampled `on[0]` pieces into a blunt curve that satisfied `scan::is_round`, returning `Grip::Held` without calling `region::of_region`.
- **Chosen:**
  1. In `crates/app/src/seat_check_grip.rs` (`Contact::grip`): use `scan::is_round` whenever `self.top.is_some()`, regardless of `has_surface()`. Because `is_round(p)` implies `draws_back(p)`, this is strictly monotonic: it can only add a `Small` finding where `Held` was silent and can never remove a finding or weaken a hold.
  2. In `crates/app/src/seat_check_feet.rs` (`at_foot`): call `region::of_region(&c, [f.0, f.1])` whenever `shadows == Grip::Held && (wide || !s.held.has_surface())`. On an uncut stock the exact surface never drops pieces of a narrow edge; on a cut stock a `Grip::Held` shadow with `!wide` can hide a narrow diagonal edge whose partial scan fell short of `ENOUGH` while its projected shadow looked blunt to `is_round`.
- **Why:** Fixes all 11 silent rows in the 40-row table with two minimal, monotonic guards without changing uncut-stock behaviour (keeps `1B block of 40 mm, bar 10 mm from X 18.9` in `grip_needless.rs` silent). Preserves every existing `"line only"` finding on yaw 3°, 10°, 12°, 20°, 45° and preserves `"only 0.020 mm"` on `(15°, 0.010 mm)` (the #9505 PR 2c pin case). Keeps the flat-sitting twin silent.
- **Dropped:**
  - Increasing direction count or switching to rotating calipers in `Held::on_a_line`: would change existing `"only ... mm"` words (including `(15°, 0.010 mm)` and any narrow flat strip up to `2.5 * sqrt(w * TOL)` turned off the 16 angles) into `"line only"`, and still would not cover contacts where `on_a_line` legitimately returns `false` on a sharp edge.
  - Changing `SCAN` lattice step `0.03125`: only shifts which widths fall between samples, does not prevent `draws_back` or diagonal-shadow `is_round` from silencing a sharp edge.
- **Cost to change:** Two one-line conditions in `seat_check_grip.rs` and `seat_check_feet.rs`. Note: a lying round bar (smooth or faceted) on a top still satisfies `is_round`.
