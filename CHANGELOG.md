# Changelog

## [0.6.2] - 2026-12-08

### Fixed
- **Surreal Engine staging & shared saves:** Automatically stages `game_link` with `DeusEx.exe.stock.bak`, directory junctions for `RealSystem`/`Maps`/`Textures`/`Sounds`/`Music`/`Help`/`Save`, and rewritten `..\RealSystem\` paths so `Surreal Engine` launches cleanly and shares your `Save` folder.
- **DX RUST config sync:** Writes `settings.txt` next to `dxview.exe` in addition to `AppData\Roaming\dxview\settings.txt`.
- **Installer process handling:** Stops running `DeusEx.exe` before installing and retries / renames locked files aside safely.

## [0.6.1] - 2026-12-08

### Fixed
- **Engine 64-bit DLL diagnostics on 32-bit Windows host:** `resolve_dll` now checks `C:\Windows\Sysnative` before `System32` when running as 32-bit WoW64, eliminating false `is 32-bit` import errors on 64-bit engines (`DXEngine`, `DX Rust`, `Surreal Engine`, `OpenDE`).
- **Runtimes detection:** Added Visual C++ 2008 SP1 detection via `WinSxS`, checked both `SysWOW64` and `System32`, and added clear `INSTALLED` / `MISSING` status chips.
- **Multiplayer cleanup & shortcut removal:** Removed the desktop shortcut creation step from Multiplayer setup and ensured `UNDO EVERYTHING` uninstalls all multiplayer patch backups, removes `ini.before-multiplayer`, cleans legacy shortcuts, and reloads launcher settings.

## [0.6.0] - 2026-12-08

### Added
- **Unified single-binary `DeusEx.exe`:** Merged the launcher UI (`deusexe-launcher`) and the 32-bit 1112fm Unreal Engine 1 game entry point (`deusexe-game`) into a single executable. Launching normally opens the configuration UI; clicking Play boots the game directly via `--play`.
- **In-game GUI scaling (`GUIScalingFix`):** Implemented Kentie-style `APlayerPawnExt::execPreRenderWindows` native hooking using the 1112fm SDK so `1x`–`5x` GUI scale works cleanly inside the original game without external DLLs or injectors.
- **Standalone installer (`deusexe-installer`):** Added `DeusExeInstaller.exe` with the launcher's dark cyber-HUD theme, centered window placement, automatic game directory detection, stock `DeusEx.exe.stock.bak` backup, manual **INSTALL** action, and Discord community link launch on completion.
- **Native Linux launcher entry:** Wired `deusexe-game` on non-Windows targets directly to the launcher UI while keeping Steam/Proton and Wine launch routing intact.
- **Auto-detected resolution & smart defaults:** First launch automatically detects the primary monitor's native resolution and defaults to Fullscreen, `1x` GUI scale, `D3DDrv.D3DRenderDevice` (DX7), and `dgVoodoo2` with DirectX 12 (`d3d12_fl12_0`).

### Fixed
- **dgVoodoo2 watermark:** Updated `wrapper::apply` to disable `dgVoodooWatermark` under `[DirectX]` and `3DfxWatermark` under `[Glide]` instead of `[General]`.
- **PreRenderWindows stack & frame-loop bugs:** Fixed `Unknown code token 04` and per-frame `Hide()/Show()` sound spam by replacing `execPreRenderWindows` cleanly without re-invoking the stock native every frame.
- **Settings persistence & DX7 fallback:** Always syncs `WindowedColorBits` and `WindowedRenderDevice` (preserving `SoftDrv.SoftwareRenderDevice` fallback for DX7) and prevents clipped warning text in Settings.
- **Windows executable icon:** Embedded `icon.ico` directly into both `DeusEx.exe` and `DeusExeInstaller.exe`.
