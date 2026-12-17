# Vault Editor

[Open Vault Editor](https://liquizz.github.io/vault-editor/)

A browser-based Fallout Shelter save utility written in Rust and Leptos. All processing happens in WebAssembly on the device.

Choose **Try demo** to explore the editor with fictional data. The demo supports editing and verification. Downloads are disabled because the sample is incomplete.

![Vault overview with current balances and the review panel](docs/overview.png)

## Terminal controls

The [start screen](docs/terminal.png) accepts `open` and `demo` at the `VLT:/>` prompt. With a save loaded, type `overview`, `resources`, `dwellers`, `inventory` or `layout` to navigate. Enter `help` for the commands available on the current screen. Commands only trigger local interface actions.

Type the first letters of a command to see a muted inline suggestion. Press **Tab** or **Right Arrow**, or tap the **Tab** button to complete it. **Escape** dismisses the suggestion. **Enter** runs the command.

**Sound** starts enabled after interaction. The editor synthesizes short key clicks, navigation tones and feedback for commands, opening, verification and closing with Web Audio. Choose **SOUND ON** to mute immediately. The site remembers this preference in browser storage when available. Sound is optional and requires no audio downloads.

Choose **CRT ON** in the header to turn off the scanlines, glow and blinking cursor. The cursor also respects reduced-motion preferences. The [VT323 typeface](web/fonts/OFL.txt) is bundled locally under the SIL Open Font License.

## Workflow

1. Open a copy of an encrypted save up to 8 MiB. **Overview** shows available resource balances, roster size and stored item count.
2. Switch between **Resources**, **Dwellers**, **Inventory** and **Layout**. Drafts, selections and filters stay in memory while navigating. Only available sections appear.
3. Check **Review changes** beside the editor or below it on [mobile](docs/mobile-inventory.png). Choose an edit to undo it or **Reset all** to revert the entire draft.
4. Choose **Verify changes**, then **Download edited copy**. Further edits invalidate the verified download. Closing the file or refreshing discards the draft.

## Vault map

Choose **Try demo → Layout** or type `layout` after opening a supported save. Scroll or swipe to pan and use **−** and **+** to zoom. Select a room to see its floor, column, level, section count, recorded state and assigned dwellers. Choose a linked name to open the roster. **List** provides the same selection controls in floor order.

![Science lab with one open destination and two matching Storage rooms](docs/layout.png)

Search for a room type or combine floor, level and occupancy filters. The map dims excluded rooms and the list shows matches only. Use the minimap under the inspector to jump to a room.

**Power**, **Staffing** and **Level** show recorded values. Staffing counts assigned IDs. **Fit** shows the average relevant base SPECIAL score for supported rooms. **Scan vault** checks the whole vault for unpowered rooms, missing readings, repeated assignments, mismatched room references and unresolved dweller IDs. Choose a finding to inspect its room, then **Back to results** to restore your filtered view.

Try `find diner`, `scan vault`, `overlay power`, `overlay staffing`, `overlay fit`, `overlay level` and `overlay off` from any workspace tab. The `find` command accepts a partial display name or saved room type and starts a fresh search.

### Preview room moves

1. In **Try demo → Layout**, select the **Science lab** on floor 02. Choose **Move**, then select **Move here** on floor 03 or a highlighted Storage room to swap. You can also drag a room or use the destination dropdown in Map or List view.
2. Check the floor and column preview. Choose **Confirm** to update the draft, or **Cancel** or Escape to leave the layout alone. Swaps count as one change.
3. Use **Undo** and **Redo** or type `undo` and `redo` for layout actions. Review changes lets you remove an earlier action if the remaining placements still work. **Reset layout** keeps your other edits.

**Layout previews stay in memory.** Verify changes checks the combined encrypted preview and reopens it locally. Game compatibility is unconfirmed. Download and history for the edited copy are unavailable while layout changes are pending. To export your other changes, reset the layout and verify again. Closing or refreshing loses unsaved previews. Save a blueprint to keep its operations locally.

Only supported idle, empty rooms with sufficient reference and task data are eligible. The schematic checks room widths, recorded rocks, overlap, possible merges and paths to the entrance via adjacent rooms and aligned elevators. Widths are approximate, floors use the save’s row numbers and diamonds mark recorded rocks within the displayed area. Elevators count toward the room total. If inferred room footprints overlap, only the list is available. Missing or unsupported room records can hide Layout without preventing other edits.

### Preview room upgrades

In **Try demo → Layout**, select **Storage** on floor 00. Choose **Upgrade**, check the estimated cost and remaining caps, then choose **Confirm upgrade** or **Cancel**. Each confirmation raises the level by one. The map, level overlay and inspector reflect the draft.

![Storage upgrade confirmation showing the estimated cost and remaining caps](docs/upgrade.png)

**Resources** lets you set the caps budget before upgrades. **Overview** shows what remains. **Review changes** lists the charge for each upgrade. If the budget drops below committed costs, increase it or undo an upgrade to resume verification. Layout undo and redo include the cost. **Reset layout** keeps your manual caps entry.

Costs use [community price tables](docs/vault-layout.md#54--manage-upgrades). Level and caps changes are preview-only. Production, power use, timers and capacity effects remain unverified and are excluded from the simulation.

### Preview staff transfers

In **Try demo → Layout**, select the **Science lab** on floor 02. Under **Staff assignments**, choose Pia West with the keyboard, mouse or touch. You can also select **Power** and drag Pia’s name from the inspector onto the lab. Compare the two rosters, then **Confirm transfer** or press Escape. **Undo** restores both rosters in their original order.

![Science lab candidates ranked by base Intelligence](docs/staffing.png)

The picker uses your draft SPECIAL values and excludes equipment bonuses. Change Miles Chen’s Intelligence to 10 in **Dwellers**, then return to the lab to see the ranking change. **Fit** uses the first letter of the relevant stat and the room average. It does not predict production.

Transfers are limited to eligible workers already assigned to supported rooms. Conflicting references, busy rooms and missing status data can prevent suggestions. Capacity is estimated at two workers per section. **Transfers are preview-only** until game saves confirm the effects on tasks and production.

### Plan and compare blueprints

1. Choose **Try demo → Layout → New blueprint**. The sandbox starts with your current draft and remaining caps. Upgrade the Science lab and transfer a worker. Your existing review and verification stay intact.
2. Enter a name and choose **Save plan**, or type `blueprint save Alpha`. Undo the transfer and save as **Delta** to keep both alternatives.
3. Switch between **Starting layout**, **Proposal** and **Compare saved…**. The map keeps its zoom and pan. The summary counts swaps as one move and includes estimated upgrades. Move and transfer costs are unknown and excluded.
4. Choose **Proposal → Apply plan** and confirm. Review changes shows a single reversible layout preview. **Close plan** leaves the draft alone. Layout downloads remain disabled.
5. After reload, open the same vault with the same starting edits. Under **Local plans**, select a saved name and choose **Open plan**. Change the name field and choose **Rename**, or choose **Delete plan** and confirm.

![Blueprint proposal with a Science lab upgrade and one transfer](docs/blueprints.png)

Plans are separate from save history. They contain names, operations and fingerprints of the source and starting edits. They do not contain the vault file. Anyone using this browser profile can access them. Clearing site data or browser storage eviction can erase plans. If storage is blocked, you can still plan and apply in memory. Keep the original file and a record of starting edits.

### Build Storage in a blueprint

In **Try demo → Layout → New blueprint → Build**, choose a striped **+ L1** site or select **F02 C22–24** from the list. Choose **Confirm build** to add one level 1 Storage section. Clicking an occupied space or a rock explains why the site is blocked. Press Escape to cancel.

Use **Undo**, **Redo** and **Starting layout** to compare changes. **Save plan** keeps the proposal in this browser, including the imported room IDs used to check replay. Construction costs, power and capacity effects are unknown. Plans containing construction cannot be applied or exported. Undo the builds to apply other eligible changes.

![Storage construction preview with four sites and floor 02 selected](docs/construction.png)

## Local history

History is optional. Opening, editing, verifying and downloading alone never add a revision. The demo cannot be saved.

- Choose **Save original to history** below the workspace to keep a verified copy of the imported file. Choose **Save edit to history** after verifying changes to keep that version. Each click creates a separate revision.
- Close the file and expand **Local history** on the start screen. Revisions appear newest first with a filename, local timestamp and ID. **From #** identifies the saved source revision. To build a chain, reopen a revision before editing it. Edits from the same source are siblings.
- **Reopen** checks the save again. **Export** prepares a verified download link. **Delete** asks for confirmation and removes only that revision. Derived copies keep their source ID.

IndexedDB stores game-encrypted files and readable metadata in this browser profile for this origin. There is no extra password. Anyone using the profile and other apps on the same origin can access the data. Clearing site data, private browsing or browser storage cleanup can remove it. Keep independent backups. When storage is blocked or full, download your copy directly.

## Resources

| Group | Resources | Accepted values |
| --- | --- | --- |
| Currency | Caps, Nuka-Cola Quantum | Whole numbers |
| Utilities | Food, water, power | Up to two decimal places |
| Medical supplies | Stimpaks, RadAway | Whole numbers |

The editor accepts 0 through 999,999. Actual game storage capacity may be lower. Missing or unsupported fields remain unavailable. Ambiguous resource paths disable editing. An unchanged copy is always available for valid saves.

Resource edits replace only selected number tokens in `vault.storage.resources`. The editor preserves the original decimal precision where possible, historical balances, bonuses and unknown fields. Each download is decrypted and compared with the intended plaintext before being offered. Base64 whitespace may change.

## Inventory

Search by item name or internal ID and filter by category. The initial list shows items in the original save. Choose **Show catalog** for 22 junk items and 7 outfits, including items absent from the save. Catalog IDs come from the [junk data](https://github.com/dneverson/fallout-shelter-save-editor/blob/HEAD/public/gamedata/junk.json) and outfits observed in the public sample. Availability may vary by game version.

Use the plus and minus buttons or enter a quantity from 0 to 999. Zero removes all editable copies of that item. Pending edits stay visible in the review panel when filtered out. Choose **Undo** to revert one quantity or **Reset all** to clear all edits across the vault. The editor does not calculate storage capacity.

Only standard unassigned records in `vault.inventory.items` can be edited. Assigned records, pets, unknown categories and records with extra metadata are read-only. Equipped gear stays untouched. The editor preserves retained records in order, appends additions and may normalize whitespace between records. Saves without a readable inventory array omit this panel.

## Dwellers

Search by original name or ID, then select a dweller. Drafts stay attached to the original ID while switching people. Review all pending changes in the shared panel. Reset one dweller or use **Reset all** to clear roster, inventory and resource changes. Verify and download once for the combined edit.

- First and last names accept up to 32 characters each.
- Base SPECIAL scores accept 1–10. Equipment modifiers and training XP are preserved.
- Level accepts 1–50. This edits the stored level only. XP, level-up state and maximum health may no longer correspond to that level.
- Happiness accepts 0–100. Current health accepts 1 through the saved maximum for living, non-irradiated dwellers with supported health data.

Missing or ambiguous roster data can disable editing. A duplicate dweller ID disables the roster. Resource downloads remain available independently.

Keep an independent backup. Export has been tested with a [public sample](https://github.com/dneverson/fallout-shelter-save-editor/tree/HEAD/public/baseline), but loading the result in-game is still unverified. Unsaved drafts stay in memory until closed or refreshed.

## Run locally

Install stable Rust with rustup and install Trunk. From the repository root run

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
cd web
trunk serve
```

Open the local address printed by Trunk. For a static build run `trunk build --release` from `web/` and serve `web/dist/` over HTTP.

## Verify

```sh
cargo fmt --check
cargo test --locked --workspace
cargo clippy --workspace --target wasm32-unknown-unknown -- -D warnings
```

The tests use synthetic files generated by `python3 core/tests/reference.py` with OpenSSL. The cryptographic parameters follow the [C# prototype](https://github.com/liquizz/studious-bassoon). A fixture from that implementation and an in-game check remain outstanding. Keep personal files out of version control.

See [the roadmap](PLAN.md) for the next steps.

### Browser tests

Run `trunk build` inside `web/`. From the repository root, serve the built site with `python3 -m http.server 8517 --bind 127.0.0.1 --directory web/dist`. In another terminal at the root run

```sh
npm ci --prefix tests
tests/node_modules/.bin/playwright install --with-deps chromium firefox webkit
node tests/browser.cjs
node tests/release.cjs
```

The full Chromium suite covers the editor, terminal, audio and layout. The release suite uses Chromium, Firefox and WebKit at 320 pixels wide with touch enabled. It checks keyboard focus, accessible validation messages, reset, repeated downloads, exact bytes, reimport and network activity during processing. It also covers optional history, parent IDs, deletion, storage denial and failed writes. Set `VAULT_URL` to test a hosted build.

Real iOS Safari, Android Chrome, screen reader announcements and in-game loading still need manual verification. Keep the original save backed up separately. Try changes on a disposable profile and restore your backup if the game fails to load or retain them.

## Continuous integration

[CI](https://github.com/liquizz/vault-editor/actions/workflows/ci.yml) runs on pushes and pull requests to main and on manual dispatch. The test job checks formatting, runs workspace tests and Wasm Clippy, builds the optimized app for `/vault-editor/` and runs both browser suites. On pushes to main, GitHub Pages publishes the tested static files after tests, Trivy and the SonarQube quality gate all pass for that commit. Trivy scans the filesystem for vulnerabilities, secrets and misconfigurations on the same events and every Monday at 06:00 UTC.

Download the `trivy-report` SARIF artifact from a workflow run within 14 days. The report includes all severities. High and critical findings fail the job, with unfixed vulnerabilities excluded from the gate. Workflow logs and artifacts are public. Never commit personal saves or secrets.

The **SonarQube quality gate** job runs in CI on pushes to main and manual runs on main. The current Community server analyzes main only. Pull requests run tests and Trivy without SonarQube credentials. Configure the `vault-editor` project on a SonarQube server reachable from GitHub-hosted runners. Set these [repository secrets](https://github.com/liquizz/vault-editor/settings/secrets/actions) and run the workflow manually to verify setup.

- `SONAR_HOST_URL` holds the server base URL.
- `SONAR_TOKEN` holds a project analysis token with Execute Analysis permission.

CI collects JavaScript coverage from Chromium during the release suite. Run `COLLECT_COVERAGE=1 node tests/release.cjs` against a local build to reproduce `coverage/lcov.info`. The report merges execution of `web/src/history.js` and `web/src/plans.js` across reloads. Rust tests run separately and are outside this JavaScript coverage report.

The scanner waits up to five minutes for the submitted analysis. Missing secrets, scan errors, a timeout or a failing gate fail CI and block Pages deployment. The last successful deployment stays live. Manual runs check the gate without deploying.
