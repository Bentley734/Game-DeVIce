# Changelog

## Windows 0.5.1-r15.1-continued3

- Added 3D handheld support for stock Vodka-Continued 1.1.1 on game build 1.0.2.1. Setup keeps the Continued executable and VISE core in place.
- Added support for the matching Real iPhone handset with the expanded GameDeVIce display. The phone replacement is optional and supplied separately.
- The installer includes the updated plugin for both fresh installs and upgrades. Choose **Full 3D model** and open **Game Boy Color** on iFruit to use the handheld.

## Windows 0.5.1-r15.1

- Added **Vodka Continued** to the standalone installer. Setup detects the launcher, checks the selected runner before reading its saved game folder and reuses an existing full 3D model where available. It keeps the launcher, Vicki, VISE core, ROMs, saves and settings in place.
- Added 3D geometry uploads for Vodka Continued 1.0.2 and supported Vicki builds. The plugin also recognizes the optional Continued geometry v1 interface.
- Fixed a case where Game Boy Color opened on the HUD or stayed on iFruit. If the game reports no model for the held phone, the plugin now checks its identity against the player's handset before swapping the model.

## Windows 0.5.1-r15

- The shell and hands now use the same lighting with GTA sticks on and off. Camera brightness compensation applies only to the LCD. The close-up view and saved screen brightness stay unchanged.
- Game Boy Color now looks for the iFruit attached to the player if it cannot find the phone in either hand. After 1.2 seconds without a phone, the same cartridge opens on the HUD and moves back into your hands when the phone returns. Gameplay and audio wait for a working display. A failed launch leaves Quick Resume intact.
- Set **Height (off)** and **Height (on)** independently from Original to Eye level. The close-up starts at Original and preserves the previous LCD framing at tight zooms.
- Added **Hold distance** for GTA sticks on. Choose 24, 28, 32 (default), 36 or 40 cm. At longer distances the shoulders can rotate forward to keep both hands aligned with the controls on the Color and Slate.

## Windows setup 0.5.1-r14.1

- Added an optional LMB repair for the mismatched shell rim when VISE ran out of tick callbacks before the stream loader could start. Select **Apply LMB shell fix (32 slots)** on the full 3D model review screen.
- Setup verifies the 0.9.9 core, loader and manifests, backs up the original core and restores it if installation fails. Stock installations keep their stock features. The supported custom build keeps its iFruit, controller and CardLoot changes.
- The r14 GameDevice.asi is unchanged. VODKA and manual ZIP installs leave the VISE core untouched.

## Windows 0.5.1-r14

- Game Boy Color and Digamma now register as separate iFruit apps in GameDevice.asi. The two views take turns on one emulator worker.
- Both apps share ROMs, battery saves, cartridge clocks and Quick Resume. Digamma offers three additional manual slots and previews.
- Setup preserves the desktop player and copies missing ROMs, skin files and preferences without replacing shared progress. The earlier desktop cores and save formats stay separate.
- This release also includes the control and display changes below since r11.1.

## Windows 0.5.1-r13.2 (local build)

- Fixed **Put away** reopening the Game Boy from the same button press. The phone returns to its home screen and discards repeat launches from the closing tile until the button is released.

## Windows 0.5.1-r13.1 (local build)

- Filter and Light preview the selected profile on the Game Boy Color, GBA Unhinged and HUD. When a running console has a display override, Settings opens on that console.
- Hold R1 / RB for 3× speed. R2 / RT stays with GTA for zoom in GTA sticks mode and acts as cartridge R or Genesis Z in handheld mode.
- View, Create, Share and touchpad click send Select. The mod suppresses GTA's map shortcut while the handheld is open.

## Windows 0.5.1-r13 and r12 (local builds)

- Choose Game Boy Color or Urpo's Game Boy Advance SP Slate (**GBA Unhinged**) in Settings. The Slate has a 3:2 display.
- Tap L3 to toggle GTA sticks for walking and looking around. Adjust the hold height up to eye level or map L1 and L2 to A and B.

## Windows 0.5.1-r11.1

- Setup now prepares the full 3D model by default. It reuses a verified display or finds your game folder through VODKA or LMB and builds the mesh locally. Game files stay untouched.
- Use **Game folder…** or **Screen file…** if detection fails, or continue with **Standard display**. The [Windows guide](WINDOWS.md#full-3d-model) covers all three options.
- The artwork fills the left side of setup. The Licenses link is now at the top right.
- The r11 plugin and VISE requirements are unchanged.

## Windows 0.5.1-r11

- Single-file Windows setup for VODKA and LMB with launcher detection, an offline 3D mesh builder, backups and rollback on failure.
- In-hand 3D model with raised controls, zoom and a live LCD. A standard display and independent HUD are available without a custom mesh.
- 21 shell finishes, including Black and Charcoal. Reduced plastic sheen, richer colours and shell dimming at night preserve LCD brightness.
- Live colour previews and per-console settings. Keyboard, Xbox and PlayStation controls work from the library through gameplay.
- See the [Windows guide](WINDOWS.md) for compatibility, saves and differences from PengVIn.

## PengVIn releases

## 0.5.1 (2026-12-24)

- **Pokemon extras** are one switch in the mod's settings now, **off** at first:
  - **On:** Bill's PC on the phone, and a Pokémon Center at every ATM
  - **Off:** just the Game Boy
  - They only work with Pokémon Polished Crystal 3.2.3. More games may be added by request.
  - If you've used them, switch them on once. No restart needed.
- **PengVIn Launcher:** it now installs the finished release. Before, it built the mod on your computer.

## 0.5.0 (2026-12-24)

- **Set RTC.** One press in the mod's settings sets the clocks in all your cartridges to the real weekday and time, so that day and night in games like Pokémon Crystal are those outside your window. From there they keep running, also while the game is off.
- **Settings for each console.** Below the main settings there's now a page for the Game Boy, Game Boy Color, Game Boy Advance, NES, Super Nintendo and Genesis: every setting once more, only for that console's cartridges, and Set RTC for their clocks. With a controller, the keyboard or the mouse.
- **Fixed: saves from other emulators.** A Game Boy save with a clock at its end and most Game Boy Advance saves weren't taken ("Battery save size or format does not match"). Now they are, and the clock goes on from where it was.

## 0.4.0 (2026-12-23)

- **The Game Boy has your cartridge's buttons.** Super Nintendo: X and Y, and L and R on the back, left and right of the cartridge like on an Analogue Pocket. Game Boy Advance: L and R. Genesis: its six buttons, A, B, C and the smaller X, Y and Z above them. With a Game Boy, Game Boy Color or NES cartridge it stays a plain Game Boy Color. The buttons change with the cartridge, also while you hold it, and the ones on the front show in the pause menu too.
- **The fingers use them:** the thumb goes to every button on the front, and the index fingers press L and R behind the case.
- **For modders:** [how I swapped the phone for a Game Boy](SWAP-THE-PHONE.md), and how to put your own screen and your own model there.

## 0.3.1 (2026-12-23)

- **Fixed: A went back instead of picking** in the Game Boy's own menu and cartridge list while a Super Nintendo or Genesis cartridge was in (on a keyboard: Genesis only). They used that system's button layout. Now A picks and B goes back with every cartridge.
- **Fixed: "Finish the link first"** in Bill's PC and the Pokémon Centers, with no link anywhere. It came up when a save had never been played on this Game Boy, for example one copied over from another emulator.
- **Fixed: the cut-off title** on the ATM's Pokémon Center pages. The machine's frame hid its top edge.
- **Fixed: the thumbs stood still** for buttons that a Game Boy doesn't have: X and Y with a Super Nintendo cartridge, C, X, Y and Z with a Genesis one. Now they press A or B for those.

## 0.3.0 (2026-12-23)

First public release: Bentley734's Digamma, ported to PengVIn's native mod system (ABI 1.7).

- **A Game Boy Color in the character's hands:** it's an app on the phone, and the phone becomes the Game Boy while the app is open. F6 does both at once.
- **Both hands hold it,** and the thumbs go to the D-pad, A, B, Select and Start as you press them. Both characters, on foot, in cars and on motorbikes.
- **Six systems:** Game Boy, Game Boy Color, Game Boy Advance, NES, Super Nintendo and Genesis, with save states, Quick Resume, fast forward and cartridge clocks that keep real time.
- **Zoom:** left stick click for the next step, right stick for anything in between. How close it is when it opens is a setting.
- **View and Menu belong to the cartridge:** no button combination takes the Game Boy out. L2 + R2, held a moment, puts it away (or another pair, in the settings).
- **The screen shines as brightly as the light around you needs.**
- **20 shell colours and 10 display filters.**
- **In the pause menu too,** as the same model with its pressed buttons, shell colour and filter (needs VISE).
- **For Pokémon Polished Crystal:** Bill's PC, a save editor on the phone, and a Pokémon Center on every ATM, with healing, a trade board and Wonder Trades.
