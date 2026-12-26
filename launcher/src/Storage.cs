using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32.SafeHandles;

namespace KestrelLauncher
{
    // One installation owns a private cache. Saves and launcher settings never move with it.
    internal static class CacheStorage
    {
        internal static readonly string[] Parts = { "shaders", "pipelines", "dstorage", "images", "cars" };
        const string Leaf = "KXR Cache";
        const string Marker = ".kxr-cache";
        const string AmdLeaf = "KXR AMD DxcCache";
        static string Config(string app) { return Path.Combine(app, "kxr-storage.txt"); }
        public static string Default(string app) { return Path.Combine(app, "cache"); }
        public static string AmdDir { get { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "AMD", "DxcCache"); } }
        public static bool Same(string a, string b) { return String.Equals(a.TrimEnd('\\'), b.TrimEnd('\\'), StringComparison.OrdinalIgnoreCase); }
        static bool Inside(string path, string parent)
        {
            return (path.TrimEnd('\\') + "\\").StartsWith(parent.TrimEnd('\\') + "\\", StringComparison.OrdinalIgnoreCase);
        }
        static void Check(bool ok, string error) { if (!ok) throw new IOException(error); }
        static bool Link(string path) { return (File.GetAttributes(path) & FileAttributes.ReparsePoint) != 0; }
        static bool Exists(string path)
        {
            try { File.GetAttributes(path); return true; }
            catch (FileNotFoundException) { return false; }
            catch (DirectoryNotFoundException) { return false; }
        }
        static DriveInfo Local(string path, bool ntfs)
        {
            Check(path.Length > 2 && path[1] == ':' && path[2] == '\\' && Same(Path.GetFullPath(path), path),
                "Choose a local folder using its full path.");
            var disk = new DriveInfo(Path.GetPathRoot(path));
            Check(disk.IsReady && disk.DriveType == DriveType.Fixed, "Choose a connected, fixed local drive.");
            if (ntfs) Check(disk.DriveFormat == "NTFS", "AMD relocation needs an NTFS drive.");
            return disk;
        }
        static void Plain(string path)
        {
            for (var dir = new DirectoryInfo(path); dir != null; dir = dir.Parent)
                if (Exists(dir.FullName)) Check(!Link(dir.FullName), "Choose a folder outside links and redirected folders.");
        }
        static void Writable(string root)
        {
            Directory.CreateDirectory(root);
            using (var probe = new FileStream(Path.Combine(root, ".write-" + Guid.NewGuid().ToString("N")),
                FileMode.CreateNew, FileAccess.Write, FileShare.None, 4096, FileOptions.DeleteOnClose)) probe.WriteByte(1);
        }
        public static string Current(string app)
        {
            if (!File.Exists(Config(app))) return Default(app);
            string path = File.ReadAllText(Config(app)).Trim();
            if (Same(path, Default(app))) return Default(app);
            Check(path.Length > 3 && path[1] == ':' && path[2] == '\\' && Same(Path.GetFullPath(path), path)
                && Path.GetFileName(path) == Leaf, "Invalid cache location. Reset it in Advanced > Storage.");
            return path;
        }
        static void Owned(string app, string path)
        {
            Plain(path);
            if (Same(path, Default(app))) return;
            Local(path, false);
            var marker = Path.Combine(path, Marker);
            Check(File.Exists(marker) && !Link(marker) && Same(File.ReadAllText(marker), app),
                "Cache drive or ownership file missing. Reconnect it or reset the cache location in Advanced > Storage.");
        }
        static void Save(string app, string path)
        {
            string file = Config(app), temp = file + "." + Guid.NewGuid().ToString("N");
            File.WriteAllText(temp, path);
            try {
                if (File.Exists(file)) File.Replace(temp, file, null);
                else File.Move(temp, file);
            } finally { if (File.Exists(temp)) File.Delete(temp); }
        }
        public static string Prepare(string app)
        {
            var path = Current(app);
            Owned(app, path);
            Writable(path);
            foreach (var part in Parts) {
                var dir = Path.Combine(path, part);
                Plain(dir);
                Writable(dir);
            }
            return path;
        }
        public static string Size(long bytes)
        {
            return bytes >= 1073741824 ? (bytes / 1073741824d).ToString("0.00") + " GiB" :
                bytes > 0 ? Math.Ceiling(bytes / 1048576d).ToString("0") + " MiB" : "0 MiB";
        }
        public static string Free(string root)
        {
            try { return Size(new DriveInfo(Path.GetPathRoot(root)).AvailableFreeSpace) + " free"; }
            catch { return "Drive unavailable"; }
        }
        static IEnumerable<string> Walk(string dir)
        {
            if (!Exists(dir)) yield break;
            Check(!Link(dir), "Cache contains a link. Nothing inside the link will be moved or cleared.");
            foreach (string entry in Directory.EnumerateFileSystemEntries(dir)) {
                var attr = File.GetAttributes(entry);
                Check((attr & FileAttributes.ReparsePoint) == 0, "Cache contains a linked file or folder. Resolve it first.");
                if ((attr & FileAttributes.Directory) != 0) {
                    foreach (var file in Walk(entry)) yield return file;
                } else yield return entry;
            }
        }
        static Dictionary<string, long> Inventory(string root, bool amd)
        {
            var files = new Dictionary<string, long>(StringComparer.OrdinalIgnoreCase);
            foreach (var dir in amd ? new[] { root } : Parts.Select(p => Path.Combine(root, p)).ToArray())
                foreach (var path in Walk(dir)) {
                    var name = path.Substring(root.Length + 1);
                    if (amd) Check(!name.Contains("\\") && name.EndsWith(".parc", StringComparison.OrdinalIgnoreCase),
                        "Unrecognized files in AMD cache. Relocation cancelled.");
                    files.Add(name, new FileInfo(path).Length);
                }
            return files;
        }
        public static string Usage(string app)
        {
            var path = Current(app);
            Owned(app, path);
            return Size(Inventory(path, false).Values.Sum());
        }
        static string Digest(Stream input)
        {
            using (var sha = SHA256.Create()) return Convert.ToBase64String(sha.ComputeHash(input));
        }
        // Keep a source lock through copy and verification. Never overwrite another cache.
        [ThreadStatic] internal static Action<string> Progress;
        static void Status(string text) { if (Progress != null) Progress(text); }
        static Dictionary<string, string> CopyChecked(string source, string destination, bool amd)
        {
            var files = Inventory(source, amd);
            var disk = Local(destination, amd);
            Check(disk.AvailableFreeSpace >= files.Values.Sum() + 16L * 1024 * 1024,
                "Not enough free space. The move needs " + Size(files.Values.Sum()) + " plus working space.");
            long total = files.Values.Sum(), completed = 0;
            var tick = Stopwatch.StartNew();
            Status("Copying and verifying " + Size(total) + "…");
            var verified = new Dictionary<string, string>();
            foreach (var item in files) {
                var output = Path.Combine(destination, item.Key);
                Directory.CreateDirectory(Path.GetDirectoryName(output));
                using (var input = File.Open(Path.Combine(source, item.Key), FileMode.Open, FileAccess.Read, FileShare.Read)) {
                    using (var writer = new FileStream(output, FileMode.CreateNew, FileAccess.Write, FileShare.None)) {
                        input.CopyTo(writer);
                        writer.Flush(true);
                    }
                    input.Position = 0;
                    var hash = Digest(input);
                    using (var read = File.OpenRead(output)) Check(Digest(read) == hash, "Verification failed. The original cache is intact.");
                    verified.Add(item.Key, hash);
                    completed += item.Value;
                    if (tick.ElapsedMilliseconds >= 350) {
                        Status("Verified " + Size(completed) + " of " + Size(total) + "…");
                        tick.Restart();
                    }
                }
            }
            var latest = Inventory(source, amd);
            Check(latest.Count == files.Count && files.All(p => latest.ContainsKey(p.Key) && latest[p.Key] == p.Value),
                "The cache changed during the copy. Close graphics applications and retry.");
            return verified;
        }
        // Only remove verified originals after the new path has been committed.
        static bool Retire(string root, Dictionary<string, string> files)
        {
            Status("Checking originals and finishing the move…");
            bool complete = true;
            foreach (var item in files) {
                try {
                    string path = Path.Combine(root, item.Key);
                    Plain(path);
                    using (var reader = File.Open(path, FileMode.Open, FileAccess.Read, FileShare.Delete)) {
                        if (Digest(reader) != item.Value) { complete = false; continue; }
                        File.Delete(path);
                    }
                } catch { complete = false; }
            }
            return complete;
        }
        static void DiscardScratch(string dir)
        {
            if (!Directory.Exists(dir)) return;
            Plain(dir);
            foreach (var file in Walk(dir).ToArray()) File.Delete(file);
            foreach (var sub in Directory.GetDirectories(dir)) DiscardScratch(sub);
            Directory.Delete(dir, false);
        }
        public static string Destination(string parent, bool amd)
        {
            string full = Path.GetFullPath(parent);
            Check(Directory.Exists(full), "Select an existing folder.");
            Local(full, amd);
            Plain(full);
            return Path.Combine(full, amd ? AmdLeaf : Leaf);
        }
        public static string Change(string app, string target, bool move)
        {
            string source;
            try { source = Current(app); }
            catch (Exception) { if (!move && Same(target, Default(app))) { Save(app, target); return "Default cache restored."; } throw; }
            Check(!Same(source, target), "That cache is already selected.");
            Check(!Inside(target, source) && !Inside(source, target) && !Inside(target, AmdDir),
                "Choose a separate folder outside existing cache folders.");
            Local(target, false);
            Plain(target);
            if (!Same(target, Default(app))) {
                Check(Path.GetFileName(target) == Leaf, "Select a KXR cache destination.");
                if (Exists(target)) Owned(app, target);
            }
            Writable(target);
            if (!Same(target, Default(app)) && !File.Exists(Path.Combine(target, Marker)))
                File.WriteAllText(Path.Combine(target, Marker), app);
            if (!move) { Save(app, target); return "Location changed. The previous cache was left in place."; }
            Owned(app, source);
            Check(Inventory(target, false).Count == 0, "The destination already has cache files. Switch without moving or choose another folder.");
            var scratch = Path.Combine(target, ".moving-" + Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(scratch);
            var installed = new List<string>();
            Dictionary<string, string> hashes;
            try {
                hashes = CopyChecked(source, scratch, false);
                foreach (var part in Parts) {
                    var ready = Path.Combine(scratch, part);
                    if (!Directory.Exists(ready)) continue;
                    string dest = Path.Combine(target, part);
                    if (Directory.Exists(dest)) {
                        // An old empty directory tree may remain after a previous move.
                        Check(!Walk(dest).Any(), "Another application is using the destination.");
                        RemoveEmpty(dest);
                    }
                    Directory.Move(ready, dest);
                    installed.Add(part);
                }
                Save(app, target);
            } catch {
                foreach (var part in installed) Directory.Move(Path.Combine(target, part), Path.Combine(scratch, part));
                throw;
            } finally { DiscardScratch(scratch); }
            return Retire(source, hashes) ? "Cache moved and verified." : "Location changed. Some old files were busy or changed and were kept.";
        }
        static void RemoveEmpty(string dir)
        {
            Check(!Link(dir), "Linked cache directory.");
            foreach (var sub in Directory.GetDirectories(dir)) RemoveEmpty(sub);
            Directory.Delete(dir, false);
        }
        public static string Clear(string app)
        {
            var root = Current(app);
            Owned(app, root);
            var files = Inventory(root, false);
            foreach (var entry in files.Keys) {
                string path = Path.Combine(root, entry);
                Plain(path);
                File.Delete(path);
            }
            return "KXR cache cleared. It will rebuild on the next launch.";
        }

        // Identify the exact mount-point target. Never alter a pre-existing, unrelated redirect.
        const uint MountTag = 0xA0000003;
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        static extern SafeFileHandle CreateFile(string path, uint access, int share, IntPtr security, int mode, uint flags, IntPtr template);
        [DllImport("kernel32.dll", SetLastError = true)]
        static extern bool DeviceIoControl(SafeFileHandle h, uint code, byte[] input, int length, [Out] byte[] output, int size, out int returned, IntPtr overlapped);
        static SafeFileHandle OpenLink(string dir, bool write)
        {
            var h = CreateFile(dir, write ? 0x40000000u : 0u, 7, IntPtr.Zero, 3, 0x02200000, IntPtr.Zero);
            if (h.IsInvalid) throw new Win32Exception(Marshal.GetLastWin32Error());
            return h;
        }
        static void Junction(string link, string target)
        {
            byte[] name = Encoding.Unicode.GetBytes(@"\??\" + target), display = Encoding.Unicode.GetBytes(target);
            Directory.CreateDirectory(link);
            using (var buffer = new MemoryStream())
            using (var writer = new BinaryWriter(buffer))
            using (var h = OpenLink(link, true)) {
                writer.Write(MountTag);
                writer.Write((ushort)(12 + name.Length + display.Length));
                writer.Write((ushort)0);
                writer.Write((ushort)0);
                writer.Write((ushort)name.Length);
                writer.Write((ushort)(name.Length + 2));
                writer.Write((ushort)display.Length);
                writer.Write(name); writer.Write((ushort)0);
                writer.Write(display); writer.Write((ushort)0);
                int done;
                if (!DeviceIoControl(h, 0x900A4, buffer.ToArray(), (int)buffer.Length, null, 0, out done, IntPtr.Zero))
                    throw new Win32Exception(Marshal.GetLastWin32Error());
            }
        }
        static string JunctionTarget(string link)
        {
            byte[] bytes = new byte[16384];
            int len;
            using (var h = OpenLink(link, false)) {
                if (!DeviceIoControl(h, 0x900A8, null, 0, bytes, bytes.Length, out len, IntPtr.Zero))
                    throw new Win32Exception(Marshal.GetLastWin32Error());
            }
            int offset = 16 + BitConverter.ToUInt16(bytes, 8), size = BitConverter.ToUInt16(bytes, 10);
            Check(BitConverter.ToUInt32(bytes, 0) == MountTag && offset + size <= len, "Existing redirect is not a KXR junction.");
            string name = Encoding.Unicode.GetString(bytes, offset, size);
            Check(name.StartsWith(@"\??\") && Path.GetFileName(name) == AmdLeaf, "External AMD redirect detected. KXR will leave it alone.");
            return name.Substring(4);
        }
        public static string AmdPath(string original)
        {
            Plain(Path.GetDirectoryName(original));
            if (!Exists(original) || !Link(original)) return original;
            var target = JunctionTarget(original);
            Local(target, true);
            Plain(target);
            Check(Directory.Exists(target), "Reconnect the AMD cache drive.");
            var owner = original + ".kxr-owner";
            Check(File.Exists(owner) && !Link(owner) && Same(File.ReadAllText(owner), target),
                "Existing AMD redirect is not managed by KXR. It was left untouched.");
            return target;
        }
        public static string AmdUsage(string path) { return Size(Inventory(path, true).Values.Sum()); }
        public static string Redirect(string original, string destination)
        {
            bool undo = Same(original, destination);
            Local(original, true);
            Check(Directory.Exists(original), "AMD cache not found. Run a DirectX game first.");
            string source = AmdPath(original);
            Check(undo != Same(source, original), "Refresh Storage and check the current location first.");
            string id = Guid.NewGuid().ToString("N");
            string next = original + ".new-" + id, backup = original + ".old-" + id;
            if (!undo) {
                Local(destination, true);
                Plain(destination);
                Check(Path.GetFileName(destination) == AmdLeaf && !Inside(destination, original) && !Exists(destination),
                    "Choose a different folder. The AMD destination must be new and separate.");
            }
            string copy = undo ? next : destination;
            Check(!Exists(next) && !Exists(backup), "Another move is pending.");
            Directory.CreateDirectory(copy);
            Dictionary<string, string> hashes;
            string owner = original + ".kxr-owner";
            bool swapped = false, detached = false, registered = false;
            try {
                if (!undo) {
                    Check(!Exists(owner), "An earlier AMD move needs review. No files moved. Check " + owner);
                    Junction(next, destination);
                    Check(Same(JunctionTarget(next), destination), "Could not verify the new AMD path.");
                }
                hashes = CopyChecked(source, copy, true);
                if (!undo) {
                    using (var file = new FileStream(owner, FileMode.CreateNew, FileAccess.Write, FileShare.None)) {
                        registered = true;
                        var data = Encoding.UTF8.GetBytes(destination);
                        file.Write(data, 0, data.Length);
                        file.Flush(true);
                    }
                }
                Directory.Move(original, backup);
                detached = true;
                Directory.Move(next, original);
                swapped = true;
            } catch {
                if (detached) {
                    if (Exists(original)) throw new IOException("AMD recreated its cache during the move. Original preserved at " + backup);
                    Directory.Move(backup, original);
                }
                throw;
            } finally {
                if (!swapped) {
                    if (registered) File.Delete(owner);
                    if (!undo && Exists(next)) Directory.Delete(next, false);
                    DiscardScratch(copy);
                }
            }
            var old = undo ? source : backup;
            bool removed = Retire(old, hashes);
            try {
                if (undo) { Directory.Delete(backup, false); File.Delete(owner); }
                if (removed) Directory.Delete(old, false);
            } catch { removed = false; }
            return (undo ? "AMD cache restored." : "AMD cache moved and verified.") +
                (removed ? "" : " Some old files were kept at " + old);
        }
    }

    internal sealed partial class MainForm
    {
        bool _storageBusy, _storageScanning, _storageRefresh;
        void StorageInfo()
        {
            if (_storageBusy) return;
            if (_storageScanning) { _storageRefresh = true; return; }
            _storageScanning = true;
            string app = _st.AppDir;
            new Thread(() => {
                var info = new Dictionary<string,object>();
                try {
                    string path = CacheStorage.Current(app);
                    info["path"] = path;
                    info["custom"] = !CacheStorage.Same(path, CacheStorage.Default(app));
                    info["free"] = CacheStorage.Free(path);
                    info["usage"] = CacheStorage.Usage(app);
                } catch (Exception ex) { info["error"] = ex.Message; info["custom"] = true; }
                string amd = CacheStorage.AmdDir;
                try {
                    if (Directory.Exists(amd) || Directory.Exists(Path.GetDirectoryName(amd))) {
                        string active = CacheStorage.AmdPath(amd);
                        if (Directory.Exists(active)) {
                            info["amdPath"] = active;
                            info["amdMoved"] = !CacheStorage.Same(active, amd);
                            info["amdUsage"] = CacheStorage.AmdUsage(active);
                            info["amdFree"] = CacheStorage.Free(active);
                        }
                    }
                } catch (Exception ex) { info["amdError"] = ex.Message; }
                BeginInvokeSafe(() => { _storageScanning = false; if (_storageRefresh) { _storageRefresh = false; StorageInfo(); } else if (!_storageBusy) Send("storageInfo", info); });
            }) { IsBackground = true }.Start();
        }
        void StorageAction(string action, bool move)
        {
            if (_storageBusy || GameRunning() || Process.GetProcessesByName(Path.GetFileNameWithoutExtension(Brand.Exe)).Length > 0) {
                Toast("Close the game and wait for any active cache task first.", "info"); return;
            }
            string app = _st.AppDir, amd = CacheStorage.AmdDir;
            bool driver = action == "amd" || action == "restore";
            string target = "";
            if (action == "browse" || action == "amd") {
                using (var dialog = new FolderBrowserDialog()) {
                    dialog.Description = driver ? "Choose a parent folder for the shared AMD driver cache." : "Choose a parent folder for KXR Cache.";
                    if (dialog.ShowDialog(this) != DialogResult.OK) return;
                    target = CacheStorage.Destination(dialog.SelectedPath, driver);
                }
            } else if (action == "restore") target = amd;
            else if (action == "reset") target = CacheStorage.Default(app);
            else if (action != "clear") return;
            string prompt = driver ?
                "This changes the AMD DirectX shader cache for ALL games on this Windows account. Close games and GPU applications first.\n\n" +
                (action == "amd" ? "KXR will create an NTFS junction. Keep this drive connected. Restore the cache before uninstalling KXR or removing the drive." : "KXR will copy the files back and remove its junction.") :
                action == "clear" ? "Permanently clear KXR shaders, pipelines, streamed data and images? Your next launch may stutter while they rebuild. Saves and the AMD cache stay in place." :
                move ? "Move and verify the existing KXR cache? Verified originals will be removed." :
                "Switch locations without moving files? Any previous cache stays where it is.";
            if (target.Length > 0) prompt += "\n\n" + target + "\n" + CacheStorage.Free(target);
            if (MessageBox.Show(this, prompt, "KXR Storage", MessageBoxButtons.YesNo,
                MessageBoxIcon.Warning, MessageBoxDefaultButton.Button2) != DialogResult.Yes) return;
            _storageBusy = true;
            Send("storageBusy", true);
            new Thread(() => {
                string message; bool ok = false;
                try {
                    CacheStorage.Progress = text => BeginInvokeSafe(() => Send("storageProgress", text));
                    message = driver ? CacheStorage.Redirect(amd, target) : action == "clear" ?
                        CacheStorage.Clear(app) : CacheStorage.Change(app, target, move);
                    ok = true;
                } catch (Exception ex) { message = ex.Message; }
                finally { CacheStorage.Progress = null; }
                BeginInvokeSafe(() => {
                    _storageBusy = false;
                    Send("storageBusy", false);
                    Toast(message, ok ? "ok" : "error");
                    StorageInfo();
                });
            }) { IsBackground = true }.Start();
        }
    }
}

