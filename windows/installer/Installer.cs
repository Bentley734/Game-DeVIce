// SPDX-License-Identifier: GPL-3.0-only
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;

namespace GameDeviceSetup
{
    internal enum Launcher { Vodka, Continued, Lmb }

    // The manual ZIP never contains a core. LMB setup resources are handled separately.
    internal static class Package
    {
        internal const string Plugin = @"plugins\GameDevice.asi";
        internal const string Data = @"mods\GameDevice";
        internal static readonly string[] Systems = { "GB", "GBC", "GBA", "NES", "SNES", "Genesis" };

        internal static Stream Resource(string name)
        {
            var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(name);
            if (stream == null) throw new InvalidDataException("Missing setup resource " + name);
            return stream;
        }

        internal static string Hash(byte[] bytes)
        {
            using (var sha = SHA256.Create())
                return BitConverter.ToString(sha.ComputeHash(bytes)).Replace("-", "");
        }

        internal static string FileHash(string path)
        {
            using (var input = File.OpenRead(path))
            using (var sha = SHA256.Create())
                return BitConverter.ToString(sha.ComputeHash(input)).Replace("-", "");
        }

        internal static Dictionary<string, byte[]> Read()
        {
            var files = new Dictionary<string, byte[]>(StringComparer.OrdinalIgnoreCase);
            using (var input = Resource("Package.zip"))
            using (var zip = new ZipArchive(input, ZipArchiveMode.Read))
            {
                foreach (var entry in zip.Entries)
                {
                    if (entry.Name.Length == 0) continue;
                    string rel = entry.FullName.Replace('/', '\\');
                    if (rel != Plugin && rel != Data + @"\LICENSE" && rel != Data + @"\NOTICE.txt"
                        && rel != Data + @"\WINDOWS.md" && rel != Data + @"\SHA256.txt"
                        && rel != Data + @"\tools\screen_mesh.py"
                        && !rel.StartsWith(Data + @"\licenses\", StringComparison.Ordinal))
                        throw new InvalidDataException("Unexpected file in package " + rel);
                    using (var stream = entry.Open())
                    using (var bytes = new MemoryStream())
                    {
                        stream.CopyTo(bytes);
                        files.Add(rel, bytes.ToArray());
                    }
                }
            }
            string record = Encoding.ASCII.GetString(files[Data + @"\SHA256.txt"]).Trim();
            if (!record.Equals(Hash(files[Plugin]) + "  plugins/GameDevice.asi", StringComparison.OrdinalIgnoreCase))
                throw new InvalidDataException("Plugin verification failed. Download setup again.");
            return files;
        }
    }

    internal sealed class Installer
    {
        internal const string ActiveLoader = @"plugins\vise-vfs.asi";
        internal const string ParkedLoader = @"plugins\.disabled\vise-vfs.asi";
        const string Config = "vise-vfs.ini";
        const string Scope = "[vfs]\r\nenabled=false\r\nenable_stream_overrides=true\r\nallow_rpf_overrides=false\r\nenable_xml_patches=false\r\nmods_dir=mods/GameDevice/NoLoose\r\nstream_dir=mods/stream/GameDevice\r\n";
        const string Legacy = @"mods\Digamma";
        const string Parked = @"mods\Digamma-Desktop";
        const string Library = Package.Data + @"\roms";
        const string Stream = @"mods\stream";
        internal readonly string Root;
        internal readonly Launcher Target;
        internal readonly LmbCore Core;
        internal bool Full, EnableLoader, ParkPlayer, AlreadyInstalled, Update;
        internal string MeshInfo, Backup;
        readonly string donor, selectedGame;
        readonly bool automatic;
        bool ExplicitSource { get { return donor != null || selectedGame != null; } }
        string gameSource;
        readonly Dictionary<string, byte[]> files;
        readonly Dictionary<string, string> expected = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        readonly List<string> folders = new List<string>();
        readonly Stack<Action> undo = new Stack<Action>();
        string existingMesh;

        // Local cartridges never become part of Package.Read() or a release archive.
        sealed class LocalCopy
        {
            internal string Source, Destination, Digest;
        }
        readonly List<LocalCopy> imports = new List<LocalCopy>();
        readonly List<string> conflicts = new List<string>();
        readonly List<string> libraries = new List<string>();
        internal int ImportCount { get { return imports.Count - AppearanceCount; } }
        internal int AppearanceCount { get; private set; }
        internal int ConflictCount { get { return conflicts.Count; } }
        internal int Identical, Skipped;

        static string SystemFolder(string file)
        {
            if (file.LastIndexOf('.') <= 0) return null;
            switch (Path.GetExtension(file).ToLowerInvariant())
            {
                case ".gb": return "GB";
                case ".gbc": return "GBC";
                case ".gba": return "GBA";
                case ".nes": return "NES";
                case ".sfc": case ".smc": return "SNES";
                case ".bin": case ".md": case ".gen": return "Genesis";
                default: return null;
            }
        }

        // Match the size and archive checks made by upstream/emulation.c.
        static bool CartridgeFile(string path)
        {
            using (var input = File.OpenRead(path))
            {
                if (input.Length == 0 || input.Length > 32 * 1024 * 1024) return false;
                var prefix = new byte[6];
                int n = input.Read(prefix, 0, prefix.Length);
                return !(n >= 4 && prefix[0] == 'P' && prefix[1] == 'K' &&
                        (prefix[2] == 3 && prefix[3] == 4 || prefix[2] == 5 && prefix[3] == 6 ||
                         prefix[2] == 7 && prefix[3] == 8) ||
                    n >= 3 && prefix[0] == 0x1f && prefix[1] == 0x8b && prefix[2] == 8 ||
                    n >= 4 && prefix[0] == 'R' && prefix[1] == 'a' && prefix[2] == 'r' && prefix[3] == '!' ||
                    n >= 6 && prefix.SequenceEqual(new byte[] { 0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c }));
            }
        }

        // Enumerate each level explicitly so a junction cannot lead outside roms.
        IEnumerable<string> LegacyFiles(string relative)
        {
            foreach (var path in Directory.GetFileSystemEntries(At(relative)).OrderBy(p => p, StringComparer.Ordinal))
            {
                var attributes = File.GetAttributes(path);
                if ((attributes & FileAttributes.ReparsePoint) != 0) { ++Skipped; continue; }
                string name = Path.GetFileName(path);
                if ((attributes & FileAttributes.Directory) != 0)
                {
                    foreach (string child in LegacyFiles(Path.Combine(relative, name))) yield return child;
                }
                else if (SystemFolder(name) != null) yield return Path.Combine(relative, name);
            }
        }

        void PlanLibrary()
        {
            foreach (var old in new[] { Legacy, Parked })
            {
                string dir = old + @"\roms";
                if (Directory.Exists(At(dir))) libraries.Add(dir);
            }
            if (libraries.Count == 0) return;

            // The player scans the root and six system folders. A root copy must
            // not be duplicated under a system, which would split its save path.
            var names = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            var hashes = new HashSet<string>();
            foreach (string dir in new[] { At(Library) }.Concat(folders))
            {
                if (!Directory.Exists(dir)) continue;
                foreach (var path in Directory.GetFileSystemEntries(dir))
                {
                    string name = Path.GetFileName(path);
                    if (SystemFolder(name) == null) continue;
                    names.Add(name);
                    if ((File.GetAttributes(path) & (FileAttributes.ReparsePoint | FileAttributes.Directory)) == 0 &&
                        new FileInfo(path).Length <= 32 * 1024 * 1024)
                        hashes.Add(Package.FileHash(path));
                }
            }
            foreach (var source in libraries.SelectMany(LegacyFiles))
            {
                string path = At(source), name = Path.GetFileName(path);
                if (!CartridgeFile(path)) { ++Skipped; continue; }
                string hash = Package.FileHash(path);
                if (hashes.Contains(hash)) { ++Identical; continue; }
                if (!names.Add(name)) { conflicts.Add(source); continue; }
                string dest = Path.Combine(Library, SystemFolder(name), name);
                At(dest);
                imports.Add(new LocalCopy { Source = source, Destination = dest, Digest = hash });
                hashes.Add(hash);
            }
        }

        // Bring the chosen mobile theme and drop-in skins forward once.
        // Never replace a local setting, import a DLL or guess at save formats.
        void PlanAppearance()
        {
            string from = ParkPlayer ? Legacy : Parked;
            if (!File.Exists(At(from + @"\Player.dll"))) return;
            var candidates = new List<string> { "preferences.bin" };
            var skins = At(from + @"\skins");
            if (Directory.Exists(skins))
                foreach (string path in Directory.EnumerateFiles(skins, "*.png").OrderBy(x => x, StringComparer.Ordinal))
                    if (Path.GetExtension(path).Equals(".png", StringComparison.OrdinalIgnoreCase) &&
                        (File.GetAttributes(path) & FileAttributes.ReparsePoint) == 0)
                        candidates.Add(@"skins\" + Path.GetFileName(path));
            foreach (string rel in candidates)
            {
                string source = Path.Combine(from, rel), dest = Path.Combine(Package.Data, rel);
                string path = At(source), target = At(dest);
                if (!File.Exists(path) || File.Exists(target) || Directory.Exists(target)) continue;
                var size = new FileInfo(path).Length;
                if (rel == "preferences.bin")
                {
                    if (!(size == 6 || size == 7 || size == 8 || size == 10 ||
                          size == 528 || size == 530 || size == 532)) continue;
                }
                else
                {
                    if (size < 8 || size > 32 * 1024 * 1024) continue;
                    using (var stream = File.OpenRead(path))
                    {
                        byte[] magic = new byte[8];
                        if (stream.Read(magic, 0, 8) != 8 ||
                            !magic.SequenceEqual(new byte[] {137, 80, 78, 71, 13, 10, 26, 10})) continue;
                    }
                }
                imports.Add(new LocalCopy { Source = source, Destination = dest, Digest = Package.FileHash(path) });
                ++AppearanceCount;
            }
        }

        bool SameLibrary(Installer fresh)
        {
            return libraries.SequenceEqual(fresh.libraries) && conflicts.SequenceEqual(fresh.conflicts) &&
                Identical == fresh.Identical && Skipped == fresh.Skipped && imports.Count == fresh.imports.Count &&
                imports.Zip(fresh.imports, (a,b) => a.Source == b.Source && a.Destination == b.Destination &&
                    a.Digest == b.Digest).All(same => same);
        }

        internal string LibrarySummary(bool installed)
        {
            var text = new StringBuilder("Game Boy Color and Digamma share saves and Quick Resume. Both read games from ").Append(Library).Append(".");
            if (libraries.Count != 0)
            {
                text.Append(installed ? "\r\n\r\nCopied " : "\r\n\r\nCopy ").Append(ImportCount)
                    .Append(ImportCount == 1 ? " missing ROM" : " missing ROMs");
                if (!installed) text.Append(" from ").Append(String.Join(" and ", libraries));
                text.Append(".");
                if (Identical != 0) text.Append(" Already present (").Append(Identical).Append(").");
                if (Skipped != 0) text.Append(" Skipped links or unsupported files (").Append(Skipped).Append(").");
                if (conflicts.Count != 0) text.Append(" Skipped name conflicts (").Append(conflicts.Count).Append("). See below.");
            }
            if (AppearanceCount > 0)
                text.Append(installed ? "\r\n\r\nCopied " : "\r\n\r\nCopy ").Append(AppearanceCount)
                    .Append(AppearanceCount == 1 ? " file" : " files")
                    .Append(" for Digamma skins and settings. Existing files take priority.");
            if (ParkPlayer)
                text.Append(installed ? "\r\n\r\nMoved " : "\r\n\r\nMove ").Append(Legacy).Append(" to ").Append(Parked)
                    .Append(" to prevent a duplicate Digamma tile. The original desktop player stays available there.");
            if (libraries.Count != 0 || ParkPlayer)
                text.Append("\r\nOriginal ROMs, saves, states, cores and profiles stay with the desktop player.");
            if (conflicts.Count != 0)
            {
                text.Append("\r\n\r\nExisting names take priority. To keep both versions, copy these games under different names.");
                foreach (var path in conflicts)
                    text.Append("\r\n").Append(installed && ParkPlayer ? Parked + path.Substring(Legacy.Length) : path);
            }
            return text.ToString();
        }

        internal static string DefaultRoot(Launcher target)
        {
            if (target != Launcher.Lmb)
            {
                string configured = GamePaths.VodkaRoot(target);
                if (configured != null) return configured;
            }
            return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                target == Launcher.Continued ? "vodka-continued" :
                target == Launcher.Vodka ? "VODKA" : @"larp-more-better\bin");
        }

        static readonly string[] VodkaNames = { "vodka.exe", "vodka-vicki-0.9.2.exe", "vodka-vicki.exe" };
        static readonly string[] ContinuedNames = { "vodka-continued.exe" };
        static readonly string[] LmbNames = { "larp.exe", "larp-znver5.exe" };

        static string[] Runners(Launcher target)
        {
            switch (target)
            {
                case Launcher.Vodka: return VodkaNames;
                case Launcher.Continued: return ContinuedNames;
                case Launcher.Lmb: return LmbNames;
                default: throw new ArgumentOutOfRangeException("target");
            }
        }

        internal static bool IsRunner(string name, Launcher target)
        {
            return Runners(target).Contains(name, StringComparer.OrdinalIgnoreCase);
        }

        internal static bool LooksLike(string root, Launcher target)
        {
            if (String.IsNullOrWhiteSpace(root) || !Directory.Exists(root)) return false;
            return Runners(target).Any(name => File.Exists(Path.Combine(root, name)));
        }

        // A migrated install may leave the old executable behind without VISE.
        // Prefer a usable install, then a detected runner, then the original default.
        internal static Launcher Preferred(string[] homes)
        {
            Launcher? first = null;
            foreach (var target in new[] { Launcher.Continued, Launcher.Vodka, Launcher.Lmb })
            {
                string root = homes[(int)target];
                if (!LooksLike(root, target)) continue;
                if (!first.HasValue) first = target;
                if (File.Exists(Path.Combine(root, "vise_core.dll")) && Directory.Exists(Path.Combine(root, "plugins")))
                    return target;
            }
            return first ?? Launcher.Vodka;
        }

        static void Require(bool ok, string message)
        {
            if (!ok) throw new IOException(message);
        }

        // Restrict destinations to ordinary files below a real launcher folder.
        // Never follow directory junctions, symlinks or alternate data streams.
        static void CheckPath(string full)
        {
            for (string p = full; p != null; p = Path.GetDirectoryName(p))
            {
                try
                {
                    var a = File.GetAttributes(p);
                    Require((a & FileAttributes.ReparsePoint) == 0, "Choose a folder without links or junctions.\n" + p);
                    if (p != full) Require((a & FileAttributes.Directory) != 0, "A file blocks the folder\n" + p);
                }
                catch (FileNotFoundException) { }
                catch (DirectoryNotFoundException) { }
            }
        }

        internal string At(string relative)
        {
            Require(!String.IsNullOrEmpty(relative) && !Path.IsPathRooted(relative) &&
                relative.Split('\\','/').All(p => p.Length > 0 && p.TrimEnd(' ','.') == p &&
                    p.IndexOfAny(Path.GetInvalidFileNameChars()) < 0), "Invalid installation path.");
            string full = Path.GetFullPath(Path.Combine(Root, relative));
            Require(full.StartsWith(Root + "\\", StringComparison.OrdinalIgnoreCase), "Unexpected destination.");
            CheckPath(full);
            return full;
        }

        static void CheckStopped(string root)
        {
            foreach (var p in Process.GetProcesses())
            using (p)
            {
                string name;
                try { name = p.ProcessName.ToLowerInvariant(); }
                catch (InvalidOperationException) { continue; }
                if (!(name == "vodka" || name == "vodka-continued" || name.StartsWith("vodka-vicki", StringComparison.Ordinal) ||
                    name == "larp" || name == "larp-znver5" || name == "digamma" || name == "game_scarlett_master")) continue;
                try
                {
                    if (name != "digamma" && name != "game_scarlett_master" &&
                        !String.Equals(Path.GetDirectoryName(p.MainModule.FileName), root, StringComparison.OrdinalIgnoreCase)) continue;
                }
                catch (InvalidOperationException) { continue; }
                catch (System.ComponentModel.Win32Exception) { }
                throw new IOException("Close " + name + " before installing, then try again.");
            }
        }

        internal static byte[] ReadMesh(string input)
        {
            var f = new FileInfo(input);
            Require(f.Exists && (f.Length == 3312 || f.Length == 3328 || f.Length == 39344),
                "Select the original standard phone screen from 1.0.2.1 or a matching Game DeVIce mesh.");
            byte[] bytes = File.ReadAllBytes(input);
            if (Package.Hash(bytes) == ScreenMesh.ExpandedHash) return bytes;
            return ScreenMesh.Expand(bytes);
        }

        void FindMesh(string dir)
        {
            CheckPath(dir);
            if (!Directory.Exists(dir)) return;
            foreach (string match in Directory.GetFiles(dir, ScreenMesh.FileName))
            {
                CheckPath(match);
                Require(existingMesh == null, "Multiple phone display overrides found. Keep only one in the stream folder.");
                Require(Package.FileHash(match) == ScreenMesh.ExpandedHash,
                    "A different phone display override is installed. Move it outside the stream folder before using the full model.\n" + match);
                existingMesh = match;
            }
            foreach (string sub in Directory.GetDirectories(dir)) FindMesh(sub);
        }

        // VISE reads the root config first. Never redirect other mods or
        // silently turn on their disabled loader or change their settings.
        string StreamFolder()
        {
            string path = At(Config);
            if (!File.Exists(path)) path = At(@"plugins\" + Config);
            if (!File.Exists(path)) return Stream;
            string folder = Stream;
            bool section = false;
            foreach (var raw in File.ReadAllLines(path))
            {
                string s = raw.Split(';','#')[0].Trim();
                if (s.StartsWith("[")) section = s.Equals("[vfs]",StringComparison.OrdinalIgnoreCase);
                if (!section || !s.Contains("=")) continue;
                string key = s.Substring(0,s.IndexOf('=')).Trim().ToLowerInvariant();
                string value = s.Substring(s.IndexOf('=') + 1).Trim().Trim('"');
                if (key == "enable_stream_overrides" && !new[] { "true", "1", "yes", "on" }.Contains(value.ToLowerInvariant()))
                {
                    Require(!ExplicitSource, "Stream overrides are disabled in " + path + ". Enable them before adding the full model.");
                    MeshInfo = "Standard display. Stream overrides are disabled in vise-vfs.ini.";
                    return null;
                }
                if (key == "stream_dir") folder = value.Replace('/','\\').TrimEnd('\\');
            }
            if (!folder.Equals(Stream,StringComparison.OrdinalIgnoreCase) &&
                !folder.StartsWith(Stream + "\\",StringComparison.OrdinalIgnoreCase))
            {
                Require(!ExplicitSource, "Custom stream directory detected. Use the manual 3D instructions in WINDOWS.md.");
                MeshInfo = "Standard display. Your custom stream directory requires manual setup. See WINDOWS.md.";
                return null;
            }
            return folder;
        }

        bool CanStream(bool ready, string message)
        {
            if (ready) return true;
            Require(!ExplicitSource, message);
            MeshInfo = "Standard display. " + message;
            return false;
        }

        void PlanMesh()
        {
            bool active = File.Exists(At(ActiveLoader));
            if (!active && !automatic && !ExplicitSource) return;
            if (!CanStream(active || File.Exists(At(ParkedLoader)),
                "Install the VISE stream loader (vise-vfs.asi) for the full model.")) return;
            string folder = StreamFolder();
            if (folder == null) return;
            FindMesh(At(folder));
            if (existingMesh == null && !automatic && !ExplicitSource) return;
            if (!active)
            {
                if (!CanStream(!File.Exists(At(Config)) && !File.Exists(At(@"plugins\" + Config)),
                    "Your VISE stream loader has a custom configuration. Enable it manually before adding the model.")) return;
                string digest = Package.FileHash(At(ParkedLoader));
                if (!CanStream(digest == "6F152115B392F7CDB242E24F955233077D4F859680B743B72F9A158732BBFAB1" ||
                    digest == LmbCore.Loader,
                    "Enable your version of vise-vfs.asi in VISE before adding the full model.")) return;
                if (!CanStream(existingMesh == null ||
                    existingMesh.StartsWith(At(Stream + @"\GameDevice") + "\\", StringComparison.OrdinalIgnoreCase),
                    "Enable VISE manually to use your existing display outside the GameDevice folder.")) return;
            }
            if (existingMesh == null)
            {
                byte[] mesh;
                if (donor != null) mesh = ReadMesh(donor);
                else
                {
                    gameSource = selectedGame ?? GamePaths.Lookup(Root, Target);
                    if (gameSource == null)
                    {
                        MeshInfo = "Standard display. Setup couldn’t find your game. Go back and choose Game folder for the full 3D model.";
                        return;
                    }
                    try { mesh = GameArchive.ReadMesh(gameSource); }
                    catch (Exception ex)
                    {
                        if (ExplicitSource || !(ex is IOException || ex is InvalidDataException ||
                            ex is UnauthorizedAccessException)) throw;
                        MeshInfo = "Standard display. Setup couldn’t verify the screen in levels.rpf. Go back and choose a 1.0.2.1 game folder or screen file.";
                        return;
                    }
                }
                if (folder.Equals(Stream, StringComparison.OrdinalIgnoreCase)) folder += @"\GameDevice";
                files.Add(folder + "\\" + ScreenMesh.FileName, mesh);
            }
            if (!active)
            {
                EnableLoader = true;
                files.Add(Config, Encoding.ASCII.GetBytes(Scope));
            }
            Full = true;
            MeshInfo = existingMesh != null ? "Reuse the verified full 3D display." :
                donor != null ? "Install the full 3D model from your screen file." :
                "Build the full 3D model from your verified game files. The game archive stays unchanged.";
        }

        internal Installer(string root, Launcher target, string model)
            : this(root, target, model, null, true) { }

        internal Installer(string root, Launcher target, string model, string gameDir, bool autoDetect)
        {
            Require(!String.IsNullOrWhiteSpace(root), "Choose the launcher folder first.");
            Root = Path.GetFullPath(root).TrimEnd('\\');
            Require(Root.Length > 3 && !Root.StartsWith(@"\\",StringComparison.Ordinal), "Choose a local launcher folder.");
            CheckPath(Root);
            Target = target;
            donor = model;
            selectedGame = gameDir;
            automatic = autoDetect;
            Require(LooksLike(Root, target), target == Launcher.Continued ?
                "Choose the Vodka Continued folder containing vodka-continued.exe." : target == Launcher.Vodka ?
                "Choose the VODKA folder containing vodka.exe or vodka-vicki-0.9.2.exe." :
                "Choose the LMB bin folder containing larp.exe or larp-znver5.exe.");
            Require(File.Exists(At("vise_core.dll")) && Directory.Exists(At("plugins")),
                "Install VISE in this launcher first. Setup needs vise_core.dll and the plugins folder.");
            CheckStopped(Root);
            Require(!File.Exists(At(@"plugins\.disabled\GameDevice.asi")),
                "GameDevice.asi is disabled in this launcher. Re-enable it before updating.");
            ParkPlayer = File.Exists(At(Legacy + @"\Player.dll"));
            if (ParkPlayer) Require(!Directory.Exists(At(Parked)) && !File.Exists(At(Parked)),
                "Both Digamma folders exist. Resolve the duplicate manually before installing.");
            files = Package.Read();
            MeshInfo = "Standard display. You can add the full model later.";
            PlanMesh();
            Core = automatic || ExplicitSource ? LmbCore.Inspect(this) : LmbCore.Skip;
            foreach (string rel in files.Keys)
            {
                string path = At(rel);
                Require(!Directory.Exists(path), "A directory blocks the file " + path);
                expected[rel] = File.Exists(path) ? Package.FileHash(path) : null;
                if (rel == Package.Plugin)
                {
                    Update = expected[rel] != null;
                    AlreadyInstalled = expected[rel] == Package.Hash(files[rel]);
                }
            }
            foreach (string system in Package.Systems)
            {
                string leaf = At(Package.Data + @"\roms\" + system);
                Require(!File.Exists(leaf), "A file blocks the library folder " + leaf);
                folders.Add(leaf);
            }
            PlanLibrary();
            PlanAppearance();
        }

        void Make(string path)
        {
            if (Directory.Exists(path)) return;
            Make(Path.GetDirectoryName(path));
            CheckPath(path);
            Directory.CreateDirectory(path);
            undo.Push(delegate { if (!Directory.EnumerateFileSystemEntries(path).Any()) Directory.Delete(path); });
        }

        void Move(string source, string dest, bool directory)
        {
            string a = At(source), b = At(dest);
            if (directory) Directory.Move(a,b); else File.Move(a,b);
            undo.Push(delegate { if (directory) Directory.Move(b,a); else File.Move(b,a); });
        }

        void Put(string rel, LocalCopy sourceFile = null)
        {
            string path = At(rel);
            bool core = rel == LmbCore.FileName;
            byte[] data = sourceFile != null ? null : core ? Core.Replacement() : files[rel];
            string old = sourceFile != null ? null : core ? Core.Original : expected[rel];
            string hash = sourceFile == null ? Package.Hash(data) : sourceFile.Digest;
            Require((File.Exists(path) ? Package.FileHash(path) : null) == old,
                "A file changed after review. Start again.\n" + path);
            if (old == hash) return;
            string save = null;
            if (old != null)
            {
                if (Backup == null) Backup = At(Package.Data + @"\Setup Backups\" + DateTime.UtcNow.ToString("yyyyMMdd-HHmmss") + "-" + Guid.NewGuid().ToString("N").Substring(0,8));
                save = Path.Combine(Backup, rel);
                Make(Path.GetDirectoryName(save));
                CheckPath(save);
            }
            Make(Path.GetDirectoryName(path));
            string stage = Path.Combine(Path.GetDirectoryName(path), ".gd-" + Guid.NewGuid().ToString("N") + ".tmp");
            bool staged = false;
            try
            {
                using (var f = new FileStream(stage, FileMode.CreateNew, FileAccess.Write, FileShare.None))
                {
                    staged = true;
                    if (sourceFile == null) f.Write(data,0,data.Length);
                    else using (var source = File.OpenRead(At(sourceFile.Source))) source.CopyTo(f);
                }
                Require(Package.FileHash(stage) == hash, "Could not verify the staged file.");
                if (old == null) File.Move(stage,path); else File.Replace(stage,path,save);
                staged = false;
                undo.Push(delegate {
                    CheckPath(path);
                    Require(Package.FileHash(path) == hash, "Installed file changed.");
                    if (old == null) File.Delete(path); else File.Replace(save,path,null);
                });
                Require(Package.FileHash(path) == hash && (old == null || Package.FileHash(save) == old),
                    "File verification failed for " + path);
            }
            finally { if (staged) File.Delete(stage); }
        }

        internal void Install() { Install(false); }

        internal void Install(bool fixLmb)
        {
            CheckStopped(Root);
            // Recheck the same plan after the user reads the review screen.
            var fresh = new Installer(Root, Target, donor, selectedGame, automatic);
            Require(!fixLmb || (Core.Available && fresh.Core.Original == Core.Original),
                "The LMB core or loader is no longer eligible. Review the installation again.");
            Require(SameLibrary(fresh) && fresh.EnableLoader == EnableLoader && fresh.ParkPlayer == ParkPlayer &&
                fresh.Full == Full && fresh.gameSource == gameSource && fresh.MeshInfo == MeshInfo &&
                fresh.existingMesh == existingMesh && fresh.files.Count == files.Count &&
                files.Keys.All(k => fresh.files.ContainsKey(k) && fresh.expected[k] == expected[k]
                && Package.Hash(fresh.files[k]) == Package.Hash(files[k])), "The install plan changed. Review it again.");
            try
            {
                foreach (string path in folders) Make(path);
                foreach (string rel in files.Keys.Where(k => k != Package.Plugin)) Put(rel);
                foreach (var local in imports) Put(local.Destination, local);
                if (ParkPlayer) Move(Legacy,Parked,true);
                if (EnableLoader) Move(ParkedLoader,ActiveLoader,false);
                if (fixLmb)
                {
                    CheckStopped(Root);
                    Require(LmbCore.InspectActive(this).Original == Core.Original,
                        "The LMB core or loader changed during installation.");
                    Put(LmbCore.FileName);
                }
                Put(Package.Plugin);
                undo.Clear();
            }
            catch (Exception failure)
            {
                var problems = new List<string>();
                while (undo.Count > 0)
                {
                    try { undo.Pop()(); }
                    catch (Exception rollback) { problems.Add(rollback.Message); }
                }
                if (problems.Count != 0)
                    throw new IOException(failure.Message + "\nRollback needs attention.\n" + String.Join("\n",problems));
                throw;
            }
        }
    }
}
