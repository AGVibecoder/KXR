using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

namespace KestrelLauncher
{
    internal static class Opti
    {
        private static void Verify(string path, string expected)
        {
            if (!File.Exists(path)) throw new IOException("Missing OptiScaler component " + Path.GetFileName(path) + ". Select AMD FSR or reinstall the optional runtime.");
            using (var sha = System.Security.Cryptography.SHA256.Create())
            using (var stream = File.OpenRead(path))
                if (BitConverter.ToString(sha.ComputeHash(stream)).Replace("-", "") != expected)
                    throw new IOException("OptiScaler integrity check failed for " + Path.GetFileName(path));
        }

        internal static string Prepare(Store st, bool preloadOnly)
        {
            if (preloadOnly || st.Get("upscaler") != "optiscaler") return st.RuntimeExe;
            var exe = st.OptiRuntimeExe;
            var dir = Path.GetDirectoryName(exe);
            Verify(exe, Brand.RuntimeHash);
            Verify(Path.Combine(dir, "winmm.dll"), "593F4B38598FF0BFAE6E907230A27052E8E39468B7BB75070DE1B2AB33ADA98B");
            Verify(Path.Combine(dir, "libxess.dll"), "251659DD84A3E84DE67C886A4186E01F3ECA49B00641906FE38BB6B807E5D5B7");
            if (!File.ReadAllLines(Path.Combine(dir, "vise", "vise.ini")).Any(l => l.Replace(" ", "").Trim() == "tick_hz=120"))
                throw new IOException("OptiScaler runtime requires the KXR 120 Hz VISE profile.");
            Configure(Path.Combine(dir, "OptiScaler.ini"));
            return exe;
        }

        // OptiScaler handles upscaling only. KXR owns frame generation.
        private static void Configure(string path)
        {
            var values = new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase) {
                {"Upscalers/Dx12Upscaler", "xess"},
                {"FrameGen/Enabled", "false"},
                {"FrameGen/FGInput", "nofg"},
                {"FrameGen/FGOutput", "nofg"},
                {"Inputs/EnableXeSSInputs", "true"}, {"Inputs/EnableFfxInputs", "false"},
                {"Inputs/EnableFsr2Inputs", "false"}, {"Inputs/EnableFsr3Inputs", "false"},
                {"Menu/OverlayMenu", "true"}
            };
            values["OptiFG/HUDFix"] = "false";
            var lines = File.ReadAllLines(path);
            var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            string section = "";
            bool changed = false;
            for (int i = 0; i < lines.Length; ++i) {
                string line = lines[i].Trim();
                if (line.StartsWith("[") && line.EndsWith("]")) section = line.Substring(1, line.Length - 2);
                int n = line.IndexOf('=');
                if (n <= 0 || line.StartsWith(";") || line.StartsWith("#")) continue;
                string name = line.Substring(0, n).Trim();
                string key = section + "/" + name;
                string v;
                if (!values.TryGetValue(key, out v)) continue;
                if (!seen.Add(key)) throw new IOException("Duplicate OptiScaler.ini key " + key);
                if (line.Substring(n+1).Trim() == v) continue;
                lines[i] = name + "=" + v;
                changed = true;
            }
            if (seen.Count != values.Count) throw new IOException("Incomplete OptiScaler.ini. Restore the bundled file.");
            if (changed) Store.WriteAtomic(path, String.Join(Environment.NewLine, lines) + Environment.NewLine);
        }
    }
}
