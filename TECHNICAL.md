# Azazel Canvas technical reference

**[Back to the user guide](README.md)** · Native Windows desktop · 1.0.0-rc.18 · Lacre

Use the [desktop build](#build-and-evidence), [read-only diagnostic](#private-support-snapshot) and [Core inventory](#read-only-inventory) sections for RC18. The older setup notes describe local builds, not downloadable releases. The connected candidate, Team Lab, CLI, legacy layouts and decision log document separate development workflows. Their commands and prerequisites do not apply to the standard viewer. Do not use legacy writers on a Core installation.

This repository contains the Rust application, [Azazel Story](tools/story/README.md), packaging scripts and synthetic fixtures. It does not include game files, mod packs, personal artwork, installers or user profiles. See [Build and evidence](#build-and-evidence) for the desktop build.

Canvas manages Azazel collections. It is optional: the installation target for each character pack is to copy its own folder into the WWMI Mods directory and press F10. It must not need Canvas running at game launch. Independent multi-pack registration, runtime precedence and reload behavior remain loader acceptance targets, not verified features of this build.

## Normal Windows desktop · Core inventory and interactive profiles

Launch `AzazelCanvas.exe` without arguments. Canvas reads the folder in `%LOCALAPPDATA%\AzazelCanvas\library-v1.json`, or `mods-folder.json` if no library profile exists. With Core installed it opens the layered viewer for the providers in the manifest. `--compact` uses a narrower window. To specify Core directly, use `AzazelCanvas.exe --mods "<absolute WWMI\Mods path>"`. An explicit path must agree with a saved Library connection.

On first launch, select English or Spanish and choose the **WWMI\Mods** directory from XXMI Launcher. Do not select a character or Azazel-Core subdirectory. Check the detected collections before choosing **Save and open viewer**. This saves the connection locally and reopens Canvas. To correct a saved path, start `AzazelCanvas.exe --library`. An invalid folder check does not replace the saved location.

**Immersive** shows the assigned screens. Open a card in **Library** to browse all its artwork, or use **Preview rotation** for the ordered loading screens. **Studio** can isolate the background or character in a two-layer preview. Team uses the background only. Panels retain their bottom anchors. Choose **32:9** to see the whole panorama at a reference size of 3840 × 1080. Narrower frames crop the panorama and fit the subject at the bottom. These are source previews, not reproductions of the game's shader effects or UI. Lighting and comparisons stay in this session. Save language (English or Spanish), frame and viewer preferences in **Settings**. RC17 reads `viewer-v1.json` until you save `viewer-v2.json` beside the Library profile. It leaves the old file intact for rollback. Refresh Library after external changes.

The normal `desktop` payload is `AzazelCanvas.exe`. It does not offer character movement, scaling, executable rule changes, Lab shortcuts or demo arguments. `connected` enables the internal legacy pair tools, Team Lab and CLI. `preview` enables the synthetic preview. `authoring` enables the older Shorekeeper editing workflow outside Core. Do not enable these features in a normal package.

On Windows, the build embeds `assets\AzazelCanvas.ico` (Lacre) as icon group 1, which GPUI uses for the window and taskbar. No external icon file is needed. Settings and Windows file properties use the Cargo package version. For release candidates, the fourth numeric Windows version field is the RC number.

### RC18 · Viewer and Library

Compare can show another visible collection for the same screen without changing its assignment. The original reference stays unattenuated. The viewer keeps editing, local Library preferences and Core changes separate. Review and reset appear when applicable. **Settings → Activity** lists the last 50 successful saves in this window, not attempted writes or game events. A newer edit during a viewer save stays marked unsaved. Reset uses the primary display when supported and otherwise falls back to 16:9. The window sample does not change Windows opacity or corner settings.

The viewer stops scheduling artwork when the window is inactive or not presenting. A single in-flight job can finish. The next active frame prioritizes the selected image and comparison. A cached thumbnail stays visible until the larger preview arrives. The viewer reuses the thumbnail instead of rebuilding it. The checkerboard allocates on first use. The 120 ms image transition respects reduced motion. These changes do not affect the loader.

### Azazel menu and interactive Core v3

Click the Azazel mark, press **Alt+A** or click **both sticks** to open the menu. Use **Settings → Azazel menu** to choose Alt+A, Alt+M, Alt+K or Off and both sticks, both shoulders, the center pair or Off. Choose **Save viewer settings** to keep these choices. The two shortcuts work independently. The normal viewer checks foreground identity, not just the title. It only requests activation from `Wuthering Waves\Client\Binaries\Win64\Client-Win64-Shipping.exe`. Windows may refuse the request. Switch with Alt+Tab if that happens. The shortcuts do not start a closed app.

**Pause WuWa before using the controller.** After switching from WuWa, release the controls and confirm the pause in Canvas or repeat the pair in the menu. Canvas cannot pause WuWa or prevent it from reading a shared device. If WuWa responds in the background, leave controller navigation paused and use the keyboard or mouse. **Return to WuWa** waits for neutral input for 250 ms, rechecks the original window and checks the resulting foreground. It does not send input to the game. A pending review blocks menu replacement.

Only the reviewed Core v3 manifest `63D7BC2EFC6A6666F7F5ED292CA447D1858EB5CBDF7A07CE6E7DBE8C66589970` and v2 `525FA2F167B25D6C91EC149E7F861CC8AFAFA46D669BE7B900EAD7CF45584F91` enable their matching editors. Older valid manifests open read-only with base assignments. Root schema 1 and `azazel-core-v1` stay unchanged. The interactive schema must match `Canvas.ini` and the provider order `azazel.shorekeeper`, `azazel.lucy`. The six immutable files exclude `Canvas.ini`. Missing or noncanonical settings never trigger automatic creation or repair.

In **Immersive**, use the arrows beside the name to switch characters. On shared menus this creates a draft pin; in a collection it only browses. Left/Right follow the same rule except on the thumbnail strip or in the loading list, where they browse images. Choose **Customize** to keep the preview in view while editing. **Library** shows P01 covers, a common rule and nine thumbnails that open the matching screen in Studio.

**Screen** overrides a single menu with Shorekeeper, Lucy or the game original. Inherit follows **All menus**. The supplied v2 defaults draw a stable random preview per menu (`priority=3`). Shuffle redraws unpinned previews only. The installed split is 0. List order resolves to the first visible provider (1 or 2) when selected, not a live link to the local order. Changing visibility does not disable a mod. Personal screens always follow the selected character.

**Image** previews both layers, background only or character only. Team has no character layer. With Core v3, **Image transparency** affects the whole composition. At 0% it preserves the source opacity. At 100% Canvas shows the checkerboard and the mod leaves native artwork in place. Compare starts with the unattenuated original on the left when transparency is nonzero. Moving the slider changes the preview without decoding or rewriting DDS files. Natural, Dusk and Night and the separate window appearance sample remain local. Legacy brightness and contrast values survive migration.

**Loading** has an independent collection pool (`rotation=0/1/2`). Random (`autoplay=2`, `start=0`) shuffles visible `(provider, slide)` pairs. **Preview next load** steps through a round without replacement and avoids repeating the boundary image when alternatives exist. In order (1) and Manual (0) use the original manifest sequence and a zero-based `start` (0–13 mixed, 0–6 single). Hidden items do not renumber the file. There is no timer. The sample in Canvas is not an observation or prediction of the game's draw.

**Undo** restores a previous draft and sample. The section reset and **Reset all** return to the saved values without writing. Choose **Review…** or Ctrl+S, inspect the folder and differences, then **Save Canvas.ini**. Cancel keeps the preview. Reset or save changes before refreshing or saving local order and visibility. After a verified save, press **F10 in the game** or use the next launch. Canvas cannot confirm a reload. The mod works without Canvas running.

Canvas checks the folder chain, manifest, immutable hashes, provider metadata and the exact settings file identity and bytes again before saving. It requires a local fixed drive, exclusive staging in the WWMI parent outside Mods and same-volume handle rename. No in-place writes or copy fallback. Only `Azazel-Core\Canvas.ini` can change under Mods. The file must use canonical ASCII with LF and a final newline. Canvas stores the checksummed prior data in `%LOCALAPPDATA%\AzazelCanvas\Core-<key>.bak`, scoped to the installation, runtime and resulting settings. **Preview backup** loads it as a draft; review and confirm to revert. After a conflict or unverified write, do not reload the game. Discard the draft and refresh. Keep the backup if recovery fails.

Both reviewed runtimes declare only next/previous during loading: A/Right and B/Left. No service, web engine or injected input is required. The installed WWMI-DX12 2026.12.0 [debug pipe](https://github.com/lekarsenten/wwmi-dx12/blob/3a05b00d05dbbefc97d94a8697f85f97e2e63b0b/reshade_addon/instrumentation/debug_pipe.h) is a debug-build facility, not a supported live channel for this release. After saving, reload manually with F10 or restart WuWa.

### RC18 · Per-user update from RC17

The following setup and recovery records refer to previously prepared local installers. They do not announce public downloads. Confirm the version and origin of an installer before using it.

Close Canvas before running `AzazelCanvas-1.0.0-rc.18-x64-Setup.exe`. The unsigned installer verifies the RC17 pair, preserves it under `%LOCALAPPDATA%\AzazelCanvas-Backups\Lacre-5A244131E48E09AA5190D885000EA6E48195D6127CAA8D228B39AE1769D7480C`, and checks the RC18 executable and receipt. To restore RC17, select that backup in the same RC18 installer. Neither direction replaces user preferences or Core. Package only a reviewed desktop executable staged in `target\delivery\1.0.0-rc.18-Lacre` with `.\scripts\Build-RC18.ps1 -DesktopHash <approved SHA-256>`.

### RC17 · Per-user update from RC16

With Canvas closed, run `AzazelCanvas-1.0.0-rc.17-x64-Setup.exe`. The unsigned setup verifies the installed pair and preserves RC16 under `%LOCALAPPDATA%\AzazelCanvas-Backups\Lacre-27B64AC02B17BAA4F4F749ABCA626EBBBB2375EAED3FAB823B1C65EFC8087D01`. To restore RC16, select that backup in the same RC17 setup. The installer never ships artwork, profiles or the mod.

Core is a separate transaction. With both applications closed, run `python -I -B .\profile.py status` from the external Core profile tool's directory. Use `shuffle` for the previous v2 pair, `canvas` for v3 or `recover` only after interruption. The tool parks each profile with its own settings. Never merge directories. To generate the initial v3 tree from verified active v2 and parked stable sources, use `python -I -B .\build.py --canvas` only before staging v3. Do not regenerate over a parked profile.

### RC16 · Per-user update from RC14

Close Canvas. Use `AzazelCanvas-1.0.0-rc.16-x64-Setup.exe` to update the known RC14 executable (`EBB7A7A496B944961E5060C3EBC812B64941886D1131C115F65B75CE6AEA9526`). The installer checks the executable and receipt, preserves the previous pair under `%LOCALAPPDATA%\AzazelCanvas-Backups\Lacre-<SHA256>`, then verifies the replacement. To roll back, run the same RC16 setup and choose **Restore the verified Lacre 1.0.0-rc.14 backup**. This restores the desktop app only, not Core or user preferences. Verify the installed pair with the PowerShell check below. The unsigned installer does not activate Core or start the viewer.

Never use the RC14 setup to roll back RC16.

### RC14 only · Local setup and recovery

Check the setup SHA-256 against the release handoff from a trusted source. The local candidate is unsigned. Close Canvas first. Run `AzazelCanvas-1.0.0-rc.14-x64-Setup.exe` and choose **Install, update or repair**. Setup uses `%LOCALAPPDATA%\Programs\AzazelCanvas`, requires the x64 VC++ runtime and does not start the app. It can install from scratch or update the known Lacre rc.12 executable. Setup refuses unknown executables and redirected paths. It creates a Start menu entry only if the name is free. It does not replace a desktop shortcut.

Setup copies the recognized build and receipt into `%LOCALAPPDATA%\AzazelCanvas-Backups\Lacre-<SHA256>` before replacing files. It verifies staged and installed bytes. To roll back after updating, close Canvas, run the **same setup** again and choose **Restore the verified Lacre 1.0.0-rc.12 backup**. This option needs the previous backup. On a failed install, setup attempts to restore the previous pair. After an interruption, rerun setup. If it refuses a mismatch, keep the backup and compare the installed files before proceeding. Never edit the receipt to force an update. Check the installed pair in PowerShell:

```powershell
$dir = "$env:LOCALAPPDATA\Programs\AzazelCanvas"
$hash = (Get-FileHash "$dir\AzazelCanvas.exe" -Algorithm SHA256).Hash
if ($hash -ne (Get-Content "$dir\installed.sha256" -Raw).Trim()) { throw 'Receipt mismatch' }
$hash
```

Uninstall from **Windows Settings → Apps**. Keep user data, collections and backups separate from the program directory. There is no online updater. Package the normal locked offline x64 MSVC release with Inno Setup 6 by passing `ISCC.exe "/DReleaseDir=<absolute folder containing AzazelCanvas.exe>" scripts\AzazelCanvas.iss`. The script binds this update to the rc.12 and rc.14 hashes. Review the allowed predecessor and version fields before packaging another release.

### Loading and controller navigation

Core checks the declared DDS headers and file lengths before opening artwork. Missing declarations appear in Library. Invalid references, conflicting metadata and unsupported layouts block the scan. The viewer reads panoramas and panels in strips. One worker prioritizes the current image, comparison and neighboring screens, then nearby thumbnails. It caches up to four full previews and 36 small previews, keyed by artwork and lighting. Covers use separate P01 thumbnails. These limits are not measurements of process RAM or GPU memory. Refresh after changing files.

With Canvas active, use a standard Windows.Gaming.Input gamepad or XInput mapping. Release held inputs after connecting or returning to the window. The first input enters controller navigation. An idle pad does not reserve control. Finish the current gesture before switching. A single member of the chosen pair acts on release. Use the D-pad or left stick to focus controls, A to select, B to close or go back, LB/RB to switch views and LS/RS to cycle controls. The right stick browses artwork or moves the comparison divider. Auto uses PlayStation labels for a recognized Sony device, otherwise Xbox. Select labels manually for virtual devices. Background activation depends on Windows exposing the mapping while Canvas is inactive. Reduced motion suppresses artwork fades and reorder movement.

### Private support snapshot

Close the game or wait until disk activity is acceptable. This opt-in check hashes every declared DDS and does not launch a window, poll a controller, consult the saved profile or write to Mods. Redirect standard output to a **new file outside Mods**:

```powershell
$mods = 'D:\Example\WWMI\Mods'
$report = Join-Path $env:TEMP ("Canvas-" + [guid]::NewGuid() + ".json")
$p = Start-Process -FilePath '.\AzazelCanvas.exe' -ArgumentList "--diagnose `"$mods`"" -RedirectStandardOutput $report -Wait -PassThru
$p.ExitCode
Get-Content $report -Raw | ConvertFrom-Json
```

Compare snapshots from before and after a patch. Check `stage`, `status` and `error` first. `file_error` identifies missing or truncated data, `unavailable` covers access or concurrent changes, and `incompatible` identifies invalid layouts, manifests or integrity mismatches. `partial` lists missing declarations or assignments. Exit 0 means `consistent` on disk only; exit 1 means inspect the report or output destination, and 2 means invalid arguments. Compare `wwmi`, `runtime_sha256`, `files`, provider fingerprints, destination `sha256`, `anchors`, `owners` and the ordered `loading` list. The report contains local identifiers and relative filenames. Keep it private.

If those fields agree but the screen changed in game, the report cannot prove a reload, detector match or visible draw. `game_verified` stays false, `active_provider` stays null and game signals stay `unverified`. Record the game and loader versions, viewport, affected screen and an unaffected control separately. Do not change game files based solely on the report.

### Read-only inventory

Each missing global assignment appears once, even if `owners` is empty. An empty `loading` list produces one separate warning.

When `Azazel-Core` exists, Canvas reads `Azazel-Core\azazel.runtime.json` instead of inferring assignments from parked INI files. A missing or invalid manifest blocks the scan. Even internal builds block legacy plans, rule changes, restores and texture writes, including previously reviewed changes. Without that directory, the existing readers and write checks still apply. The separate internal CLI accepts `azazel inventory --mods "<absolute WWMI\Mods path>"` or `azazel status` with the same option.

Schema 1 uses `profile: "azazel-core-v1"`. Each collection must match its own `azazel.provider.json` for ID, name, character, `major.minor` version, folder, relative DDS paths and panel anchors. Canvas checks declared Core files (including `Core.ini`) against their uppercase SHA-256 values, rejects links and unsafe paths, and checks menu and loading references. Extra metadata such as detectors does not control Canvas. These checks establish consistency with the manifest, not authorship, DDS quality or execution by WWMI.

The CLI reports full IDs in `owners`, ordered `(pack, slide)` entries in `loading`, `read_only: true`, `game_verified: false` and `active_provider: null`. The connected Lucy/Shorekeeper view previews that order. Hiding a collection suppresses its previews without reassigning its screens or modifying the files. Local pins do not override Core. Open a collection directly to preview other declared artwork, including Lucy’s Guidebook when Shorekeeper owns it. Both use game icons. P01 supplies each collection’s cover, separate from E01.

## Internal connected candidate · Lucy and Shorekeeper 1.0 (legacy pair)

> **Historical development build.** This section describes the optional `connected` feature and external lab files. The normal desktop binary does not accept these commands. “Live” below means manual in-game switches, not synchronization between Canvas and a running game.

Launch Live 5.3.16 with `AzazelCanvas.exe --connected "<absolute WWMI\Mods path>"`. This route opens the three-view native Library with the installed pair, not Demo A/B. The folder must agree with any saved connection. This build uses `%LOCALAPPDATA%\AzazelCanvas-Connected` rather than the stable profile, defaults to Spanish and does not poll a controller. The separate `AzazelCanvasPreview.exe --web53 --es` entry point has no installed collection adapter.

### Optional Team Lab · Team 2D P01 only

```powershell
$mods = 'D:\Example\WWMI\Mods'
.\AzazelCanvas.exe --dev --mods $mods --viewport 5120x1417 --es
.\azazel.exe dev status --mods $mods --es
.\azazel.exe dev preview --mods $mods --viewport 5120x1417 --lucy '8,-4,105,90,grid' --mode split --edit lucy --diagnostics --es
```

`dev preview` without `--mods` computes a plan without reading files. With `--mods` it verifies both P01 hashes and the TeamCards pair, then adds two ASCII previews. Pass the returned `options` to `--dev --mods <path>` for the same settings. Adjustments follow identity, not slot. The checkerboard replaces unavailable original pixels; the game-dependent footer and detection cannot be reproduced locally. E01 never changes. No command writes settings, installs a module, sends input or reads game state.

`resolution`, `possible_centers`, `art_size` and offsets remain in 1920 × 1080 reference units. `--viewport WIDTHxHEIGHT` adds `cards.<identity>.physical` with projected centers for all three possible slots, scaled offsets and art size, not the fixed mask. Canvas centers both axes and scales by `min(width/1920, height/1080)`. The viewport is user-supplied, never read from the game. V1 requires 1920 × 1080. V2 targets English Team 2D at widths ≥960, heights ≥540 and aspect ratios from 1:2 through 4:1 inclusive. The full range has not been verified. `--es` changes Canvas text, not the required game language.

Use the manual sequence only after the matching Team Lab module has been loaded in WuWa. Changes to preloaded sources need no F10. Ctrl+Backspace resets both cards. Ctrl+F1 selects the identity, Ctrl+F2 cycles Mod / Original / Split, Ctrl+F3 pins diagnostics, Ctrl+F4 cycles Auto / Shorekeeper / Lucy / Grid. For F7 (X), F8 (Y), F9 (scale), F11 (opacity), use Ctrl alone to increase and Shift alone to decrease. No Alt. Live uses Ctrl+Shift and is separate. In v2, highlight and contrast are informational if the emblem and label identify the character conclusively.

The `TeamLab` package beside the executable is inert. `adaptive` contains Team Lab v2, `v1` contains the previous lab and `base` contains standard TeamCards. These are alternatives, not additional mods. The module owner handles installation and reversal. Before replacing the pair in `UI-TeamCards-4.0`, verify both hashes against `installed.sha256`, preserve the original pair outside Mods and stop on any mismatch. Never mix revisions or install more than one pair. Reverting requires the matching base pair and a manual loader reload. Reopen Lab after changing files.

`TeamLab\isolated` contains Team Lab v2.2. It shares the adaptive INI, geometry and controls. Its shader checks the elemental emblem and rejects duplicate identities. Hovering over Rebecca sometimes displayed Lucy's portrait in v2.1, so Canvas recognizes that pair on disk with a warning but no longer ships it. Check Rebecca and Lucy together, in different slots and with the cursor over each card. The effect of v2.2 on false positives and flicker still needs in-game verification.

`status` reports `terminal_profile` and `direct_dds`. Supported pairs are `classic`, `direct-3200x1080-v1` (Terminal only), `menus-direct-v1` (Terminal, Store and Quests together) and `forte-direct-v1` (all three plus personal Forte). Canvas verifies both collections' normalized rules and direct DDS hashes. Terminal uses 3200 × 1080, Store and Quests use 1920 × 1080 and Forte uses 3024 × 912, all BGRA8 sRGB with one layer and one mip. The viewer reads these flat images without layer editing. Store and Terminal use provider switches. Quests stays with Shorekeeper; Lucy is for individual preview only. Forte follows each character and cannot be assigned. In Atlas.ini only the two Supplies selectors change; Guidebook and Forte keep their bindings. Neither Focus.ini nor the DDS files are write targets.

`echo-direct-v1` extends the Forte pair with a personal, read-only Echo texture for ECO0. The viewer preserves the alpha and aspect ratio of each 2040 × 1440 DDS. Placement is an estimate: at 1920 × 1080 the image spans x=310 to x=1840 at full height. ECO1 still uses the original panel. Echo is not a shared provider.

`panel-route-v1` requires both matching Atlas rules and both verified `PanelRoute.hlsl` files. It keeps the four direct screens from the Forte revision. Overview, Weapon, Echo and Resonance Chain use the original personal panels, not the fallback `E3-Direct.dds`. At 1920 × 1080 each panel measures 512 × 944 at x=160. The top is y=154 for Shorekeeper Echo, y=137.5 for Shorekeeper Weapon and y=136 otherwise. The viewer scales uniformly from the lower left. `panel_route` reports the shader hash and anchors. Canvas never writes panel textures or shaders.

`combined-route-v1` requires the matching Atlas, E01 and Podcast rules from both packs and all four PanelRoute and MenuRoute shaders. It preserves the panel geometry above. MenuRoute targets **1920 × 1080 only** for Team, Data Bank, Synthesis, Guidebook, Supplies and Pioneer Podcast. Guidebook and its controls remain with Shorekeeper. `menu_route` describes this limit, not a live reading of the game.

Mixed revisions are blocked. Backup folders append `-T01-direct-v1`, `-menus-direct-v1`, `-forte-direct-v1`, `-echo-direct-v1`, `-panel-route-v1` or `-combined-route-v1` to the folder hash under `pair-backups`. Restore keeps the installed profile's bindings and requires its own backups.

Drag the logo or open space in the header to move the window. Double-click there to maximize or restore. The rightmost buttons minimize, maximize or restore, and close. Dismiss open dialogs and wait for connected operations to finish before closing. Canvas asks before discarding unsaved framing drafts or connected selection changes.

Applying and restoring rules require Windows `FileRenameInfoEx` with POSIX replacement support. Canvas keeps the original INI locked against writers during replacement. If recovery stops on an external edit, do not press F10. Compare the reported file with the review journal and backups before retrying.

Library keeps rotation, preference saving, Live, Standard, restoration and refresh in a fixed action bar. Scroll the content with the wheel, scrollbar, Page Up, Page Down, Home or End. The review shows the number of affected INI files and has a separate scroll area. Lucy 1.0's individually bound `GB.dds` is preview-only when its exact descriptor, master rules, binding and DDS layout match. This does not add a descriptor entry or allow Lucy to supply Guidebook.

Library shows the two P01 covers, nine global destinations and their current Canvas providers. Missing portraits use initials. Selecting a card opens its own installed DDS files in Immersive. The mixed rotation includes seven loading slots per available collection. Team has no extra subject layer; vertical panels retain their bottom anchors. Studio lets you preview lighting and adjust compatible subject layers, compare and keep previous versions for this session. **Saving an artwork does not write a DDS.** The viewer settings and artwork history are in memory. Refresh the Library after external changes.

1. In **Library → Shared menu preferences**, choose a provider for Terminal, Team, Data Bank, Synthesis, Supplies, Store or Pioneer Podcast. A pin overrides the session mix or list order. Hiding a collection suspends its pins in Canvas. It does not rename, disable or remove the mod.
2. **Save preferences** only saves the Canvas choices. **Standard…** reviews fixed assignments. **Prepare Live…** reviews assignments to use at startup plus manual shortcuts. Both use the current draft, even if it is not saved. Check the folder, all seven owners, INI paths and backup location. Cancel leaves both installations unchanged. Confirm only when no other tool is editing or reloading the rules.
3. Do not press F10 or close Canvas during the write. Wait for verification, then press **F10 manually** in WWMI. This verifies files, not what the game rendered. Standard stays fixed until another apply or restore. Live starts with those choices but can switch already declared textures in the game. A new Canvas session mix is not automatically applied.
4. **Restore rules…** shows a second review. It restores the verified 1.0 session split, not the previous Canvas selection or the unmodded game. After verification, press F10 manually. If recovery is incomplete, do not reload. Keep the backups and review restoration before proceeding.

The writer accepts only the recognized pair and exact supported rule and shader revisions. It changes the session operands in up to five paired INI files per collection. Live also adds named variables and key sections in Lucy's `Azazel.ini`. It does not change the personal screens, P01, loading rotation, Guidebook, Quests, shaders or DDS files. Guidebook and Quests remain with Shorekeeper. Checks cover the two packages, not unrelated mods or the live game process.

Before changes, Canvas rechecks the reviewed state and saves byte-for-byte copies and a hash manifest under `%LOCALAPPDATA%\AzazelCanvas-Connected\pair-backups\<folder hash>`. Files are replaced individually, not as an atomic set. Lucy yields before the other side changes. A failed write attempts to unwind verified changes in reverse order without overwriting unexpected external edits. Interrupted or unsupported states may require manual recovery. Changing either release requires a fresh compatibility review.

### Live · manual switches

After the initial F10, keep the game in the foreground and hold **Ctrl + Shift** without Alt. Tap the function key once and release. Each shortcut toggles Lucy ↔ Shorekeeper for a single screen. These are function keys, not number-row keys.

| Key | Screen | ID |
|---|---|---|
| F1 | Terminal | T01 |
| F2 | Team | E01 |
| F3 | Data Bank | DBB |
| F4 | Synthesis | SYN |
| F7 | Supplies | INV |
| F8 | Store | ST01 |
| F9 | Pioneer Podcast | P31 |

Both sides consult the same nonpersistent variable for each screen. Reloading with F10 is intended to reset the seven variables to the reviewed defaults. Canvas cannot see changes made with these keys, send keys, or report the active provider. Keep both packs installed while Live is prepared. Restore the original rules before removing either pack, changing versions or returning to an older editor. The previous connected build cannot interpret the Live variables.

The [WWMI-DX12 add-on's hotkey documentation](https://github.com/lekarsenten/wwmi-dx12#hotkeys) describes mod keys and F10. The installed `d3dx.ini` documents `[Constants]`, named variables, `[Key]`, `type = cycle`, `smart` and modifier exclusions. Live requires `check_foreground_window = 1` and unmodified F10. The loader check rejects overlapping function-key bindings in that file, including `VK_` and hexadecimal forms. It cannot guarantee that a game binding or another mod will not respond. The current shaders do not expose live framing. There is no external transport or game memory access.

### Developer CLI · JSON schema 1

`azazel.exe` is a console executable next to the Live GUI. It emits one JSON object on stdout, with `schema`, `version`, `ok` and either `result` or `error.code`/`error.message`. JSON is the default; `--json` is optional. Use local absolute paths only.

```powershell
.\azazel.exe help
.\azazel.exe version
.\azazel.exe capabilities
$mods = 'D:\Example\WWMI\Mods'
.\azazel.exe status --mods $mods
.\azazel.exe inventory --mods $mods
$selection = @('--mods', $mods, '--mode', 'live', '--all', 'lucy', '--set', 'E01=shorekeeper')
$plan = .\azazel.exe plan @selection | ConvertFrom-Json
$plan.result | Format-List
```

Choose `standard` (default) or `live`. Supply `--all lucy` or `--all shorekeeper` and overrides, or set all seven individually. `plan`, `apply` and `restore` are read-only without confirmation. To request a reviewed write, use `apply` with the same arguments and `--confirm <plan_id>`. For recovery, preview `restore --mods <path>` first, then repeat with its own `--confirm <plan_id>`. A matching ID opens a Windows confirmation dialog with **No** selected. There is no unattended approval flag. Never answer the dialog automatically. A new review is required after any relevant change.

The plan ID binds the mode, installation, backup path, assignments, reviewed rule and texture digests, saved preferences and, for Live, the loader configuration. `written=true` only follows file verification. A manual F10 is still required. `status` reports disk state and startup choices, not a runtime observation. Exit codes: 0 success, 2 usage, 3 inspection/review failure or no change, 4 stale plan, 5 cancellation, 6 write/verification failure. On error do not reload or retry blindly.

Build from the developer shell described below:

```powershell
cargo build --offline --locked --release --target x86_64-pc-windows-msvc --features desktop,connected --bin AzazelCanvas --bin azazel --target-dir target\preview-53-msvc
```

`AzazelCanvasPreview.exe` is a separate synthetic-only entry point. Even without arguments it cannot open the connected editor. `--web53 --es` selects the Spanish demo. It accepts no controller or persistence options.

## Folder connection and legacy Library (without Core)

**Immersive** is the first tab. At startup or after a successful connection, Canvas opens the first available local preview from a visible collection without changing priority or menu choices. If no compatible artwork is available, **Library** remains available for recovery. Choose the same `WWMI\Mods` folder used by XXMI Launcher. Browse, drop a folder or paste an absolute path and press Enter. Canvas checks the active `[Include]` entry `include_recursive = Mods` in the parent `d3dx.ini`, the `WWMIv1` namespace in `Core\WWMI\WuWa-Model-Importer.ini`, and read access to the directory. This verifies structure, not which launcher instance is running. An invalid path, unavailable folder, valid empty installation and incomplete collection have different states.

The inventory refreshes every three seconds while idle. Only Azazel candidates are listed. **Installed** shows installation paths and ownership boundaries. **Settings** lets you reconnect or disconnect. The old `mods-folder.json` is a read-only starting suggestion when no manager preferences exist. **Save preferences** stores the connection, order, mode, visibility and per-menu choices in `%LOCALAPPDATA%\AzazelCanvas\library-v1.json`, independently of the loader and artwork projects. The editor checks for concurrent changes and refuses a stale save. Reload discards the unsaved preference draft. Missing pack IDs retain their preferences for a later return.

**Immersive → Library → Studio** share a screen selection. Select a shared menu and choose its provider in Library. Both artwork views focus on that screen. Choose **All screens** or press Esc to browse again without clearing the pin. Personal and loading artwork follow the selected visible collection. When a pin is paused, both views follow the same fallback as Library and identify the actual preview source. An eligible provider without compatible artwork shows an explanation, not another pack's image. Only the recognized Shorekeeper installation currently supports local editing.

Select a card's portrait or name to open that collection in **Immersive**. Canvas keeps the current destination if it has a preview, otherwise it opens the first readable screen in that collection. Switch to **Studio** to inspect the same image and frame. Selecting a shared menu in Library returns to assigned providers. Browsing a card does not change pins, order or saved preferences.

Use the arrow keys to browse, Shift+Left/Right to change frame, G/C to switch grid and carousel, and Esc to return to Library from the full browser. The internal `authoring` feature retains local Shorekeeper profiles, favorites, comparison, subject position and scale. The normal release only previews installed files. Existing user files and backups remain separate.

### Opt-in Web 5.3 candidate

`AzazelCanvas.exe --web53 [--es] [--compact] [--controller] [--demo-settings]` selects the native preview before the normal editor reads application data, starts input polling or connects to a folder. It opens at 1122 logical pixels, or 572 with `--compact`. This route and [AzazelStory](tools/story/README.md) share the GPUI workspace and use the same screen-assignment algorithm as the connected editor. They use only Demo A and Demo B. Neither a WebView nor a browser is required.

The preview keeps drafts, versions, activity, favorites, visibility and assignments in memory. Save and Restore affect one synthetic work only. Window styling is a sample, not a change to Windows. This mode cannot read the installed collection library or modify game files. It does not replace the regular editor.

The following options are independent and off by default. Neither is available in Story.

- `--controller` polls XInput only while the candidate window is active. Release the controls, press once to switch to controller prompts, then release before navigating. Losing focus or disconnecting resets the input latch. Auto uses Xbox labels for XInput. PlayStation labels are a manual choice, not native device detection. Menu opens search; A in the search field opens the on-screen keyboard. B dismisses the top layer.
- `--demo-settings` reads `%LOCALAPPDATA%\AzazelCanvas-Preview53\viewer-v1.json` if present. **Settings → Save preview settings** is the only write. Language, appearance sample, motion, framing, guides, initial view, prompts and sensitivity are stored separately from editor data. Reset changes the current session until explicitly saved. Invalid, redirected or concurrently changed files are not overwritten. Without this option, settings expire with the window.

The existing per-destination Shorekeeper review, backup, application and restore workflow remains separate from manager preferences. Those actions still require an explicit confirmation and the compatible local history, rules and shaders. Close the game first. Restore steps back to an earlier mod texture; it does not disable the mod. The seven loading slots cannot be disabled individually because the shared detector already suppresses the original draw. Do not confirm installation changes during a design review.

### Interface language

Open **Settings → Language** (**Ajustes → Idioma**) to choose English or Español. English is the default. The choice takes effect immediately after a successful save. Canvas stores `"en"` or `"es"` in `%LOCALAPPDATA%\AzazelCanvas\language-v1.json`, separately from the collection draft. Switching does not commit the draft, change the active profile, reset navigation or update game files. A conflicting or invalid language file raises a notice instead of being overwritten.

For new features, use `i18n::text` for labels, accessibility names, dialogs and errors, and `ui_format!` for complete sentences with values. Resolve labels at render time. Keep navigation keys independent of translated text. Use `SCENES` and `GLOBALS` directly for game destinations in both languages. Never translate character names, brands, user data, filenames, paths, IDs or shortcuts. Localize the surrounding instructions. Native system dialogs, toolkit fallback text and raw system diagnostics may use another language.

### Three different kinds of state

1. **Installed configuration:** local filenames, metadata and recognized rule references. `Configured` means the expected declarations and resources are present, not proof of which artwork WWMI displayed. `Disabled` reflects recognized disable guards or a descriptor declaration. Missing dependencies are incomplete; conflicting or unfamiliar bindings are unverified. Canvas does not reset the installation on discovery.
2. **Canvas preference:** the preview uses the current draft. **Save preferences** persists that draft for the next launch. Neither step changes WWMI.
3. **Effective in-game state:** unknown until observed in the loader. Saving preferences does not publish the preview, modify WWMI, launch the game or send F10. A Canvas process session is not a game session.

### How each shared screen chooses a provider

- **Rotate by session** (default): Canvas scores eligible, visible providers separately for each menu at session start. A refresh or reorder does not reroll an unchanged set. A new session can repeat a choice. It does not guarantee equal distribution.
- **Use list order**: pick the first visible provider that has this screen configured. Drag the six-dot grip or use the arrows. Esc cancels a drag. Hidden cards keep their place and can be unhidden in that same row.
- **Always use …** overrides the mode for just that menu. Hiding or losing that provider pauses the exception without erasing it. Canvas explains which provider it chose instead. Unhiding or reconnecting resumes the pin when the provider is eligible again. **Follow** clears the exception.

Use **••• → Hide**, **Unhide** or **Hide all except this**. The crossed-out eye means hidden in Canvas, not disabled in WWMI. Hidden collections stay in the same list but cannot supply menus or artwork. If none qualify, Canvas shows no provider. Escape or an outside click closes the menu.

**Unhide all** appears beside the collection count when at least one installed, unambiguous collection is hidden. It also works after reopening an all-hidden library. It changes only draft visibility, preserves order and pins, and leaves missing or duplicate IDs alone. Use **Save preferences** to keep the change.

**Folder switching is blocked.** The previously observed `exclude_recursive = DISABLED*` rule can exclude a directory by name. It does not prove the directory belongs to one pack or establish that no other pack depends on it. Shorekeeper spans shared modules. Descriptor v1 does not authenticate ownership, inventory or dependencies. This candidate never renames a mod folder. F10 reloads WWMI files and cannot apply these Canvas-only preferences. A future release requires a trusted, complete inventory and dependency evidence, an independently verified exclusion rule, plain dedicated directories, an unoccupied destination, explicit review, a durable reversal record, revalidation before each no-overwrite rename and verification after each direction. Never infer an original path by stripping an arbitrary prefix.

### Scope and ownership

- Personal screens: Overview, Weapon, Echo, **Forte** and Resonance Chain follow the detected character. The personal portrait is separate from Team. Global preferences never select personal providers. A new character requires a verified detector; unknown characters should retain the game artwork.
- Shared menus: Terminal, Team, Data Bank, Synthesis, Supplies, Store, Pioneer Podcast, Quests and Guidebook. Guidebook and its navigation, daily and weekly controls form one provider. Small controls are not editable assets. Keep one provider through each menu and its subsections.
- Loading: H01–H06 and H06B are distinct. A bounded mixed rotation with previous/next and no immediate repeats where possible is planned. Ten entries is a hypothesis, not a verified memory budget.
- Shorekeeper 1.0 is one collection in either layout. Canvas recognizes `azazel.pack` plus known INI namespaces and checks individual resources, including the earlier Canvas disable markers. No shared directory is removable as a collection tree.
- **Uninstall is blocked.** Neither legacy markers nor the descriptor below prove file ownership. Before enabling removal, require a trusted release inventory for an isolated pack, a review naming the collection and exact path, explicit confirmation, and a fresh comparison of every file and directory before acting. Reject shared roots, extra files, links, redirected paths, changed content and foreign owners. Never delete a folder recursively by name.

## Shorekeeper 1.0 layouts

Select `WWMI\Mods`, not the package or its `Modules` directory. New packages use `Azazel-<Character>` without a version suffix. This changes only the external folder name. Keep the Azazel Canvas brand, `azazel.*` IDs, `azazel.pack`, internal module names and `major.minor` versions unchanged. The current layout is `Mods\Azazel-Shorekeeper\Modules`:

```text
Azazel-Shorekeeper\azazel.pack
Azazel-Shorekeeper\Modules\
    Shorekeeper-1.0\azazel.pack
    Shorekeeper-1.0\Atlas.ini
    Azazel-Focus-16\
    Azazel-E01-Equipo\
    Azazel-GuideButtons\
    Azazel-P01-Shorekeeper\
    Azazel-Podcast-P31\
    Azazel-Store-ST01\
    Azazel-T01-Terminal\
    WuWaUI-H02-Fondos\
```

Both markers must contain `shorekeeper` followed by `version=1.0` on a separate line. Canvas checks the nine directories, rejects redirected paths and verifies the inner Atlas namespace. An outer Atlas, a leftover flat sibling or a second marked Shorekeeper installation with a Shorekeeper-prefixed folder blocks selection. Canvas does not recursively search unrelated folders. The inner pack is never a second card. Missing or unrecognized resources remain unavailable.

Canvas also reads the previous `Mods\Shorekeeper-1.0\Modules` layout and the original flat layout with nine folders directly under Mods. Never install the old and new outer folders together. `Azazel-Shorekeeper` requires `Modules` and cannot also declare an independent descriptor.

Library and Installed retain the outer package path and `azazel.shorekeeper` identity. The Team portrait and installation operations resolve relative to the verified module base. Immersive and Studio still require compatible local artwork. Review shows the actual target. Confirmation rechecks the layout and destination. Recovery stays keyed to the original Mods path; reference manifests keep their module-relative keys. Canvas does not migrate files or rewrite reference history. An incompatible receipt, rule, shader or external edit still blocks replacement. Package markers do not authorize removal.

## Independent collection descriptor v1

This is an **inventory contract**, not a loader feature or authentication scheme. An independent folder is a direct child named `Azazel-<Character>` without a version suffix. Reserved internal modules are not independent collections. Duplicate IDs or conflicting folder names block provider selection. Keep the same ID across renames to preserve preferences. Each folder contains `azazel.collection.json` (UTF-8, at most 32 KiB) and `Azazel.ini`. Example schema, not a bundled pack:

```json
{
  "schema": 1,
  "id": "azazel.example",
  "name": "Example",
  "character": "Example",
  "version": "1.0",
  "destinations": { "FOR": true, "ST01": true, "GB": false }
}
```

The ID suffix uses 1–64 lowercase ASCII letters, digits or hyphens. `azazel.shorekeeper` identifies the legacy collection. Duplicate IDs are excluded from provider selection, not resolved by folder order. Names, character and version are nonempty strings of at most 80 bytes. Unknown fields and destinations are rejected. The namespace must be `Azazel_<suffix>` with hyphens changed to underscores. Each key `K` needs `[ResourceK]` with `filename = K.dds` and a matching ordinary file. Guidebook also needs `Nav`, `Daily` and `Weekly` resources. The descriptor cannot supply an arbitrary file path. A true value declares availability; false declares disabled. Resource presence does not verify pixels, shader dispatch or runtime identity.

Independent previews are **read-only**. Canvas reads one-mip DX10 BGRA sRGB (91) textures. Panoramas use two 3840 × 1080 or 7680 × 2160 layers. The subject occupies the central half of the second layer; Team (`E01`) uses only the background. Panels use one 2048 × 3776 layer; `C3a` also accepts 1024 × 1888. Bottom anchors in full-size coordinates are 3776 for Overview and Chain, 3770 for Weapon and 3704 for Echo. Lucy 1.0 uses 3776 for all four. The smaller Chain format is not an installation or export target. No independent profile edits, replacement, restore or activation controls are available.

Destination keys: `O1 W1 E3 FOR C3a P01` (personal), `T01 E01 DBB SYN INV ST01 P31 A99 GB` (shared), `H01 H02 H03 H04 H05 H06 H06B` (loading).

### Automatic collection covers

Declare `P01` in `destinations` and bind `[ResourceP01]` to `filename = P01.dds` in the same folder's `Azazel.ini`. Canvas reads only that direct, unlinked file, even if the destination is declared off. Legacy Shorekeeper uses `Azazel-P01-Shorekeeper\P01.ini`, namespace `Portrait`, `[ResourceP01Marker]`, `[CommandListP01Marker]` and `x85 = 0`. Neither path uses the shared E01 background.

Legacy portraits use a 464 × 920 DX10 BC7_UNORM (98) array with two layers and one mip. Independent portraits accept one or two layers of BC7 (98/99), RGBA (28/29) or BGRA (87/91), one mip, up to 2048 × 4096 and 32 MiB. Height must exceed width. Canvas reads the first layer; BC7 requires mode 6 throughout that layer. Canvas centers a square at the first nonzero alpha row (320 × 320 at 464 pixels wide), shrinking it if needed at the bottom. This is a framing convention, not face detection. The 160 × 160 thumbnail stays in memory. Refresh checks the binding and DDS content before reuse. Missing, ambiguous, transparent or unsupported portraits fall back to character initials. No portrait ships in the executable.

## Build and evidence

Use an x64 Visual Studio Developer PowerShell at the project root with the C++ build tools, Windows SDK, CMake and Rust MSVC specified in [rust-toolchain.toml](rust-toolchain.toml). For the first build, omit `--offline` so Cargo can fetch locked dependencies. With those dependencies cached:

```powershell
cargo build --offline --locked --release --target x86_64-pc-windows-msvc --no-default-features --features desktop --bin AzazelCanvas --target-dir target\core-desktop-msvc
```

The desktop viewer and Story do not require a personal library or encoder to compile. For legacy authoring only, set `AZAZEL_H02_LIBRARY` to the absolute directory of the authorized H02 catalog and `AZAZEL_TEXCONV` to the absolute path of the pinned `texconv.exe` before building. Use your local environment or the `[env]` section of the ignored `.cargo\config.toml`. The existing integrity checks still apply. Never commit these paths, the library or the tool.

**Observed:** read-only inspection of the existing WWMI structure, the include rule, core namespace and known module INIs. This establishes the legacy layout, not a runtime test. The desktop build compiles separately from [Story](tools/story/README.md). Historical authoring sources are not desktop routes.

**Pending validation:** `tests\library.rs` uses synthetic directories only. On an authorized runner, cover two and four collections, reversed install order, missing and duplicate providers, unavailable paths, hidden rows, concurrent preferences and a preferred collection returning. Validate keyboard, drag, standard Xbox/PlayStation prompts and ambiguous-device fallback separately. A compatible mapping does not certify physical controller support.

**Loader work not implemented:** choose global providers before requesting textures, distribute them across eligible packs, retain selections through unrelated F10 reloads if possible, and start fresh with a new session. Validate without Canvas, without duplicate draws and without changing menus mid-session. The [WWMI-DX12 release](https://github.com/lekarsenten/wwmi-dx12/blob/v2026.12.0/README.md#L101) documents reload, not multi-pack arbitration. Check [array budgeting](https://github.com/lekarsenten/wwmi-dx12/blob/v2026.12.0/reshade_addon/textures/tex_budget.cpp#L255-L259) and [garbage collection](https://github.com/lekarsenten/wwmi-dx12/blob/v2026.12.0/reshade_addon/textures/tex_gc.cpp#L322-L328) before committing to a rotation size. Evaluate BC7 layers against visual quality, alpha, first-use latency and measured VRAM. Do not infer memory residency from file size.

### Decision log

These historical notes predate the current Core editor. For the current behavior, start with the [user guide](README.md).

2026-12-19 · Revision 8: Require the single `Azazel-` prefix for new collections. Preserve the historical Shorekeeper layout.

2026-12-19 · Revision 7: Offer English and Spanish in Settings. Game destination names stay in English.

2026-12-19 · Revision 6: Keep internal identity and recovery keys independent of the external folder name.

2026-12-19 · Revision 5: Accept a single consolidated Shorekeeper package alongside support for the original layout. Synthetic coverage includes conflicting markers, mixed layouts, stale review and recovery across a layout change. Runtime verification is pending.

2026-12-19 · Revision 4: Recover hidden collections in one draft action. Use each collection's vertical Team portrait for cards, drag previews and Installed.

2026-12-19 · Revision 3: Immersive first, a single ordered Library, temporary suspension of hidden pins and explicit provider explanations. This replaces the visibility-only rule in revision 2. Folder operations remain blocked. No loader behavior was changed or verified.

2026-12-19 · Revision 2: Share destination focus and provider resolution across views. Move visibility and removal to the collection menu. Keep only the grip and arrows for priority changes. No changes to loader behavior.

2026-12-19 · Revision 1: Library replaces the authoring entry points. One legacy multi-folder collection is known. Additional collections are contract fixtures until real packages and loader behavior are verified. Record future decisions here with date, evidence and loader validation status.
