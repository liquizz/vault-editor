# Milestone 5 · Interactive vault layout

**Goal** — Open a save, explore a floor-by-floor map, rearrange existing rooms, upgrade supported rooms and export one verified copy alongside other edits. Keep the entire workflow in the browser.

## Proposed experience

Add **Layout** to the workspace and `layout` to terminal help and completion. Use the existing green terminal theme, CRT and sound preferences. Give the map the full workspace width with a collapsible inspector and an accessible Review changes panel. On narrow screens, keep panning within the map and put the inspector below it.

Illustrative selection in the synthetic demo (spacing is schematic)

```text
VAULT LAYOUT                       [−] [+] [Fit] [List]
00  [ Entrance ][↕][ Living quarters       ][↕]
01              [↕][ Diner • L1 ][ Water   ][↕]
02              [↕][ Open       ][ Power   ][↕]

DINER    Floor 01    Level 1    2 sections    0 assigned
[Move]  [Upgrade to level 2]                 [Details]
```

Select a room, choose **Move**, then select a highlighted destination. Show a ghost footprint and the reason a blocked cell is unavailable. Confirm the placement or press Escape to cancel. Dragging is a shortcut. Keep touch scrolling distinct from dragging. Provide a floor and destination list with the same actions for keyboard and screen reader users. Label states with text or patterns as well as color.

**Upgrade** previews the next supported level, any confirmed dependent changes and the effect on caps. State explicitly whether the edit costs caps. Never silently change balances. Keep unknown effects unavailable. A wider merged room and a higher level are separate concepts.

## Delivery sequence

### 5.1 · Inspect the vault

- [ ] Add an optional room reader in `core/src/rooms.rs` and a synthetic multi-floor demo in `core/tests/reference.py`. Include different merge sizes, obstacles, a shaft, occupied rooms and open space.
- [ ] Compare positions against a game screenshot from the same save. Establish coordinate origin, bounds, footprint by type and merge size, obstacle geometry and special records. Keep uncertain geometry visibly unresolved and disable placement where it could affect validation.
- [ ] Render a scrollable, zoomable map in `web/src/layout.rs` with selectable rooms, a list view and an inspector for type, floor, size, level, state and assigned dwellers. Link known dwellers to the roster. Preserve selection across tabs.
- [ ] Test malformed, missing and duplicate records. Other editor sections must remain usable. Selection and zoom never dirty the save. Verify the demo on desktop and at 320 px with keyboard and touch.

**Done when** the map matches the reference floor by floor, selection identifies the right room and opening Layout leaves an unchanged export byte-equivalent after decryption.

### 5.2 · Move and swap

- [ ] Start with idle, empty rooms of verified types. Lock the entrance, elevators, special records, active tasks, unresolved references and occupied rooms. Preserve room IDs, array order, levels and merge sizes.
- [ ] In Rust, validate the entire proposed layout for bounds, overlap, obstacles, supported alignment, entrance reachability and elevator connections. Reject moves that could trigger an unverified automatic merge. Recheck the source gap as well as the destination.
- [ ] Deliver single moves to open space first. Then allow equal-footprint swaps as one atomic action so crowded vaults can be reorganized. A failed operation leaves the draft unchanged.
- [ ] Show source and destination in Review changes. Undo swaps together. Revalidate dependent moves on undo and explain conflicts. Reset all restores the imported layout.

**Done when** legal moves and swaps survive export, reimport and a disposable game reload. Test a blocked destination, a disconnected floor, a conflicting undo and a canceled move.

### 5.3 · Manage upgrades

- [ ] Capture paired saves immediately before and after a single in-game upgrade. Repeat by room type, merge size and level. Separate unrelated timer changes from required updates to production, capacity, tasks, statistics and resources.
- [ ] Implement a versioned table of verified transitions with prerequisites, level limits and exact field changes. Start with one demonstrated transition. Block unknown combinations, active rooms and upgrades that would cause unsupported merges.
- [ ] Offer one level at a time with before and after values. Proposed default is to charge the verified in-game cost against the draft caps balance. Show the resulting total in Resources and Review changes, prevent overspending and undo the charge with the upgrade. Keep upgrades preview-only until cost and side effects are confirmed.
- [ ] Test moving and upgrading the same room, repeated upgrades, maximum level, insufficient caps and manual caps edits in both orders.

**Done when** the game loads the edited copy, shows the intended level and balance, runs the affected room correctly and retains changes after saving and reopening.

## Evidence and export rules

A locally inspected [public sample](https://github.com/dneverson/fallout-shelter-save-editor/blob/main/public/baseline/Vault2.sav) contains 12 entries in `vault.rooms`. Fields include `row`, `col`, `type`, `mergeLevel`, `level`, `deserializeID` and `dwellers`. Some `savedRoom` values on dwellers match room IDs. It also contains `FakeWasteland`, `vault.rocks`, an empty `vault.ultracite` and task references. These observations guide investigation. One sample cannot establish universal widths, playable bounds, ID semantics or upgrade rules.

Use the same Rust validation for preview and export. Bind actions to the imported save and checked room identities. Replay the draft from the original, resolve overlapping edits into one final value per field and patch only approved byte ranges. Reject stale or ambiguous targets. Decrypt the exported copy and compare against expected edits, including unchanged assignments and unknown fields. Invalidate previous verification on every mutation. Reuse history, demo restrictions and the existing unsaved-changes dialog.

Run Rust tests and Chromium, Firefox and WebKit workflows with synthetic fixtures only. Include a combined room, resource, inventory and dweller edit, network monitoring and history reopen. Record platform, game version, operation, reload result and persistence after a second save. Keep unverified operations in demo or preview until tested on backed-up disposable copies. Never commit personal saves.

Defer construction, demolition, merging, splitting, elevator relocation, occupied-room moves, downgrades and automatic optimization until their individual rules are verified.
