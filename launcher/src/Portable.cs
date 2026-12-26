using System;
using System.IO;
using System.Collections.Generic;

namespace KestrelLauncher
{
    internal static class Portable
    {
        // Every installation holds KXR's Direct3D 12 twice. Before a start, a copy that is missing or
        // damaged is made again from the other one: with it broken, Windows refuses Direct3D 12 to the
        // game, and the runtime can only avoid that while nothing else has loaded Direct3D yet.
        // Returns what to put in the play log. Never stops a start.
        internal static string RepairDirect3D(string root)
        {
            string said = "";
            try {
                using (var stream = typeof(Portable).Assembly.GetManifestResourceStream("duplicates.txt"))
                using (var input = new StreamReader(stream)) {
                    string line;
                    while ((line = input.ReadLine()) != null) {
                        var fields = line.Split('|');
                        if (fields.Length != 3 || !fields[1].EndsWith("\\D3D12Core.dll",StringComparison.OrdinalIgnoreCase)) continue;
                        bool first = Intact(Path.Combine(root,fields[1]),fields[0]), second = Intact(Path.Combine(root,fields[2]),fields[0]);
                        if (first && !second) said += Restore(root,fields[1],fields[2],fields[0]);
                        else if (second && !first) said += Restore(root,fields[2],fields[1],fields[0]);
                        else if (!first && Broken(Path.Combine(root,fields[1]),null))
                            said += "Direct3D: both copies of D3D12Core.dll are damaged or blocked. Reinstall KXR to repair them." + Environment.NewLine;
                    }
                }
            }
            catch (Exception ex) { said += "Direct3D: could not check D3D12Core.dll. " + ex.Message + Environment.NewLine; }
            return said;
        }

        private static bool Intact(string path, string digest)
        {
            try { return File.Exists(path) && String.Equals(Launch.RuntimeDigest(path),digest,StringComparison.OrdinalIgnoreCase); }
            catch (IOException) { return false; }
            catch (UnauthorizedAccessException) { return false; }
        }

        // A whole file of another version was put there on purpose, and the runtime asks Windows for that
        // version. Without a readable version, or with the version of KXR's own, the file is broken.
        private static bool Broken(string path, string good)
        {
            if (!File.Exists(path)) return true;
            string version = System.Diagnostics.FileVersionInfo.GetVersionInfo(path).FileVersion;
            return String.IsNullOrEmpty(version) ||
                (good != null && version == System.Diagnostics.FileVersionInfo.GetVersionInfo(good).FileVersion);
        }

        private static string Restore(string root, string from, string to, string digest)
        {
            string source = Path.Combine(root,from), target = Path.Combine(root,to), folder = Path.GetDirectoryName(target);
            if (!Broken(target,source)) return "";
            string temp = Path.Combine(folder,".kxr-" + Guid.NewGuid().ToString("N") + ".tmp");
            try {
                Directory.CreateDirectory(folder);
                File.Copy(source,temp,false);
                if (!Intact(temp,digest)) throw new IOException("The new copy failed its check.");
                if (File.Exists(target)) {
                    File.SetAttributes(target,FileAttributes.Normal);
                    File.Delete(target);
                }
                File.Move(temp,target);
                return "Direct3D: " + to + " was damaged or missing, repaired from KXR's second copy." + Environment.NewLine;
            }
            catch (Exception ex) { return "Direct3D: " + to + " is damaged or missing and could not be repaired. " + ex.Message + Environment.NewLine; }
            finally { try { File.Delete(temp); } catch (IOException) { } catch (UnauthorizedAccessException) { } }
        }

        // This list is compiled into KXR.exe. The portable marker supplies no paths or commands.
        internal static void Prepare(string root)
        {
            if (!File.Exists(Path.Combine(root,"KXR-Portable.txt"))) return;
            using (var stream = typeof(Portable).Assembly.GetManifestResourceStream("duplicates.txt"))
            using (var input = new StreamReader(stream)) {
                string line;
                while ((line = input.ReadLine()) != null) {
                    var fields = line.Split('|');
                    if (fields.Length != 3) throw new InvalidDataException("Invalid package metadata.");
                    string source = Path.Combine(root, fields[1]);
                    string target = Path.Combine(root, fields[2]);
                    if (File.Exists(target)) continue;
                    string folder = Path.GetDirectoryName(target);
                    for (string p = folder; !String.Equals(p,root,StringComparison.OrdinalIgnoreCase); p = Path.GetDirectoryName(p)) {
                        if (String.IsNullOrEmpty(p) || (Directory.Exists(p) && (File.GetAttributes(p) & FileAttributes.ReparsePoint) != 0))
                            throw new IOException("Unexpected folder link in " + fields[2]);
                    }
                    if (!File.Exists(source)) throw new IOException("Missing " + fields[1]);
                    Directory.CreateDirectory(folder);
                    string temp = Path.Combine(folder,".kxr-" + Guid.NewGuid().ToString("N") + ".tmp");
                    try {
                        File.Copy(source, temp, false);
                        if (!String.Equals(Launch.RuntimeDigest(temp),fields[0],StringComparison.OrdinalIgnoreCase))
                            throw new IOException("File check failed for " + fields[1]);
                        File.Move(temp, target);
                    } finally {
                        if (File.Exists(temp)) File.Delete(temp);
                    }
                }
            }
        }
    }
}
