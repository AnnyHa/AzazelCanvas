# Native review inventory

Baseline: 0.4.0 has a real Windows PNG picker, hash-addressed originals, ordered per-target project data, framing, save review, reopen and verified H02/DirectXTex folder export. It has no installation manager. The approved 05b HTML adds Packs, Screens, Framing, Review, Settings, comparisons, a loading guide, import and reversible application.

| Area | Acceptance boundary |
|---|---|
| PNG, library order, save/reopen, DDS/INI export | Real workstation implementation. Keep the existing studio and its regression suites. |
| Packs, screens, comparison, review, settings | Exercise as native views. Fixture packs do not claim installed game content. |
| Conflict, original, apply, undo, update and recovery | Practice data only. Require deliberate actions and preserve unrelated targets and pending work. |
| Game compatibility and release engineering | External pending: no game observation, installer ownership, live reload, signed distribution or clean-machine portability is implied. |

## Review matrix

### Lacre 1.0.0-rc.18 · 24 December 2026

The per-user installer exited with code 0. Windows, executable version and receipt agree on RC18. The installed binary SHA-256 is `28B415DCD33E588753B3642FF331D14F907AF4DA54C8162C382A07DB9940BD4D`; the installer is `8F6D08E89150C36DB65CAABE0D3A818546949DA7B12418C5058D59B99A451252`. The retained RC17 binary and receipt match the predecessor. The installed `--diagnose` returned `consistent` on disk with 44 assets, nine menu owners, fourteen loading entries, no issues and `game_verified: false`. Core v3, `Canvas.ini` and the folder preference retained their previous hashes.

One headless debug Story run, not a comparison against RC17:

| Synthetic collections | Scenes | Slides | Reused thumbnails on promotion | Peak retained pixel bytes | Walk time (ms) |
|---:|---:|---:|---:|---:|---:|
| 5 | 105 | 35 | 34 | 17,107,200 | 11,225 |
| 10 | 210 | 70 | 68 | 17,280,000 | 19,053 |
| 20 | 420 | 140 | 138 | 17,280,000 | 39,258 |

The combined process used 58.31 CPU seconds. Observed peak working set: 51,478,528 bytes. Maximum sampled private memory: 25,337,856 bytes at 100 ms intervals. These numbers include synthetic image allocation. The two-layer pixel budget is 4 × 2,764,800 + 36 × 172,800 bytes. It excludes the retained source, checkerboard, covers, renderer, allocator overhead and in-flight work. The new optional checkerboard is 589,824 RGBA bytes instead of 2,359,296 allocated at startup. The subject lookup table adds 65,536 bytes on first use. No frame-rate, GPU, VRAM, installed idle CPU or comparative speed claim follows from this run.

**Core v3 static composition review.** All five shaders receive transparency through `w94` and use source-alpha blending. Adaptive, Bank and Loading scale the final composite alpha, or the subject alpha for character-only mode. Terminal, Store, Pioneer Podcast, Quests, Forte and loading defer partial replacements until after the native draw. Team's E01 background, the shared menu paths and Bank's header fallback use the existing draw context. Vertical scales the source alpha; Weapon and Echo defer partial replacements and restore the saved anchor. Overview and Resonance Chain retain their direct draw paths.

`CommandListCard` deliberately skips the matched native portrait and repeated draws at 0–99%. Portrait multiplies the sampled P01 alpha by the corner and bottom masks and by the opacity factor. A partial fade exposes the underlying surface, not the original character's face. At 100% the override bypasses the replacement and the native portrait returns. This boundary may look abrupt. Removing `handling = skip` would risk two faces, and substituting E01 would lose personal identity. No shader or active profile was changed. Check both characters, an unaffected neighbor, hover and 2D/3D transitions at 0, 50, 99 and 100% before considering a different composition.

**Still pending:** production visual review, real DDS navigation timing, inactive resource measurements, concurrent save and rollback exercises, and in-game reload and presentation. Check Auto after reset, both languages, reduced motion, comparison without reassignment, the three Activity sources, failed saves and edits made during a pending save. No controller or game session was exercised for RC18.

### Lacre 1.0.0-rc.17 · Core v3

The installed desktop and its receipt match the release payload. The prior RC16 pair and the prior `shuffle` profile are separate rollback targets. The read-only product diagnostic reports two collections with 22 DDS each, nine owners and fourteen loading entries. FXC and DXC compiled both stages of the five shaders. None of this confirms a visible draw or controller exclusivity.

| Pending scenario | Acceptance condition |
|---|---|
| Navigation | Check the brand button, each keyboard shortcut and Off, and mouse, keyboard and controller focus at 400, 607, 608 and 1122 logical pixels in EN and ES. Leave and return with a draft and a pending review. Check saved viewer preferences and the RC16 fallback separately. |
| Hardware | Start neutral. Hold each pair, release only one member, reconnect held, split inputs between devices and change focus. Expect one action and no stray single actions. Verify automatic and manual labels on physical Xbox and PlayStation mappings. |
| Handoff | From paused WuWa only, request activation. Check a denied foreground request and manual Alt+Tab. Confirm the pause, check for unexpected game response, and use keyboard only if the game still reacts. Verify a held stick delays return and focus loss cancels it. No shortcut from an unrelated app. |
| Image | Drag to 0%, 37% and 100%, compare with the original and undo a full drag once. Check both layers, subject only, Team, P01, panels and loading transitions. Review and save, reload manually, verify native draws, then check restoration and stale-write rejection. Verify both collections without Canvas. |

### Lacre 1.0.0-rc.16 · pending authorized acceptance

Use isolated data and the v2 reference, not a player's profile. Retain the RC15 baseline and conflict checks below with v2 bytes. Check RC14, v1 and any unreviewed v2 digest in read-only mode.

| Scenario | Acceptance condition |
|---|---|
| Visual navigation | At 400, 607, 608, 1020, 1021 and 1122 logical pixels, in EN/ES, check P01 covers, all nine menu tiles, Customize and Done. Keep selection across tabs. Left/Right change characters outside the strip and navigate slides in Loading. Verify Tab, Enter, Escape, named controls, XInput focus, review scrolling and cancel. No customization hotkey guide or position controls. |
| Screen and image | Check inherited random assignments remain stable while browsing. Shuffle does not change pinned menus. Test both providers, original, hidden owners, personal screens, Team, global background toggle and list-order resolution. Check layer swatches, light, RGB endpoints, rapid adjustments, undo and reset while decoding. Confirm the review excludes preview light and local metadata. |
| Loading | Run two random rounds of 14 pairs and two of each single-provider pool. Distinguish H06 and H06B, avoid repeats across round boundaries, and preserve menu draws. Check an empty hidden pool, manual, in order and out-of-range start reset. Reject shuffled files with nonzero start. |
| Saving and upgrade | Review, cancel, save, reopen, preview backup and revert. Compare bytes and reject concurrent changes. Verify the RC14 → RC16 → RC14 workflow separately, including receipts, version metadata, locked files and failed updates. Check that no mod, profile or prior setup is installed with the app. Verify F10 or next launch separately; no live synchronization claim. |

### Lacre 1.0.0-rc.15 · pending authorized acceptance

Use a disposable WWMI tree, synthetic artwork, an isolated account and the approved interactive manifest. No test below establishes live synchronization.

| Scenario | Acceptance condition |
|---|---|
| Version boundary | Valid RC14, a reformatted or different manifest, wrong provider order, malformed or absent settings: no Core write control. A broken immutable hash still blocks inventory. Check that no file is created during discovery. |
| Preview | Switch every shared menu independently, especially Guidebook, Store, Pioneer Podcast and Quests. Change priority, hide an owner and check no reassignment. Compare all three layer choices, Team without a foreground, Forte, panels, P01 and RGB endpoints. Check rapid lighting changes during decode. |
| Rotation | Match the exact 14 pairs and each seven-slide subset including H06B. Check first/last, hidden entries, automatic/manual, start reset, Back and navigation between tabs. |
| Review and recovery | In EN/ES at 400 and 1122 logical pixels, verify keyboard, UI Automation names, controller focus and scrolling. Cancel, close with a draft, confirm, reopen, preview backup and confirm rollback. Compare exact bytes. Only Canvas.ini may differ under Mods. Verify the guide uses Insert, not digits. |
| Conflicts | Between review and save change the profile, runtime, provider or settings. Try identical-byte file replacement, read-only files, hard links, directory redirection, simultaneous writers, a corrupt backup, unavailable staging and a failed rename. Expect refusal or explicit recovery status, never truncation or an instruction to reload after failure. |
| Game boundary | Separately authorize loader checks with Canvas closed. Observe F10 or next launch, temporary shortcuts including ambiguous Insert, and A/B during a full loading transition. Do not infer a successful game reload from a disk receipt. |

### Lacre 1.0.0-rc.13 · pending authorized acceptance

Use a disposable Windows account, synthetic artwork and the normal desktop feature only. Do not repoint a player's preferences. This matrix records expected behavior, not completed runs.

| Scenario | Acceptance condition |
|---|---|
| First launch, ES/EN and repair | Reject a character directory, inaccessible location, malformed Core and incomplete DDS with distinct guidance. Confirm the displayed providers, save and reopen into the layered viewer. Recover a wrong connection with `--library`. |
| One, four and ten providers | No extra cards. Check personal panels, P01, owner counts, filters, search, rotation, comparison, hiding, unhide all, reordering and saved IDs. Insert a provider before the selected one on disk and refresh. Never transfer a favorite or edit to a different identity. |
| Rapid navigation | Alternate collections, lighting, Studio layers and slides during decoding, then refresh. Check artwork identity, reduced motion and stale result rejection. Compare peak working set and frame time with rc.12 on the same machine. |
| Controller | Start with two neutral pads. Navigate on the second, hold a button on the first, then unplug the second. Require a new neutral before accepting the held button. Repeat after losing focus, with triggers and sticks, then switch pads in both directions. Check disabled controls, long Library scrolling, layer buttons, comparison, search keyboard, dialogs, Back, retry, all-hidden and single-card states. Check pointer and keyboard use afterward. |
| RC12 Xbox regression | EN, 1122 × 832, 32:9. In the guide, background the window: expect paused, not disconnected. Reactivate, release controls, B → RB → RB. From Terminal (Shorekeeper), Right twice must focus Data Bank (Lucy) without selecting it. A must toggle Data Bank on and Terminal off and show Lucy exactly once. Repeat at 110 and 160 ms holds. |
| Support report | Compare two synthetic reports after changing a single DDS, then repeat with a missing DDS, mismatched provider and mismatched Core.ini. Never infer game state from file consistency. |
| Setup | Check a clean user install, known rc.12 upgrade, repair, restore, reinstall and uninstall. Try a locked EXE, changed receipt, unrelated EXE, redirected path, altered backup and interruption between replacements. Check executable and receipt hashes after each transition. Preserve profiles, Mods, unrelated shortcuts and backups. |

### 0.16.0 native workspace migration

| Route | Direct observation on the final Windows candidate | Boundary |
|---|---|---|
| Artwork studio → Echo, Forte, Weapon, Supplies | All four destinations opened and returned to the same home in wide and 572-pixel layouts. | Route checks, not a new game calibration. |
| Loading backgrounds | In compact: selected Maris, moved it first, reviewed, canceled, verified the draft and enabled save, then confirmed. The saved button became disabled. The wide instance reopened with Maris first; all three rows precede the selected-work actions. | Isolated synthetic project. |
| Terminal, Team background, Team portrait | Opened each from home and returned in both layouts. Terminal showed the empty selection; both Team destinations exposed export. | Not every native file-picker, failure or export dialog was manually replayed in both layouts. |
| My packs | Wide and compact: synthetic pack card, disabled inclusion of art already in the draft, explicit link to the loading list. | Local unsigned library, not a remote catalog. |
| Practice | Opened all nine pages in both layouts, including compact navigation and return to Studio. Captured the simulated-workspace marker and artwork. | Navigation verified; not every simulation branch was manually repeated. No loader, game, physical controller or assistive-technology certification. |

Build evidence: locked MSVC release build and Clippy with desktop enabled, formatting check, independent core tests, and the full release test suite including opt-in export regressions. Visual evidence uses the isolated sample profile, not personal art.

SDD 0.21 / Architecture 0.12. **Real** means observed on this workstation, not a portable release certification. **Simulated** means the named decision can be exercised with fixtures. A row is not a pass for all production criteria in its group.

| Criteria | Real or simulated evidence | Remaining production boundary |
|---|---|---|
| Approved HTML: Packs, Screens, Framing, Review, Settings | Native GPUI views with original synthetic art; add without applying, choose either pack, move/remove, compare, change focus/zoom, reset, guide, confirm/cancel, mark preview, undo. The real studio retains its PNG and export flows. | User usability evaluation and arbitrary monitor configurations. |
| A01, A06, A10, A17, A35 | Real v1 project migration backup, invalid/future schema rejection; mock future package reader, altered payload, unknown journal, unsafe ZIP paths, separable card vs unsupported mask. | Signed historical/future distribution corpus and production recovery journal. |
| A02, A03, A11, A18 | Simulated incompatible build, offline catalog, corrected profile, changed profile with same revision, merge/split review. Checking a catalog alone does not clear incompatibility. | Authoritative profile registry, trusted keys, measured resource mapping. |
| A04, A05, A12–A14, A16, A20, A27–A28 | Virtual active/backup/manual trees; foreign file, wrong volume, no space, occupied/shared root and ambiguous inventories. Confirmation snapshots checked. Restart after moving the manual tree, recover, repeat without claiming ownership. | Real multi-volume/filesystem transaction, power loss, path alias and concurrent loader behavior. |
| A07, A22, A23, A26, A34 | Import two fixture packs, resolve a shared loading conflict, apply original or order, undo while preserving another draft. Pack lab can import a card and apply it independently of pending loading edits. | Full multi-target production compositor and live install. |
| A09, A19, A21, A24–A25, A38 | Mock old/new, rejected signer, altered and future packages. HD 16:9 / 32:9 fixture distributions share one source. Local sample ZIP writer/reader rejects altered bytes without extraction or overwrite. Picker and drop use the same reader. Real native PNG picker supports cancellation. | Authenticated third-party releases, actual ZIP drag gesture on all hosts and true offline installation. |
| A08, A15, A30–A31, A39 | Real 16:9 crop pipeline and independent BC7 synthetic patch check from 0.3. Simulated 16:9, 21:9 and 32:9 rules distinguish inherit/recommended/custom; resetting fixture preferences preserves the composition. | In-game calibration of aspect, HDR, HD/UHD, DPI and independent per-art production overrides. |
| A29, A37, A41 | Fixture live publication blocked; explicit reload then observation tracked by generation. Applying or undoing cannot carry observation forward. No in-game inputs. | Loader reload atomicity and real observations per backend/build/target. |
| A32–A33, A36, A40 | Native buttons, Tab, Enter, Escape, safe cancel, XInput D-pad/accept/back scoped to the active editor. Tests cover two logical pads, connection/held buttons and release gating. | No physical XInput device on any of four slots. Physical Xbox/PlayStation, remapping, Steam Input, touch and device-specific glyph accuracy not certified. |
| A42–A45 | Simulated zero/one/many contextual navigation, independent bar/text, clean exit, three-frame loop and budget/poster fallback. Real ordered DDS/INI export and player preview are separate. | Real contextual input, loader/provider isolation, clip codec and GPU/VRAM benchmarks. |
| A46–A47 | Pack lab simulates mapping-only versus changed-art updates and refuses offline, wrong-base and incompatible cases. Preserves art and order; H02 export already verifies reused real layers. | Authenticated partial download, real network interruption and real patch application. |

### Evidence

**0.24.0 / portable variants:** The fresh-project integration test extracts a real generated ZIP into synthetic Mods, discovers two Weapon panel variants, defaults to the author's favorite, saves the other locally, reimports without duplication or replacement, and compares the installed DDS bytes. A third, uncurated image is excluded. Negative cases cover path-like hashes, tampered PNGs, hard links and a junction. The rebuilt personal 1.0 pack adds only the data folder; all playable files match the prior export.

**0.23.0 / Shorekeeper panel layouts:** `tests/shared_panels.rs` migrates a non-default Echo area, edits only Chain's geometry and independently decodes four synthetic DDS arrays. In shared mode their alpha bounds match exactly, with zero alpha outside the rectangle. In per-tab mode only Chain's bounds change; the other three payloads are byte-identical. The test reopens the layout, checks off/on restoration, inheritance after reset, independent crops and opacity, a conflicting stale save, and excludes Forte, Supplies and legacy profiles. The export contains one C16 filter, seven shared dispatch hooks, an original transparent witness, eight saved texture slots and explicit restoration before drawing. The user observed the C16 pilot in game; the exported implementation was checked on disk, not in game. No live Mods files are written by these checks.

**0.22.0 / Echo diagnostic plate:** `tests/diagnostic_plate.rs` compares the complete two-layer DDS at `(160,112,512,944)` with the approved pilot SHA-256 (`972bc44aea8893c89b72a050d345081bbfd46b18e14221c1ff533fa6f6ad99d1`). This includes border, straight alpha, two-pixel quarter lines and the stroked `E / ECHO` label. A second case checks an offset, non-default rectangle and transparent exterior. The three synthetic reference PNGs share a generator; no font binary or private art is embedded. The diagnostic exporter takes only the area and output root, never the saved artwork or a Mods directory.

**0.21.0 / Edit area:** Echo uses a 1920 × 1080 transparent canvas and an independently editable rectangle, initially `(160,112,512,944)`. The UI uses GPUI's resolved canvas bounds for letterboxed pointer coordinates. Wide native checks moved the panel without changing its size and resized the corner without moving the origin. After importing synthetic moon artwork, canceling a full-screen edit kept the new image and restored the previous rectangle; saving and reopening at 572 px retained both. The optional schematic uses approximate screen coordinates, not game screenshots. Tests cover reversed drawing, edge clamps, proportional cropping, source alpha, full-screen coverage, persistence and decoding the exterior alpha of the BC7 payload. No game UI claim is made for Weapon or Overview by this editor change.

**0.20.0 / full-screen Forte:** Compared the editor's G02 export with the user-approved pilot without launching the game. The two-layer BC7 sRGB array is byte-identical (SHA-256 `a23f644dc014c3e9a8fd25003a6a5b9ea3e2824c61e5504f778901009c762891`); one physical picture, full 1920 × 1080 frame, 90% straight alpha. The old strip is not an input to the current export. Synthetic regression cases cover both the new array and the older single-layer strip. The Terminal T01 drawing provider is external and required.

**0.18.0 / read-only installed inventory.** Windows acceptance used `--isolated-studio` and two synthetic folders outside app data, never the active loader or personal preferences.

| Case | Evidence | Limit |
|---|---|---|
| First launch, defer, settings, suggestion | Compact first-launch screen; Not now persisted across restart. Connected the offered synthetic location from Settings. | No scan of actual loader installations. |
| Change, cancel, disconnect | Cancel in the native directory picker retained the old path; choosing the alternate fixture stored it. Disconnect left the fixture packs in place. | Windows local filesystem on this tower. |
| Live inventory | Extracted the GUI-exported ZIP, added a second Shorekeeper folder and an unmarked control. Two distinct cards appeared; renaming one, replacing its DDS and moving the duplicate out left one correctly named card. | File presence, not a claim about DDS quality or loader compatibility. |
| Missing root and restart | Renamed the connected synthetic directory; unavailable appeared instead of empty, including after relaunch. Restoring it brought both rows back without manual refresh. Wide and compact layouts and native accessibility group names verified. | No physical drive disconnect, network share or access-control change. |
| Package and path boundaries | Integration tests exercised all Atlas outputs, P01, extracted factory ZIP, unknown marker IDs and a real directory junction. | Flat adjacent pack folders only; no Apply, install, adoption or ownership verification. |

**0.17.0 / Atlas effects:** `tests/atlas_pack.rs` verifies all four presets, independent selections, unchanged source PNG, legacy Forte artwork, zero settings after reopen, raw DDS alpha with and without a fade, bounded preview pixels, and the recommended ZIP. For source alpha 80 at approximately half the recommended fade height and 90% opacity, both the preview and FOR DDS yield alpha 36 without dimming the straight RGB. The factory midpoint yields alpha 22 from source alpha 48, not a second application of the mask. In the compact Windows editor, the Forte controls displayed 90% / 18%; turning the fade off and reducing opacity produced a draft, and Restore returned it to the saved composition. No game rendering was tested for this revision.

**0.11.0 / 16:9:** The real Interface artwork workspace exports scoped ECO/FOR/FIC/INV content. `tests/atlas_pack.rs` independently reads each DX10 surface, tests straight alpha, fit and Supplies placement, and checks recommended versus personal exports. Imported Forte art with alpha 80 near the top remains 80 at 100% and becomes 40 at 50%; only the synthetic factory source carries a painted fade. Preview samples a cached source on a background worker with a maximum width of 800 pixels, using the same normalized mapping as export. Factory settings and artwork are independent from all personal selections. The GUI-produced factory headers matched all four calibration references byte for byte. The ZIP contains four original DDS files, one scoped INI and a readme. These checks do not establish loader behavior in game.

**0.9.0:** P01 exports only a straight-alpha BC7_UNORM portrait. `tests/portrait_export.rs` decodes the array independently and checks alpha 0/64/128/255, non-premultiplied color on translucent swatches, compositing over dark/light values, a colored center mark, and identical alpha at the bottom and top after zoom. It also checks reopen, both physical layers, independent H02/T01 project files and rejection by the opaque pipeline. This validates exported data, not in-game rendering.

**0.8.0:** Terminal T01 is an independent real authoring/export target, not a practice screen. A synthetic PNG was framed and saved while a reordered loading draft remained unsaved. T01 reopened in the compact editor; its output contains only the two-layer texture. `tests/terminal_export.rs` checks the saved six-entry H02 project byte-for-byte, retains a different pending loading order, and rejects a loading project passed to Terminal export. Player-reported pilot behavior is separate from this editor verification; no in-game installation or reload is performed.

**0.7.0 scope change:** the real studio now imports constrained unsigned character artwork ZIPs, not just the practice ZIP. `tests/local_packs.rs` checks both import orders, idempotency, immutable pack revisions, independent library/project state and a mixed-pack DDS export. Official signed packages and live application remain outside this milestone.

Wide and compact Windows review sessions used only synthetic artwork. Exercised apply/cancel/undo, settings return, frame comparison, interrupted operation, refusal of modified manual files, restart and restore, independent card application, and player mode. Unit tests cover the branches not physically replayed by hand. The real export integration tests use the locked H02 archive and pinned DirectXTex on this tower. No game, active Mods directory, remote publisher or online update service is part of these runs.
