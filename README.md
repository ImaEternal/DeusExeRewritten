<p align="center">
  <img src="crates/deusexe-launcher/assets/icon.png" alt="Deus Exe Rewritten" width="160">
</p>

<h1 align="center">Deus Exe Rewritten</h1>

<p align="center">
  <a href="https://discord.gg/FD2H3ZfZaJ"><img src="https://img.shields.io/badge/Join%20our%20Discord-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Join our Discord"></a>
</p>

<p align="center">A project by <a href="https://playdeusex.com">PlayDeusEx.com</a></p>

A fast, native launcher and mod manager for **Deus Ex (2000)**, written in Rust. It starts the game, fixes the usual modern-Windows problems, installs mods and engines for you, and shows what is in your latest save.

![Tour of every tab](docs/screenshots/tour.gif)

> **Not affiliated with the game's makers.** See the [legal notice](#legal-notice).

## What it does

**Play**
- **One-click launch** with a beam-up animation, then it starts the game, or whichever engine you have selected, with the right arguments.
- **Safe mode** for when the game will not start, and a **recovery panel** that notices an unclean exit, shows how the last run ended and offers a config reset with `.bak` copies.
- **Install check** that lists missing required game files before you waste a launch on them.
- **Config in one place**: resolution, window mode, colour depth, field of view, GUI scale, renderer, audio latency, frame limit and compatibility fixes, instead of four .ini files.

**Your character**
- **Profile** reads your newest save directly: name, location, map, difficulty, inventory count, every augmentation (installed, on or off, level 1 to 4) and every skill with its training level.
- **A live 3D model of your character.** It is built from the mesh and skins stored in the save, and it **changes with your augmentations**: whatever you had switched on when you saved shows up on the model as cloak shimmer, energy shield, speed trails, protective shells, regeneration glow and more, with effects for 17 augmentations.
- **Save slots** with date, description and location.

**Engines, switched for you**
- Install **DXEngine, DX Rust, Surreal Engine or OpenDE** with one click. The launcher finds the newest Windows release on GitHub, downloads it, checks the size, unpacks it into its own folder and records the version.
- **Update** replaces an engine without ever leaving it half-installed. **Uninstall** removes only that engine's folder. Your game files are never touched.
- Your choice is remembered. Press Launch and the right engine starts with the right arguments for that engine; nothing to configure by hand. If the selected engine is removed, the launcher falls back to the original automatically.

**Mods and patches**
- **Mod catalog** with 32 entries: 25 install in one click and were each downloaded and checked, Deus Ex: Revision installs through Steam (the launcher starts the Steam install), and the rest link to their page because their installers cannot be unpacked safely by a launcher. Archives can be ZIP, 7z, RAR, Inno Setup, NSIS or WIM, and large files download over parallel connections.
- **Install from your own archive** with a file picker.
- **Patches** list the engines each one works on, and the launcher blocks the install while an incompatible engine is active. Installed patches back up every file they replace, so removing one restores the original game exactly.
- **Screenshots** gallery for the pictures the game and engines save, with viewer, delete and open-folder.

### Screenshots

| | |
|---|---|
| ![Config](docs/screenshots/settings.png) | ![Profile](docs/screenshots/profile.png) |
| ![Mods](docs/screenshots/mods.png) | ![Downloads and patches](docs/screenshots/downloads.png) |
| ![Engines](docs/screenshots/engines.png) | ![Screenshots gallery](docs/screenshots/shots.png) |

| First run | Launch |
|---|---|
| ![Start-up intro](docs/screenshots/intro.gif) | ![Launch animation](docs/screenshots/launch.gif) |

### Features up close

**The model follows your augmentations.** Each frame is the same character with a different augmentation active in the save. Switch one on in game, save, and the launcher shows it.

<p align="center"><img src="docs/screenshots/augmentations.gif" alt="Augmentation effects: cloak, shield, speed, ballistic, regeneration, vision, combat strength, microfibral muscle" width="420"></p>

**Augmentations and skills from the save.** Levels, on/off state and skill training, read straight from the file.

<p align="center"><img src="docs/screenshots/profile-detail.png" alt="Augmentation and skill panels" width="760"></p>

**Recovery after a crash.** The launcher notices an unclean exit, shows the exit code and offers safe mode, a config reset (with `.bak` copies) or dismiss.

<p align="center"><img src="docs/screenshots/recovery.png" alt="Recovery panel and display settings" width="760"></p>

**Install check.** Missing required game files show up before you launch.

<p align="center"><img src="docs/screenshots/install-check.png" alt="Status lamps: unclean exit, missing 8 files" width="260"></p>

## Engines

Pick what runs the game in the **Engines** tab. The launcher downloads the newest release for Windows from the project's own GitHub page, unpacks it into its own folder and records the version. Uninstalling removes only that folder. Your game files are never changed by an engine install.

| Engine | What it is |
|---|---|
| Original | The stock `DeusEx.exe`, or Kentie's Deus Exe if you installed it |
| [DXEngine](https://github.com/JuggyMcNutty/DXEngine) | A Surreal Engine fork aimed at playing Deus Ex as the original does |
| [DX Rust](https://github.com/Grissyelda/dx-rust) | A rewrite of Deus Ex in Rust and Bevy (pre-release, experimental; use at your own discretion) |
| [Surreal Engine](https://github.com/dpjudas/SurrealEngine) | A general Unreal Engine 1 reimplementation (nightly builds) |
| [OpenDE](https://github.com/jarmitage99/OpenDE) | An open-source Deus Ex engine |

The alternative engines are young projects. Expect missing features and rough edges that belong to them, not to this launcher.

## Patches and fixes

| Patch | Install |
|---|---|
| [Deus Exe Modern](https://github.com/theastropath/DeusExeModern) | automatic |
| [DXController](https://github.com/dsgls/DXController) | automatic |
| [Echelon Renderer](https://github.com/onnoj/DeusExEchelonRenderer) | automatic |
| [Kentie D3D10 renderer](https://kentie.net/article/d3d10drv/) | automatic |
| [Modernization Update](https://github.com/michaeljhkim/Deus-Ex-Modernization-Update) | link |
| [Community Update](https://www.nexusmods.com/deusex/mods/60) | link |
| [Official patch and maps patch](https://dxgalaxy.org/downloads/) | link |
| [Resolution and lighting fix](https://github.com/silentgameplays/DeusEx-GOTY-Resolution-Fix-Windows) | link |
| [Gamepad Overhaul](https://github.com/kynoptic/dx-gamepad-overhaul/releases) | link |
| [Hanfling OpenGL renderer](https://coding.hanfling.de/launch/) | link |

Every patch here is listed as working on the original engine only. Items marked "link" ship as installers or live on sites that cannot be fetched automatically, so the launcher opens their page.

## Map editor

The **EDITOR** tab downloads the newest release of [DeusEdix](https://github.com/Gabby16Bitbox/DeusEdix), a map editor for Deus Ex and Deus Ex: Revision by Gabby16Bitbox. The launcher checks the installer against the checksum the author publishes next to it, then runs it. **Check for update** compares the newest release with what you installed. DeusEdix is its own project under GPL-3.0; this launcher only fetches it and is not affiliated with it.

## Display and graphics

- **Resolution check:** the launcher knows your screen size and warns when the chosen resolution runs off the edges, has no matching fullscreen mode, or is a different shape from the screen and would stretch. **Fit screen** sets it to match.
- **Updates itself (Windows):** on start the launcher checks the latest GitHub release and offers it. Updating downloads it, checks it against the checksum GitHub lists, and replaces the exe in its own folder, so it stays in your game folder. The old exe is deleted on the next start.
- **Tray while you play (Windows):** starting the game hides the launcher in the tray; it comes back when the game closes, or when you click the tray icon. Steam launches leave it visible.
- **High-DPI fix:** a checkbox (on by default) tells Windows not to scale the game's window on high-DPI screens, the usual reason a high resolution spills past the screen. It sets a per-program compatibility flag for the game's exe and can be switched off.
- **Borderless on the stock game:** the original `DeusEx.exe` has no borderless mode. The launcher notices, and at save time uses fullscreen at the same size instead (at your desktop size that looks identical and does not change the display mode).
- **Ultrawide:** the field of view is worked out from the resolution (wider screens get a wider view so the picture is not zoomed in) and written for the stock exe; Deus Exe's own launcher does this itself. Ultrawide sizes such as 2560x1080, 3440x1440 and 3840x1600 are offered when your display supports them.
- **Windowed warning:** a window with its title bar taller than the screen is flagged.
- **Direct3D 9 and 10 renderers:** one click in Patches installs [D3D9DrvRTX](https://github.com/mmdanggg2/D3D9DrvRTX) (DX9) or [Kentie's D3D10 renderer](https://kentie.net/article/d3d10drv/) (DX10, checked against a pinned checksum). Both undo cleanly. DX10 needs Microsoft's Visual C++ 2010 x86 and DirectX runtimes, linked from its page.
- **One-click multiplayer:** the Multiplayer tab installs a Direct3D 9 renderer, DXMTL and Deus Exe, switches the master server from master0.gamespy.com to master.333networks.com, sets your player name, net speed and a medkit key, and makes a desktop shortcut on Windows. Every ini change is recorded and Undo restores it. It is verified for the original engine only; the tab warns on any other. The Patches tab lists multiplayer patches first, then renderers, audio, input, executables, fix packs and modding tools. Pinned downloads are checked against a fixed checksum.
- **The Nameless Mod** is unpacked the way its own installer does it (its `System` folder and `TNM2` content folder in the game folder, without replacing any file the game already has) and starts from its own `TNM.exe`.
- **Renderer list:** each renderer is labelled with its DirectX generation (DX7, DX9, DX10, DX11) or OpenGL, Glide or Software.
- **DX11 and DX12:** the Graphics API panel installs [dgVoodoo2](https://github.com/dege-diosg/dgVoodoo2) into the game's System folder, with backups, so the DirectX 7, 8 and 9 renderers draw through Direct3D 11 or 12 and scale cleanly to the screen. **Remove** puts the game's files back.

## Under the hood

**Rust, one executable, no web view.** The launcher and replacement `DeusEx.exe` ship as one single binary built on native [egui](https://github.com/emilk/egui) (`eframe`) + the 1112fm UE1 SDK, split into small workspace crates so the install logic, mod kit, and UI can be tested apart. Built with LTO and size optimisation.

**It reads Unreal Engine 1 packages itself.** Saves are `.dxs` files in the version 68 package format. The launcher has its own parser for the header, name, import and export tables, compact indices and tagged properties. It follows the player's `AugmentationSystem` and `SkillSystem` object chains to read what you really have installed. Cyclic chains, truncated files and corrupted data are covered by tests and end in an error, not a crash.

**A software 3D renderer for the character.** A small rasterizer draws the mesh and skins found in the save into a texture, so there is no extra graphics API or asset pipeline. The augmentation effects are applied to the rendered image, tracking the character's silhouette.

**Archive handling that distrusts the archive.** Every extractor rejects paths that would leave the game folder, and mod names are validated. Downloads have a 4 GiB cap and fall back from four parallel range requests to one stream if the server does not allow ranges.

**Engine installs that cannot half-finish.** A new engine is unpacked beside the old one and swapped in last. Download hosts are limited to GitHub, repository names are validated before they touch a URL, and the asset must match the size GitHub reported.

**Reversible patches.** A patch records every file it adds and every file it replaces, and keeps the originals. A failure mid-install rolls the whole thing back.

**Cheap to run.** The UI repaints on demand and the animations are throttled, which keeps memory near 100 MB and CPU in the low single digits while they play. Background work runs one job at a time, so two installs can never write to the game folder together.

**Tested.** Over 100 tests run with `cargo test --workspace`, including the save parser, archive guards, engine and patch install and rollback, launch planning and the screenshot reader. `--print-command` shows exactly what a launch would run without starting anything.

## Build

You need Rust 1.88 or newer.

```sh
# Linux (native launcher)
cargo build --release -p deusexe-game

# Windows (unified 32-bit DeusEx.exe + standalone 64-bit installer)
cargo build --release --target i686-pc-windows-msvc -p deusexe-game
cargo build --release -p deusexe-installer
```

`DeusEx.exe` launches the configuration UI by default and boots the game directly when started with `--play` (including native `GUIScalingFix`, `BorderlessFullscreenWindow`, `UseAutoFOV`, `FPSLimit`, and `RawInput`). On first run it auto-detects your monitor resolution and defaults to DX7 with dgVoodoo2 (DirectX 12, watermark disabled), fullscreen, and 1x GUI scale.

Run `DeusExeInstaller.exe` to auto-detect your Deus Ex folder, back up your stock `DeusEx.exe` (`DeusEx.exe.stock.bak`), and install the unified `DeusEx.exe`.

On Linux and the Steam Deck, a Steam install starts through Steam (`steam -applaunch`), which applies Proton. Other installs start through `umu-run` or `wine` when one is on PATH; set `DEUSEXE_RUNNER` to use another runner.

Point it at your game folder with the in-app path field or `DEUSEX_DIR`. To see exactly what a launch would run without starting anything:

```sh
deusexe --print-command [--safe] [--mod=<name>]
```

Run the tests with `cargo test --workspace`.

## Layout

| Crate | Purpose |
|---|---|
| `deusexe-game` | Unified `DeusEx.exe` (launcher UI + 1112fm game entry point & hooks) |
| `deusexe-installer` | Standalone GUI installer (`DeusExeInstaller.exe`) |
| `deusexe-launcher` | The egui UI library: tabs, effects, save profile |
| `deusexe-modkit` | Mod catalog, safe archive extraction, GitHub releases, engines, patches |
| `deusexe-core` | Config, ini handling, game paths, renderer options |
| `deusexe-platform` | Game install and Proton/Wine discovery |
| `deusexe-plugin` | Plugin interface and plugin list handling |
| `deusexe-win` | Win32 window, input and process helpers |

## License

GPL-3.0-only. See [LICENSE](LICENSE). In plain terms: you may use, change and share this project, but anyone who distributes a modified version must publish its complete source under the same license. It cannot be taken, modified and closed.

## Credits

This project builds on **[Deus Exe](https://github.com/mkentie/DeusExe)** by Kentie (`mkentie`), the launcher that made Deus Ex run well on modern Windows. This is a separate rewrite in Rust and does not contain its code. Its design is the starting point.

Ideas for the install check, launch plan and recovery notes came from the Deus Ex launcher projects by [JuggyMcNutty](https://github.com/JuggyMcNutty/deusex-launcher) and [port-ex-machina](https://github.com/JuggyMcNutty/port-ex-machina).

**Engine makers**
- [JuggyMcNutty, DXEngine](https://github.com/JuggyMcNutty/DXEngine)
- [Grissyelda, DX Rust](https://github.com/Grissyelda/dx-rust)
- [dpjudas, Surreal Engine](https://github.com/dpjudas/SurrealEngine)
- [jarmitage99, OpenDE](https://github.com/jarmitage99/OpenDE)

**Tool makers**
- [mmdanggg2, D3D9DrvRTX](https://github.com/mmdanggg2/D3D9DrvRTX), the Direct3D 9 renderer
- [dege-diosg, dgVoodoo2](https://github.com/dege-diosg/dgVoodoo2), the DirectX 11 and 12 wrapper
- [Gabby16Bitbox, DeusEdix](https://github.com/Gabby16Bitbox/DeusEdix), the map editor

**Patch and fix makers**
- [theastropath, Deus Exe Modern](https://github.com/theastropath/DeusExeModern)
- [dsgls, DXController](https://github.com/dsgls/DXController)
- [onnoj, Echelon Renderer](https://github.com/onnoj/DeusExEchelonRenderer)
- [kynoptic, Gamepad Overhaul](https://github.com/kynoptic/dx-gamepad-overhaul)
- [michaeljhkim, Modernization Update](https://github.com/michaeljhkim/Deus-Ex-Modernization-Update)
- [silentgameplays, Resolution Fix](https://github.com/silentgameplays/DeusEx-GOTY-Resolution-Fix-Windows)
- [Kentie, D3D10 renderer](https://kentie.net/article/d3d10drv/)
- [Hanfling, OpenGL renderer](https://coding.hanfling.de/launch/)
- [The Deus Ex Community Update team](https://www.moddb.com/mods/deus-ex-community-update)
- [Deus Ex Galaxy, official and maps patches](https://dxgalaxy.org/downloads/)
- [Die4Ever, Deus Ex Randomizer](https://github.com/Die4Ever/deus-ex-randomizer)

**Mod makers.** Every mod below belongs to its authors, who are named on its page. The launcher only links to and downloads from ModDB.
- [GMDX](https://www.moddb.com/mods/gmdx)
- [Deus Ex: Revision](https://www.moddb.com/mods/deus-ex-revision)
- [The Nameless Mod](https://www.moddb.com/mods/the-nameless-mod)
- [Malkavian Mod](https://www.moddb.com/mods/malkavian-mod)
- [Zodiac](https://www.moddb.com/mods/zodiac)
- [Hotel Carone](https://www.moddb.com/mods/hotel-carone)
- [Deus Ex Transcended](https://www.moddb.com/mods/deus-ex-transcended)
- [Lay D Denton Project](https://www.moddb.com/mods/the-lay-d-denton-project)
- [2027](https://www.moddb.com/mods/2027)
- [Redsun 2020](https://www.moddb.com/mods/redsun-2020)
- [The Cassandra Project](https://www.moddb.com/mods/the-cassandra-project)
- [Terminus Machina](https://www.moddb.com/mods/terminus-machina)
- [Augmentique](https://www.moddb.com/mods/augmentique)
- [BioMod](https://www.moddb.com/mods/biomod)
- [Deus Ex: Nihilum](https://www.moddb.com/mods/nihilum)
- [Deus Ex Community Update](https://www.moddb.com/mods/deus-ex-community-update)
- [JC Lip Sync Fix](https://www.moddb.com/mods/joe-wintergreens-deus-ex-lipsync-mod)
- [New Vision](https://www.moddb.com/mods/new-vision)
- [Project HDTP](https://www.moddb.com/mods/project-hdtp)
- [Shifter](https://www.moddb.com/mods/shifter1)
- [Vanilla? Madder. (VMD)](https://www.moddb.com/mods/vanilla-madder)
- [Palimpsest](https://www.moddb.com/mods/palimpsest)
- [Deus Ex: Machine God](https://www.moddb.com/mods/deus-ex-machine-god)
- [Engalus](https://www.moddb.com/mods/engalus)
- [Burden of 80 Proof](https://www.moddb.com/mods/burden-of-80-proof)
- [Der Zeit Mann](https://www.moddb.com/mods/der-zeit-mann)
- [Second Revision](https://www.moddb.com/mods/second-revision)
- [The Purist Mod](https://www.moddb.com/mods/the-purist-mod)
- [GMDX: Augmented Edition](https://www.moddb.com/mods/give-me-deus-ex-augmented-edition)
- [Deus Ex Randomizer](https://www.moddb.com/mods/deus-ex-randomizer)
- [Helios Texture Overhaul](https://www.moddb.com/mods/helios-texture-overhaul)
- [Deus Ex Gore Mod](https://www.moddb.com/mods/deus-ex-gore-mod)

**Components**
- Fonts Chakra Petch and Orbitron, under the SIL Open Font License (license files in `crates/deusexe-launcher/assets/fonts`)
- [7-Zip](https://www.7-zip.org/) by Igor Pavlov, for RAR and WIM extraction (license in `crates/deusexe-modkit/assets/7zip`)
- [egui and eframe](https://github.com/emilk/egui), plus the other crates listed in `Cargo.lock`

## Legal notice

This project is **not affiliated with, endorsed by or connected to** Ion Storm, Eidos, Square Enix or any other developer or publisher of Deus Ex. Deus Ex and its names, logos and artwork are the property of their owners. This launcher contains no game data: you need your own legal copy of the game. A small amount of artwork derived from the game (the logo texture and the player model textures) is used only to display the launcher's interface.

It is also **not affiliated with any of the engine makers, patch makers or mod makers credited above**. Their projects are independent, linked here for convenience, and are installed at your own risk under their own licenses. Check each one before you use it.

The software is provided as is, with no warranty, as the GPL describes.
