using System;
using System.IO;
using System.Collections.Generic;

namespace KestrelLauncher
{
    internal static class Portable
    {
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
