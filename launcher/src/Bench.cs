// Kestrel launcher: the benchmark. The short route of the larp Universal Benchmark
// Tool (island road, house, city loop), flown by the game itself on the player's
// own settings and measured frame by frame.
//
// Nothing in the Kestrel runtime changes. For a run, bench\kit\runtime is copied
// beside the runtime exe and taken away again when the game closes:
//   xinput1_4.dll   the benchmark's XInput proxy. kestrel.exe imports xinput1_4, so
//                   Windows loads this one from the exe's folder; it forwards every
//                   call to the system DLL and, only when LARP_BENCH_ROUTE is set,
//                   starts VISE (vise\vise_core.dll).
//   vise\           VISE, the script extender, with the game's native map and the
//                   route plugin (plugins\larp-bench-route.asi), which flies the
//                   camera along LARP_BENCH_ROUTE and writes "bench route: ..." lines
//                   to stderr: Kestrel's log.
// The run plays on a copy of the saves and settings (bench\data), so it never
// touches the player's own.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace KestrelLauncher
{
    internal sealed class BenchRun
    {
        public string DataDir;      // LARP_DATA_DIR for the run
        public string RouteFile;    // LARP_BENCH_ROUTE
        public string ScriptFile;   // LARP_INPUT_SCRIPT: presses A through the menus
        public string LogFile;      // logs\bench.log
        public string RuntimeDir = null; // No benchmark kit is installed by the manual KXR launcher.
        public double RouteSeconds; // how long the route takes once in the world
        public bool Standard;       // the Universal Benchmark's standard settings, not the player's
        public string Upscaler;     // the standard's upscaler for this card: dlss on NVIDIA, fsr elsewhere
    }

    internal sealed class BenchZone
    {
        public int Number; public string Name; public int Frames; public double Seconds;
        public double AverageFps; public double LowFps; public double WorstMs; public double MedianMs = double.NaN; public double P99Ms = double.NaN;
    }

    internal static class Bench
    {
        public const string RouteName = "virage-reference-short";
        private static readonly CultureInfo Inv = CultureInfo.InvariantCulture;

        public static string Root(Store st) { return Path.Combine(st.AppDir, "bench"); }
        public static string Kit(Store st) { return Path.Combine(Root(st), "kit"); }
        public static string ResultsDir(Store st) { return Path.Combine(st.AppDir, "results"); }

        public static bool Available(Store st)
        {
            string k = Kit(st);
            return File.Exists(Path.Combine(k, "route-short.txt")) && File.Exists(Path.Combine(k, "runtime", "xinput1_4.dll")) &&
                   File.Exists(Path.Combine(k, "runtime", "vise", "vise_core.dll")) && File.Exists(Path.Combine(k, "runtime", "vise", "plugins", "larp-bench-route.asi"));
        }

        // ------------------------------------------------------------ the standard run
        // The Universal Benchmark's standard (its max-fps route test, as its launch-kestrel.ps1
        // runs Kestrel): every launcher option at its default, 2560x1440, the upscaler in quality
        // mode (DLSS on NVIDIA, FSR elsewhere), no frame generation, no cap (Kestrel's highest,
        // 240), no V-Sync, no Reflex, no mods; the game's settings all at its own values but the
        // cap, Reflex and soft shadows at the game's own High ("strict retail"). Results compare
        // with other standard runs, on any PC.
        public const string StandardResolution = "2560x1440";
        public const string StandardFrameRate = "240";

        public static string StandardUpscaler(string gpu)
        {
            string g = (gpu ?? "").ToUpperInvariant();
            return g.Contains("NVIDIA") || g.Contains("GEFORCE") || g.Contains("RTX") || g.Contains("GTX") ? "dlss" : "fsr";
        }

        // A launcher option's value in the standard run: the standard's, else the option's default.
        public static string StandardValue(BenchRun run, string key)
        {
            switch (key)
            {
                case "upscaler": return run.Upscaler;
                case "upscaler_mode": return "quality";
                case "resolution": return StandardResolution;
                case "display_mode": return "borderless";
                case "frame_generation": return "off";
                case "fps": return "off";
                case "vsync": case "hdr": case "mods_enabled": return "0";
                case "diag_log": case "diag_frames": case "cpu_profile": return "0";
                case "overrides": return "";
            }
            Opt o;
            return Opts.ByKey.TryGetValue(key, out o) ? o.Default : "";
        }

        // The standard's switches, on top of what the launcher made of the defaults. The last
        // seven are the benchmark's own; Kestrel ignores those it does not have.
        public static void ApplyStandard(System.Collections.Specialized.StringDictionary env)
        {
            env["LARP_FRAME_RATE"] = StandardFrameRate;
            env["LARP_FRAME_GENERATION"] = "off";
            env["LARP_NO_FRAME_GEN"] = "1";
            env["LARP_FG_HUDLESS"] = "0";
            env["LARP_VSYNC"] = "0";
            env["LARP_REFLEX"] = "off";
            env["LARP_FRAME_CAP"] = "off";
            env["LARP_FRAME_PACING"] = "cap";
            env["LARP_LATENT_SYNC"] = "0";
            env["LARP_MAX_REFRESH"] = "0";
            env["LARP_SOFT_SHADOWS_ABOVE_LOW"] = "1";
            env["LARP_RT_SUN_ABOVE_LOW"] = "1";
            env["LARP_RT_ULTRA"] = "off";
        }

        public static string StandardSetup(BenchRun run)
        {
            return "Standard: 2560x1440, " + (run.Upscaler == "dlss" ? "DLSS" : "AMD FSR") + " Quality, no frame generation, uncapped, no V-Sync, no Reflex, game settings at the game's own";
        }

        // The run's folder: a fresh copy of the saves and settings, the route and the pad script.
        // A standard run gets the standard's settings file in place of the player's.
        public static BenchRun Prepare(Store st, bool standard, string gpu, out string error)
        {
            error = null;
            if (!Available(st)) { error = "The benchmark files are missing (bench\\kit). Reinstall the launcher."; return null; }
            string saves = Path.Combine(st.DataGameDir, "saves");
            if (!Directory.Exists(saves) || !Directory.EnumerateFileSystemEntries(saves).Any())
            { error = "The benchmark needs a save that loads into the world. Play once, save, quit, then run it."; return null; }

            string root = Root(st);
            string data = Path.Combine(root, "data");
            try
            {
                if (Directory.Exists(data)) Directory.Delete(data, true);
                string title = Path.Combine(data, Path.GetFileName(st.DataGameDir));
                CopyDir(saves, Path.Combine(title, "saves"));
                string ini = Path.Combine(st.DataGameDir, "settings.ini");
                if (standard)
                    File.WriteAllLines(Path.Combine(title, "settings.ini"), new[] {
                        "; Kestrel launcher: the Universal Benchmark's standard run. Every setting not listed is at the game's own value.",
                        "frame_rate = " + StandardFrameRate,
                        "reflex = off",
                        "shadow_soft_shadows = high" }, Encoding.ASCII);
                else if (File.Exists(ini)) File.Copy(ini, Path.Combine(title, "settings.ini"), true);
                foreach (string f in Directory.GetFiles(st.DataGameDir, "graphics-defaults-*.ini")) File.Copy(f, Path.Combine(title, Path.GetFileName(f)), true);
            }
            catch (Exception ex) { error = "Could not copy the saves for the benchmark: " + ex.Message; return null; }

            var run = new BenchRun();
            run.DataDir = data;
            run.RouteFile = Path.Combine(Kit(st), "route-short.txt");
            run.ScriptFile = Path.Combine(root, "input_script.txt");
            run.LogFile = Path.Combine(st.AppDir, "logs", "bench.log");
            run.RouteSeconds = RouteSeconds(run.RouteFile);
            run.Standard = standard;
            run.Upscaler = StandardUpscaler(gpu);
            // A every 3 s from 8 s to 240 s: through the start prompt and the menus into the save.
            var lines = new List<string>();
            for (double t = 8; t < 240; t += 3) lines.Add(t.ToString("0.0", Inv) + "s press A");
            File.WriteAllLines(run.ScriptFile, lines.ToArray(), Encoding.ASCII);
            Directory.CreateDirectory(Path.GetDirectoryName(run.LogFile));
            if (File.Exists(run.LogFile)) File.Delete(run.LogFile);
            return run;
        }

        // The route's time once in the world: its start, each zone, the settles and holds.
        private static double RouteSeconds(string file)
        {
            double total = 0, settle = 0; int zones = 0;
            try
            {
                foreach (string raw in File.ReadAllLines(file))
                {
                    var p = raw.Trim().Split(' ');
                    double v;
                    if (p.Length >= 2 && p[0] == "start" && double.TryParse(p[1], NumberStyles.Float, Inv, out v)) total += v;
                    else if (p.Length >= 2 && p[0] == "settle" && double.TryParse(p[1], NumberStyles.Float, Inv, out v)) settle = v;
                    else if (p.Length >= 3 && p[0] == "zone" && double.TryParse(p[2], NumberStyles.Float, Inv, out v)) { total += v; zones++; }
                    else if (p.Length >= 2 && p[0] == "hold" && double.TryParse(p[1], NumberStyles.Float, Inv, out v)) total += v;
                }
            }
            catch (IOException) { }
            return total + settle * zones;
        }

        // Puts the kit beside the runtime exe. Refuses when another xinput1_4.dll is already there.
        public static string Install(Store st, string runtimeDir)
        {
            string src = Path.Combine(Kit(st), "runtime");
            string proxy = Path.Combine(runtimeDir, "xinput1_4.dll");
            if (File.Exists(proxy) && !SameFile(proxy, Path.Combine(src, "xinput1_4.dll")))
                return "There is already an xinput1_4.dll beside the Kestrel runtime (" + runtimeDir + "). Move it away to run the benchmark.";
            try
            {
                CopyDir(src, runtimeDir);
                File.WriteAllText(Path.Combine(runtimeDir, "vise", "plugins", "larp-bench-route-label.txt"), "Kestrel launcher" + Environment.NewLine);
            }
            catch (Exception ex) { return "Could not set up the benchmark beside the runtime: " + ex.Message; }
            return null;
        }

        // Takes the kit away again (only files that are the kit's own). Safe to call any time the game is closed.
        public static void Uninstall(Store st, string runtimeDir)
        {
            string src = Path.Combine(Kit(st), "runtime");
            if (!Directory.Exists(src) || !Directory.Exists(runtimeDir)) return;
            try
            {
                string proxy = Path.Combine(runtimeDir, "xinput1_4.dll");
                if (File.Exists(proxy) && SameFile(proxy, Path.Combine(src, "xinput1_4.dll"))) File.Delete(proxy);
                string vise = Path.Combine(runtimeDir, "vise");
                if (Directory.Exists(vise) && File.Exists(Path.Combine(vise, "vise_core.dll")) &&
                    SameFile(Path.Combine(vise, "vise_core.dll"), Path.Combine(src, "vise", "vise_core.dll")))
                {
                    // Keep VISE's own log of the run beside the bench log.
                    string log = Path.Combine(vise, "vise.log");
                    if (File.Exists(log)) File.Copy(log, Path.Combine(st.AppDir, "logs", "bench-vise.log"), true);
                    Directory.Delete(vise, true);
                }
            }
            catch (Exception) { }
        }

        public static void UninstallAll(Store st)
        {
            Uninstall(st, st.BinDir);
            Uninstall(st, Path.Combine(st.BinDir, "OptiScalerRuntime"));
        }

        private static bool SameFile(string a, string b)
        {
            try
            {
                var fa = new FileInfo(a); var fb = new FileInfo(b);
                if (!fa.Exists || !fb.Exists || fa.Length != fb.Length) return false;
                return File.ReadAllBytes(a).SequenceEqual(File.ReadAllBytes(b));
            }
            catch (IOException) { return false; }
        }

        private static void CopyDir(string src, string dst)
        {
            Directory.CreateDirectory(dst);
            foreach (string f in Directory.GetFiles(src)) File.Copy(f, Path.Combine(dst, Path.GetFileName(f)), true);
            foreach (string d in Directory.GetDirectories(src)) CopyDir(d, Path.Combine(dst, Path.GetFileName(d)));
        }

        // ------------------------------------------------------------ reading the log

        private static readonly Regex ZoneRe = new Regex(@"bench route: zone (\d+) (\S+) end: (\d+) frames in ([\d.]+) s, ([\d.]+) fps average, 1% low ([\d.]+) fps, worst frame (\d+) ms(?:, median ([\d.]+) ms, 99th percentile ([\d.]+) ms)?");
        private static readonly Regex StartRe = new Regex(@"^bench route: zone (\d+) (\S+) start$");
        private static readonly Regex EndRe = new Regex(@"bench route: finished: (\d+) zones, (\d+) frames in ([\d.]+) s, ([\d.]+) fps average, 1% low ([\d.]+) fps, worst frame (\d+) ms(?:, median ([\d.]+) ms, 99th percentile ([\d.]+) ms)?");

        public sealed class Progress
        {
            public bool World; public bool Seen; public string Failed;
            public int Current; public string CurrentName;
            public List<BenchZone> Zones = new List<BenchZone>();
            public BenchZone Whole;
        }

        // Reads what the run's log says so far. Called every few seconds; the log stays small.
        public static Progress Read(string logFile)
        {
            var p = new Progress();
            string text;
            try
            {
                using (var f = new FileStream(logFile, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
                using (var r = new StreamReader(f, Encoding.UTF8)) text = r.ReadToEnd();
            }
            catch (IOException) { return p; }
            catch (UnauthorizedAccessException) { return p; }
            foreach (string raw in text.Split('\n'))
            {
                int at = raw.IndexOf("bench route: ", StringComparison.Ordinal);
                if (at < 0) continue;
                string line = Regex.Replace(raw.Substring(at), @"\x1b\[[0-9;]*m", "").TrimEnd('\r');
                p.Seen = true;
                if (line.StartsWith("bench route: the world is shown", StringComparison.Ordinal)) p.World = true;
                var s = StartRe.Match(line);
                if (s.Success) { p.Current = int.Parse(s.Groups[1].Value, Inv); p.CurrentName = s.Groups[2].Value; continue; }
                var m = ZoneRe.Match(line);
                if (m.Success)
                {
                    int n = int.Parse(m.Groups[1].Value, Inv);
                    if (p.Zones.All(z => z.Number != n)) p.Zones.Add(Zone(m, n, m.Groups[2].Value, 3, 4, 5, 6, 7, 8, 9));
                    continue;
                }
                m = EndRe.Match(line);
                if (m.Success) { p.Whole = Zone(m, 0, "whole route", 2, 3, 4, 5, 6, 7, 8); continue; }
                if (line.StartsWith("bench route: FAILED: ", StringComparison.Ordinal) || line.StartsWith("bench route: STOPPED: ", StringComparison.Ordinal))
                    p.Failed = line.Substring(line.IndexOf(':', 13) + 1).Trim();
            }
            return p;
        }

        private static BenchZone Zone(Match m, int number, string name, int frames, int secs, int avg, int low, int worst, int median, int p99)
        {
            Func<int, double> D = g => m.Groups[g].Success ? double.Parse(m.Groups[g].Value, Inv) : double.NaN;
            return new BenchZone {
                Number = number, Name = name, Frames = (int)D(frames), Seconds = D(secs), AverageFps = D(avg),
                LowFps = D(low), WorstMs = D(worst), MedianMs = D(median), P99Ms = D(p99) };
        }

        // ------------------------------------------------------------ results

        public static string N(double x, string f = "0.0") { return double.IsNaN(x) ? "n/a" : x.ToString(f, Inv); }

        // Writes results\bench-<date>.txt and adds a line to results\bench.csv. Returns the text file.
        public static string Save(Store st, Progress p, string gpu, string setup)
        {
            string dir = ResultsDir(st);
            Directory.CreateDirectory(dir);
            DateTime now = DateTime.Now;
            string file = Path.Combine(dir, "bench-" + now.ToString("yyyyMMdd-HHmmss", Inv) + ".txt");
            var sb = new StringBuilder();
            sb.AppendLine("Kestrel benchmark  " + now.ToString("yyyy-MM-dd HH:mm", Inv));
            sb.AppendLine("Route     " + RouteName + " (larp Universal Benchmark Tool short route)");
            sb.AppendLine("GPU       " + gpu);
            sb.AppendLine("Settings  " + setup);
            sb.AppendLine();
            sb.AppendLine(string.Format(Inv, "{0,-14} {1,8} {2,12} {3,10} {4,10} {5,12}", "Zone", "Seconds", "Average fps", "1% low", "99th pct", "Worst frame"));
            foreach (var z in p.Zones.Concat(new[] { p.Whole }))
                sb.AppendLine(string.Format(Inv, "{0,-14} {1,8} {2,12} {3,10} {4,10} {5,12}", z.Name, N(z.Seconds, "0"), N(z.AverageFps), N(z.LowFps),
                    double.IsNaN(z.P99Ms) ? "n/a" : N(z.P99Ms) + " ms", N(z.WorstMs, "0") + " ms"));
            File.WriteAllText(file, sb.ToString(), Encoding.UTF8);

            string csv = Path.Combine(dir, "bench.csv");
            bool head = !File.Exists(csv);
            Func<string, string> Q = s => "\"" + (s ?? "").Replace("\"", "\"\"") + "\"";
            using (var w = new StreamWriter(csv, true, Encoding.UTF8))
            {
                if (head) w.WriteLine("date,route,gpu,settings,average_fps,low_1pct_fps,p99_ms,worst_ms");
                w.WriteLine(string.Join(",", new[] { Q(now.ToString("yyyy-MM-dd HH:mm", Inv)), Q(RouteName), Q(gpu), Q(setup),
                    N(p.Whole.AverageFps), N(p.Whole.LowFps), N(p.Whole.P99Ms), N(p.Whole.WorstMs, "0") }));
            }
            return file;
        }

        // The last few runs, newest first, for the Settings page.
        public static List<Dictionary<string, object>> History(Store st, int count)
        {
            var list = new List<Dictionary<string, object>>();
            string csv = Path.Combine(ResultsDir(st), "bench.csv");
            if (!File.Exists(csv)) return list;
            try
            {
                foreach (string line in File.ReadAllLines(csv).Skip(1).Reverse().Take(count))
                {
                    var c = SplitCsv(line);
                    if (c.Count < 8) continue;
                    list.Add(new Dictionary<string, object> { { "date", c[0] }, { "gpu", c[2] }, { "settings", c[3] }, { "avg", c[4] }, { "low", c[5] }, { "p99", c[6] } });
                }
            }
            catch (IOException) { }
            return list;
        }

        private static List<string> SplitCsv(string line)
        {
            var o = new List<string>(); var cur = new StringBuilder(); bool q = false;
            for (int i = 0; i < line.Length; i++)
            {
                char ch = line[i];
                if (q) { if (ch == '"') { if (i + 1 < line.Length && line[i + 1] == '"') { cur.Append('"'); i++; } else q = false; } else cur.Append(ch); }
                else if (ch == '"') q = true;
                else if (ch == ',') { o.Add(cur.ToString()); cur.Clear(); }
                else cur.Append(ch);
            }
            o.Add(cur.ToString());
            return o;
        }
    }
}
