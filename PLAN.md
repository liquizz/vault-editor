# Fallout Shelter web save editor in Rust

Working name • vault-editor

**First release goal** — Visit the site on a phone or computer, open a copy of a supported save, preview one change, export a separate file, and confirm the game loads it. Process saves entirely in the browser. Users must be able to access and transfer their own save files on the target platform.

## What survives from the prototype

Reviewed [studious-bassoon at 18de13b](https://github.com/liquizz/studious-bassoon/tree/18de13b/FSSEditor). The repository has no issue backlog or feature list. The code establishes this scope.

| Evidence | Decision for Rust |
| --- | --- |
| [DecryptionService](https://github.com/liquizz/studious-bassoon/blob/18de13b/FSSEditor/FSSEditor.Logic/FalloutSavesDecryption/DecryptionService.cs) and FalloutSavesService | Reproduce the file format and verify compatibility independently. |
| [Controller](https://github.com/liquizz/studious-bassoon/blob/18de13b/FSSEditor/FSSEditor.Web/Controllers/FalloutSaveController.cs) exposes import, retrieval by ID and encrypted download | Keep open and export. Add the missing operation to change the document before export. |
| Repository supports insert, list, fetch and delete. The bundled SQLite file has one metadata row and lacks the migration's JsonString column. | Start with in-memory documents. Build optional local history later. The row cannot recover a save. |
| Angular starter app and an HTTP download helper | Preserve the file picker and download experience in a responsive web UI. No existing editor screens need porting. |

## Proposed design

Build one static site with Rust, Leptos in client-side rendering mode, WebAssembly and Trunk. Serve the HTML, CSS, JS glue and Wasm from the same origin over HTTPS. No backend, account or save upload is required.

Use a Cargo workspace with a browser-independent `vault-core` library and a `vault-web` frontend. Keep the following modules in the core library.

- `src/codec.rs` converts encrypted bytes to plaintext bytes and back. Use RustCrypto crates and base64. Keep compatibility constants private to this module.
- `src/document.rs` retains original bytes and parses a working copy with serde_json using arbitrary precision and preserved object order. Check for duplicate keys before mapping objects. Reject ambiguous input. Preserve unknown fields and array order.
- `src/edit.rs` defines supported edits, validates the old value and proposed value, and returns a preview containing the path, before and after. Apply changes to a copy. Reject stale previews.
In `vault-web`, use a standard file input, with drag and drop as an enhancement. Check file size before reading. Pass bytes to Rust and keep the original and pending edits in memory. Return typed errors for invalid input and unsupported formats. Download verified bytes through a Blob URL with a distinct name such as `Vault1-edited.sav`. Release URLs after use.

Bundle assets locally, omit third-party scripts and analytics, and never include save data in URLs, logs or network requests. Clear document state on close. Explain that refreshing loses unsaved changes.

## Implementation order

### 1. Open and download an unchanged save in the browser

- [ ] Create the workspace and a minimal responsive page with Open and Download controls and ignore real saves, plaintext dumps, local databases and scratch directories. Commit only synthetic fixtures with known provenance.
- [ ] Use the old C# encryptor to produce a fixed reference from synthetic UTF-8 JSON with Unicode, nested fields and multiple blocks. Record the expected plaintext and ciphertext. Derive the passphrase from the first eight Base64 characters of UTF-8 PlayerData. Check the legacy PBKDF2 defaults against the reference and match its 32-byte key, fixed salt and IV, CBC padding and Base64 encoding.
- [ ] Test both directions against that reference. Include malformed Base64, truncated blocks, bad padding, invalid UTF-8 and malformed JSON. Read the full stream. The old implementation uses single reads that can return partial results.
- [ ] Show a read-only summary on import. Decode and re-encode the full file in Wasm before download. Compare decrypted bytes and block download on a mismatch. Test the reference in both native Rust and Wasm.

- [ ] Test a private copy from one known platform and game version. Compare decrypted bytes before and after. With the original backed up separately, check the exported copy in a disposable game profile and record the result.

**Exit check** — Both reference tests pass and the game loads an unchanged re-encoded save. If a real sample is unavailable, mark game compatibility unverified. A Rust-only round trip can hide matching encoder and decoder mistakes.

### 2. Make one useful edit

Caps are a proposed first field. The old code identifies no editable fields.

- [ ] Compare two saves from the same test vault before and after a known caps change. Confirm the exact path, numeric representation, related fields and supported range. If ambiguous, keep the field read-only until resolved.
- [ ] Add a labeled caps input, before-and-after preview, Reset and Download edited copy. Reject missing fields, wrong types and out-of-range values. Never create guessed paths. Confirm before replacing a document with pending edits.
- [ ] Decode the export and compare the entire parsed document to the input before offering a download. Allow only the approved change. Test unknown nested fields, large numbers, canceled file selection and repeated downloads.

- [ ] Load the edited copy in the test profile, verify the displayed amount, save again and reopen it. Verify the original file hash is unchanged.

**Exit check** — The game retains the new value and automated tests show no unrelated changes. The browser workflow is ready for usability testing.

### 3. Release the responsive site

- [x] Exercise keyboard focus, live validation markup, touch input, narrow screens and download retries in automated tests.
- [x] Run the synthetic edit and reimport workflow in Chromium, Firefox and WebKit with network monitoring.
- [x] Build with `trunk build --release` in CI, test under `/vault-editor/` and configure GitHub Pages to publish the tested build.

- [ ] Verify screen reader announcements with assistive technology and test file selection, download and reimport on real iOS Safari and Android Chrome devices.
- [ ] Provide platform-specific backup and restore instructions after in-game verification.

**Exit check** — A visitor can open, preview, reset, edit and download from the hosted site without installation. Report browser support separately from game compatibility.

### 4. Add optional browser history

- [x] Offer opt-in IndexedDB storage for encrypted save copies, IDs, filenames, timestamps and parent revision IDs. Explain that history is specific to the browser and site, can be cleared and is unsuitable as the only backup.
- [x] Support list, reopen, export and confirmed deletion. Keep editing and downloading available when storage is denied or full.

- [ ] Add resource or dweller edits individually once each has a confirmed schema, validation rules, a focused diff test and an in-game check.

### 5. Interactive vault layout

See the [layout editor plan](docs/vault-layout.md) for the proposed interface, save format evidence and acceptance checks.

- [ ] 5.1 Explore a selectable vault map and inspect rooms and assignments. Implemented, pending in-game geometry comparison.
- [x] 5.2 Search rooms, explore heatmaps and inspect vault diagnostics.
- [ ] 5.3 Move eligible rooms, swap equal-size rooms and undo or redo actions. Preview implemented, pending in-game verification before export.
- [ ] 5.4 Preview room upgrades with coordinated caps edits. Cost previews implemented, pending paired game saves and reload tests before export.
- [ ] 5.5 Recommend dwellers by SPECIAL and reassign eligible dwellers. Preview implemented, pending paired saves and in-game verification before export.
- [x] 5.6 Save named local blueprints, compare layouts and apply a reviewed plan to the in-memory draft.

### 6. Construction and optimization

See the [construction and optimization plan](docs/construction.md) for the demo walkthrough, proposed rules and acceptance checks. Structural changes stay in local blueprints until each operation is verified in game.

- [ ] 6.1 Build a single Storage room with placement feedback and reversible local plans.
- [ ] 6.2 Preview demolition and protect access to remaining rooms.
- [ ] 6.3 Merge and split compatible empty rooms explicitly.
- [ ] 6.4 Suggest staffing improvements with an explanation and user confirmation.
- [ ] 6.5 Suggest moves and swaps to free contiguous space on a selected floor.

## Release checks

Run cargo fmt --check, cargo clippy --all-targets -- -D warnings and cargo test in CI using synthetic data. Track platform, game version, unchanged export, edited export and reload outcome in a compatibility table. Claim support only for tested combinations. Leave automatic live-save replacement, cloud synchronization and hosted accounts outside the initial release.
