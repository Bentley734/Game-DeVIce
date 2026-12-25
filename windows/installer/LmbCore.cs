// SPDX-License-Identifier: GPL-3.0-only
using System;
using System.IO;
using System.Runtime.Serialization;
using System.Runtime.Serialization.Json;

namespace GameDeviceSetup
{
    // Only recognized inputs may be upgraded. A version string by itself is never sufficient.
    internal sealed class LmbCore
    {
        internal const string FileName = "vise_core.dll";
        internal const string Stock = "58C038159242EF6F3AAB2C6A4696C35003E51ED8E3E24057BEB38E0A2039312C";
        internal const string Paging = "B89B6EFE39F93B8719E34AAB506404E9935FF37003F56C784B6E81201AFDFD33";
        internal const string Loader = "8A81AF8C9EDAE25C7EC60ABED171D5F4F783DF39A0D7072C9A75504862F13923";
        const string TestedPaging = "ABCC6B2624FF42C10703F3D3F9AD3A7D06B40BF23FDFA167160EF87AF4BE6E56";
        internal readonly string Original, Info;
        internal bool Available { get { return Original != null; } }
        internal static readonly LmbCore Skip = new LmbCore("");

        LmbCore(string info, string original = null)
        {
            Info = info;
            Original = original;
        }

        [DataContract]
        sealed class Bundle
        {
            [DataMember(Name = "version")] public string Version { get; set; }
            [DataMember(Name = "target_build")] public string Build { get; set; }
            [DataMember(Name = "platform")] public string Platform { get; set; }
            [DataMember(Name = "core_library")] public string Core { get; set; }
        }

        [DataContract]
        sealed class InstallState
        {
            [DataMember(Name = "version")] public string Version { get; set; }
            [DataMember(Name = "files")] public InstalledFiles Files { get; set; }
        }

        [DataContract]
        sealed class InstalledFiles
        {
            [DataMember(Name = "vise_core.dll")] public string Core { get; set; }
            [DataMember(Name = "plugins/vise-vfs.asi")] public string Vfs { get; set; }
        }

        static T Read<T>(string file) where T : class
        {
            using (var stream = File.OpenRead(file))
            {
                if (stream.Length > 1024 * 1024) return null;
                return new DataContractJsonSerializer(typeof(T)).ReadObject(stream) as T;
            }
        }

        static bool Compatible(Installer plan, string loaderPath)
        {
            try
            {
                var bundle = Read<Bundle>(plan.At("vise-bundle.json"));
                if (bundle == null || bundle.Version != "0.9.9" || bundle.Build != "1.0.2.1" ||
                    bundle.Platform != "windows-x64" || bundle.Core != FileName) return false;
                var state = Read<InstallState>(plan.At("vise-install-state.json"));
                if (state == null || state.Version != bundle.Version || state.Files == null ||
                    !String.Equals(state.Files.Core, Stock, StringComparison.OrdinalIgnoreCase) ||
                    !String.Equals(state.Files.Vfs, Loader, StringComparison.OrdinalIgnoreCase)) return false;
                return Package.FileHash(plan.At(loaderPath)) == Loader;
            }
            catch (SerializationException) { return false; }
            catch (System.Xml.XmlException) { return false; }
            catch (IOException) { return false; }
            catch (UnauthorizedAccessException) { return false; }
        }

        internal static LmbCore Inspect(Installer plan)
        {
            return Inspect(plan, plan.EnableLoader ? Installer.ParkedLoader : Installer.ActiveLoader);
        }

        internal static LmbCore InspectActive(Installer plan)
        {
            return Inspect(plan, Installer.ActiveLoader);
        }

        static LmbCore Inspect(Installer plan, string loaderPath)
        {
            if (plan.Target != Launcher.Lmb || !plan.Full) return Skip;
            string hash = Package.FileHash(plan.At(FileName));
            if (hash == LmbHashes.Stock || hash == LmbHashes.Paging || hash == TestedPaging)
                return new LmbCore("The 32-slot LMB fix is already installed.");
            if ((hash != Stock && hash != Paging) || Installer.LooksLike(plan.Root, Launcher.Vodka) ||
                Installer.LooksLike(plan.Root, Launcher.Continued) || !Compatible(plan, loaderPath))
                return new LmbCore("VISE unchanged. The optional shell fix requires a recognized LMB 0.9.9 VISE bundle and loader.");
            return new LmbCore("If the shell has a mismatched rim, the stream loader may be out of slots. " +
                "The optional fix backs up and replaces the shared vise_core.dll with a 32-slot build (up from 16)." +
                (hash == Paging ? " Keeps your iFruit and CardLoot changes." : " Keeps the stock feature set."), hash);
        }

        internal byte[] Replacement()
        {
            if (!Available) throw new IOException("The LMB fix is unavailable for this installation.");
            using (var input = Package.Resource(Original == Stock ? "LmbStock.dll" : "LmbPaging.dll"))
            using (var output = new MemoryStream())
            {
                input.CopyTo(output);
                var bytes = output.ToArray();
                if (Package.Hash(bytes) != (Original == Stock ? LmbHashes.Stock : LmbHashes.Paging))
                    throw new InvalidDataException("LMB core verification failed. Download setup again.");
                return bytes;
            }
        }
    }
}
