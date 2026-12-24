<p align="center">
  <img src="assets/lacre.png" width="96" height="96" alt="">
</p>

<h1 align="center">Azazel Canvas</h1>

<p align="center">
  Preview and customize Azazel artwork for <strong>Wuthering Waves</strong> on Windows.<br>
  <a href="https://github.com/AnnyHa/AzazelCanvas/releases">Releases</a> ·
  <a href="#get-started">Get started</a> ·
  <a href="#save-and-reload">Save and reload</a> ·
  <a href="TECHNICAL.md">Technical reference</a>
</p>

Canvas lets you compare two collections on the same screen, choose which one supplies a menu and preview a loading sequence. It’s optional: compatible mods work with Canvas closed. This repository does **not** include the game, a mod loader, character packs or their artwork.

> **Source only for now.** There is no public installer yet. GitHub’s **Code → Download ZIP** gives you source code, not a Windows app. [Build RC18 from source](#build-from-source) or check [Releases](https://github.com/AnnyHa/AzazelCanvas/releases) for the first stable installer.

## Get started

You need **64-bit Windows 10 or later**, Direct3D 11 support and the Microsoft Visual C++ x64 runtime. To browse installed collections, you also need a compatible WWMI setup and Azazel packs. The full editing workflow below requires a supported **Azazel Core v3** profile. Core v2 does not support image transparency.

**Installation:** When the Windows x64 installer is available on Releases, close Canvas, run setup and open **Azazel Canvas** from the Start menu. Keep the app separate from your `Mods` folder.

1. Open Canvas and select **English** or **Español**. In-game screen names stay in English.
2. Choose the `WWMI\Mods` folder your launcher uses. Select the folder that contains `Azazel-Core` and the character folders, not one of those subfolders.
3. Check the detected collections. With Core detected, choose **Save and open viewer**. Otherwise, choose **Save preferences**. This saves the folder connection locally, without changing the game.

**Updates:** The public source is `1.0.0-rc.18`. Check Releases manually. RC19 adds update notifications but is still a local candidate, not a public release.

## Choose what appears in the game

| View | What to do |
| --- | --- |
| **Immersive** · Visor | Browse the assigned screens. Use **Compare** to see another collection without changing the assignment. The arrows beside a character’s name can create a draft assignment on a shared screen. |
| **Library** · Biblioteca | Open a collection to browse its artwork, or pick a menu thumbnail to edit that screen. Hiding a collection here does not uninstall or disable the mod. |
| **Studio** · Estudio | Choose **Screen** for the menu assignment, **Image** for layers and transparency, or **Loading** for the collection pool and playback order. |

For example, to change only **Terminal**, open **Library → Terminal**, choose a collection under **Screen** and leave **All menus** alone. Choose **Inherit** to follow the shared rule again, or **Game original** to keep the game’s own artwork.

## Save and reload

**Preview changes appear immediately in Canvas, not in the running game.**

1. Choose **Review…** or press **Ctrl+S**. Check the destination folder and the changes.
2. Choose **Save Canvas.ini**. Wait for confirmation that Canvas verified the file on disk.
3. Return to the game and press **F10** to reload WWMI, or restart the game. Canvas cannot confirm the reload.

**Save viewer settings** and **Save order & visibility** affect Canvas only. Lighting presets and comparisons are previews. To undo a saved Core change, choose **Preview backup** when available, review it, save again and reload.

## Troubleshooting

**Wrong folder or missing collection?** Run `AzazelCanvas.exe --library` to reconnect. Use **Refresh** after changing files. If Canvas reports a conflict or cannot verify a save, do not reload the game. Check the folder and [recovery guidance](TECHNICAL.md#azazel-menu-and-interactive-core-v3) first.

**No editing controls?** Some profiles open read-only. Check the [supported Core profiles](TECHNICAL.md#azazel-menu-and-interactive-core-v3). Do not edit a manifest or checksum to unlock the editor.

**Using a controller?** Pause the game first. With Canvas running, click the Azazel mark, press **Alt+A** or click both sticks to open the menu. If Windows keeps the game in front, use **Alt+Tab**. If the game still responds in the background, use the keyboard or mouse in Canvas.

## Build from source

Install Rust with the [pinned MSVC toolchain](rust-toolchain.toml), Visual Studio 2022 C++ Build Tools, the Windows SDK and CMake. In an x64 Developer PowerShell at the repository root, run:

```powershell
cargo build --locked --release --target x86_64-pc-windows-msvc --no-default-features --features desktop --bin AzazelCanvas
.\target\x86_64-pc-windows-msvc\release\AzazelCanvas.exe
```

To explore the interface without a game installation, use [Azazel Story](tools/story/README.md). It runs separately with synthetic landscapes. For implementation details and known limits, see the [technical reference](TECHNICAL.md) and [validation notes](ACCEPTANCE.md).
