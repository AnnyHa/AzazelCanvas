# Azazel Story

Story is a separate Windows application, not an editor flag. It compiles the same `src\studio_ui.rs` as the editor. It has its own manifest and lockfile, does not depend on `azazel-canvas`, and never initializes `Editor`, profile storage, input devices, game integration or folder watchers. Its three landscapes are generated in memory. The only optional output is a layout trace on stdout; the PowerShell runner saves it in a new directory you choose.

The normal editor uses the real profile. Do not use it as a substitute for Story when a synthetic review is required.

## Build

Use Windows x64, Rust 1.100.1 MSVC, Visual Studio 2022 Build Tools with the x64 C++ toolchain, Windows SDK and CMake. Both executables need a desktop session, DXGI, Direct3D 11 and the x64 Microsoft Visual C++ runtime (`VCRUNTIME140.dll`). Run the following from the **AzazelCanvas root** in an x64 Visual Studio Developer PowerShell. Offline builds require the locked crates in the local Cargo cache. The script requires PowerShell 7. Nothing below installs tools or replaces the stable shortcut.

```powershell
cargo build --offline --locked --release --target x86_64-pc-windows-msvc --features desktop --bin AzazelCanvas --target-dir target\candidate-100-rc5
cargo build --offline --locked --manifest-path tools\story\Cargo.toml --target x86_64-pc-windows-msvc --bin AzazelStory --target-dir target\story-rc5
```

The first command produces `target\candidate-100-rc5\x86_64-pc-windows-msvc\release\AzazelCanvas.exe`. The second produces `target\story-rc5\x86_64-pc-windows-msvc\debug\AzazelStory.exe`. Do not add `--release` to the second command. Both use GPUI Kit `=0.13.0` with `gpui-pre`, `component` and `assets`, GPUI Pre 0.3.16 and Component 0.13.0. Story also uses `image` for synthetic PNGs and `serde_json` for measurements.

GPUI Kit 0.13.0 declares `gpui-kit/inspector`. On the original offline build host, resolving that feature requested the uncached `gpui-fast` package. The pinned engine, macros and component library also compile the inspector under `debug_assertions`. Story uses this supported development configuration and calls `Window::toggle_inspector` directly. `gpui_kit::init` registers **Ctrl+Shift+I** on Windows. The normal release has no Story code, measurement callbacks, inspector feature or test support. To inspect the resolved product features:

```powershell
cargo tree --offline --locked --features desktop --target x86_64-pc-windows-msvc -e features -i gpui-kit
```

## Shared component contract

`src\studio_ui.rs` owns the visual system. Keep project state, routing and file operations in `src\workspace.rs` and the editor modules. Do not duplicate the controls in Story.

| API | Responsibility |
|---|---|
| `Section`, `SECTIONS`, `Section::label`, `columns`, `content_height` | Section order, EN/ES labels, responsive geometry and usable height. |
| `header`, `shell` | Fixed five-tab navigation and a separate scroll viewport. The owner supplies navigation, scroll state and the content. The editor passes through tab cells unchanged. Story attaches a prepaint observer to the same cells. |
| `page`, `panel`, `heading`, `title`, `toolbar`, `notice` | Layout, surface hierarchy, headings and feedback. |
| `accent`, `action_surface`, `secondary`, `quiet`, `segment` | Primary, outlined, low-emphasis and selected actions. The caller owns IDs, disabled state, focus, accessible names and behavior. |
| `canvas`, `selection`, `thumbnail` | Artwork surface, selected border/fill and accessible thumbnail buttons. Framing, clipping and artwork remain caller-owned. |
| `dialog_width`, `dialog_body`, `dialog_actions` | Width, independently scrollable review body and wrapping footer actions. |

Preserve the existing dark palette, blue selection and gold guides. The base control height is 44 logical pixels, compact actions 38, navigation 36. Domain colors such as diagnostic masks and portrait backdrops are not general-purpose UI tokens.

## Authorized interactive review

```powershell
$story = (Resolve-Path '.\target\story-rc5\x86_64-pc-windows-msvc\debug\AzazelStory.exe').Path
& $story --wide
& $story --narrow --es
```

Close each window before the next command. `--wide` requests 1122 logical pixels, `--narrow` requests 400 and `--width=N` accepts 400 through 2400. The language and width controls change only the running example. Use the Inspector button or **Ctrl+Shift+I** in an interactive window, not during measurement.

1. Switch through Gallery, Studio, Collections, Installed and Settings. The selected cell must remain visible while loading. No back control, extra action or translated label should move the other tabs.
2. Exercise EN/ES, Loading, Empty, thumbnail selection, left/right arrows, the frame guide, Reset and both outcomes of the synthetic review dialog. Check Tab and Shift+Tab focus, Enter, Escape, hover, contrast and text clipping. No real artwork is needed.
3. Scroll the examples with a short window. The header must stay fixed. Repeat at the approved Windows display scales. Compare approved screenshots of the Story window at identical logical size, scale, locale and state. Record screen-reader and pixel-level observations separately.

## RC18 synthetic collections

Use `AzazelStory.exe --collections=5`, `--collections=10` or `--collections=20` with optional `--es` and `--width=1122`. These development-only cases use generated landscapes, deterministic session IDs, nine global routes and seven slides per collection. They do not extend the real two-provider Core contract. The ordinary `--web53` pair remains available.

`AzazelStory.exe --cache-report` runs all three workloads without opening a window. It exercises the session model, hides and restores one collection, then walks each rotation once using generated 1280 × 360 and 640 × 360 RGBA buffers. The scenario requests the current and next full previews plus up to nine thumbnail entries. It uses the viewer's image preparation and eviction functions and checks the current owner, scene, channel order, alpha and cache bounds. Output is one JSON object per workload. `peak_cached_pixel_bytes` counts retained full and small pixel buffers after each step, excluding allocations in progress. It is neither peak working set nor GPU residency. The workload does not decode DDS, access devices, read preferences or connect to the game.

## Web 5.3 candidate

The `--web53` development entry point also renders the shared RC17 brand menu, shortcut choices and Studio image transparency control. Check the checkerboard and original comparison using the synthetic landscapes. Preferences expire with the window. Story does not monitor WuWa or access physical controllers.

`AzazelStory.exe --web53 --width=1122` opens the same native workspace as `AzazelCanvas.exe --web53`. Add `--es` for Spanish. Story includes the shared Rust modules directly, not the editor, folder scanner or controller backend. The demo starts on Demo A, Terminal, 16:9, Original, guides off. Each collection uses the same three landscapes in a different sequence for Terminal, Team, Data Bank and Loading 1–3. The panorama extends the outermost pixel columns to 32:9, matching the synthetic web reference.

1. In Library, select a card and check the Immersive underline. Pin a global screen, hide its owner, then unhide it. The pin should pause and resume. Check drag, Esc cancellation, arrows, independent undo for order and visibility, all hidden, and Unhide all. Removal and folder actions stay disabled.
2. Select a global screen and switch between Immersive and Studio. Expand to all global screens. Preview rotation and use Ctrl+K to search by name, code or owner. Compare the two entries with the same loading ID. Changing the source must not change assignments.
3. Use Left/Right for artwork, Shift+Left/Right for frame presets, F for focus, Y for comparison, G for Library and C for Immersive. Check the split against another owner, the session copy and each lighting preset. Use the divider slider with keyboard and pointer.
4. Adjust the synthetic sun in Studio with drag or sliders. Team stays background-only. Save with Ctrl+S or the title action, cancel once, then confirm. Restore twice, check Activity and try the Edited filter. All changes expire when the window closes.
5. Open Settings with Ctrl+Comma. Check EN/ES, frame, guides, reduced motion, appearance sample, controller prompts and reset. No controller is polled. The window sample does not set native opacity or corners. Auto uses the primary display ratio when supported.

For an authorized comparison, capture the same selection and aspect ratio in both languages at 400, 572, 607, 608, 834–836, 1019–1021 and 1122 logical pixels at 100%, 125% and 150%. Check the fixed header, active underline, title wrapping, frame corners, focus return, clipping and selected thumbnail. The Web 5.3 header stacks through 835 pixels, so both 607 and 608 use two rows. This is independent of the standard gallery's 608-pixel transition. `--audit` still measures the standard gallery only; combining the flags is an error. The geometry and state tests do not establish visual parity.

### Synthetic controller events

In Story `--web53` only, hold **Ctrl+Shift** and tap one key per pulse. No controller driver, device, preference file or input injection into another window is used.

| Key | Synthetic action |
|---|---|
| Arrows | D-pad navigation or horizontal slider adjustment |
| Enter / Backspace | A / B: select or type, back |
| X / Y | Favorite / Compare |
| Q / E | LB / RB: change view |
| Minus / Equals | LT / RT: change frame width |
| A / D / W / S | Right stick: browse, slide the divider or move the Studio subject |
| F / K | View / Menu: focus mode or search |
| Page Up / Page Down | L3 / R3: previous or next control |

Open search and press A on the field. Use the six-column keyboard to enter letters, digits and spaces. Delete removes one character. Done applies up to 50 characters and focuses the first result or the field. Cancel or Esc leaves the original query unchanged. Verify that one Back closes only one menu or dialog and that no click reaches a covered action. Settings reset opens a nested confirmation with Cancel focused.

The input model uses a 0.27 stick dead zone, 370/135 ms direction delays and 380 ms browsing repeats. The artwork, reorder, thumbnail lift and dialog transitions target 220, 215, 170 and 160 ms respectively. The native dropdown uses the Kit's fixed 150 ms entrance rather than the web's 130 ms. Check reduced motion separately; these values describe configuration, not measurements.

## Authorized layout regression run

Run only on an authorized, unlocked desktop with enough logical room for the requested client widths. This opens only synthetic Story windows, one at a time. Do not interact with them while the matrix runs. Use a fresh output path for every run.

```powershell
$out = Join-Path $env:TEMP ('AzazelStory-' + [guid]::NewGuid().ToString('N'))
.\tools\story\Measure-Layout.ps1 -Story $story -OutputDirectory $out
```

For one width, `& $story --audit --width=608` prints JSON Lines to stdout. The runner checks 400, 572, 607, 608 and 1122 logical pixels. Each run crosses five selected sections, two languages, ready/loading and top/scrolled states: **40 cases per width, 200 total**. The audit records actual child bounds using `Div::on_children_prepainted`, then reads `ScrollHandle::bounds` and its offset on the next frame. It compares each tab with the independent RC4 baseline and the first frame. Expected geometry: 12 px outer margin, 4 px padding and spacing, 36 px tab height, equal columns, a 3+2 arrangement below 608 px and one row at or above 608. The body starts at y=96 or y=56 respectively. Tolerance is 1.1 logical pixels for rounding.

A missing measurement, incorrect viewport, overlap, movement, incorrect state, missing scroll, early close or incomplete trace fails the run. Inspect the first failing record and stderr. A constrained desktop or DPI rounding at the breakpoint can invalidate the requested width; inspect the recorded viewport and scale before diagnosing a product regression. The runner does not update baselines. It leaves a timed-out Story window for manual inspection.

These checks measure layout, not screenshots, content correctness, live editor routing, accessibility conformance or game compatibility. The offline build does not enable `test-support` or `render_to_image`. Use separate approved visual evidence for pixels and native behavior.

## Upstream references

The published kit's `.cargo_vcs_info.json` identifies revision `24bbe05a8345e463355792e6d070f2269aec2e7a`. Relevant examples: [Kit initialization and root](https://github.com/longbridge/gpui-kit/blob/24bbe05a8345e463355792e6d070f2269aec2e7a/crates/kit/src/lib.rs), [Story window](https://github.com/longbridge/gpui-kit/blob/24bbe05a8345e463355792e6d070f2269aec2e7a/crates/story/src/lib.rs), [Button Story](https://github.com/longbridge/gpui-kit/blob/24bbe05a8345e463355792e6d070f2269aec2e7a/crates/story/src/stories/button_story.rs), [inspector registration](https://github.com/longbridge/gpui-kit/blob/24bbe05a8345e463355792e6d070f2269aec2e7a/crates/component/src/inspector.rs). Story uses the Kit facade, bundled assets, dark theme, focus handle, `Render` state and native listeners. It does not vendor the upstream showcase.
