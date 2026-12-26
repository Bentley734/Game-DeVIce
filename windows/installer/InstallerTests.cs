// SPDX-License-Identifier: GPL-3.0-only
// Run with windows\installer\test.cmd. These tests exercise the actual
// embedded release and the installer without invoking the UI or a launcher.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;

namespace GameDeviceSetup
{
    internal static class InstallerTests
    {
        const string Config = "vise-vfs.ini";
        const string Digamma = @"mods\Digamma";
        const string Parked = @"mods\Digamma-Desktop";
        const string Profile = @"mods\stream\GameDevice\" + ScreenMesh.FileName;
        const string Data = Package.Data + @"\";
        static string scratch;
        static int count;
        static Dictionary<string, byte[]> payload;

        static void Check(bool ok, string why)
        {
            if (!ok) throw new Exception(why);
        }

        static void Run(string name, Action test)
        {
            test();
            ++count;
            Console.WriteLine("PASS " + name);
        }

        static void Reject(Action action, string reason)
        {
            try { action(); }
            catch (Exception ex)
            {
                if (!(ex is IOException || ex is InvalidDataException) ||
                    ex.Message.IndexOf(reason, StringComparison.OrdinalIgnoreCase) < 0) throw;
                return;
            }
            throw new Exception("Expected rejection mentioning " + reason);
        }

        static void Write(string root, string relative, string text = "")
        {
            string path = Path.Combine(root, relative);
            Directory.CreateDirectory(Path.GetDirectoryName(path));
            File.WriteAllText(path, text, new UTF8Encoding(false));
        }

        static string Fixture(string name, string exe = "vodka.exe")
        {
            string root = Path.Combine(scratch, name);
            Directory.CreateDirectory(Path.Combine(root, "plugins"));
            Write(root, exe);
            Write(root, "vise_core.dll");
            return root;
        }

        // Include empty directories and every byte, including hidden files,
        // to catch abandoned stage files, backups and incomplete rollbacks.
        static string Snapshot(string root)
        {
            return String.Join("\n", Directory.GetFileSystemEntries(root, "*", SearchOption.AllDirectories)
                .OrderBy(p => p, StringComparer.Ordinal)
                .Select(p => p.Substring(root.Length) + (Directory.Exists(p) ? "/" : ":" + Package.FileHash(p))));
        }

        static void VerifyPayload(string root)
        {
            foreach (var f in payload)
                Check(Package.FileHash(Path.Combine(root, f.Key)) == Package.Hash(f.Value), "Different " + f.Key);
            string manifest = File.ReadAllText(Path.Combine(root, Data + "SHA256.txt")).Trim();
            Check(manifest.Equals(Package.FileHash(Path.Combine(root, Package.Plugin)) +
                "  plugins/GameDevice.asi", StringComparison.OrdinalIgnoreCase), "Installed ASI hash mismatch");
            foreach (var system in new[] { "GB", "GBC", "GBA", "NES", "SNES", "Genesis" })
                Check(Directory.Exists(Path.Combine(root, Data + @"roms\", system)), "Missing " + system);
            Check(!Directory.GetFiles(root, ".gd-*.tmp", SearchOption.AllDirectories).Any(), "Stage file left behind");
        }

        static void Manifest()
        {
            payload = Package.Read();
            Check(payload[Package.Plugin][0] == 'M' && payload[Package.Plugin][1] == 'Z', "Missing ASI image");
            foreach (var doc in new[] { "WINDOWS.md", "NOTICE.txt", "LICENSE", "SHA256.txt", @"tools\screen_mesh.py" })
                Check(payload[Data + doc].Length > 0, "Missing or empty " + doc);
            Check(payload.Keys.Any(k => k.StartsWith(Data + @"licenses\")), "No third-party notices");
            Check(payload.Keys.Count(k => k.EndsWith(".asi", StringComparison.OrdinalIgnoreCase)) == 1 &&
                !payload.Keys.Any(k => k.EndsWith(".dll", StringComparison.OrdinalIgnoreCase) ||
                k.EndsWith(".zdr") || k.EndsWith(".ini") || k.StartsWith(Data + @"roms\") ||
                k.StartsWith(Data + @"saves\") || k.StartsWith(Data + @"states\")),
                "Package contains an extra player or player-specific files");
        }

        static string Runner(Launcher target)
        {
            return target == Launcher.Lmb ? "larp.exe" : target == Launcher.Continued ?
                "vodka-continued.exe" : "vodka.exe";
        }

        static void Clean(Launcher target)
        {
            string root = Fixture("clean-" + target, Runner(target));
            string initial = Snapshot(root);
            var first = new Installer(root, target, null);
            Check(!first.Full && !first.Update && !first.AlreadyInstalled && !first.EnableLoader &&
                !first.ParkPlayer && first.ImportCount == 0 && initial == Snapshot(root), "Clean plan or dry run");
            first.Install();
            VerifyPayload(root);
            Check(!File.Exists(first.At(Config)) && !File.Exists(first.At(Installer.ActiveLoader)) &&
                !Directory.Exists(first.At(@"mods\stream")), "Standard install changed VFS");
            string installed = Snapshot(root);
            var repeat = new Installer(root, target, null);
            Check(repeat.AlreadyInstalled, "Same build not recognized");
            repeat.Install();
            Check(repeat.Backup == null && installed == Snapshot(root), "Repeat install changed files");
        }

        static void Previous(string root)
        {
            Write(root, Package.Plugin, "previous plugin");
            Write(root, Data + "WINDOWS.md", "previous docs");
            Write(root, Digamma + @"\Player.dll", "previous player");
            Write(root, Digamma + @"\roms\GBC\upgrade.gbc", "legacy cartridge");
            Write(root, Digamma + @"\saves\saved.sav", "legacy save");
            Write(root, Digamma + @"\states\saved.state", "legacy state");
            Write(root, Digamma + @"\cores\old.dll", "legacy core");
            Write(root, Digamma + @"\preferences.bin", "legacy preferences");
            foreach (var file in new[] { @"mods\Digamma.dll", @"plugins\BentleyPhone.asi",
                Data + "settings.ini", Data + "consoles", Data + "hotkey.txt", Data + "last",
                Data + @"roms\GBA\fixture.gba", Data + @"saves\GBA\fixture.gba.sav",
                Data + @"states\fixture.state", @"mods\stream\other\prop.zdr" })
                Write(root, file, "keep " + file);
        }

        static void Update()
        {
            string root = Fixture("upgrade", "vodka-vicki-0.9.2.exe");
            Previous(root);
            string before = Snapshot(root);
            var plan = new Installer(root, Launcher.Vodka, null);
            Check(plan.Update && !plan.AlreadyInstalled && plan.ParkPlayer && plan.ImportCount == 1 && !plan.EnableLoader &&
                Snapshot(root) == before, "Unexpected upgrade plan");
            plan.Install();
            VerifyPayload(root);
            Check(File.ReadAllText(Path.Combine(plan.Backup, Package.Plugin)) == "previous plugin" &&
                File.ReadAllText(Path.Combine(plan.Backup, Data + "WINDOWS.md")) == "previous docs", "Backup bytes");
            Check(!Directory.Exists(plan.At(Digamma)) &&
                File.ReadAllText(plan.At(Data + @"roms\GBC\upgrade.gbc")) == "legacy cartridge" &&
                !File.Exists(plan.At(Data + @"saves\saved.sav")) && !File.Exists(plan.At(Data + @"states\saved.state")) &&
                !File.Exists(plan.At(Data + @"cores\old.dll")) && !File.Exists(plan.At(Data + "preferences.bin")),
                "Upgrade copied legacy data other than the ROM");
            var current = new HashSet<string>(Snapshot(root).Split('\n'));
            foreach (var record in before.Split('\n'))
                if (record.StartsWith(@"\" + Digamma + @"\"))
                    Check(current.Contains(@"\" + Parked + record.Substring(1 + Digamma.Length)),
                        "Legacy files changed during parking " + record);
                else if (record.Contains(":") && !payload.ContainsKey(record.Substring(1, record.IndexOf(':') - 1)))
                    Check(current.Contains(record), "Lost previous data " + record);
            var repeat = new Installer(root, Launcher.Vodka, null);
            Check(!repeat.ParkPlayer && repeat.ImportCount == 0 && repeat.Identical == 1,
                "Already parked player should be left alone");
        }

        static void ImportLibrary()
        {
            string root = Fixture("parked-library", "larp.exe");
            const string src = Parked + @"\roms\";
            const string dest = Data + @"roms\";
            var games = new[] { @"GB\one.gb", @"GBC\two.GBC", @"GBA\three.gba", @"NES\four.Nes",
                @"SNES\five.sfc", @"SNES\six.smc", @"Genesis\seven.bin", @"Genesis\eight.md", @"Genesis\nine.gen" };
            foreach (string game in games)
                Write(root, src + @"nested\import\" + Path.GetFileName(game), game);
            Write(root, src + "existing.gb", "already present");
            Write(root, dest + "existing.gb", "already present");
            Write(root, src + "renamed.gb", "already present");
            Write(root, src + "DIFFERENT.GBC", "conflict");
            Write(root, dest + @"GBC\different.gbc", "keep");
            Write(root, src + "ignore.sav", "save");
            Write(root, src + "not-a-game.gba.zip", "zip");
            Write(root, src + "empty.gb");
            Write(root, src + "archive.nes", "PK\u0003\u0004test");
            Write(root, src + "large.bin");
            using (var file = File.OpenWrite(Path.Combine(root, src + "large.bin"))) file.SetLength(33554433);
            Write(root, Parked + @"\Player.dll", "desktop");
            string originals = Snapshot(Path.Combine(root, Parked));
            var plan = new Installer(root, Launcher.Lmb, null);
            Check(!plan.ParkPlayer && plan.ImportCount == games.Length && plan.Identical == 2 &&
                plan.Skipped == 3 && plan.ConflictCount == 1 && plan.LibrarySummary(false).Contains("DIFFERENT.GBC"),
                "Incomplete library review");
            plan.Install();
            VerifyPayload(root);
            foreach (string game in games)
                Check(File.ReadAllText(plan.At(dest + game)) == game, "Missing game " + game);
            Check(Directory.GetFiles(plan.At(Data + "roms"), "*", SearchOption.AllDirectories).Length == games.Length + 2 &&
                File.ReadAllText(plan.At(dest + @"GBC\different.gbc")) == "keep" &&
                File.ReadAllText(plan.At(dest + "existing.gb")) == "already present" &&
                originals == Snapshot(plan.At(Parked)), "Import changed user data or copied extra files");
            var repeat = new Installer(root, Launcher.Lmb, null);
            string installed = Snapshot(root);
            repeat.Install();
            Check(repeat.ImportCount == 0 && repeat.Identical == games.Length + 2 && repeat.ConflictCount == 1 &&
                installed == Snapshot(root), "Repeat import was not idempotent");
        }

        static void Appearance()
        {
            string root = Fixture("appearance");
            Write(root, Parked + @"\Player.dll");
            Write(root, Parked + @"\preferences.bin", "0123456789");
            Write(root, Parked + @"\skins\Pocket White.png");
            Write(root, Parked + @"\skins\Other.png", "not a PNG!");
            Write(root, Parked + @"\skins\keep.png");
            Write(root, Data + @"skins\keep.png", "keep local");
            byte[] png = { 137, 80, 78, 71, 13, 10, 26, 10, 0 };
            foreach (string name in new[] { "Pocket White", "keep" })
                File.WriteAllBytes(Path.Combine(root, Parked, "skins", name + ".png"), png);
            var plan = new Installer(root, Launcher.Vodka, null);
            Check(plan.AppearanceCount == 2 && plan.ImportCount == 0, "Theme review");
            plan.Install();
            Check(File.ReadAllText(plan.At(Data + "preferences.bin")) == "0123456789" &&
                File.ReadAllBytes(plan.At(Data + @"skins\Pocket White.png")).SequenceEqual(png) &&
                File.ReadAllText(plan.At(Data + @"skins\keep.png")) == "keep local" &&
                !File.Exists(plan.At(Data + @"skins\Other.png")), "Theme import");
            Check(new Installer(root, Launcher.Vodka, null).AppearanceCount == 0, "No duplicate themes");
        }

        static void ChangedLibrary()
        {
            string root = Fixture("library-changed");
            string game = Digamma + @"\roms\sample.gba";
            Write(root, game, "reviewed");
            var plan = new Installer(root, Launcher.Vodka, null);
            Check(!plan.ParkPlayer && plan.ImportCount == 1, "Library without a desktop player");
            Write(root, game, "modified");
            string before = Snapshot(root);
            Reject(plan.Install, "changed");
            Check(before == Snapshot(root), "Stale source modified the installation");
            plan = new Installer(root, Launcher.Vodka, null);
            Write(root, Data + @"roms\GBA\sample.gba", "arrived");
            before = Snapshot(root);
            Reject(plan.Install, "changed");
            Check(before == Snapshot(root), "Destination changed after review was overwritten");
        }

        static void RejectUnsafe()
        {
            string root = Fixture("invalid");
            var plan = new Installer(root, Launcher.Vodka, null);
            foreach (var bad in new[] { @"..\out", "plugins/../out", @"plugins\.\x", @"\rooted", @"C:\x",
                @"plugins\\x", @"plugins\x:alternate", @"mods\bad. \x", "mods/.", "" })
                Reject(() => plan.At(bad), "Invalid installation path");
            Reject(() => new Installer(root, Launcher.Lmb, null), "LMB");
            Reject(() => new Installer(Path.Combine(scratch, "missing"), Launcher.Vodka, null), "VODKA");
            string noCore = Path.Combine(scratch, "no-core");
            Write(noCore, "vodka.exe");
            Reject(() => new Installer(noCore, Launcher.Vodka, null), "VISE");
            Write(root, @"plugins\.disabled\GameDevice.asi");
            Reject(() => new Installer(root, Launcher.Vodka, null), "disabled");
            string both = Fixture("ambiguous");
            Write(both, Digamma + @"\Player.dll");
            Write(both, Parked + @"\Player.dll");
            Reject(() => new Installer(both, Launcher.Vodka, null), "Both Digamma");
            string blocked = Fixture("blocked");
            Write(blocked, Data + @"roms\GBA");
            Reject(() => new Installer(blocked, Launcher.Vodka, null), "blocks");
        }

        static void ChangedPlan()
        {
            string root = Fixture("changed");
            var plan = new Installer(root, Launcher.Vodka, null);
            Write(root, Package.Plugin, "new arrival");
            string before = Snapshot(root);
            Reject(plan.Install, "changed");
            Check(before == Snapshot(root), "Stale review wrote files");
        }

        static void LockedPlugin(string screen, string loader)
        {
            string root = Fixture(screen == null ? "locked" : "locked-model");
            Previous(root);
            if (loader != null) ParkLoader(root, loader);
            else if (screen != null) Write(root, Installer.ActiveLoader, "existing");
            var plan = new Installer(root, Launcher.Vodka, screen);
            Check(plan.ParkPlayer && plan.Full == (screen != null) &&
                plan.EnableLoader == (loader != null), "Incomplete rollback fixture");
            string before = Snapshot(root);
            using (var held = File.Open(plan.At(Package.Plugin), FileMode.Open, FileAccess.Read, FileShare.Read))
            {
                try { plan.Install(); throw new Exception("Locked plugin replaced"); }
                catch (Exception ex)
                {
                    int code = ex.HResult & 65535;
                    if (!(ex is IOException || ex is UnauthorizedAccessException) ||
                        !(code == 32 || code == 5 || code == 33) || plan.Backup == null) throw;
                }
            }
            Check(before == Snapshot(root), "Incomplete locked-plugin rollback");
        }

        static void StandardConfig()
        {
            foreach (var disabled in new[] { true, false })
            {
                string root = Fixture(disabled ? "disabled" : "custom");
                string config = disabled ? Config : @"plugins\" + Config;
                string text = "[vfs]\n" + (disabled ? "enable_stream_overrides=off\n" : "stream_dir=custom\n");
                Write(root, Installer.ActiveLoader, "installed");
                Write(root, config, text);
                Write(root, Profile, "inactive screen");
                var plan = new Installer(root, Launcher.Vodka, null);
                Check(!plan.Full && !plan.EnableLoader, "Expected standard mode");
                plan.Install();
                VerifyPayload(root);
                Check(File.ReadAllText(plan.At(config)) == text && (disabled || !File.Exists(plan.At(Config))) &&
                    File.ReadAllText(plan.At(Installer.ActiveLoader)) == "installed" &&
                    File.ReadAllText(plan.At(Profile)) == "inactive screen", "Changed VFS in standard mode");
            }
        }

        static void InvalidScreens()
        {
            string root = Fixture("reject-model");
            string bad = Path.Combine(root, "invalid.zdr");
            foreach (int size in new[] { 0, 3344, 3312, 3328, 39344 })
            {
                File.WriteAllBytes(bad, new byte[size]);
                Reject(() => Installer.ReadMesh(bad), "original");
            }
            Reject(() => new Installer(root, Launcher.Vodka, bad), "stream loader");
            Write(root, Installer.ParkedLoader, "unrecognized");
            Reject(() => new Installer(root, Launcher.Vodka, bad), "your version");
            Write(root, Config, "[vfs]\r\nenable_stream_overrides=true\r\n");
            Reject(() => new Installer(root, Launcher.Vodka, bad), "custom configuration");
            string active = Fixture("active");
            Write(active, Installer.ActiveLoader, "installed");
            Write(active, Config, "[vfs]\nenable_stream_overrides=off\n");
            Reject(() => new Installer(active, Launcher.Vodka, bad), "disabled");
            Write(active, Config, "[vfs]\nstream_dir=mods/stream/../other\n");
            Reject(() => new Installer(active, Launcher.Vodka, bad), "Invalid installation path");
            Write(active, Config, "[vfs]\nstream_dir=outside\n");
            Reject(() => new Installer(active, Launcher.Vodka, bad), "Custom stream");
            Write(active, Config, "[vfs]\nenable_stream_overrides=true\n");
            Write(active, @"mods\stream\other\" + ScreenMesh.FileName, "external");
            string before = Snapshot(active);
            Reject(() => new Installer(active, Launcher.Vodka, bad), "different phone display");
            Check(before == Snapshot(active), "Conflicting override was changed");
        }

        // Put launcher settings in scratch, separate from any input game folder.
        // Both JSON and basic TOML strings escape Windows path separators.
        static string GameLauncher(string name, Launcher target, string game)
        {
            string root = Fixture(target == Launcher.Lmb ? Path.Combine(name, "bin") : name, Runner(target));
            Write(root, Installer.ActiveLoader, "existing loader");
            string escaped = game.TrimEnd('\\').Replace("\\", "\\\\") + "\\\\";
            if (target != Launcher.Lmb)
                Write(root, "launcher-config.json", "{\"paths\":{\"gameDir\":\"" + escaped +
                    "\",\"larpExe\":\"" + Path.Combine(root, Runner(target)).Replace("\\", "\\\\") + "\"}}");
            else
                Write(Path.GetDirectoryName(root), "lmb.toml",
                    "[other]\r\ngame_dir = 'ignore'\r\n[meta]\r\ngame_dir = \"" + escaped + "\" # game\r\n");
            return root;
        }

        static void GameHints()
        {
            string game = Path.Combine(scratch, "GTA #1 \u00e9");
            string v = GameLauncher("hint-v", Launcher.Vodka, game);
            string l = GameLauncher("hint-l", Launcher.Lmb, game);
            Write(game, "levels.rpf", "fixture");
            Check(GamePaths.Lookup(v, Launcher.Vodka) == null && GamePaths.Lookup(l, Launcher.Lmb) == null,
                "Accepted a game folder without its executable");
            Write(game, "game_scarlett_master.exe");
            Check(GamePaths.Lookup(v, Launcher.Vodka) == game && GamePaths.Lookup(l, Launcher.Lmb) == game,
                "Escaped or trailing path separator in launcher settings");
            Write(v, "launcher-config.json", File.ReadAllText(Path.Combine(v, "launcher-config.json"))
                .Replace("vodka.exe", "missing.exe"));
            Check(GamePaths.Lookup(v, Launcher.Vodka) == null, "Accepted a mismatched VODKA core");
            Write(v, "launcher-config.json", "{");
            Check(GamePaths.Lookup(v, Launcher.Vodka) == null, "Malformed VODKA settings");
            string literal = "[meta]\ngame_dir = '" + game + "' # literal\n";
            Write(Path.GetDirectoryName(l), "lmb.toml", literal);
            Check(GamePaths.Lookup(l, Launcher.Lmb) == game, "Lost a quoted # in LMB settings");
            Write(Path.GetDirectoryName(l), "lmb.toml", literal + literal);
            Check(GamePaths.Lookup(l, Launcher.Lmb) == null, "Accepted ambiguous LMB game paths");
        }

        static void ContinuedPaths()
        {
            string game = Path.Combine(scratch, "continued-game");
            Write(game, "game_scarlett_master.exe");
            Write(game, "levels.rpf", "fixture");
            string root = GameLauncher("portable-continued", Launcher.Continued, game);
            string old = GameLauncher("portable-classic", Launcher.Vodka, game);
            string lmb = GameLauncher("portable-lmb", Launcher.Lmb, game);
            string[] homes = { old, root, lmb };
            Check(Installer.Preferred(homes) == Launcher.Continued, "Continued was not detected");
            Check(GamePaths.Lookup(root, Launcher.Continued) == game, "Portable Continued settings");
            Reject(() => new Installer(root, Launcher.Vodka, null), "VODKA");
            Reject(() => new Installer(root, Launcher.Lmb, null), "LMB");
            Reject(() => new Installer(old, Launcher.Continued, null), "vodka-continued.exe");
            Reject(() => new Installer(lmb, Launcher.Continued, null), "vodka-continued.exe");

            // Both launcher generations read the same JSON format. A core from the
            // wrong generation must not provide a game hint in a mixed folder.
            Write(root, "vodka.exe");
            Check(GamePaths.Lookup(root, Launcher.Vodka) == null, "Reused Continued settings in VODKA");
            string config = File.ReadAllText(Path.Combine(root, "launcher-config.json"));
            Write(root, "launcher-config.json", config.Replace("vodka-continued.exe", "vodka.exe"));
            Check(GamePaths.Lookup(root, Launcher.Continued) == null, "Reused VODKA settings in Continued");
            File.Delete(Path.Combine(root, "vodka-continued.exe"));
            Write(root, "vodka-continued-launcher.exe");
            Check(!Installer.LooksLike(root, Launcher.Continued) && Installer.Preferred(homes) == Launcher.Vodka,
                "Accepted launcher UI without its runner");
        }

        static void ContinuedUpgrade(string donor)
        {
            string root = Fixture("continued-upgrade", "vodka-continued.exe");
            Previous(root);
            const string vfs = "[vfs]\r\nenabled=false\r\nenable_stream_overrides=true\r\n" +
                "allow_rpf_overrides=false\r\nenable_xml_patches=false\r\n" +
                "mods_dir=mods/GameDevice/NoLoose\r\nstream_dir=mods/stream\r\n";
            Write(root, Config, vfs);
            Write(root, Installer.ActiveLoader, "active");
            foreach (string file in new[] { "vodka-continued.exe", "vodka-continued-launcher.exe", "vise_core.dll",
                @"mods\vicki-love.dll", @"Vicki-Love\audio\dialogue.bin", @"mods\protagonist-swap.ini",
                @"mods\stream\real-iphone\prop_am_smartphone_01a.zft", @"mods\stream\real-miami-storefronts\shop.zdr",
                @"mods\textures\phone.dds" }) Write(root, file, "keep " + file);
            string before = Snapshot(root);
            var plan = new Installer(root, Launcher.Continued, donor);
            Check(plan.Update && plan.Full && !plan.EnableLoader && !plan.Core.Available &&
                before == Snapshot(root), "Unexpected Continued review");
            Reject(() => plan.Install(true), "LMB");
            Check(before == Snapshot(root), "LMB fix changed Continued");
            plan.Install();
            VerifyPayload(root);
            Check(Package.FileHash(plan.At(Profile)) == ScreenMesh.ExpandedHash &&
                File.ReadAllText(plan.At(Config)) == vfs, "Changed shared streams or installed wrong mesh");
            var after = new HashSet<string>(Snapshot(root).Split('\n'));
            foreach (var record in before.Split('\n'))
                if (!record.StartsWith(@"\" + Digamma + @"\") && record.Contains(":") &&
                    !payload.ContainsKey(record.Substring(1, record.IndexOf(':') - 1)))
                    Check(after.Contains(record), "Changed unrelated file " + record);
            var repeat = new Installer(root, Launcher.Continued, null);
            Check(repeat.Full && repeat.AlreadyInstalled && !repeat.Core.Available, "Existing Continued mesh ignored");
            repeat.Install();
            Check(after.SetEquals(Snapshot(root).Split('\n')), "Continued repair changed files");
        }

        static void UnsupportedGame()
        {
            string game = Path.Combine(scratch, "unsupported-game");
            Write(game, "game_scarlett_master.exe");
            Write(game, "levels.rpf", "unsupported layout");
            string root = GameLauncher("unsupported-v", Launcher.Vodka, game);
            Check(GamePaths.Lookup(root, Launcher.Vodka) == game, "Unsupported fixture was never detected");
            string before = Snapshot(root);
            Reject(() => GameArchive.ReadMesh(game), "1.0.2.1");
            Reject(() => new Installer(root, Launcher.Vodka, null, game, true), "1.0.2.1");
            var fallback = new Installer(root, Launcher.Vodka, null);
            Check(!fallback.Full && !fallback.EnableLoader && fallback.MeshInfo.Contains("levels.rpf") &&
                before == Snapshot(root),
                "Unsupported automatic game source changed the plan or wrote files");
            fallback.Install();
            VerifyPayload(root);
            Check(!Directory.Exists(fallback.At(@"mods\stream")) && !File.Exists(fallback.At(Config)),
                "Unsupported automatic source changed VFS");
        }

        static void GameSource(string game)
        {
            // Never copy or snapshot the input game. Compare metadata only.
            var archive = new FileInfo(Path.Combine(game, "levels.rpf"));
            long size = archive.Length;
            DateTime modified = archive.LastWriteTimeUtc;
            byte[] mesh = GameArchive.ReadMesh(game);
            Check(mesh.Length == 39344 && Package.Hash(mesh) == ScreenMesh.ExpandedHash,
                "Game source differs from the verified full model");
            foreach (var target in new[] { Launcher.Vodka, Launcher.Continued, Launcher.Lmb })
            {
                string root = GameLauncher("auto-" + target, target, game);
                string before = Snapshot(root);
                var automatic = new Installer(root, target, null);
                Check(automatic.Full && !automatic.EnableLoader && before == Snapshot(root),
                    "Automatic game source plan failed for " + root);
                automatic.Install();
                VerifyPayload(root);
                Check(Package.FileHash(automatic.At(Profile)) == ScreenMesh.ExpandedHash &&
                    File.ReadAllText(automatic.At(Installer.ActiveLoader)) == "existing loader",
                    "Automatic install changed the loader or installed a different model");
            }
            string manual = Fixture("manual-game");
            Write(manual, Installer.ActiveLoader, "existing loader");
            Write(manual, "vodka-portable.txt");
            var explicitPlan = new Installer(manual, Launcher.Vodka, null, game, true);
            Check(explicitPlan.Full, "Explicit folder without launcher settings was ignored");
            explicitPlan.Install();
            Check(Package.FileHash(explicitPlan.At(Profile)) == ScreenMesh.ExpandedHash,
                "Explicit game source did not survive review");
            string standard = GameLauncher("opt-out", Launcher.Lmb, game);
            var skip = new Installer(standard, Launcher.Lmb, null, null, false);
            Check(!skip.Full && !skip.EnableLoader, "Ignored opt-out with valid game settings");
            skip.Install();
            VerifyPayload(standard);
            Check(!Directory.Exists(skip.At(@"mods\stream")) && !File.Exists(skip.At(Config)),
                "Opt-out still added the model or VFS settings");
            archive.Refresh();
            Check(archive.Length == size && archive.LastWriteTimeUtc == modified, "Game archive metadata changed");
        }

        static void ReviewGameSource(string game)
        {
            string root = GameLauncher("review-game", Launcher.Vodka, game);
            string config = Path.Combine(root, "launcher-config.json");
            string settings = File.ReadAllText(config);
            var plan = new Installer(root, Launcher.Vodka, null);
            Check(plan.Full, "Missing automatic model at review");
            Write(root, "launcher-config.json", "{}");
            string before = Snapshot(root);
            Reject(plan.Install, "changed");
            Check(before == Snapshot(root), "Changing game path after review wrote files");
            Write(root, "launcher-config.json", settings);
            new Installer(root, Launcher.Vodka, null).Install();
            Write(root, "launcher-config.json", "{}");
            before = Snapshot(root);
            var reuse = new Installer(root, Launcher.Vodka, null);
            Check(reuse.Full && reuse.AlreadyInstalled, "Valid model required the original game again");
            reuse.Install();
            Check(before == Snapshot(root), "Existing model was replaced during repair");
        }

        static void AutoLoader(string game, string loader)
        {
            string root = GameLauncher("auto-disabled", Launcher.Vodka, game);
            string inactive = Path.Combine(root, Installer.ParkedLoader);
            // Replace only the fixture's mock loader with a supported parked copy.
            File.Delete(Path.Combine(root, Installer.ActiveLoader));
            ParkLoader(root, loader);
            var skip = new Installer(root, Launcher.Vodka, null, null, false);
            skip.Install();
            Check(File.Exists(inactive) && !File.Exists(skip.At(Config)) && !File.Exists(skip.At(Profile)),
                "Opt-out with a known game changed the disabled loader");
            var plan = new Installer(root, Launcher.Vodka, null);
            Check(plan.Full && plan.EnableLoader && File.Exists(inactive), "Missing loader change on review");
            plan.Install();
            Check(!File.Exists(inactive) && Package.FileHash(plan.At(Installer.ActiveLoader)) == Package.FileHash(loader) &&
                File.ReadAllLines(plan.At(Config)).Contains("stream_dir=mods/stream/GameDevice") &&
                Package.FileHash(plan.At(Profile)) == ScreenMesh.ExpandedHash, "Automatic loader setup failed");
        }

        static void ScreenInputs(string donor)
        {
            var stock = File.ReadAllBytes(donor);
            Check(Package.Hash(stock) == ScreenMesh.SourceHash, "GAME_DEVICE_TEST_SCREEN must be stock .zdr");
            byte[] result = Installer.ReadMesh(donor);
            Check(result.Length == 39344 && Package.Hash(result) == ScreenMesh.ExpandedHash,
                "Output differs from validated screen_mesh.py profile");
            string decoded = Path.Combine(scratch, "screen.#dr");
            File.WriteAllBytes(decoded, stock.Skip(16).ToArray());
            Check(result.SequenceEqual(Installer.ReadMesh(decoded)), "Decoded and wrapped donors diverged");
            string expanded = Path.Combine(scratch, "expanded.zdr");
            File.WriteAllBytes(expanded, result);
            Check(result.SequenceEqual(Installer.ReadMesh(expanded)), "Expanded donor changed");
            result[result.Length - 1] ^= 1;
            File.WriteAllBytes(expanded, result);
            Reject(() => Installer.ReadMesh(expanded), "original");
            Check(Package.FileHash(donor) == ScreenMesh.SourceHash, "Stock donor changed");
        }

        static void FullModel(string donor, Launcher target)
        {
            bool vodka = target != Launcher.Lmb;
            string root = Fixture("full-" + target, target == Launcher.Continued ? Runner(target) :
                vodka ? "vodka-vicki.exe" : "larp-znver5.exe");
            Write(root, Installer.ActiveLoader, "current loader");
            Write(root, @"mods\stream\other\asset.zdr", "keep");
            string config = "[vfs]\r\nenabled=false\r\nenable_stream_overrides=true\r\n" +
                "stream_dir=\"mods/stream/Custom\"\r\n";
            if (vodka)
            {
                Write(root, Config, config);
                Write(root, @"plugins\" + Config, "[vfs]\nenable_stream_overrides=false\n");
            }
            var plan = new Installer(root, target, donor);
            Check(plan.Full && !plan.EnableLoader, "Already active loader");
            plan.Install();
            VerifyPayload(root);
            string profile = vodka ? @"mods\stream\Custom\" + ScreenMesh.FileName : Profile;
            Check(Package.FileHash(plan.At(profile)) == ScreenMesh.ExpandedHash, "Incorrect 3D mesh");
            Check(File.ReadAllText(plan.At(Installer.ActiveLoader)) == "current loader" &&
                File.ReadAllText(plan.At(@"mods\stream\other\asset.zdr")) == "keep", "Modified other mods");
            if (vodka) Check(File.ReadAllText(plan.At(Config)) == config &&
                File.ReadAllText(plan.At(@"plugins\" + Config)) == "[vfs]\nenable_stream_overrides=false\n",
                "Configuration changed");
            else Check(!File.Exists(plan.At(Config)) && !File.Exists(plan.At(@"plugins\" + Config)),
                "Added unwanted LMB VFS settings");
            string before = Snapshot(root);
            var reuse = new Installer(root, target, null);
            Check(reuse.Full && reuse.AlreadyInstalled, "Did not recognize existing profile");
            reuse.Install();
            Check(before == Snapshot(root), "Existing full install modified");
            string copy = Path.Combine(Path.GetDirectoryName(profile), "duplicate", ScreenMesh.FileName);
            Directory.CreateDirectory(Path.GetDirectoryName(plan.At(copy)));
            File.Copy(plan.At(profile), plan.At(copy));
            Reject(() => new Installer(root, target, donor), "Multiple phone display");
        }

        static void ParkLoader(string root, string loader)
        {
            string parked = Path.Combine(root, Installer.ParkedLoader);
            Directory.CreateDirectory(Path.GetDirectoryName(parked));
            File.Copy(loader, parked);
        }

        static void EnableLoader(string donor, string loader)
        {
            string root = Fixture("enable-loader");
            ParkLoader(root, loader);
            var standard = new Installer(root, Launcher.Vodka, null);
            Check(!standard.EnableLoader && !standard.Full, "Silent loader activation");
            standard.Install();
            Check(File.Exists(standard.At(Installer.ParkedLoader)) && !File.Exists(standard.At(Config)),
                "Standard install enabled parked loader");
            var full = new Installer(root, Launcher.Vodka, donor);
            Check(full.Full && full.EnableLoader, "Missing optional loader transition");
            full.Install();
            Check(!File.Exists(full.At(Installer.ParkedLoader)) &&
                Package.FileHash(full.At(Installer.ActiveLoader)) == Package.FileHash(loader), "Wrong loader");
            string[] options = File.ReadAllLines(full.At(Config));
            foreach (string required in new[] { "[vfs]", "enabled=false", "enable_stream_overrides=true",
                "allow_rpf_overrides=false", "enable_xml_patches=false", "mods_dir=mods/GameDevice/NoLoose",
                "stream_dir=mods/stream/GameDevice" })
                Check(options.Contains(required), "Missing scope setting " + required);
            Check(Package.FileHash(full.At(Profile)) == ScreenMesh.ExpandedHash, "Missing scoped model");
        }

        static void LmbResources()
        {
            foreach (string variant in new[] { "Stock", "Paging" })
            using (var stream = Package.Resource("Lmb" + variant + ".dll"))
            using (var output = new MemoryStream())
            {
                stream.CopyTo(output);
                Check(Package.Hash(output.ToArray()) == (variant == "Stock" ? LmbHashes.Stock : LmbHashes.Paging),
                    "Invalid embedded " + variant + " core");
            }
            Check(LmbHashes.Stock != LmbHashes.Paging, "Duplicate LMB variants");
            Check(payload[Data + @"licenses\windows\installer\vise\LICENSE.txt"].Length > 0, "Missing VISE license");
        }

        static string LmbFixture(string name, string core, string loader, bool parked = false)
        {
            string root = Fixture(name, "larp-znver5.exe");
            File.Copy(core, Path.Combine(root, LmbCore.FileName), true);
            if (parked) ParkLoader(root, loader);
            else File.Copy(loader, Path.Combine(root, Installer.ActiveLoader));
            Write(root, "vise-bundle.json", "{\"version\":\"0.9.9\",\"target_build\":\"1.0.2.1\"," +
                "\"platform\":\"windows-x64\",\"core_library\":\"vise_core.dll\"}");
            Write(root, "vise-install-state.json", "{\"version\":\"0.9.9\",\"files\":{\"vise_core.dll\":\"" +
                LmbCore.Stock.ToLowerInvariant() + "\",\"plugins/vise-vfs.asi\":\"" + LmbCore.Loader.ToLowerInvariant() + "\"}}");
            return root;
        }

        static void LmbRepair(string screen, string loader, string stock)
        {
            string root = LmbFixture("lmb-stock", stock, loader);
            var plan = new Installer(root, Launcher.Lmb, screen);
            Check(plan.Core.Original == LmbCore.Stock, "Expected stock offer");
            plan.Install();
            Check(Package.FileHash(plan.At(LmbCore.FileName)) == LmbCore.Stock, "Changed core without opt-in");
            var repair = new Installer(root, Launcher.Lmb, null);
            Check(repair.AlreadyInstalled && repair.Full && repair.Core.Available, "Missing repair option");
            repair.Install(true);
            Check(Package.FileHash(plan.At(LmbCore.FileName)) == LmbHashes.Stock &&
                Package.FileHash(Path.Combine(repair.Backup, LmbCore.FileName)) == LmbCore.Stock, "Bad stock repair");
            VerifyPayload(root);
            string before = Snapshot(root);
            var repeat = new Installer(root, Launcher.Lmb, null);
            Check(!repeat.Core.Available && repeat.Core.Info.Contains("already installed"), "Repeat fix offered");
            repeat.Install();
            Check(before == Snapshot(root), "Repair not idempotent");
        }

        static void LmbPaging(string screen, string loader, string paging, bool locked)
        {
            string root = LmbFixture(locked ? "lmb-rollback" : "lmb-paging", paging, loader, true);
            Previous(root);
            var plan = new Installer(root, Launcher.Lmb, screen);
            Check(plan.EnableLoader && plan.Core.Original == LmbCore.Paging, "Expected paging upgrade");
            if (locked)
            {
                string before = Snapshot(root);
                using (var held = File.Open(plan.At(Package.Plugin), FileMode.Open, FileAccess.Read, FileShare.Read))
                {
                    try { plan.Install(true); throw new Exception("Locked plugin replaced"); }
                    catch (Exception ex)
                    {
                        int code = ex.HResult & 65535;
                        if (!(ex is IOException || ex is UnauthorizedAccessException) ||
                            !(code == 32 || code == 5 || code == 33) || plan.Backup == null) throw;
                    }
                }
                Check(before == Snapshot(root), "Incomplete LMB rollback");
                return;
            }
            plan.Install(true);
            VerifyPayload(root);
            Check(Package.FileHash(plan.At(LmbCore.FileName)) == LmbHashes.Paging &&
                Package.FileHash(Path.Combine(plan.Backup, LmbCore.FileName)) == LmbCore.Paging &&
                Package.FileHash(plan.At(Installer.ActiveLoader)) == LmbCore.Loader, "Wrong custom variant or VFS");
            foreach (var file in new[] { Data + "settings.ini", Data + @"saves\GBA\fixture.gba.sav" })
                Check(File.ReadAllText(plan.At(file)) == "keep " + file, "Lost user data");
        }

        static void LmbGuards(string screen, string loader, string stock)
        {
            string root = LmbFixture("lmb-eligibility", stock, loader);
            Check(!new Installer(root, Launcher.Lmb, null, null, false).Core.Available, "Offered in standard mode");
            Write(root, "vodka.exe");
            Check(!new Installer(root, Launcher.Vodka, screen).Core.Available &&
                !new Installer(root, Launcher.Lmb, screen).Core.Available, "Offered for VODKA or mixed folder");
            File.Delete(Path.Combine(root, "vodka.exe"));
            Write(root, "vodka-continued.exe");
            Check(!new Installer(root, Launcher.Continued, screen).Core.Available &&
                !new Installer(root, Launcher.Lmb, screen).Core.Available, "Offered LMB repair on Continued");
            File.Delete(Path.Combine(root, "vodka-continued.exe"));
            var plan = new Installer(root, Launcher.Lmb, screen);
            Check(plan.Core.Available, "Expected valid baseline");
            foreach (string file in new[] { "vise-bundle.json", "vise-install-state.json",
                Installer.ActiveLoader, LmbCore.FileName })
            {
                byte[] original = File.ReadAllBytes(plan.At(file));
                Write(root, file, file == "vise-bundle.json" ?
                    Encoding.UTF8.GetString(original).Replace("0.9.9", "0.9.10") : "changed");
                string before = Snapshot(root);
                Check(!new Installer(root, Launcher.Lmb, screen).Core.Available, "Offered for modified " + file);
                Reject(() => plan.Install(true), "no longer eligible");
                Check(before == Snapshot(root), "Wrote files after changed " + file);
                File.WriteAllBytes(plan.At(file), original);
            }
        }

        static void LmbBundle(string screen, string loader, string stock, string bin)
        {
            string root = LmbFixture("lmb-manifests", stock, loader);
            foreach (var file in new[] { "vise-bundle.json", "vise-install-state.json" })
                File.Copy(Path.Combine(bin, file), Path.Combine(root, file), true);
            Check(new Installer(root, Launcher.Lmb, screen).Core.Original == LmbCore.Stock, "Unrecognized installed manifests");
        }

        static int Main()
        {
            try
            {
                string target = Path.GetFullPath("target");
                Check(String.Equals(target, Path.GetFullPath(AppDomain.CurrentDomain.BaseDirectory).TrimEnd('\\'),
                    StringComparison.OrdinalIgnoreCase) && (File.GetAttributes(target) & FileAttributes.ReparsePoint) == 0,
                    "Run windows\\installer\\test.cmd from this project");
                // Keep nested license files and temporary writes below MAX_PATH in deep checkouts.
                scratch = Path.Combine(target, "it-" + Guid.NewGuid().ToString("N").Substring(0, 8));
                Check(!Directory.Exists(scratch), "Unexpected scratch directory");
                Directory.CreateDirectory(scratch);
                try
                {
                    Run("embedded package, hash and documentation", Manifest);
                    Run("clean VODKA and repeat", () => Clean(Launcher.Vodka));
                    Run("clean Vodka Continued and repeat", () => Clean(Launcher.Continued));
                    Run("clean LMB and repeat", () => Clean(Launcher.Lmb));
                    Run("upgrade backups, Digamma and user data", Update);
                    Run("desktop preferences and skin import", Appearance);
                    Run("shared library import, duplicates, conflicts and repeat", ImportLibrary);
                    Run("library changes between review and setup", ChangedLibrary);
                    Run("unsafe paths and incompatible installs", RejectUnsafe);
                    Run("changed plan", ChangedPlan);
                    Run("locked ASI restores files and legacy folders", () => LockedPlugin(null, null));
                    Run("standard mode preserves disabled and custom VFS", StandardConfig);
                    Run("bad donors, VFS settings and conflicting screen", InvalidScreens);
                    Run("portable VODKA and LMB game folder settings", GameHints);
                    Run("Continued detection, portable config and mixed folder guards", ContinuedPaths);
                    Run("unsupported automatic fallback and explicit rejection", UnsupportedGame);
                    string game = Environment.GetEnvironmentVariable("GAME_DEVICE_TEST_GAME");
                    string loader = Environment.GetEnvironmentVariable("GAME_DEVICE_TEST_VFS");
                    if (String.IsNullOrWhiteSpace(game))
                        Console.WriteLine("SKIP optional game source (set GAME_DEVICE_TEST_GAME)");
                    else
                    {
                        game = Path.GetFullPath(game);
                        Run("verified game source, all launchers, manual selection and opt-out", () => GameSource(game));
                        Run("game path changes after review and reuse without game", () => ReviewGameSource(game));
                        if (!String.IsNullOrWhiteSpace(loader))
                            Run("automatic scoped loader activation and opt-out", () => AutoLoader(game, loader));
                    }
                    string donor = Environment.GetEnvironmentVariable("GAME_DEVICE_TEST_SCREEN");
                    if (String.IsNullOrWhiteSpace(donor))
                        Console.WriteLine("SKIP optional full model (set GAME_DEVICE_TEST_SCREEN)");
                    else
                    {
                        Run("stock, decoded, expanded and corrupted screen", () => ScreenInputs(donor));
                        Run("full VODKA, scoped VFS and duplicate profile", () => FullModel(donor, Launcher.Vodka));
                        Run("full Continued, scoped VFS and duplicate profile", () => FullModel(donor, Launcher.Continued));
                        Run("Continued upgrade preserves Vicki, shared VFS and other mods", () => ContinuedUpgrade(donor));
                        Run("full LMB, default VFS and duplicate profile", () => FullModel(donor, Launcher.Lmb));
                        if (String.IsNullOrWhiteSpace(loader))
                        {
                            loader = null;
                            Console.WriteLine("SKIP parked VFS activation (set GAME_DEVICE_TEST_VFS)");
                        }
                        else Run("optional scoped VFS activation", () => EnableLoader(donor, loader));
                        Run("locked ASI rolls back full model and loader", () => LockedPlugin(donor, loader));
                    }
                    Run("LMB embedded core checksums and licenses", LmbResources);
                    string stock = Environment.GetEnvironmentVariable("GAME_DEVICE_TEST_VISE_STOCK");
                    string paging = Environment.GetEnvironmentVariable("GAME_DEVICE_TEST_VISE_PAGING");
                    string bin = Environment.GetEnvironmentVariable("GAME_DEVICE_TEST_LMB");
                    if (!String.IsNullOrEmpty(donor) && !String.IsNullOrEmpty(loader))
                    {
                        if (!String.IsNullOrEmpty(stock))
                        {
                            Run("LMB opt-out, stock repair, backup and repeat", () => LmbRepair(donor, loader, stock));
                            Run("LMB skip and review guards", () => LmbGuards(donor, loader, stock));
                            if (!String.IsNullOrEmpty(bin))
                                Run("LMB installed manifests", () => LmbBundle(donor, loader, stock, bin));
                        }
                        if (!String.IsNullOrEmpty(paging))
                        {
                            Run("LMB paging upgrade and parked loader", () => LmbPaging(donor, loader, paging, false));
                            Run("LMB core and loader rollback", () => LmbPaging(donor, loader, paging, true));
                        }
                    }
                    Console.WriteLine("{0} installer tests passed.", count);
                    return 0;
                }
                finally
                {
                    if (Path.GetDirectoryName(Path.GetFullPath(scratch)) == target &&
                        (File.GetAttributes(scratch) & FileAttributes.ReparsePoint) == 0)
                        Directory.Delete(scratch, true);
                }
            }
            catch (Exception ex)
            {
                Console.Error.WriteLine("FAIL after {0} passing tests: {1}", count, ex);
                return 1;
            }
        }
    }
}
