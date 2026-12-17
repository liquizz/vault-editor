# Milestone 6 · Construction and optimization

**Goal** — Try structural changes in a local blueprint, compare alternatives and understand the tradeoffs before choosing a design. Start with a playable workflow in the synthetic demo. All rules below are proposed simulation rules until checked against game saves.

## First walkthrough

1. Open **Layout → New blueprint → Build**. Choose a single level 1 Storage room. Preview the footprint on the map or choose a destination from the list.
2. In the demo, try floor 02, columns 19–21. The rock at column 21 blocks construction. Move the preview to columns 22–24 next to the elevator. Confirm and inspect the new room.
3. Switch between **Starting layout** and **Proposal** without losing the selection's location or zoom. Review one added room, three occupied columns and an unknown construction cost.
4. Save the proposal locally, reopen it, demolish the new room and undo. Close the blueprint and confirm the original map and any earlier resource edits are intact.

Use the existing terminal styling and sound preference. Show additions with a plus and a patterned outline, removals as dashed outlines in comparison mode, and blocked cells with a reason. Keep the inspector below the map on narrow screens. Every action needs a keyboard and touch path, visible focus, announced results and a way to cancel before committing.

## Delivery sequence

### 6.1 · Build one room

- [ ] Add a Rust simulation layer over the [existing draft](../core/src/placement.rs). Give imported rooms stable references by validated save ID and proposed rooms separate blueprint-local IDs. Never use a sorted display index as persistent identity. Reject duplicates, missing targets and stale preconditions.
- [ ] Extract shared footprint and connectivity checks. Start with Storage, one section, level 1, inside existing floor and column bounds. Require side contact, clear cells, entrance access and intact shafts. Block unresolved geometry, obstacles, overlap and potential automatic merges.
- [ ] Add Build, preview, confirm, cancel, undo and redo. Mark power and capacity effects unknown. Keep synthetic rooms out of staffing and upgrade actions until their rules are supported.
- [ ] Extend [local plans](../web/src/layout/plans.rs) with a versioned operation format. Preserve existing v1 plans and ordinary Apply behavior. Replay structural plans against the same source and starting draft. Reject unsupported versions without overwriting them. Support comparison and in-memory use when storage is denied.

**Exit check** — Complete steps 1–3 of the walkthrough and reopen a saved build. Undo restores the exact starting layout. A blocked or canceled build leaves the plan and redo history intact.

### 6.2 · Demolish safely

- [ ] Start with proposed rooms and eligible imported Storage rooms. Require empty, idle rooms with complete, consistent references. Protect entrances, elevators, active tasks, occupied rooms and unknown records. Never evict or silently move dwellers.
- [ ] Preview the vacated footprint and identify any rooms or shafts that would lose access. Reject disconnected results. Show unknown refunds and any unverified capacity impact before confirmation.
- [ ] Rebuild from the starting snapshot when removing a step. If later steps depend on it, identify the first conflict and keep the original sequence intact. Preserve room IDs, assignments and action order through undo and redo.

**Exit check** — Complete the walkthrough. Test removing a bridge, reusing a freed footprint, undo after reuse and deleting an earlier build that a later action references.

### 6.3 · Merge and split

- [ ] Offer explicit Merge for horizontally adjacent, empty, eligible Storage rooms on the same floor and level. Initially cap the result at three sections. Show both sources and the result. Never merge as a side effect of placement.
- [ ] Offer Split at a section boundary. Keep the pieces separate in the schematic and warn that the game may recombine them. Preserve the union of occupied cells and level. Track which source rooms produced each new ID.
- [ ] Validate the whole replacement as one action. Reject ambiguous neighbors, mismatched levels and unsupported widths. Explain which room blocks the change.

**Exit check** — Merge a double and single, split at either boundary, save and replay. Undo both actions and recover the original identities. Test stale selections and failure halfway through a replacement.

### 6.4 · Suggest staffing changes

- [ ] Reuse [transfer eligibility](../core/src/staffing.rs) and draft base SPECIAL values. Let users pin rooms and dwellers. Start with a single legal transfer that improves the worker's relevant base stat score from source to destination. Skip missing scores and avoid emptying a staffed room.
- [ ] Show the stat calculation, both rosters, remaining slots and any unknown power reading. Explain that this score cannot predict resource output. Recheck pins, stats, capacity and availability on acceptance.
- [ ] Put accepted suggestions into the proposal as one undoable group. Discarding a suggestion changes nothing. Use stable IDs to break ties.

**Exit check** — A synthetic case with a known best transfer yields the same suggestion on replay. A stale suggestion fails cleanly. A full, pinned or already well-matched vault can return no improvement.

### 6.5 · Suggest layout changes

- [ ] Start with one measurable goal, increasing the largest contiguous buildable gap on a selected floor. Show the previous and proposed width in sections. Count only placements that pass the build validator.
- [ ] Search legal moves and equal-size swaps of eligible empty rooms. Respect pins and fixed infrastructure. Exclude automatic construction, demolition, merging, upgrades and transfers. Prefer fewer edits for equal gains, then stable room order.
- [ ] Bound the search by a documented candidate limit, keep the UI responsive and allow cancellation. Report the best improvement found within that limit. Show each move on the map and require confirmation before adding the group.

**Exit check** — On a fragmented test floor, produce a larger usable gap without disconnecting rooms. Test a blocked gap, no improvement, cancellation and repeated runs. Undo the group in one step.

## Safety and release checks

- **Separate planning from saving.** The current save writer pairs existing records and patches known fields. Structural plans must stay in the sandbox. Disable Apply with an explanation and enforce the restriction in Rust, including mixed plans. Never pass structural steps to encrypted verification, downloads or save history. Closing a plan preserves the live draft and its verification.
- **Keep costs honest.** Show known upgrade charges separately from unknown costs and refunds. Never count an unknown refund toward available caps or show a final balance as verified. Do not infer production, storage limits or unlock requirements.
- **Test every slice.** Use synthetic fixtures for Rust validation, replay, malformed plans and unchanged live save bytes. Exercise the demo in Chromium, Firefox and WebKit, including 320 px touch, keyboard, storage failures, offline editing and no save uploads. Keep the existing CI tests, Trivy scan and SonarQube gate.
- **Investigate export independently.** For each operation, compare disposable before/after saves and matching screenshots. Record platform, game version, IDs, references, costs, capacity, timers and unrelated changes. Require a reviewed field diff, encrypted round trip, in-game reload and persistence after a second save before considering export for that combination. Keep personal saves out of the repository.

Milestone 6 is complete when all five previews pass their exit checks and users can save, compare and discard proposals without altering the source. Export support is tracked separately. New floors, rock removal, elevator relocation, occupied-room moves, downgrades and production forecasting remain outside this milestone.
