// Starting the game: the launch variables (as the classic launcher sets them)
// and a process that writes its own output to logs\play.log, so the launcher
// can close the moment the game is up.
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using Microsoft.Win32.SafeHandles;

namespace KestrelLauncher
{
    internal sealed class LaunchResult
    {
        public Process Process;
        public string Error;
    }

    internal static class Launch
    {
        public static string UpscalerScaleValue(string mode)
        {
            string m = (mode ?? "").Trim().ToLowerInvariant();
            if (m == "native") return "1.0";
            if (m == "ultra quality") return "0.77";
            if (m == "quality") return "0.6667";
            if (m == "balanced") return "0.58";
            if (m == "performance") return "0.5";
            if (m == "ultra performance") return "0.3333";
            return mode;
        }

        // Use the same profile as the manual fork. Never fall back to Kestrel,
        // the stock KXR binary or their cache folders.
        internal static System.Collections.Specialized.StringDictionary EnvironmentFor(Store st, bool preloadOnly)
        {
            var env = new System.Collections.Specialized.StringDictionary();
            foreach (System.Collections.DictionaryEntry e in Environment.GetEnvironmentVariables())
            {
                var k = (string)e.Key;
                if (!Regex.IsMatch(k, "^(LARP|KESTREL|KXR37|KXR|THANOS|FOOLERY)_", RegexOptions.IgnoreCase)) env[k] = (string)e.Value;
            }
            foreach (string line in File.ReadAllLines(Path.Combine(st.AppDir, "runtime.env")))
            {
                int at = line.IndexOf('=');
                if (at <= 0) continue;
                string key = line.Substring(0, at);
                if (key.StartsWith("LARP_AFMF", StringComparison.OrdinalIgnoreCase)
                    || key.StartsWith("LARP_KXR_FG", StringComparison.OrdinalIgnoreCase)
                    || key.StartsWith("LARP_KXR_FLOW", StringComparison.OrdinalIgnoreCase)) continue;
                if (key.StartsWith("LARP_", StringComparison.Ordinal))
                    env[key] = line.Substring(at + 1);
            }
            string cache = CacheStorage.Current(st.AppDir);
            env["LARP_BUILD_NAME"] = Brand.Name + " " + Brand.Version;
            env["LARP_SHADER_REPLACE"] = Path.Combine(st.BinDir, "shader-replace");
            env["LARP_DEFER_LISTS"] = st.Get("draw_threads") == "helpers" ? "1" : "auto";
            env["KXR37_BUFFER_SUBMIT"] = "1";
            env["KXR37_GAMEPLAY_START"] = "1";
            env["KXR37_RECYCLE_CLEAN"] = "1";
            // Streaming spikes: share the buffer view pass between threads, each slot once.
            env["KXR37_PARALLEL_SWEEP"] = "1";
            env["KXR37_SWEEP_ONCE"] = "1";
            // Experimental: keep what did not change of that pass from frame to frame,
            // and look at new buffer views before the frame waits for it.
            if (!preloadOnly && st.Get("buffer_reuse") == "1") {
                env["KXR37_HEAP_REUSE"] = "1";
                env["KXR37_HEAP_EARLY"] = "1";
            }
            // Experimental. Shader compiling needs it too: the shaders kept are made with it.
            env["LARP_STRICT_SIGNATURES"] = st.Get("strict_shaders") == "1" ? "1" : "0";
            env["LARP_UPLOAD_POOL"] = "1";
            env["LARP_WDDM_BATCH"] = "1";
            env["KXR37_GPU_DETILE"] = "adaptive";
            env["LARP_HITCHES"] = "0";
            env["LARP_DATA_DIR"] = Path.Combine(st.AppDir, "data");
            env["LARP_FSR_PATH"] = Path.Combine(st.BinDir, "fsr");
            if (st.Get("upscaler") == "dlss") env["LARP_DLSS_PATH"] = Path.Combine(st.BinDir, "dlss");
            env["LARP_KEEP_GRAPHICS_PIPELINES"] = "1";
            env["LARP_PRELOAD_THREADS"] = st.Get("preload_threads");
            env["LARP_DISPLAY_MODE"] = st.Get("display_mode");
            // These legacy defaults must not override the game's own controls.
            foreach (var key in new[] { "LARP_FRAME_CAP", "LARP_VSYNC", "LARP_REFLEX", "LARP_ANTILAG2",
                "LARP_CVV", "LARP_FIRST_PERSON", "LARP_HUD_PLACEMENT", "LARP_HUD_SCALE",
                "LARP_TEXTURE_DETAIL", "LARP_EXPOSURE", "LARP_SHARPENING", "LARP_PERF_OVERLAY",
                "LARP_ANISO_16", "LARP_HAIR_TILE_SHADOWS", "LARP_TEXTURE_BIAS" }) env.Remove(key);
            env["LARP_FRAME_RATE"] = st.LaunchFrameRate;
            if (st.Get("resolution") == "Title Default") env.Remove("LARP_RESOLUTION");
            else env["LARP_RESOLUTION"] = st.Get("resolution");
            env.Remove("LARP_FRAME_GENERATION");
            env.Remove("LARP_UPSCALER");
            if (st.Get("upscaler") != Opts.InGame) env["LARP_UPSCALER"] = st.Get("upscaler");
            ConfigureRendering(env, st.Get);
            // Allocate reflection targets only on game startup, never during pipeline preparation.
            env.Remove("KXR_REFLECTION_LAYERS");
            env["KXR_REFLECTIONS"] = !preloadOnly && st.Get("allow_rt") == "1" ? "1" : "0";
            if (env["KXR_REFLECTIONS"] == "1") {
                string layers = String.Join(",", Array.ConvertAll(Store.ReflectionLayers, k => st.Get(k)));
                if (layers != "auto,auto,auto") env["KXR_REFLECTION_LAYERS"] = layers;
            }
            // Select by generator so F10 can still toggle Off / 2x live.
            env.Remove("LARP_XESS_FG");
            env.Remove("LARP_XESS_PATH");
            env.Remove("LARP_XEFG_UI");
            if (env["LARP_FRAME_GENERATOR"] == "xess") {
                if (preloadOnly) {
                    env["LARP_FRAME_GENERATOR"] = "fsr";
                    env["LARP_FRAME_GENERATION"] = "off";
                } else {
                    env["LARP_FRAME_GENERATOR"] = "xess";
                    env["LARP_XESS_PATH"] = Path.Combine(st.BinDir, "xess");
                    env["LARP_XEFG_UI"] = "compose";
                    env.Remove("LARP_FG_ASYNC");
                }
            }
            env.Remove("LARP_MVFG_TARGET_FPS");
            env.Remove("LARP_MVFG_AUTO_STRENGTH");
            env.Remove("LARP_SATURATION");
            env.Remove("LARP_FILM_GRAIN");
            // These effects are selected before rendering, including during preparation.
            env.Remove("LARP_VIGNETTE");
            env.Remove("LARP_DOF");
            env.Remove("LARP_HEAT_HAZE");
            if (st.Get("vignette") != Opts.InGame) env["LARP_VIGNETTE"] = st.Get("vignette");
            if (st.Get("depth_of_field") != Opts.InGame) env["LARP_DOF"] = st.Get("depth_of_field");
            if (st.Get("heat_haze") != Opts.InGame) env["LARP_HEAT_HAZE"] = st.Get("heat_haze");
            bool optiFsr = !preloadOnly && st.Get("upscaler") == "optiscaler" && st.Get("frame_generation") == "2x";
            if (optiFsr) {
                env.Remove("LARP_NO_FRAME_GEN");
                env["LARP_FRAME_GENERATOR"] = "fsr";
                env["LARP_FRAME_GENERATION"] = "2x";
            }
            if (!preloadOnly && (st.Get("upscaler") != "optiscaler" || optiFsr)) {
                if (st.Get("saturation") != Opts.InGame) env["LARP_SATURATION"] = st.Get("saturation");
                env["LARP_FILM_GRAIN"] = st.Get("film_grain");
                string target = st.Get("mvfg_target");
                string generator = env["LARP_FRAME_GENERATOR"], multiplier = env["LARP_FRAME_GENERATION"];
                if (target != "off" && (generator == null || multiplier == null)) {
                    var game = st.InheritedValues();
                    if (generator == null) game.TryGetValue("frame_generator", out generator);
                    if (multiplier == null) game.TryGetValue("frame_generation", out multiplier);
                }
                if (target != "off" && Opts.Get("mvfg_target").Choices.Any(c => c.Value == target)
                    && ((generator == "mvfg" && new[] { "2x", "3x", "4x" }.Contains(multiplier))
                        || ((generator == "fsr" || generator == "xess") && multiplier == "2x"))) {
                    env["LARP_MVFG_TARGET_FPS"] = target;
                    // The swap chain queue is selected once, at startup.
                    // Leave fixed generation and other backends untouched.
                    if (generator != "xess" && !env.ContainsKey("LARP_FG_ASYNC")) env["LARP_FG_ASYNC"] = "1";
                    if (generator == "mvfg" && multiplier == "2x" && st.Get("mvfg_strength") == "1")
                        env["LARP_MVFG_AUTO_STRENGTH"] = "1";
                }
            }
            if (st.Get("upscaler") == "optiscaler") {
                if (preloadOnly) {
                    env.Remove("KESTREL_SR");
                    env.Remove("KESTREL_XESS_QUALITY");
                }
            } else if (st.Get("frame_generation") == "off") {
                env.Remove("LARP_NO_FRAME_GEN");
            }
            if (st.Get("hdr") == "1") ConfigureHdr(env, true, st.Get("hdr_paper_white"), st.Get("hdr_peak"));
            env["LARP_RENODX"] = st.Get("hdr") == "1" && st.Get("renodx") == "1" ? "1" : "0";
            Action<string, string> option = (k, name) => {
                var value = st.Get(k);
                if (!String.IsNullOrEmpty(value) && value != Opts.InGame) env["LARP_" + name] = value;
            };
            option("texture_detail", "TEXTURE_DETAIL");
            option("exposure", "EXPOSURE");
            // F9 cycles Off, Small, Full during this session only.
            env["LARP_PERF_OVERLAY"] = "0";
            option("texture_bias", "TEXTURE_BIAS");
            env.Remove("LARP_ANISO_LEVEL");
            string aniso = st.Get("aniso_16");
            if (aniso == "1") env["LARP_ANISO_16"] = "1";
            else if (aniso == "2" || aniso == "4" || aniso == "8") env["LARP_ANISO_LEVEL"] = aniso;
            option("tree_mesh_range", "TREE_LOD_SCALE");
            option("sun_atlas", "SUN_SHADOW_QUALITY");
            if (st.Get("base_quality_profile") != "default") option("base_quality_profile", "CONSOLE_PRESET");
            else env.Remove("LARP_CONSOLE_PRESET");
            option("phone_exposure", "PHONE_EXPOSURE_FIX");
            option("ds_speaker", "DS_SPEAKER");
            option("ds_touchpad", "DS_TOUCHPAD");
            option("hair_shadows", "HAIR_TILE_SHADOWS");
            if (st.Get("controls") != "auto") option("controls", "CONTROLS");
            option("prompts", "PROMPTS");
            Mods.Sort(st);
            if (st.Get("mods_enabled") != "1") env["LARP_NO_MODS"] = "1";
            env["LARP_CAR_LOGOS"] = st.Get("car_logos") == "0" ? "0" : "1";
            env["LARP_CAR_LOGOS_FILE"] = Path.Combine(st.BinDir, "logos.bin");
            // The 3D badges and names. The runtime makes them from the game's files at the first start.
            env["LARP_CAR_MODELS_FILE"] = Path.Combine(st.BinDir, "cars.bin");
            env["KXR_DISCORD"] = st.Get("discord") == "0" ? "0" : "1";
            if (st.Get("sharpening") != Opts.InGame) env["LARP_SHARPENING"] = st.Get("sharpening");
            env["LARP_NEURAL_RENDERING"] = preloadOnly || !st.NeuralFiles ? "off" : st.Get("neural_rendering");
            env.Remove("LARP_PRELOAD");
            if (preloadOnly) env["LARP_PRELOAD"] = "1";
            if (preloadOnly) env["LARP_LOG"] = "info";
            env["LARP_CACHE_DIR"] = cache;
            env["LARP_PIPELINE_CACHE_DIR"] = Path.Combine(cache, "pipelines");
            return env;
        }

        internal static void VerifyXeSS(string folder)
        {
            foreach (var part in new[] {
                new[] { "libxess_fg.dll", "EC5E0C65E075570C6EDE72618BB666D0BE0C2E10B2EA9762C0FE8CB8E375AB27" },
                new[] { "libxell.dll", "D2030DCD694FDA8F2EC7E044B13E6DB8F0B56D4BA9113A5EFAD334E3F3DED8C7" }
            }) {
                string path = Path.Combine(folder, part[0]);
                if (!File.Exists(path) || RuntimeDigest(path) != part[1])
                    throw new IOException("Missing or unexpected XeSS component " + part[0] + ". Restore the bundled bin\\xess folder or choose another frame generator.");
            }
        }

        internal static string RuntimeDigest(string path)
        {
            using (var sha = System.Security.Cryptography.SHA256.Create())
            using (var stream = File.OpenRead(path))
                return BitConverter.ToString(sha.ComputeHash(stream)).Replace("-", "");
        }

        internal static void VerifyRuntime(string path)
        {
            if (!File.Exists(path) || RuntimeDigest(path) != Brand.RuntimeHash)
                throw new IOException("KXR could not verify the runtime. Reinstall KXR to repair it.");
        }

        public static LaunchResult Start(Store st, bool preloadOnly, BenchRun bench = null)
        {
            var r = new LaunchResult();
            if (bench != null) { r.Error = "The KXR preload fork is for manual play."; return r; }
            if (!st.RuntimeOk || !st.GameFolderOk()) { r.Error = "Check your KXR executable and game folder."; return r; }
            try
            {
                VerifyRuntime(st.RuntimeExe);
                string repaired = Portable.RepairDirect3D(st.AppDir);
                CacheStorage.Prepare(st.AppDir);
                if (!preloadOnly) {
                    st.ReadF10();
                    st.SyncGameGraphics();
                    st.EnsureGlobalIllumination();
                    if (st.ResolveSettings(null)) st.Save();
                    st.WriteEasyMenu();
                }
                var env = EnvironmentFor(st, preloadOnly);
                if (env["LARP_FRAME_GENERATOR"] == "xess") VerifyXeSS(env["LARP_XESS_PATH"]);
                string runtime = Opti.Prepare(st, preloadOnly);
                string console = st.Get("console").Contains("Series S") ? "series-s" : "series-x";
                string args = "run \"" + Path.Combine(st.GameDir, Brand.TitleExe) + "\" --execute --console " + console + " -- -skipToIIS";
                var header = DateTime.Now.ToString("s") + " KXR " + Brand.Version + " " + runtime + Environment.NewLine +
                    "Cache " + env["LARP_CACHE_DIR"] + Environment.NewLine + repaired;
                if (env["LARP_FRAME_GENERATOR"] == "xess")
                    header += "XeSS FG requested, XeLL + HUD composition, SDK pacing" + Environment.NewLine;
                if (env.ContainsKey("LARP_MVFG_TARGET_FPS"))
                    header += (env["LARP_FRAME_GENERATOR"] == "fsr" ? "FSR" : env["LARP_FRAME_GENERATOR"] == "xess" ? "XeSS experimental" : "MVFG") + " target " + env["LARP_MVFG_TARGET_FPS"] + " FPS, variable strength " +
                        (env.ContainsKey("LARP_MVFG_AUTO_STRENGTH") ? "on" : "off") +
                        ", separate presentation queue requested " + (env["LARP_FG_ASYNC"] == "1" ? "yes" : "no") + Environment.NewLine;
                if (runtime == st.OptiRuntimeExe)
                    header += "OptiScaler upscaling, XeSS input, frame generation " +
                        (env["LARP_FRAME_GENERATION"] == "2x" ? "FSR 2x" : "off") + Environment.NewLine;
                if (env.ContainsKey("LARP_FSR_VERSION"))
                    header += "Requested FSR upscaling " + env["LARP_FSR_VERSION"] + " (Auto if unavailable)" + Environment.NewLine;
                r.Process = Spawn(runtime, args, st.AppDir, env, st.LogFile, header, false);
            }
            catch (Exception ex) { r.Error = "KXR could not start. " + ex.Message; }
            return r;
        }

        private static void ConfigureRendering(System.Collections.Specialized.StringDictionary env, Func<string, string> Get)
        {
            string quality = Get("upscaler_mode");
            env.Remove("LARP_UPSCALER_SCALE");
            if (!string.IsNullOrEmpty(quality) && quality != Opts.InGame) env["LARP_UPSCALER_SCALE"] = UpscalerScaleValue(quality);
            ConfigureSuperResolution(env, Get("upscaler"), quality);
            ConfigureNative(env, Get("upscaler"));
            string count = Get("frame_generation");
            bool off = count == "off" || Get("upscaler") == "off" || Get("upscaler") == "game" || Get("upscaler") == "optiscaler";
            env.Remove("LARP_FRAME_GENERATOR");
            env.Remove("LARP_FRAME_GENERATION");
            env.Remove("LARP_NO_FRAME_GEN");
            // Capture is gated by live frame generation in the runtime. Arm it
            // even when starting with FG off so F10 can enable it later.
            env["LARP_FG_HUDLESS"] = "1";
            if (off) { env["LARP_FRAME_GENERATION"] = "off"; env["LARP_NO_FRAME_GEN"] = "1"; }
            else
            {
                if (count != Opts.InGame) env["LARP_FRAME_GENERATION"] = count;
                var generator = Get("frame_generator");
                env["LARP_FRAME_GENERATOR"] = generator == "xess" || generator == "mvfg" ? generator : "fsr";
            }
        }

        private static void ConfigureSuperResolution(System.Collections.Specialized.StringDictionary env, string mode, string quality)
        {
            env.Remove("KESTREL_SR");
            env.Remove("KESTREL_XESS_QUALITY");
            env.Remove("LARP_FSR_VERSION");
            // N7 matches a version prefix against the actual adapter's providers.
            // Unavailable versions leave FidelityFX's automatic selection intact.
            if (mode == "fsr31" || mode == "fsr41") {
                env["LARP_UPSCALER"] = "fsr";
                env["LARP_FSR_VERSION"] = mode == "fsr41" ? "4.1" : "3.1";
                return;
            }
            if (mode != "xess" && mode != "optiscaler") return;
            env["LARP_UPSCALER"] = "fsr"; // keeps the FidelityFX resource bridge and fallback
            env["KESTREL_SR"] = mode;
            string[] modes = { "ultra performance", "performance", "balanced", "quality", "ultra quality", "", "native" };
            int index = Array.IndexOf(modes, quality);
            if (index < 0 || index == 5) index = 3;
            env["KESTREL_XESS_QUALITY"] = (100 + index).ToString(System.Globalization.CultureInfo.InvariantCulture);
            env["LARP_UPSCALER_SCALE"] = UpscalerScaleValue(modes[index]);
        }

        private static void ConfigureHdr(System.Collections.Specialized.StringDictionary env, bool enabled, string paper, string peak)
        {
            foreach (string prefix in new[] { "LARP_HDR", "DARNER_HDR" })
            {
                env.Remove(prefix); env.Remove(prefix + "_PAPER_WHITE"); env.Remove(prefix + "_MAX_NITS");
            }
            if (!enabled) return;
            env["LARP_HDR"] = "1";
            int n;
            if (int.TryParse(paper, out n) && n >= 80 && n <= 500) env["LARP_HDR_PAPER_WHITE"] = n.ToString(System.Globalization.CultureInfo.InvariantCulture);
            if (int.TryParse(peak, out n) && n >= 200 && n <= 10000) env["LARP_HDR_MAX_NITS"] = n.ToString(System.Globalization.CultureInfo.InvariantCulture);
        }

        private static void ConfigureNative(System.Collections.Specialized.StringDictionary env, string mode)
        {
            env.Remove("KESTREL_TITLE_SCALE");
            env.Remove("KESTREL_TITLE_TAA");
            if (mode != "off" && mode != "game") return;
            env["LARP_UPSCALER"] = "off";
            env["LARP_UPSCALER_SCALE"] = mode == "game" ? "0.6667" : "1.0";
            env["KESTREL_TITLE_SCALE"] = mode == "game" ? "2/3" : "1/1";
            env["LARP_FRAME_GENERATION"] = "off";
            env["LARP_NO_FRAME_GEN"] = "1";
        }

        // ---------------------------------------------------------------- CreateProcess with output to a file

        [StructLayout(LayoutKind.Sequential)]
        private struct SECURITY_ATTRIBUTES { public int nLength; public IntPtr lpSecurityDescriptor; public bool bInheritHandle; }

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        private struct STARTUPINFO
        {
            public int cb; public string lpReserved, lpDesktop, lpTitle;
            public int dwX, dwY, dwXSize, dwYSize, dwXCountChars, dwYCountChars, dwFillAttribute, dwFlags;
            public short wShowWindow, cbReserved2; public IntPtr lpReserved2, hStdInput, hStdOutput, hStdError;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct PROCESS_INFORMATION { public IntPtr hProcess, hThread; public int dwProcessId, dwThreadId; }

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern SafeFileHandle CreateFile(string name, uint access, uint share, ref SECURITY_ATTRIBUTES sa, uint disposition, uint flags, IntPtr template);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool CreateProcess(string app, StringBuilder cmd, IntPtr pa, IntPtr ta, bool inherit, uint flags,
            IntPtr env, string dir, ref STARTUPINFO si, out PROCESS_INFORMATION pi);

        [DllImport("kernel32.dll")] private static extern bool CloseHandle(IntPtr h);

        private static Process Spawn(string exe, string args, string dir, System.Collections.Specialized.StringDictionary env,
            string logFile, string header, bool highPriority)
        {
            Directory.CreateDirectory(Path.GetDirectoryName(logFile));
            File.WriteAllText(logFile, header, new UTF8Encoding(false));
            var sa = new SECURITY_ATTRIBUTES { nLength = Marshal.SizeOf(typeof(SECURITY_ATTRIBUTES)), bInheritHandle = true };
            const uint FILE_APPEND_DATA = 4, SHARE_ALL = 7, OPEN_EXISTING = 3, NORMAL = 0x80;
            using (var log = CreateFile(logFile, FILE_APPEND_DATA, SHARE_ALL, ref sa, OPEN_EXISTING, NORMAL, IntPtr.Zero))
            using (var nul = CreateFile("NUL", 0x80000000, SHARE_ALL, ref sa, OPEN_EXISTING, NORMAL, IntPtr.Zero))
            {
                if (log.IsInvalid) throw new Win32Exception(Marshal.GetLastWin32Error(), "cannot open logs\\play.log");
                var block = new StringBuilder();
                var keys = env.Keys.Cast<string>().OrderBy(k => k, StringComparer.OrdinalIgnoreCase);
                foreach (string k in keys)
                {
                    // StringDictionary lower-cases its keys; Windows variables are case-insensitive.
                    string v = env[k];
                    if (v == null) continue;
                    block.Append(k.StartsWith("larp_", StringComparison.Ordinal) || k.StartsWith("kestrel_", StringComparison.Ordinal) ||
                        k.StartsWith("kxr37_", StringComparison.Ordinal) || k.StartsWith("kxr_", StringComparison.Ordinal) ? k.ToUpperInvariant() : k)
                         .Append('=').Append(v).Append('\0');
                }
                block.Append('\0');
                IntPtr envPtr = Marshal.StringToHGlobalUni(block.ToString());
                try
                {
                    var si = new STARTUPINFO { cb = Marshal.SizeOf(typeof(STARTUPINFO)), dwFlags = 0x100 /* USESTDHANDLES */,
                        hStdInput = nul.DangerousGetHandle(), hStdOutput = log.DangerousGetHandle(), hStdError = log.DangerousGetHandle() };
                    const uint CREATE_UNICODE_ENVIRONMENT = 0x400, CREATE_NO_WINDOW = 0x08000000, HIGH_PRIORITY_CLASS = 0x80;
                    uint flags = CREATE_UNICODE_ENVIRONMENT | CREATE_NO_WINDOW | (highPriority ? HIGH_PRIORITY_CLASS : 0);
                    var cmd = new StringBuilder("\"" + exe + "\" " + args);
                    PROCESS_INFORMATION pi;
                    if (!CreateProcess(exe, cmd, IntPtr.Zero, IntPtr.Zero, true, flags, envPtr, dir, ref si, out pi))
                        throw new Win32Exception(Marshal.GetLastWin32Error());
                    CloseHandle(pi.hThread);
                    try
                    {
                        // Open the Process's own handle while ours keeps the process object alive.
                        var p = Process.GetProcessById(pi.dwProcessId);
                        IntPtr own = p.Handle;
                        return own != IntPtr.Zero ? p : null;
                    }
                    catch (ArgumentException) { return null; } // already gone: the log says why
                    finally { CloseHandle(pi.hProcess); }
                }
                finally { Marshal.FreeHGlobal(envPtr); }
            }
        }
    }
}
