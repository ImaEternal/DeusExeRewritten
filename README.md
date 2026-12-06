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

- **One-click launch** with a beam-up animation, then it runs the game or the engine you picked.
- **Config that matters**: resolution, display mode, compatibility fixes, audio and timing, in one tab instead of four .ini files.
- **Safe mode** when the game will not start, and a **recovery panel** that notices an unclean exit, shows how the last run ended and lets you reset the config.
- **Install check**: tells you which required game files are missing before you waste a launch on them.
- **Profile**: reads your newest save directly and shows the character, location, difficulty, installed augmentations (on/off, level), skills, and a 3D model that wears the augmentation effects you had active.
- **Mods**: lists installed mods, picks the active one, installs from a local archive, and leaves the base game alone.
- **Downloads**: a curated ModDB catalog installed in one click. It handles ZIP, 7z, RAR, Inno Setup, NSIS and WIM packages and refuses archives that try to write outside the game folder.
- **Engines**: install, update, switch to and cleanly remove alternative engines straight from GitHub releases.
- **Patches**: fixes and patches, each tied to the engines it works on. A patch cannot be installed while an incompatible engine is active. Installed patches back up every file they replace, so removal restores the original game.
- **Screenshots**: a gallery of the pictures the game and engines save, with viewer, delete and open-folder.
- **Light on resources**: about 100 MB of memory and a few percent CPU while the animations run.

### Screenshots

| | |
|---|---|
| ![Config](docs/screenshots/settings.png) | ![Profile](docs/screenshots/profile.png) |
| ![Mods](docs/screenshots/mods.png) | ![Downloads and patches](docs/screenshots/downloads.png) |
| ![Engines](docs/screenshots/engines.png) | ![Screenshots gallery](docs/screenshots/shots.png) |

| First run | Launch |
|---|---|
| ![First-run intro](docs/screenshots/intro.gif) | ![Launch animation](docs/screenshots/launch.gif) |

### Features up close

**Augmentation effects on your character.** The profile reads your save and draws the augmentations you had switched on.

<p align="center"><img src="docs/screenshots/augmentations.gif" alt="Augmentation effects: cloak, shield, speed, ballistic, regeneration, vision, combat strength, microfibral muscle" width="420"></p>

**Augmentations and skills from the save.** Levels, on/off state and skill training, read straight from the file.

<p align="center"><img src="docs/screenshots/profile-detail.png" alt="Augmentation and skill panels" width="760"></p>

**Recovery after a crash.** The launcher notices an unclean exit, shows the exit code and offers safe mode, a config reset (with `.bak` copies) or dismiss.

<p align="center"><img src="docs/screenshots/recovery.png" alt="Recovery panel and display settings" width="760"></p>

**Install check.** Missing required game files show up before you launch.

<p align="center"><img src="docs/screenshots/install-check.png" alt="Status lamps: unclean exit, missing 8 files" width="320"></p>

**The logo.** Electricity arcs from the centre ball of the spinning model.

<p align="center"><img src="docs/screenshots/logo.gif" alt="Spinning logo with electricity" width="300"></p>

## Engines

Pick what runs the game in the **Engines** tab. The launcher downloads the newest release for Windows from the project's own GitHub page, unpacks it into its own folder and records the version. Uninstalling removes only that folder. Your game files are never changed by an engine install.

| Engine | What it is |
|---|---|
| Original | The stock `DeusEx.exe`, or Kentie's Deus Exe if you installed it |
| [DXEngine](https://github.com/JuggyMcNutty/DXEngine) | A Surreal Engine fork aimed at playing Deus Ex as the original does |
| [DX Rust](https://github.com/Grissyelda/dx-rust) | A rewrite of Deus Ex in Rust and Bevy (pre-release) |
| [Surreal Engine](https://github.com/dpjudas/SurrealEngine) | A general Unreal Engine 1 reimplementation (nightly builds) |
| [OpenDE](https://github.com/jarmitage99/OpenDE) | An open-source Deus Ex engine |

The alternative engines are young projects. Expect missing features and rough edges that belong to them, not to this launcher.

## Patches and fixes

| Patch | Install |
|---|---|
| [Deus Exe Modern](https://github.com/theastropath/DeusExeModern) | automatic |
| [DXController](https://github.com/dsgls/DXController) | automatic |
| [Echelon Renderer](https://github.com/onnoj/DeusExEchelonRenderer) | automatic |
| [Kentie D3D10 renderer](https://kentie.net/article/d3d10drv/) | link |
| [Modernization Update](https://github.com/michaeljhkim/Deus-Ex-Modernization-Update) | link |
| [Community Update](https://www.nexusmods.com/deusex/mods/60) | link |
| [Official patch and maps patch](https://dxgalaxy.org/downloads/) | link |
| [Resolution and lighting fix](https://github.com/silentgameplays/DeusEx-GOTY-Resolution-Fix-Windows) | link |
| [Gamepad Overhaul](https://github.com/kynoptic/dx-gamepad-overhaul/releases) | link |
| [Hanfling OpenGL renderer](https://coding.hanfling.de/launch/) | link |

Every patch here is listed as working on the original engine only. Items marked "link" ship as installers or live on sites that cannot be fetched automatically, so the launcher opens their page.

## Build

You need Rust 1.88 or newer.

```sh
cargo build --release -p deusexe-launcher
```

The launcher builds and runs on Linux and Windows. Starting the game from it only works on Windows. For a Windows build from Linux, add the `x86_64-pc-windows-gnu` target.

Point it at your game folder with the in-app path field or `DEUSEX_DIR`. To see exactly what a launch would run without starting anything:

```sh
deusexe-launcher --print-command [--safe] [--mod=<name>]
```

Run the tests with `cargo test --workspace`.

## Layout

| Crate | Purpose |
|---|---|
| `deusexe-launcher` | The egui app: tabs, effects, save profile |
| `deusexe-modkit` | Mod catalog, safe archive extraction, GitHub releases, engines, patches |
| `deusexe-core` | Config, ini handling, game paths, renderer options |
| `deusexe-platform` | Game install and Proton/Wine discovery |
| `deusexe-game` | Replacement `DeusEx.exe` entry point |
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

## About how this was made

Some LLM assistance was used on this project. Most of the core code was reviewed and written by hand, and it builds on several years of work from the open repositories credited above.
