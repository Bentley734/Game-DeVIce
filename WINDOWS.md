# Game DeVIce + Digamma 0.5.1-r15.1-continued3 for Vodka-Continued 1.1.1, VODKA and LMB

Windows x64 port of [StrawberryEggRoll's Game DeVIce v0.5.1](https://github.com/StrawberryEggRoll/Game-DeVIce/tree/v0.5.1), based on Bentley734's Digamma-PC. This release pairs the 3D handheld with the [original Digamma-PC phone player](https://github.com/Bentley734/Digamma-PC) in one ASI. It targets game 1.0.2.1 and VISE ABI 1.10, with VISE 0.9.8 on Vodka Continued and VODKA, and 0.9.9 on LMB.

## Install and play

Download and run [Game-DeVIce-0.5.1-r15.1-continued3-Setup.exe](https://github.com/Bentley734/Game-DeVIce/releases/download/v0.5.1-r15.1-continued3/Game-DeVIce-0.5.1-r15.1-continued3-Setup.exe). The installer runs offline on Windows x64 with .NET Framework 4.8. It uses your existing launcher and VISE installation. No Python or source checkout is needed for setup.

1. Close the game and the standalone Digamma player. Run the EXE and select **Vodka Continued**, **VODKA** or **LMB**. For portable installations, browse to the directory containing the game launcher executable, `vise_core.dll` and `plugins`.
2. Setup prepares the [full 3D model](#full-3d-model) by default. Choose **Standard display** to skip this step. If detection fails, you can review a standard installation or go back and use **Game folder…** or **Screen file…**.
3. Review the display mode and proposed changes. If you see a mismatched rim on LMB, check [**Apply LMB shell fix (32 slots)**](#lmb-shell-fix) when offered. Select **Install**, **Update** or **Repair**. Setup parks an old desktop Digamma player folder as `mods\Digamma-Desktop` if present. Go back or close setup to cancel. Shared phone plugins stay in place.
4. Use **Open ROM folders** to add cartridges. Install separately for each launcher you use. Leave LMB Clean Session off.

Setup checks the embedded plugin digest, backs up replaced files under `mods\GameDevice\Setup Backups` and rolls back failed installs. It preserves settings, cartridge files and saves. To update later, run the new installer with the game closed.

### Two apps on iFruit

- **Game Boy Color** opens the handheld. Choose Game Boy Color or GBA Unhinged in Settings. If the phone is unavailable for 1.2 seconds, the game opens on the HUD with the Color layout. The same session moves back to your selected model when the phone returns. Put it away before switching apps.
- **Digamma** opens the phone player. Choose a system and game, or **Quick Resume** for the last cartridge. Use the D-pad, Cross / A to select and Circle / B to go back in menus. During play, press **L3 + R3** together for shortcut mode and tap **R3** to return. On a keyboard, use Enter, Backspace and Esc. **F2** opens Game tools, including three manual slots. The handheld shortcuts below apply to Game Boy Color.
- VISE handles paging. Press and release **Down** on the bottom row for the next page, or **Up** on the top row for the previous one. Extra pages appear as the grid fills. A compatible VISE build with phone paging must be installed separately.
- Each launcher has one active game at a time. Both tiles read the same library, cartridge battery, clock, last game and automatic checkpoint under `mods\GameDevice`. Your data stays local to that launcher. Bill's PC remains optional.
- Setup copies missing ROMs from an existing Digamma installation. It skips matching files and reports name conflicts for review. It also copies missing Digamma preferences and PNG skins when available. Original desktop saves, snapshots and cores stay in the desktop folder. Existing Game DeVIce progress takes priority. Do not rename desktop `.dgs` snapshots or `.srm` files over the shared saves.
- To add Digamma skins, put compatible PNGs in `mods\GameDevice\skins` and reopen Settings.

### Manual ZIP

Close the game. Extract [Game-DeVIce-0.5.1-r15.1-continued3-VODKA-LMB.zip](https://github.com/Bentley734/Game-DeVIce/releases/download/v0.5.1-r15.1-continued3/Game-DeVIce-0.5.1-r15.1-continued3-VODKA-LMB.zip) into the launcher folder that contains `plugins` and `mods`. Enable `GameDevice.asi` and VISE. Keep Clean Session off in LMB. Restart the launcher if its mod list is stale. For a manual upgrade, park a legacy `mods\Digamma` player folder as `mods\Digamma-Desktop` first to avoid two Digamma tiles. Copy any missing cartridges into the shared ROM folders. Use the EXE for automatic migration. The ZIP name still ends in `VODKA-LMB` and covers all three launchers.

| Launcher | Installation root |
| --- | --- |
| Vodka Continued | `%LOCALAPPDATA%\vodka-continued` |
| VODKA | `%LOCALAPPDATA%\VODKA` |
| LMB | `%LOCALAPPDATA%\larp-more-better\bin` |

### Full 3D model

Open **Game Boy Color** on the phone. While playing, press **R3** for the handheld menu. From there or from the cartridge list, press **Triangle / Y** or **F2**, move down once to **Model** and use left or right to switch live. The selection applies to all cartridges and persists in `settings.ini`. A fresh install starts on **Game Boy Color**.

- **GBA Unhinged** uses [Urpo's Game Boy Advance SP Slate](https://sketchfab.com/3d-models/game-boy-advance-sp-slate-d645f514b3e64e0ead8253e8b58b31c4) in graphite with a 3:2 screen. GBA cartridges fill the display. Other systems retain their own proportions. This option changes the full in-hand model only. The HUD and standard display retain the Color layout.
- **Game Boy Color** restores your saved colours. Its **Shell** row offers 21 finishes. **Black** follows Chocolate, one step left from Atomic Purple. Charcoal remains a separate finish.

The full model uses the phone display material for every surface. At night the mod dims the housing and printed details relative to the LCD. The LCD and power LED stay lit.

Both views use the same shell texture and the same small light over the player's shoulder. With **GTA sticks** on, the mod compensates for the gameplay camera's exposure only inside the LCD. It compares the exposure with the last steady close-up reading. If either reading is unavailable, it reduces LCD brightness by 1.25 stops. Switching back restores the original close-up. The saved screen brightness stays unchanged. Reflections can still vary with camera angle and surroundings.

The full model needs VISE’s stream loader and a matching display mesh. Setup first reuses a verified mesh in the active stream folder. Otherwise it looks up the game folder saved by Vodka Continued or VODKA (`paths.gameDir` in `launcher-config.json`) or LMB (`game_dir` under `[meta]` in `lmb.toml`). It reads and verifies two small sections of your local 1.0.2.1 `levels.rpf` and builds the display in memory. It writes the override under the launcher, leaves game files untouched and bundles no game data.

- **Game folder…** lets you select the directory containing `levels.rpf` and `game_scarlett_master.exe`.
- **Screen file…** accepts the original uncompressed `le_screen_b_smartphone_01a.zdr` (3,328 bytes), its decoded 3,312-byte export or a verified 39,344-byte Game DeVIce mesh.
- **Standard display** skips building a new mesh and leaves existing overrides in place. Without a mesh, you can use the inset screen and HUD. Run setup again to add the full model later.

Setup preserves an active loader and its settings. When it finds a supported disabled `vise-vfs.asi` with no custom configuration, the review page lists its activation. That option scopes streaming to `mods\stream\GameDevice`. For a different loader or config, enable stream overrides in VISE yourself. Resolve conflicting overrides before proceeding.

For a manual install, enable the stream loader. The ZIP includes a standalone script for the original uncompressed ZDR. From the launcher directory with Python 3.8 or newer, run

```powershell
python -I .\mods\GameDevice\tools\screen_mesh.py "C:\path\to\le_screen_b_smartphone_01a.zdr" ".\mods\stream\GameDevice\le_screen_b_smartphone_01a.zdr"
```

The standard display gains space for the original mesh. It shows the normal phone when the app is closed. Leave the separate `_play` asset alone. Install only one override for the standard display. The game archive stays unchanged. To remove this override, close the game and move the generated file outside the stream folder.

### Vodka Continued

Select **Vodka Continued** in setup. Use the folder containing `vodka-continued.exe`, `vise_core.dll` and `plugins`. If you also use VODKA, the two launchers may share a saved configuration. Setup uses the game path only when the configured runner matches your selection. Use **Game folder…** if it points to your other installation.

With **Full 3D model** selected, open Game Boy Color from iFruit. Check `vise.log` for `full Game Boy model active` and a successful geometry upload. The plugin verifies the renderer on stock Continued 1.1.1, stock 1.0.2 and the supported 1.0.2 Vicki build. Builds that export `vodka_streamed_geometry_v1` use that interface instead. Setup leaves the runner and VISE core in place. If the renderer is unknown, the phone display remains available.

The matching Real iPhone handset also needs the expanded GameDeVIce display. Keep one copy of the screen override enabled. If your runner, phone or display differs, check `vise.log` for the model status. The plugin logs version `0.5.1-r15.1-continued3`.

### LMB shell fix

If the handheld has a different color around its edges, look in `vise.log` for a `vise-vfs.asi` startup failure with `out_of_memory` and a Game DeVIce `stock display fallback` message. Other plugins can use all 16 VISE tick callbacks before the stream loader starts. The full display mesh then fails to load.

Close the game, run setup r15.1-continued3 and select **LMB** and **Full 3D model**. On **Review**, check **Apply LMB shell fix (32 slots)**. Choose **Update** for older versions, or **Repair** if r15.1-continued3 is already installed. The checkbox starts off because the fix replaces the shared `vise_core.dll` used by all plugins in that launcher. The manual ZIP leaves VISE alone.

Setup checks the LMB 0.9.9 VISE manifests, the actual core and the stream loader for Windows x64 game build 1.0.2.1. The stock build gets 32 callbacks with the stock features. The recognized custom build keeps its iFruit paging, controller and CardLoot changes. Setup skips Vodka Continued, VODKA, mixed launcher folders, standard display, unrecognized versions and already fixed cores. If the checkbox is missing, check the review message and make sure stream overrides are enabled. Leave **Clean Session** off.

After launch, look for `32 tick slots` and a full model activation in `vise.log`. A launcher repair may restore the stock core. If the problem returns, run setup again. To undo just the shell fix, close LMB and restore `mods\GameDevice\Setup Backups\<timestamp>\vise_core.dll` from that setup run to the same LMB `bin` directory. Only restore it while that same VISE version is installed.

### Cartridges and controls

Put your unzipped cartridges in **`mods\GameDevice\roms`** under the launcher you use. Each installation has its own library. It scans that folder and the six folders below. No games or BIOS files are installed.

| Subfolder | Cartridge extensions |
| --- | --- |
| GB | .gb |
| GBC | .gbc |
| GBA | .gba |
| NES | .nes |
| SNES | .sfc, .smc |
| Genesis | .md, .gen, .bin |

Open **Game Boy Color** on the phone for the in-hand view. For the standalone HUD, press **Ctrl+Shift+G** during gameplay. The VISE pause menu can also open the handheld when its overlay is running. Press A or X on the keyboard to rescan an empty list. Reopen the cartridge list to refresh a populated library.

On a **DualSense or DualShock 4**, use the D-pad or left stick, **Cross** to choose, **Circle** to go back, and **Triangle** for settings in the library. If your last cartridge resumes, press **R3** and select **Cartridges**. Tap **L3** during play to switch between GTA sticks and handheld controls. Hold **L2 + R2** to put the handheld away. The plugin reads a shared, read-only USB or Bluetooth handle during play. The launcher keeps control of haptics and adaptive triggers.

| Action | Controller | Keyboard |
| --- | --- | --- |
| Choose or go back | A or B | X or Z |
| Directions | D-pad or left stick | Arrows |
| Start | Menu / Options | Enter |
| Select | View / Back, Create / Share or touchpad click | Backspace or Right Shift |
| Handheld menu during play | Right stick click | M or Esc |
| Settings from menu or library | Y | F2 |
| Toggle GTA sticks during play | Left stick click (L3) | F2, then GTA sticks |
| Cycle zoom | L3 in menus or a pause-menu session | G |
| Smooth zoom | Right stick | Page Up or Page Down |
| Fast forward at 3× | Hold R1 / RB | Hold Tab |
| GTA zoom with GTA sticks on | R2 / RT | |
| Put away | R3 → Put away, or hold LT + RT | Esc → Put away, or Ctrl+Shift+G |

When you launch from the phone, **Put away** returns to the phone's home screen. Release the confirm button before choosing the tile again. A held button or a queued repeat from that tile no longer starts a new session.

While the handheld is open, Select goes to the cartridge and GTA's map stays closed. With **GTA sticks** on, R2 / RT stays with GTA for zoom. Switch GTA sticks off with L3 to use R2 / RT as cartridge R or Genesis Z. The keyboard mappings work in both modes.

GBA shoulders use LB and RT or A and S. On SNES, A/B/X/Y/L/R use B/A/Y/X/LB/RT on the controller and X/Z/S/A/D/C on the keyboard. Genesis A/B/C/X/Y/Z use X/A/B/LB/Y/RT or Z/X/C/A/S/D.

## Digamma controls

While playing, press **R3** to open the handheld menu, then **Triangle / Y** or **F2**. Change a setting with left or right, then back out with **Circle / B** and resume the cartridge. These settings save immediately for all consoles. Both switches start off.

Press **Up** from **Profile** twice for **Hold distance**, three times for **Height (on)**, four times for **Height (off)** or five times for **GTA sticks**. Both heights offer **Original**, **Low**, **Medium**, **High** and **Eye level**. Each applies while seated and standing on both the Color and Slate.

| Setting | While playing |
| --- | --- |
| **GTA sticks** | Tap **L3** to toggle without opening Settings. Walk with the left stick, look around with the right and play the cartridge with the D-pad. Centre the sticks after switching back to use them on the handheld. |
| **Height (off)** | Adjust the close-up with GTA sticks off. **Original** keeps the previous pose. Press **Left** once from Original for **Eye level**. The hands and shell rise together, with a small upward shift on screen when the whole shell fits. Tighter zooms keep the LCD framed. |
| **Height (on)** | Choose how high to hold the handheld during free look. **High** is the default. **Eye level** brings the centre of the shell level with the character’s eyes. |
| **Hold distance** | With GTA sticks on, choose **24**, **28**, **32** (default), **36** or **40 cm** from the eyes to the centre of the shell. For more space while seated, press **Right** twice from 32 cm. With GTA sticks off, the grip stays at 32 cm and the zoom control remains independent. |
| **L1/L2 as A/B** | L1 / LB presses cartridge A and L2 / LT presses cartridge B. Face buttons still work. For the original L shoulder or Genesis X, hold L3 first and press L1. This combination leaves GTA sticks unchanged. |

Opening the handheld menu brings back the close-up. Centre each stick before reusing it to navigate or zoom. The game camera controls the view during free look, so the handheld can move out of frame. The HUD shortcut also supports walking. The pause-menu entry keeps both sticks with the handheld. Close shortcuts take priority over the aliases, including the default **L2 + R2**.

In `mods\GameDevice\settings.ini`, `gta_sticks` and `left_ab` use `1` for On and `0` for Off. The close-up uses `hold_height_off`. Free look uses `hold_height` and `hold_distance`. Values use the names shown in Settings, such as `Eye level` and `40 cm`. The VISE log shows `GTA sticks: walk and look` when the cartridge gives the sticks to GTA and `GTA sticks: handheld` when you switch back.

## Settings and saves

Use up and down to pick a setting, then left and right to change it. The first row selects **All systems** or a console. An asterisk marks a per-console override.

**Filter** and **Light** change live on both models. **Shell** changes the Game Boy Color finish. Settings opens on the running console if it has a saved override for any of these three settings. Otherwise it opens on **All systems**.

The screen previews the profile selected on the first row. When you leave Settings, the library uses **All systems** and a running game uses its console's overrides. To make a console follow the shared filter, highlight **\*Filter** on that console's profile and press **Square** on PlayStation, **X** on Xbox or **F** on the keyboard. This resets just that row.

For **Set RTC**, open settings from the cartridge list and confirm twice. Changing **Pokemon extras** takes effect on the next launch. With a supported Polished Crystal 3.2.3 cartridge and a save, open Bill's PC on the phone. Its Poké Center row opens healing and trades directly. The Windows port does not replace ATM menus.

Battery saves, quick resume states, settings and backups live under `mods\GameDevice`. For example, `roms\GBC\demo.gbc` uses `saves\GBC\demo.gbc.sav`. Close the handheld before copying a save. Choose Restart game if an older state resumes. The shared quick resume file for this example is `states\GBC\demo.gbc.state`. Keep the ROM filename and folder unchanged so both apps find the same progress.

For a custom HUD shortcut, put a single Windows virtual key number in `mods\GameDevice\hotkey.txt` and restart. Use `0x75` for F6 if it is free, or `0` to disable the shortcut. The default avoids conflicts with F6 in both launchers.

## Compatibility and recovery

To remove this release, close the game and disable `plugins\GameDevice.asi`. Move only the Game DeVIce screen override outside the stream folder. To roll back an upgrade, restore the previous plugin and documentation from the dated backup, using the folder paths inside that backup. If setup parked your old player, you can now rename `mods\Digamma-Desktop` back to `mods\Digamma` if that name is free. If setup specifically enabled a previously disabled VFS loader for this mod, you can disable it again and archive its generated `vise-vfs.ini` if no other mods now use it. Keep `mods\GameDevice` to retain your data.

- The player runs inside `plugins\GameDevice.asi`. It has no Digamma runtime dependency. If replacing a multi-app Digamma installation, rename just the `mods\Digamma` folder to `mods\Digamma-Desktop` with the game closed. Preserve the shared `mods\Digamma.dll` and `plugins\BentleyPhone.asi` for the other phone apps.
- In-hand rendering is experimental. The plugin supports the six-part and eight-part handset layouts on game 1.0.2.1. It reshapes the matching phone mesh and restores it when you close the app. Other phones sharing that mesh may change while the handheld is open.
- With the expanded display, the plugin hides the handset geometry and uses the chosen handheld model, including the D-pad, A/B buttons, Start and Select. The full model uses one live texture with the original shell art, controls and LCD. VISE's display shader and the 512 × 1024 texture budget can affect lighting and fine detail. Without the display override the older inset face and separately tinted rim remain available.
- On split CPU and GPU buffers, the plugin uses a private renderer routine in stock Vodka Continued 1.1.1, recognized stock and Vicki builds of Vodka Continued 1.0.2 and VODKA 0.9.2, and LMB 0.8.1 standard and znver5 builds. It checks the executable and routine hashes, live allocations, and model layout before writing. If validation fails, the handheld stays on the original phone screen. The grip and camera can still work. No launcher files need patching.
- Search `vise.log` for `[GameDevice]`. Look for `full GBA Unhinged model active` or `full Game Boy model active`. A `stock display fallback` message means the new display mesh did not load. Check VISE stream overrides and the file name. A deferred swap message identifies a failed layout or upload check. Closing the app restores the handset and camera.
- **The iFruit home screen stays up.** If the phone is missing for 1.2 seconds, Game Boy Color temporarily shows the handheld on the HUD. It keeps looking for your phone and moves the same session back to the in-hand view when it returns. Put Away still works. If no display works for six seconds, the app closes. Check `vise.log` for `[GameDevice] waiting:`, `temporary HUD visible` and `phone screen submitted`. You can also close the phone and press **Ctrl+Shift+G** for the standalone HUD.
- **Audio plays but the handheld stays purple.** Put it away, close the phone and press **Ctrl+Shift+G** to compare the HUD with the in-hand view. To test the stock display, follow the next step. Restore `model=1` with the game closed to turn the 3D model back on. When reporting the issue, include the launcher and VISE versions, whether the HUD worked, and the relevant `[GameDevice]` lines from `vise.log`. Remove personal paths before sharing.
- For an ordinary phone display without the model, grip or camera changes, close the game and set `model=0` in `mods\GameDevice\settings.ini` after first launch. The HUD also works independently of the prop. A frame-generation configuration can disable the pause overlay. The gameplay shortcut can use native HUD drawing in that case.
- Close the handheld before changing mods. Restart the game after installing or disabling the plugin. Check `vise.log` for `[GameDevice]`, especially registration of both Game Boy Color and Digamma and any display errors. To revert, disable `GameDevice.asi` and restore the earlier folder name. All libraries and saves can stay in place.

## Source and verification

The [r15.1-continued3 source archive](https://github.com/Bentley734/Game-DeVIce/releases/download/v0.5.1-r15.1-continued3/Game-DeVIce-0.5.1-r15.1-continued3-VODKA-LMB-source.zip) includes the Rust player, Digamma phone UI and artwork, bundled C cores, C++ VISE bridge, installer, compiled art and tests. See `NOTICE.txt`, `LICENSE` and the VISE SDK license for credits and terms. The Game Boy Color model is by Wikiti and the Game Boy Advance SP Slate is by Urpo. Both are credited under CC BY 4.0.

The build uses the included `src/art/slate.mesh` and `src/art/slate.rgba`. To rebuild those assets from the original Sketchfab ZIP, install NumPy and Pillow for Python 3.11 or later, then run `python src/art/slate.py path/to/game-boy-advance-sp-slate.zip`. The converter checks the archive version, simplifies the model and reserves a 420 × 280 live display. The plugin needs no separate model files at runtime.

Build on Windows with Visual Studio C++ x64 build tools, Rust 1.98.1 for x86_64-pc-windows-msvc and LLVM-MinGW UCRT. Put Cargo on PATH, set `LLVM_MINGW` to the toolchain root, and fetch the locked dependencies once with `cargo +1.98.1 fetch --locked`. Run `windows\plugin.cmd test` from the source root. The output is `target\GameDevice.asi`. To include the six additional homebrew core checks, set `DG_CORE_TESTS` to the demo ROM directory generated by Digamma-PC's test build. The upstream Linux build instructions remain in README.md.

After building the plugin, use Python 3.11 or newer for `python windows\package.py`. This creates both ZIPs. The installer additionally needs the [VISE v0.9.9 source ZIP](https://api.github.com/repos/letilav0/VISE/zipball/v0.9.9) and [Dear ImGui v1.91.6 source ZIP](https://github.com/ocornut/imgui/archive/refs/tags/v1.91.6.zip). Save them under the filenames used below. From the project root in an x64 MSVC developer prompt with Git, Ninja and CMake 3.24 or newer on PATH, run

```bat
python windows\installer\vise\prepare.py VISE-0.9.9.zip imgui-1.91.6.zip
windows\installer\build.cmd
windows\installer\test.cmd
```

The preparation script verifies both inputs, applies each patch to a separate clean tree, builds and tests both cores offline, then generates the DLLs and their expected hashes in `target`. Pass `--sdl path\to\SDL3.dll` for the optional controller test. The built-in x64 .NET Framework compiler embeds the two cores, the manual ZIP and the cover image in setup. The build writes `dist\SHA256SUMS.txt` for the EXE and both ZIPs.

The installer tests run in temporary folders. Optional environment variables point to read-only inputs. Use `GAME_DEVICE_TEST_GAME` for the local 1.0.2.1 game folder, `GAME_DEVICE_TEST_SCREEN` for the original ZDR and `GAME_DEVICE_TEST_VFS` for a supported stream loader. With the original screen and 0.9.9 loader, set `GAME_DEVICE_TEST_VISE_STOCK` and `GAME_DEVICE_TEST_VISE_PAGING` to the respective original 16-slot DLLs for upgrade and rollback tests. Set `GAME_DEVICE_TEST_LMB` to the LMB bin folder to check its manifests.

The offline tests cover the compiled ASI lifecycle, simulated VISE phone and HUD behavior, wired and wireless input reports, menu navigation, model changes, restoration after a failed upload, isolated cartridge storage, the software renderer, clocks, saves and core execution. Set `GD_TEST_SONY=1` to require a live PlayStation controller during tests. Pass launcher executable paths to `target\streamed_test.exe` to check supported builds on disk. Real gameplay, the physical hand pose, rendering on a live GPU and the optional cartridge-specific editor still need in-game verification.
