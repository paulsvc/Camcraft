## #10576 - Refuse a second work offset or shifted zero under `startPoint: g92` in `brother-hs-wire.cps`

**What was decided.** With the default option `startPoint: g92`,
`assets/posts/brother-hs-wire.cps` now records the first wire section's
`WorkOffset`, `SetupName`, `OriginX`, and `OriginY` (`firstWcs`) and refuses
any later wire section that either uses a different work offset word or shares
the same work offset word with a different XY origin (`> 1e-6 mm`). Both
refusals name both setups and the option title `Work offset word (G54..)`,
set `wcsMismatch = true`, and return before writing the refused section's
notes, `G0`, `M00`, `G40`, or cutting moves.

Every other wire/EDM post in `assets/posts/` was audited for the same gap:

| Post | Behaviour | Status |
|---|---|---|
| `brother-hs-wire.cps` | Default `startPoint: g92` wrote one `G92` and skipped `wcsWord` | **Fixed** (refuses second work offset or differing origin) |
| `wire-iso.cps` | Writes `if (wcsWord) block([wcsWord]);` on every `onSection` (line 323); writes no `G92` | Safe (no change) |
| `sodick-ln2w.cps` | Refuses non-`G54..G59` (lines 506-509), writes `block([wcsWord]);` on every `onSection` (line 524); writes no `G92` | Safe (no change) |
| `sodick-wire.cps` | Refuses non-`G54..G59` (lines 396-399), writes `block([wcsWord]);` on every `onSection` (line 409); writes no `G92` | Safe (no change) |
| `g-edm.cps` | Refuses more than one wire section (lines 206-209) and any non-`G54` offset (lines 220-223); writes no `G92` | Safe (no change) |
| `agie-native.cps` | Metadata stub for `crates/app/src/posting_agie.rs`, which refuses multi-setup groups (line 163); writes no `G92` | Safe (no change) |
| `sinker-iso.cps` | Sinker EDM; writes `block([wcsWord]);` on every `onSection` (line 251); writes no `G92` | Safe (no change) |

**Why.** Under `startPoint: g92`, `brother-hs-wire.cps` sets the coordinate
frame once on the first start point (`if (g92 && !started)`) and never emits
`G54..G59` (`if (!g92 && wcsWord)`). A second setup on a different work offset
(or on the same offset with a different XY origin in a raw stream that bypasses
`crates/app/src/posting_wcs_slot.rs`) would silently cut in the first setup's
`G92` frame at the wrong position. Per the Prime Directive, a wrong frame is
refused by name instead of posting.

**Considered and dropped.**
- Emitting a second `G92` at the second setup's start point: rejected because
  the post cannot know the physical offset between two setups' start holes on
  the machine, and would need a separate setup/stop workflow.
- Switching the default `startPoint` from `g92` to `work-offset`: rejected as
  unnecessary churn; the HS-70A workflow uses `G92` by default for single-frame
  programs, and `startPoint: work-offset` remains available for multi-offset
  jobs.
- Checking only `wcsWord` and ignoring `OriginX`/`OriginY`: rejected because a
  raw stream sent straight to `post::engine::run_with` bypasses the app's
  `posting_wcs_slot` guard and would silently shift the second setup by
  `(orgX1 - orgX2, orgY1 - orgY2)`.

**Cost to change later.** Low — `checkG92Wcs()` is isolated to a few lines in
`assets/posts/brother-hs-wire.cps` and pinned by four tests in
`crates/app/tests/brother_hs_wire_post_options.rs`.
