# Windows community package and listing images

Run these commands from the root of this checkout. For the installer and player build, see [Source and verification](../../WINDOWS.md#source-and-verification). Use a short checkout path on Windows to leave room for nested .NET Framework test fixtures.

## Recreate the r11.1 ZIP

Use Python 3 and the three original [release files](https://github.com/Bentley734/Game-DeVIce/releases/tag/v0.5.1-r11.1). With the GitHub CLI installed, run

```powershell
gh release download v0.5.1-r11.1 --repo Bentley734/Game-DeVIce --dir target/release-files
python windows/site/bundle.py target/release-files
```

The packager checks all three published SHA-256 hashes, adds the instructions, license, notice and checksums, and verifies all eight entries. It refuses to overwrite an existing ZIP. It accepts only the pinned release assets. For another release, update the names, checksums and instructions together.

The original `target/GameDeVIce-Windows-0.5.1-r11.1.zip` has SHA-256 `73b95f7d2b568c156a5e844e9f1cba74e18c4f33f1deba7281508fb490b45cb9`. Different compression libraries can change the ZIP hash without changing the files inside.

## Recreate the gallery

Use [the Windows development toolchain](../../WINDOWS.md#source-and-verification), Node.js 22.15 or later and the Windows Segoe UI regular and semibold fonts. Set `DG_SCREEN_PROFILE` to your own prepared 39,344-byte screen file. The full-model installer puts it in `mods/stream/GameDevice` under the selected launcher. You can also [prepare one separately](../../WINDOWS.md) from your local game.

```powershell
$env:DG_PREVIEW = (New-Item -Path target/preview -ItemType Directory -Force).FullName
$env:DG_SCREEN_PROFILE = (Resolve-Path 'C:\path\to\mods\stream\GameDevice\le_screen_b_smartphone_01a.zdr').Path
.\windows\plugin.cmd test
node windows/site/render.cjs cover
node windows/site/render.cjs shells
```

The renderer reads the test exports and writes `GameDeVIce-Windows.png` and `GameDeVIce-Shells.png` in `target/preview`. The third image is [the setup preview](../../docs/windows-setup.png). Keep the screen file and intermediate mesh exports private. The ZIP builder never scans the launcher or game directory.
