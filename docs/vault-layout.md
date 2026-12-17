# Milestone 5 · Interactive vault layout

**Goal** — Inspect a vault, diagnose problems and try out layouts before committing changes. Move rooms, manage upgrades and assign dwellers in a single draft, then export a verified copy. Keep the entire workflow in the browser.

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

- [x] Add an optional room reader in `core/src/rooms.rs` and a synthetic multi-floor demo in `core/tests/reference.py`. Include different merge sizes, obstacles, a shaft, occupied rooms and open space.
- [ ] Compare positions against a game screenshot from the same save. Establish coordinate origin, bounds, footprint by type and merge size, obstacle geometry and special records. Keep uncertain geometry visibly unresolved and disable placement where it could affect validation.
- [x] Render a scrollable, zoomable map in `web/src/layout.rs` with selectable rooms, a list view and an inspector for type, floor, size, level, state and assigned dwellers. Link known dwellers to the roster. Preserve selection across tabs.
- [x] Test malformed, missing and duplicate records. Other editor sections must remain usable. Selection and zoom never dirty the save. Verify the demo on desktop and at 320 px with keyboard and touch.

**Verification so far** — The four-floor demo has 18 selectable records. The public sample below displays 11 after excluding the exterior marker. The schematic estimates three columns per room section and one per elevator. Map geometry still needs a matching game screenshot.

**Done when** the map matches the reference floor by floor, selection identifies the right room and opening Layout leaves an unchanged export byte-equivalent after decryption.

### 5.2 · Search, heatmaps and diagnostics

- [x] Search by room type and filter by floor, level and occupancy. Add a minimap for large vaults. Keep matching rooms accessible in the list view.
- [x] Add switchable overlays with a legend, patterns and text equivalents. Start with recorded power, occupancy and upgrade level.
- [x] Build a vault health report from the same data. Each finding explains the evidence, identifies the affected room and opens its inspector. Distinguish an unknown value from zero or a healthy result. Label saved readings separately from projections.
- [x] Support `scan vault`, `find diner` and `overlay staffing` in terminal help and completion.

- [ ] Follow up when geometry and production rules are verified. Add connectivity, capacity, production and SPECIAL suitability. Recompute diagnostics as later phases introduce room and assignment edits.

**Done when** a user can find an unpowered room from the report, locate it on the map and return to the filtered list. Verify missing readings, ambiguous references, multiple matches and no matches. All inspection actions leave the draft unchanged.

### 5.3 · Move, swap and undo

- [x] Start with idle, empty rooms of supported preview types. Lock the entrance, elevators, special records, active tasks, unresolved references and occupied rooms. Preserve room IDs, array order, levels and merge sizes.
- [x] In Rust, validate the entire proposed layout for bounds, overlap, obstacles, supported alignment, entrance reachability and elevator connections. Reject moves that could trigger an unverified automatic merge. Recheck the source gap as well as the destination.
- [x] Deliver single moves to open space first. Then allow equal-footprint swaps as one atomic action so crowded vaults can be reorganized. A failed operation leaves the draft unchanged.
- [x] Show source and destination in Review changes. Record each move or swap as one action. Support Undo and Redo from the toolbar and terminal. Revalidate dependent edits on replay, explain conflicts and clear redo after a new edit. Reset all restores the imported layout.

**Preview status** — The browser checks a combined draft in memory and discards the encrypted bytes. Rust tests reopen a synthetic move and swap with a caps edit and compare the entire JSON document. The schematic limits moves to the existing footprint bounds, requires a neighboring room or elevator, and treats each recorded rock as one blocked column. Each room section spans three columns and an elevator spans one. These are preview assumptions.

- [ ] Compare geometry and changes against matching game saves and screenshots. Test a move and a swap in a disposable profile before enabling layout downloads and history for a verified format.

**Done when** legal moves and swaps survive export, reimport and a disposable game reload. Test a blocked destination, a disconnected floor, a conflicting undo, redo after a swap, branching after undo and a canceled move.

### 5.4 · Manage upgrades

- [ ] Capture paired saves immediately before and after a single in-game upgrade. Repeat by room type, merge size and level. Separate unrelated timer changes from required updates to production, capacity, tasks, statistics and resources.
- [ ] Implement a versioned table of verified transitions with prerequisites, level limits and exact field changes. Start with one demonstrated transition. Block unknown combinations, active rooms and upgrades that would cause unsupported merges.
- [x] Offer one level at a time with before and after values. Charge estimated costs against the preview budget. Show the resulting total in Resources and Review changes, prevent overspending and undo the charge with the upgrade. Keep upgrades preview-only until cost and side effects are confirmed.
- [x] Test moving and upgrading the same room, repeated upgrades, maximum level, insufficient caps and manual caps edits in both orders.

**Preview prices v1** use the single, double and triple room upgrade tables for [Living Quarters](https://sharlikran.github.io/fsdoc/LivingQuarters.html), [Power Generator](https://sharlikran.github.io/fsdoc/PowerGenerator.html), [Diner](https://sharlikran.github.io/fsdoc/Diner.html), [Water Treatment](https://sharlikran.github.io/fsdoc/WaterTreatment.html), [Storage](https://sharlikran.github.io/fsdoc/StorageRoom.html), [Science Lab](https://sharlikran.github.io/fsdoc/ScienceLab.html) and [Medbay](https://sharlikran.github.io/fsdoc/Medbay.html). These are estimates for planning. No game version has been validated against paired saves.

The simulation uses the same eligibility checks as moves and rejects adjacent same-type rooms that could merge at the target level. The input caps amount is the budget. The encrypted preview applies the total cost once and changes only the room level for each upgrade. No simulation of production, tasks, timers, capacity or power consumption is implied. Export and history for edited copies remain disabled until these effects are established.

**Done when** the game loads the edited copy, shows the intended level and balance, runs the affected room correctly and retains changes after saving and reopening.

### 5.5 · Assign dwellers and explain recommendations

- [x] Show the room roster, available slots and eligible candidates. Rank by the verified relevant SPECIAL attribute and explain the score. Label base stats explicitly when equipment effects are unknown. Refresh suggestions after roster edits.
- [ ] Compare paired saves for a single transfer. Check room lists, dweller references, task state and any dependent fields. Block transfers when capacity, availability, references or side effects are uncertain.
- [x] Offer drag and drop and a keyboard-accessible picker. Preview both rosters before confirmation. Update both rooms and the dweller as one reversible action. Suggestions always require a user choice.
- [x] Test full rooms, unavailable dwellers, duplicate IDs, stale suggestions and undo after a transfer. Refresh staffing and suitability overlays after each change.

**Preview scope.** The [room guide](https://playtested.guide/fallout-shelter/guides/rooms/) informs the base stat mapping. Power uses Strength, Water uses Perception, Diner uses Agility and Medbay and Science lab use Intelligence. The [merged room guide](https://achievementguides.com/guides/fallout-shelter) describes six workers at full size. The planner assumes two per section. An explicit power-off reading blocks incoming transfers. Unknown power remains visible and permits a preview.

A transfer changes two ordered `dwellers` lists and one `savedRoom` reference in memory. The synthetic fixture checks those fields against the entire reopened document. Before enabling downloads, compare a disposable save immediately before and after a single in-game transfer, including task IDs, timers and room states. Verify the edited copy in game and save it again.

**Done when** a recommended transfer survives export, game reload and another save with the dweller in exactly one intended room. Unrelated assignments and stats remain intact.

### 5.6 · Plan, compare and apply blueprints

- [x] Start a sandbox from the current draft. Toggle between the starting layout and proposal at the same zoom and position. Summarize moves, upgrades, transfers and total cost. Flag unknown costs and show the remaining balance.
- [x] Save, reopen, rename and delete named plans locally on explicit request. Store versioned operations and a source fingerprint in IndexedDB. Keep plans separate from encrypted save history. Explain browser storage limits and allow in-memory planning if storage fails.
- [x] Check the source save and draft before applying. If either changed, show conflicts and require a fresh comparison. Validate all operations together. On confirmation, add the plan to Review changes as one undoable action. Never partially apply a failing plan.
- [x] Support `blueprint save Alpha` with confirmation before overwriting. Protect unsaved plans on exit. Canceling a plan leaves existing edits and their verification intact.

**Done when** a user can compare two named alternatives, reopen one after reload against the same starting state, apply it and undo back to the exact prior draft. Test mismatched saves, changed drafts, storage denial and insufficient funds.

### Optional refinements

Add a local PNG export with dweller names hidden by default. Consider multi-room selection for bulk edits once grouped validation and undo are reliable. Neither feature blocks the six phases.

## Evidence and export rules

A locally inspected [public sample](https://github.com/dneverson/fallout-shelter-save-editor/blob/main/public/baseline/Vault2.sav) contains 12 entries in `vault.rooms`. Fields include `row`, `col`, `type`, `mergeLevel`, `level`, `deserializeID` and `dwellers`. Some `savedRoom` values on dwellers match room IDs. It also contains `FakeWasteland`, `vault.rocks`, an empty `vault.ultracite` and task references. These observations guide investigation. One sample cannot establish universal widths, playable bounds, ID semantics or upgrade rules.

Use the same Rust validation for preview and export. Bind actions to the imported save and checked room identities. Replay the draft from the original, resolve overlapping edits into one final value per field and patch only approved byte ranges. Reject stale or ambiguous targets. Decrypt the exported copy and compare against expected edits, including all untouched assignments and unknown fields. Invalidate previous verification on every mutation. Reuse history, demo restrictions and the existing unsaved-changes dialog.

Run Rust tests and Chromium, Firefox and WebKit workflows with synthetic fixtures only. Include a combined room, resource, inventory and dweller edit, network monitoring and history reopen. Record platform, game version, operation, reload result and persistence after a second save. Keep unverified operations in demo or preview until tested on backed-up disposable copies. Never commit personal saves.

[Milestone 6](construction.md) will explore construction, demolition, merging, splitting and automated optimization in blueprint mode first. Elevator relocation, moving occupied rooms and downgrades remain outside the initial scope.
