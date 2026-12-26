# Game DeVIce + Digamma for Windows

Play your own cartridges on a handheld inside the game. This Windows port of [StrawberryEggRoll’s Game DeVIce](https://github.com/StrawberryEggRoll/Game-DeVIce) supports stock Vodka-Continued 1.1.1, Vodka Continued 1.0.2, VODKA 0.9.2 and LMB 0.8.1 with VISE on game build 1.0.2.1.

**[Download the Windows installer · 0.5.1-r15.1-continued3](https://github.com/Bentley734/Game-DeVIce/releases/download/v0.5.1-r15.1-continued3/Game-DeVIce-0.5.1-r15.1-continued3-Setup.exe)** · [Release notes, ZIPs and checksums](https://github.com/Bentley734/Game-DeVIce/releases/tag/v0.5.1-r15.1-continued3) · [Installation, controls and saves](WINDOWS.md)

**Using Vodka Continued?** Choose **Vodka Continued** and leave **Full 3D model** selected. On stock 1.1.1 the handheld works through the plugin. Setup keeps your current runner and VISE core in place. The matching Real iPhone replacement needs the expanded display. [See the compatibility notes](WINDOWS.md#vodka-continued).

**Seeing a mismatched rim on LMB?** Run setup r15.1-continued3 with **Full 3D model** selected. On **Review**, check **Apply LMB shell fix (32 slots)** and choose **Update** for older versions, or **Repair** for r15.1-continued3. [Check compatibility and learn how to undo the fix](WINDOWS.md#lmb-shell-fix).

One plugin installs **Game Boy Color** for the in-hand 3D model and **Digamma** for [Bentley734’s original phone player](https://github.com/Bentley734/Digamma-PC). Use either app to play the same cartridge. Put the handheld away or leave Digamma before opening the other. In Digamma choose **Quick Resume** to pick up the shared checkpoint.

1. Close the game. Run the installer and choose **Vodka Continued**, **VODKA** or **LMB**. Setup checks for VISE and uses the launcher’s saved game folder to prepare the [full 3D model](WINDOWS.md#full-3d-model) automatically. It reuses a verified model if one is already installed.
2. Review the changes and install. If setup cannot find the game, use **Game folder…** or **Screen file…**, or continue with **Standard display**. You can add the full model later.
3. Open the ROM folders from setup and add your own unzipped files. Launch the game and open **Game Boy Color** or **Digamma** on iFruit. For another page, press and release Down on the bottom row. Press **Ctrl+Shift+G** for the HUD.

The handheld includes [Urpo’s Game Boy Advance SP Slate](https://sketchfab.com/3d-models/game-boy-advance-sp-slate-d645f514b3e64e0ead8253e8b58b31c4) as **GBA Unhinged**. Open **Settings → Model** to switch between the Slate and the Game Boy Color in the full 3D view. The Slate uses the original graphite finish and a 3:2 LCD. See [NOTICE.txt](NOTICE.txt) for attribution and changes.

Tap **L3** during play to toggle [GTA sticks](WINDOWS.md#digamma-controls). Walk and look around while playing with the D-pad. Turn on **L1/L2 as A/B** separately to use the left shoulder and trigger as cartridge buttons.

In Settings, set **Height (off)** and **Height (on)** separately from Original to Eye level. With GTA sticks on, **Hold distance** ranges from 24 to 40 cm. Try 36 or 40 cm for more room while seated.

Hold **R1 / RB** for 3× fast-forward. **R2 / RT** keeps GTA zoom while GTA sticks is on and plays cartridge R or Genesis Z when it is off. Use View, Create, Share or a touchpad click for **Select**.

The Game Boy Color has raised controls, a working LCD and 21 finishes. Open Settings with **Triangle**, **Y** or **F2** in the library or handheld menu. Change **Filter** for a live preview on either model. **Shell** changes the Game Boy Color finish. See [Windows settings](WINDOWS.md) for per-console overrides.

![All 21 shell finishes rendered offline, from Atomic Purple to Black](docs/windows-shells.png)

For Linux, see the [original PengVIn release](https://github.com/StrawberryEggRoll/Game-DeVIce/releases). The following documentation describes that host.

---

# Game DeVIce for PengVIn

A native [PengVIn](https://app.radicle.xyz/nodes/seed.radicle.garden/rad:z2K8fticzSEZb5PF9YDFk2GHY3V3b) mod for the steely wheely automobiley (the car game): your character takes out a **Game Boy Color**, and you play your own cartridges on it. Based on Bentley734's [Digamma](https://github.com/Bentley734/Digamma-PC), with the [Game Boy Color model](https://sketchfab.com/3d-models/game-boy-color-03c6fe28d45244d2acd55486e3cfee19) by Wikiti.

![The character takes out the Game Boy Color, plays, looks closer and puts it away](docs/take-out.gif)

- **A real Game Boy Color in the character's hands**, with your game running live on its screen. Put it away and your place is kept.
- **Both hands hold it**, and the fingers go to the buttons as you press them. Both characters, on foot, in cars and on motorbikes.
- **It has your cartridge's buttons**: X and Y for Super Nintendo, the six of the Genesis pad, and L and R for Super Nintendo and Game Boy Advance. L and R are on the back, left and right of the cartridge, like on an Analogue Pocket. With a Game Boy, Game Boy Color or NES cartridge it's a plain Game Boy Color.
- **Six systems**: Game Boy, Game Boy Color, Game Boy Advance, NES, Super Nintendo and Genesis. You bring your own cartridge files; none are included.
- **Zoom**: click the left stick for the next step, or use the right stick to zoom smoothly. The Game Boy stays square to the view and in the middle.
- **A screen you can read anywhere**: how brightly it shines follows the light around you, day and night.
- **21 shell colours and 10 display filters**, picked in the pause menu. No restart needed.
- **Clocks in real time**: day and night in Pokémon Gold, Silver and Crystal are those outside your window, and the clock keeps running while the game is off. **Set RTC** in the settings sets it to the real weekday and time.
- **Settings for each console**: its own shell colour, display filter, volume and more, if you want.
- **Save states, Quick Resume and fast forward.**
- **In the pause menu too** (with VISE installed), without your character.
- **Optional extras for Pokémon Polished Crystal**: a save editor on the phone, and a Pokémon Center on every ATM. Off at first. More games may be added by request.

## Learn how I did this

**[How I swapped the phone for a Game Boy](SWAP-THE-PHONE.md)**, and how you can put your own screen and your own model on the phone, step by step.

## Screenshots

| In your hands | On the beach |
|---|---|
| ![The Game Boy Color in both hands](docs/hands.jpg) | ![The widest view, with the character's shadow on the sand](docs/natural.jpg) |

| On a motorbike | On the phone |
|---|---|
| ![On a motorbike](docs/bike.jpg) | ![The Game Boy Color's tile on the phone](docs/phone.jpg) |

| From outside (a test camera, not a view of the mod) | In the pause menu (with VISE) |
|---|---|
| ![The character playing, seen over her shoulder](docs/outside.jpg) | ![In the pause menu](docs/pause.jpg) |

| The cartridge's clock | A console's own settings |
|---|---|
| ![Pokémon's clock shows the real time](docs/clock.jpg) | ![The page of the Game Boy Color with Set RTC](docs/console.jpg) |

![The original 20 shell colours before the new palette and Black finish](docs/shells.jpg)

### Buttons

The Game Boy has the buttons of the cartridge that's in. They change with it.

![The buttons with each system's cartridges, and L and R on the back](docs/buttons.jpg)

### Zoom levels

Click the left stick (keyboard: G) for the next one, or push the right stick up or down for anything in between. It opens at **Whole Game Boy**; the setting **Zoom when it opens** changes that.

| 1. Natural | 2. Closer | 3. Whole Game Boy |
|---|---|---|
| ![Zoom level 1: Natural](docs/zoom-1.jpg) | ![Zoom level 2: Closer](docs/zoom-2.jpg) | ![Zoom level 3: Whole Game Boy](docs/zoom-3.jpg) |

| 4. Screen and buttons | 5. Screen only |
|---|---|
| ![Zoom level 4: Screen and buttons](docs/zoom-4.jpg) | ![Zoom level 5: Screen only](docs/zoom-5.jpg) |

## Download

What's new: see [CHANGELOG.md](CHANGELOG.md).

Get `game-device-<version>.zip` from the [PengVIn releases](https://github.com/StrawberryEggRoll/Game-DeVIce/releases).

## Requirements

- PengVIn **unstable 66d550a** or newer, the first one where mods can add phone apps (mod ABI 1.7). PengVIn's stable 0.3.1 (2aba0df) is one day older than that and refuses to load it. Tested on unstable 1d6b2fc.
- Game version 1.0.2.1
- Linux x86_64
- Optional: **VISE** (0.9.1 or newer, from PengVIn's mod browser) for the Game Boy Color row in the pause menu.

## Install

1. Close the game.
2. Extract the zip into `~/.local/share/PengVIn/mods/`. Make the `mods` folder if it's missing.
3. Check that `~/.local/share/PengVIn/mods/game-device/mod.toml` exists.
4. Start the game once, so that the mod makes its folders, and copy your cartridge files (not zipped) into `~/.local/share/PengVIn/mods/.pengvin/data/game-device/roms/`.
5. Press **F6**, or open the phone and choose **Game Boy Color**.

Or let the PengVIn Launcher do steps 2 and 3: **Mods** → **Browse** → **Sources**, add this repository's link, choose **Game DeVIce** and press **Install**.

## Controls

| | Controller | Keyboard |
|---|---|---|
| Take it out | the phone's **Game Boy Color** tile | **F6**, or the phone |
| Put it away | hold **L2 + R2** a moment | **F6** |
| D-pad | D-pad or left stick | Arrows |
| Start, Select | Menu, View | Enter, Backspace |
| Next zoom step | click the left stick | G |
| Zoom smoothly | right stick up / down | Page Up / Page Down |
| Handheld menu: save states, cartridges, restart | click the right stick | M or Esc |
| Fast forward | R2 | Tab |

The other buttons go with the cartridge. On a controller, those of the Super Nintendo sit where they were on its own pad:

| Cartridge | Buttons | Controller | Keyboard |
|---|---|---|---|
| Game Boy, Game Boy Color, NES | A, B | A, B | X, Z |
| Game Boy Advance | A, B, L, R | A, B, LB, RB | X, Z, A, S |
| Super Nintendo | A, B, X, Y, L, R | B, A, Y, X, LB, RB | X, Z, S, A, D, C |
| Genesis | A, B, C, X, Y, Z | X, A, B, LB, Y, RB | Z, X, C, A, S, D |

In the handheld menu and the cartridge list, A picks and B goes back.

The buttons for taking it out, zoom and the handheld menu can be rebound in Pause → PengVIn → Mods. What puts it away is a setting of the mod.

## Settings

Pause → PengVIn → Mods → Game DeVIce:

| | |
|---|---|
| Shell colour | 21 colours, default **Atomic Purple** |
| Display filter | 10 looks, from plain to a grey Game Boy |
| Screen brightness | 0.2 to 3, default **1** (what fits the light around you) |
| Volume | default **0.8** |
| Zoom when it opens | a fixed step, or the last one you used |
| Put away with | **L2 + R2**, or another pair of buttons |
| Pokemon extras | [Bill's PC and the Pokémon Centers](#extras-for-pokémon-polished-crystal), default **Off** |
| Set RTC | sets the clocks in all your cartridges |
| Game Boy, Game Boy Color, Game Boy Advance, NES, Super Nintendo, Genesis | opens a page with the same settings once more, only for that console's cartridges, and with **Set RTC** for them |

What you change on a console's page gets a red mark and counts only while one of its cartridges is in. Everything else goes by the main settings. **X** (keyboard: F) gives a setting back to them. Which console a cartridge belongs to goes by its file: `.gb` is Game Boy, `.gbc` Game Boy Color.

### Clocks

Some cartridges have a clock, like those of Pokémon Gold, Silver, Crystal, Ruby, Sapphire and Emerald, and of games made from them like Polished Crystal. It goes by your computer's clock, not by the time in the car game, and it keeps running while the Game Boy is put away and while the game is off.

**Set RTC** makes the time in those games the real one, and shows what it is now. It only sets the clock; your saved game stays as it is. (Only a Polished Crystal game that was started without the cartridge's clock keeps its time in the saved game. There **Take back** in Bill's PC, one of the [extras](#extras-for-pokémon-polished-crystal), undoes it.) Two things to know:

- Start the game once before, or save in it for Ruby, Sapphire and Emerald.
- When summer time starts or ends, press it again.

![Set RTC in the mod's settings](docs/set-rtc.jpg)

### Saves from other emulators

Put the Game Boy away and copy the `.sav` into `~/.local/share/PengVIn/mods/.pengvin/data/game-device/saves/`, into the folder that its cartridge has in `roms`, and name it like the cartridge file with `.sav` added. For `roms/GBC/Crystal.gbc` that's `saves/GBC/Crystal.gbc.sav`. If there's a clock at its end, it goes on from there. If you've played that cartridge here before, choose **Restart game** in the handheld menu afterwards.

## Extras for Pokémon Polished Crystal

The mod has some integrations with one cartridge, [Pokémon Polished Crystal 3.2.3](https://github.com/Rangi42/polishedcrystal). **Pokemon extras** in the mod's settings switches them on and off, without a restart:

| Pokemon extras | |
|---|---|
| **Off** (at first) | Just the Game Boy |
| **On** | **Bill's PC** on the phone: edit your saved game |
| | **A Pokémon Center** on every ATM: heal and trade |

- **Cartridges:** tested with Pokémon Polished Crystal 3.2.3, and they only work with that one. Other cartridges and other versions stay as they are.
- **More games** may be added by request: open an [issue](../../issues).

![Pokemon extras in the mod's settings](docs/extras.jpg)

| Bill's PC on the phone | A Pokémon Center on an ATM |
|---|---|
| ![Bill's PC on the phone](docs/bills-pc.jpg) | ![A Pokémon Center on an ATM](docs/center.jpg) |

| The trade board | A Wonder Trade |
|---|---|
| ![The trade board](docs/board.jpg) | ![A Wonder Trade](docs/wonder.jpg) |

| The way in: X on the bank's first page |
|---|
| ![The bank's page with the Poké Center button](docs/atm.jpg) |

Both are drawn with the cartridge's own letters, frames and sprites.

**Bill's PC**, a second tile on the phone, changes the game you're playing, or your saved game if none is running:

- Items, balls, medicine, berries, TMs and HMs, key items, money, coins, Battle Points, candies and apricorns
- Your party: heal, level, held item, nature, ability, shiny, friendship, best genes, hatch an egg soon
- Any Pokémon for your party, with its level and form
- Wild Pokémon on or off
- **Take back** undoes your changes one by one. The last ten saves before a change are kept as files, too.
- **Poké Center** marks the nearest one on the map

**Pokémon Centers** are on all 246 ATMs. Use an ATM and press **X** (keyboard: Space) on the bank's first page:

- **Heal** your party
- **Trade board**: five offers a day from people around the state. The Pokémon you get has the level of yours, a nickname and something to hold, like the trades in the games.
- **Wonder Trade**: give one, get one nobody knows before. Five a day: 60 % common, 27 % uncommon, 10 % rare, 3 % very rare. The day's luck is fixed, so loading an older save doesn't roll again.

## Limits

- The Game Boy *is* the phone: while it's out, the phone's model is reshaped in memory, and put back afterwards. Another phone of the same model close by changes for that time too, and the phone's own button hints stay on the screen.
- Holding View and Menu together for two seconds quits the game. That's PengVIn's own shortcut.
- No game files are touched.

## Uninstall

Delete the `game-device` folder. Your saves stay in `~/.local/share/PengVIn/mods/.pengvin/data/game-device/`.

## Building

```sh
cargo build --release   # target/release/libgame_device.so
cargo test --release
```

Needs a C compiler. What the parts do, and how to change the model and the screen: [SWAP-THE-PHONE.md](SWAP-THE-PHONE.md). Put `libgame_device.so` next to `mod.toml` in a folder named `game-device`. `crates/pengvin-mod` is a copy of PengVIn's mod library (ABI 1.7), `upstream` has Digamma's emulator setup and the cores. The tests that need a Polished Crystal cartridge take its path from `DG_PK_ROM` and are skipped without it.

## Credits and license

- [Digamma](https://github.com/Bentley734/Digamma-PC) by Bentley734 (GPL-3.0): the original mod, its idea and its emulator setup. Cores: binjgb, mGBA, FCEUmm, LakeSnes and ClownMDEmu.
- The model: ["Game Boy Color"](https://sketchfab.com/3d-models/game-boy-color-03c6fe28d45244d2acd55486e3cfee19) by [Wikiti](https://sketchfab.com/wikiti), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Rebuilt with fewer polygons, given the other systems' buttons and repainted for the other shell colours.
- How the characters' skeletons are laid out: KLVS (Villain Wear) and Z-ROX (Modmee).
- [Polished Crystal](https://github.com/Rangi42/polishedcrystal) by Rangi and contributors, and the symbol file that tells where its data is.
- Game Boy, Nintendo and Pokémon belong to their owners. Not affiliated with them, the game's makers or PengVIn. No cartridges, BIOS files or game files are included.
- Code: GPL-3.0 (see `LICENSE`), like Digamma. `NOTICE.txt` lists every part with its origin and license.
