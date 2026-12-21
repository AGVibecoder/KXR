// Mods: .dll and .asi files the runtime loads at start (apps/larp/src/mods.rs).
// bin\mods is the one folder both runtimes read (bin\kestrel.exe and
// bin\OptiScalerRuntime\kestrel.exe). A disabled mod keeps its file with
// ".off" added, which the loader skips.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;

namespace KestrelLauncher
{
    internal static class Mods
    {
        // Proxy loaders: Kestrel loads .asi itself, and these names would shadow system DLLs.
        private static readonly string[] Proxies = { "dinput8", "dxgi", "d3d11", "d3d12", "winmm", "version", "dsound", "xinput1_3", "xinput1_4", "winhttp", "wininet", "dbghelp", "vorbisfile", "bink2w64" };

        public static string Dir(Store st) { return Path.Combine(st.BinDir, "mods"); }

        private static bool IsMod(string path, out bool enabled)
        {
            string n = path.ToLowerInvariant();
            enabled = n.EndsWith(".dll") || n.EndsWith(".asi");
            return enabled || n.EndsWith(".dll.off") || n.EndsWith(".asi.off");
        }

        public static List<Dictionary<string, object>> List(Store st)
        {
            var list = new List<Dictionary<string, object>>();
            string dir = Dir(st);
            if (!Directory.Exists(dir)) return list;
            foreach (string f in Directory.GetFiles(dir).OrderBy(x => x, StringComparer.OrdinalIgnoreCase))
            {
                bool on;
                if (!IsMod(f, out on)) continue;
                var fi = new FileInfo(f);
                string file = on ? fi.Name : fi.Name.Substring(0, fi.Name.Length - 4);
                var m = new Dictionary<string, object>();
                m["file"] = file;
                m["name"] = Path.GetFileNameWithoutExtension(file);
                m["kind"] = Path.GetExtension(file).TrimStart('.').ToUpperInvariant();
                m["on"] = on;
                m["size"] = fi.Length;
                m["date"] = fi.LastWriteTime.ToString("d MMM yyyy");
                try
                {
                    var vi = FileVersionInfo.GetVersionInfo(f);
                    m["desc"] = (vi.FileDescription ?? "").Trim();
                    m["version"] = (vi.ProductVersion ?? vi.FileVersion ?? "").Trim();
                    m["author"] = (vi.CompanyName ?? "").Trim();
                }
                catch (IOException) { }
                list.Add(m);
            }
            return list;
        }

        // Other folders the runtime also reads, if they hold mods (shown, not managed).
        public static List<string> Elsewhere(Store st)
        {
            var found = new List<string>();
            foreach (string d in new[] {
                Path.Combine(st.AppDir, "mods"),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "larp", "mods") })
            {
                try
                {
                    if (Directory.Exists(d) && Directory.GetFiles(d).Any(f => { bool on; return IsMod(f, out on) && on; })) found.Add(d);
                }
                catch (IOException) { }
                catch (UnauthorizedAccessException) { }
            }
            return found;
        }

        // Installs .dll / .asi files (with same-named config files beside them) and .zip packs.
        // Returns what was installed and what was refused.
        public static string Install(Store st, IEnumerable<string> paths, out int added)
        {
            added = 0;
            string dir = Dir(st);
            Directory.CreateDirectory(dir);
            var problems = new List<string>();
            foreach (string path in paths)
            {
                try
                {
                    string ext = Path.GetExtension(path).ToLowerInvariant();
                    if (ext == ".zip") added += FromZip(path, dir, problems);
                    else if (ext == ".dll" || ext == ".asi")
                    {
                        string why = Refuse(Path.GetFileName(path));
                        if (why != null) { problems.Add(why); continue; }
                        string stem = Path.GetFileNameWithoutExtension(path);
                        foreach (string f in Directory.GetFiles(Path.GetDirectoryName(path), stem + ".*"))
                        {
                            string fe = Path.GetExtension(f).ToLowerInvariant();
                            if (f == path || fe == ".ini" || fe == ".json" || fe == ".toml" || fe == ".cfg" || fe == ".txt" || fe == ".yaml" || fe == ".yml")
                                File.Copy(f, Path.Combine(dir, Path.GetFileName(f)), true);
                        }
                        RemoveDisabledTwin(dir, Path.GetFileName(path));
                        added++;
                    }
                    else problems.Add(Path.GetFileName(path) + ": not a .dll, .asi or .zip");
                }
                catch (Exception ex) { problems.Add(Path.GetFileName(path) + ": " + ex.Message); }
            }
            return problems.Count == 0 ? null : string.Join("\n", problems.ToArray());
        }

        private static string Refuse(string fileName)
        {
            string stem = Path.GetFileNameWithoutExtension(fileName).ToLowerInvariant();
            if (Proxies.Contains(stem))
                return fileName + " is a proxy / ASI loader. Kestrel loads .asi mods by itself, so it is not needed (and could break the game).";
            return null;
        }

        private static void RemoveDisabledTwin(string dir, string file)
        {
            string off = Path.Combine(dir, file + ".off");
            if (File.Exists(off)) File.Delete(off);
        }

        // Extracts every folder of the archive that holds a .dll or .asi, keeping sub-folders.
        private static int FromZip(string zipPath, string dir, List<string> problems)
        {
            int count = 0;
            string root = Path.GetFullPath(dir).TrimEnd('\\') + "\\";
            using (var zip = ZipFile.OpenRead(zipPath))
            {
                var modEntries = zip.Entries.Where(e => e.Name.EndsWith(".asi", StringComparison.OrdinalIgnoreCase) ||
                                                         e.Name.EndsWith(".dll", StringComparison.OrdinalIgnoreCase)).ToList();
                if (modEntries.Count == 0) { problems.Add(Path.GetFileName(zipPath) + ": no .dll or .asi inside"); return 0; }
                var bases = modEntries.Select(e => e.FullName.Substring(0, e.FullName.Length - e.Name.Length)).Distinct()
                    .OrderBy(b => b.Length).ToList();
                foreach (var e in zip.Entries)
                {
                    if (e.Name.Length == 0) continue;
                    string b = bases.FirstOrDefault(x => e.FullName.StartsWith(x, StringComparison.OrdinalIgnoreCase));
                    if (b == null) continue;
                    string rel = e.FullName.Substring(b.Length).Replace('/', '\\');
                    bool topLevelMod = rel.IndexOf('\\') < 0 && modEntries.Contains(e);
                    if (topLevelMod)
                    {
                        string why = Refuse(e.Name);
                        if (why != null) { problems.Add(why); continue; }
                    }
                    string target = Path.GetFullPath(Path.Combine(dir, rel));
                    if (!target.StartsWith(root, StringComparison.OrdinalIgnoreCase)) continue; // zip-slip
                    Directory.CreateDirectory(Path.GetDirectoryName(target));
                    e.ExtractToFile(target, true);
                    if (topLevelMod) { RemoveDisabledTwin(dir, e.Name); count++; }
                }
            }
            return count;
        }

        public static string Toggle(Store st, string file, bool on)
        {
            string dir = Dir(st);
            string name = Path.GetFileName(file ?? "");
            bool dummy;
            if (name.Length == 0 || !IsMod(name, out dummy)) return "Unknown mod.";
            string live = Path.Combine(dir, name), off = live + ".off";
            try
            {
                if (on && File.Exists(off)) { if (File.Exists(live)) File.Delete(off); else File.Move(off, live); }
                if (!on && File.Exists(live)) { if (File.Exists(off)) File.Delete(off); File.Move(live, off); }
                return null;
            }
            catch (Exception ex) { return ex.Message; }
        }

        public static string Remove(Store st, string file)
        {
            string dir = Dir(st);
            string name = Path.GetFileName(file ?? "");
            bool dummy;
            if (name.Length == 0 || !IsMod(name, out dummy)) return "Unknown mod.";
            try
            {
                foreach (string p in new[] { Path.Combine(dir, name), Path.Combine(dir, name + ".off") })
                    if (File.Exists(p)) Microsoft.VisualBasic.FileIO.FileSystem.DeleteFile(p,
                        Microsoft.VisualBasic.FileIO.UIOption.OnlyErrorDialogs, Microsoft.VisualBasic.FileIO.RecycleOption.SendToRecycleBin);
                return null;
            }
            catch (Exception ex) { return ex.Message; }
        }
    }
}
