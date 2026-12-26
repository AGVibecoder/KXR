// Settings store, presets and the game's own settings.ini.
// The file formats and preset values match the classic launcher, so both
// launchers can be used on the same install and switch freely.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace KestrelLauncher
{
    internal sealed partial class Store
    {
        public readonly string AppDir, BinDir, RuntimeExe, SettingsIni, GameDirTxt, OptionsIni, LogFile, GameIni, DataGameDir, PresetsDir;
        private readonly Dictionary<string, string> _s = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        private readonly Dictionary<string, string> _defaultsX = new Dictionary<string, string>();
        private readonly Dictionary<string, string> _defaultsS = new Dictionary<string, string>();
        public bool FirstRun;

        public Store(string appDir)
        {
            AppDir = appDir;
            BinDir = Path.Combine(appDir, "bin");
            RuntimeExe = Path.Combine(BinDir, Brand.Exe);
            SettingsIni = Path.Combine(appDir, "launcher-settings.ini");
            GameDirTxt = Path.Combine(appDir, "game-dir.txt");
            OptionsIni = Path.Combine(appDir, "options.ini");
            LogFile = Path.Combine(appDir, "logs", "play.log");
            DataGameDir = Path.Combine(appDir, "data", "7952987A");
            GameIni = Path.Combine(DataGameDir, "settings.ini");
            PresetsDir = Path.Combine(appDir, "presets");
        }

        public void Load(int screenW, int screenH)
        {
            FirstRun = !File.Exists(SettingsIni);
            // A new install starts on Recommended. A folder that has game settings keeps them.
            bool fresh = FirstRun && !File.Exists(GameIni);
            if (FirstRun)
            {
                string res = screenW + "x" + screenH;
                if (Opts.ByKey["resolution"].Choices.Any(c => c.Value == res)) _s["resolution"] = res;
            }
            LoadSettings();
            ReadF10();
            LoadGraphicsDefaults();
            if (fresh) ApplyRecommended();
            if (ResolveSettings(null) | MoveToFsr41()) Save();
        }

        // The presets named FSR Auto before they named FSR 4.1: move a player who is on one,
        // once, so that Auto can still be chosen after.
        private bool MoveToFsr41()
        {
            if (Get("ui_fsr41_base") == "1") return false;
            _s["ui_fsr41_base"] = "1";
            if (Get("upscaler") != "fsr") return true;
            _s["upscaler"] = "fsr41";
            if (!RecommendedActive() && !HighFpsActive()) _s["upscaler"] = "fsr";
            return true;
        }

        // After a game session: read what the game saved and the defaults it captured.
        public void ReloadGame()
        {
            LoadGraphicsDefaults();
            SyncGameGraphics();
            ReadF10();
            ResolveSettings(null);
            Save();
        }

        // ---------------------------------------------------------------- values

        public string Get(string key)
        {
            string v;
            if (_s.TryGetValue(key, out v)) return v;
            if (key.StartsWith("ui_f10_", StringComparison.Ordinal)) return "0";
            Opt o;
            return Opts.ByKey.TryGetValue(key, out o) ? o.Default : "";
        }

        public void Set(string key, string value)
        {
            AutoChanges = "";
            if (AllMenuKeys.Contains(key)) {
                if (value == "@f10") {
                    _s["ui_f10_" + key] = "1";
                    Save();
                    return;
                }
                _s.Remove("ui_f10_" + key);
            }
            Opt o;
            if (key == "game_dir") value = NormalizeGameDir(value);
            else if (Opts.ByKey.TryGetValue(key, out o) && o.Kind != Kind.Text && o.Kind != Kind.Folder) value = Normalize(o, value);
            var field = GameSettingMap.FirstOrDefault(pair => pair[0] == key);
            if (field != null)
            {
                UpdateGameSettingsIni(new[] { new[] { field[1], value == Opts.InGame ? "default" : value } });
                SyncGameGraphics();
            }
            else if (key == "light_rt" || key == "high_fps_detail")
            {
                var group = key == "light_rt" ? HighFpsGameIni : HighFpsDetailGameIni;
                var fields = SwitchFields(key, group, value == "1");
                if (fields.Length > 0) UpdateGameSettingsIni(fields);
                SyncGameGraphics();
            }
            else _s[key] = value ?? "";
            ResolveSettings(key);
            Save();
        }

        public Dictionary<string, string> Snapshot()
        {
            var d = new Dictionary<string, string>();
            foreach (var k in Opts.ByKey.Keys) d[k] = MenuValue(k);
            d["setup_done"] = Get("setup_done");
            foreach (var k in _s.Keys) if (k.StartsWith("ui_", StringComparison.OrdinalIgnoreCase)) d[k] = _s[k];
            return d;
        }

        // Existing presets and native rendering rules still use these internally.
        // Present one Game default row across setup, Easy, Advanced and the game.
        private static bool LegacyScale(string key, string value)
        {
            return key == "upscaler" && (value == "game" || value == "off");
        }

        private string MenuValue(string key)
        {
            string value = Get(key);
            return LegacyScale(key, value) ? Opts.InGame : value;
        }

        private static string Normalize(Opt o, string v)
        {
            if (o.Choices == null || o.Choices.Length == 0) return v;
            string t = (v ?? "").Trim();
            if (LegacyScale(o.Key, t.ToLowerInvariant())) return t.ToLowerInvariant();
            string head = t;
            int p = t.IndexOf(" (", StringComparison.Ordinal);
            if (p > 0 && t != Opts.InGame) head = t.Substring(0, p);
            foreach (var c in o.Choices)
            {
                if (string.Equals(c.Value, t, StringComparison.OrdinalIgnoreCase)) return c.Value;
                if (string.Equals(c.Value, head, StringComparison.OrdinalIgnoreCase)) return c.Value;
                if (string.Equals(c.Label, t, StringComparison.OrdinalIgnoreCase)) return c.Value;
            }
            return o.Default;
        }

        public static string NormalizeGameDir(string raw)
        {
            string s = (raw ?? "").Trim().Trim('"');
            if (s.EndsWith(".exe", StringComparison.OrdinalIgnoreCase))
            {
                string parent = Path.GetDirectoryName(s);
                if (!string.IsNullOrEmpty(parent)) return parent;
            }
            return s;
        }

        private static bool LabKey(string raw)
        {
            string key = raw.ToLowerInvariant();
            if (key.StartsWith("ui_f10_", StringComparison.Ordinal)) key = key.Substring(7);
            return key == "hudless_fg" || key == "flow_target" || key == "flow_sync" || key == "afmf" || key.StartsWith("afmf_")
                || key == "kxr_fg" || key.StartsWith("kxr_fg_") || key.StartsWith("kxr_flow");
        }

        // Kestrel options that never reached this runtime. Old profiles and presets still list them.
        private static readonly HashSet<string> Retired = new HashSet<string> {
            "title_taa", "vsync", "hud_edge", "hud_bottom", "contrast", "low_latency",
            "weather_recovery", "neural", "neural_card", "neural_sync", "neural_style", "neural_strength",
            "neural_preset", "neural_follow", "chunks", "chunks_active", "chunks_release", "chunks_lead",
            "tex_links", "midlayer_budget", "vram_line", "shader_d2", "fixed_state_cache", "host_ia_cache",
            "delta_root_constants", "empty_work_skip", "entry_cache", "upload_pool", "wddm_batch",
            "dma_copy_coalesce", "compute_chain", "compute_chain_tex", "barrier_coalesce", "sync_after_compute",
            "narrow_indirect", "scoped_copy_barrier", "deep_barriers", "copy_batch_barriers",
            "opt_barrier_dedup", "opt_draw_fast", "opt_gpu_upload_staging", "kestrel_rt_sites",
            "larp_texture_at_cache", "larp_copy_memo", "larp_descriptor_stripes", "rt_narrow_barriers",
            "rt_parallel_blas", "smart_split", "chunks_atlas", "tex_atlas", "chunks_max", "pipeline_wait",
            "native_f16", "fast_permute", "shader_loop_exit", "shader_join_edges", "one_queue", "stream_budget",
            "direct_mouse", "mouse_sens", "kb_driving", "ds_triggers", "fsr_dir", "dlss_dir", "neural_dir",
            "neural_dir_nvidia", "diag_log", "diag_frames", "cpu_profile", "overrides", "kestrel_gpu_memory",
            "mods_host_name", "reflection_sharpness"
        };
        private static bool RetiredKey(string raw)
        {
            string key = raw.ToLowerInvariant();
            return Retired.Contains(key.StartsWith("ui_f10_", StringComparison.Ordinal) ? key.Substring(7) : key);
        }

        private static bool LabGenerator(string value)
        {
            switch (value.Trim().ToLowerInvariant().Replace(" ", "").Replace("-", "").Replace("_", "")) {
                case "optiscaler": case "optifg": case "dlss": case "ditto": case "dittosr":
                case "afmf": case "afmf2": case "afmf2.1": case "kxrfg": case "kxrflow": case "flow": return true;
                default: return false;
            }
        }

        private void LoadSettings()
        {
            try
            {
                if (File.Exists(GameDirTxt))
                {
                    var lines = File.ReadAllLines(GameDirTxt);
                    if (lines.Length > 0 && !string.IsNullOrWhiteSpace(lines[0])) _s["game_dir"] = lines[0].Trim();
                }
                if (File.Exists(SettingsIni))
                {
                    bool unavailable = false;
                    foreach (var raw in File.ReadAllLines(SettingsIni))
                    {
                        string line = raw.Trim();
                        if (line.Length == 0 || line.StartsWith(";") || line.StartsWith("#")) continue;
                        int eq = line.IndexOf('=');
                        if (eq <= 0) continue;
                        string k = line.Substring(0, eq).Trim().ToLowerInvariant();
                        string v = line.Substring(eq + 1).Trim();
                        if (k == "keep_pipelines") { if (v == "1") _s["pipeline_mode"] = "compile-all"; continue; }
                        if (k == "hor_plus" || k == "game_dir" || k == "skip_intro" || k == "perf_overlay" || LabKey(k) || RetiredKey(k)) continue;
                        if (k == "frame_generator") unavailable = LabGenerator(v);
                        Opt o;
                        _s[k] = Opts.ByKey.TryGetValue(k, out o) ? Normalize(o, v) : v;
                    }
                    if (unavailable) _s["frame_generation"] = "off";
                }
                SyncGameGraphics();
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        }

        public string LaunchFrameRate
        {
            get { return Get("fps") == "off" ? "300" : Get("fps"); }
        }

        public void Save()
        {
            TrySave();
        }

        private bool TrySave()
        {
            try
            {
                string gameDir = Get("game_dir").Trim().Trim('"');
                if (gameDir.Length > 0)
                    File.WriteAllText(GameDirTxt, gameDir + Environment.NewLine, new UTF8Encoding(false));

                File.WriteAllText(OptionsIni,
                    "; Managed by the launcher" + Environment.NewLine +
                    "frame_rate = " + LaunchFrameRate + Environment.NewLine, new UTF8Encoding(false));

                var keys = new List<string>();
                foreach (var k in Opts.ByKey.Keys) if (k != "game_dir") keys.Add(k);
                foreach (var k in _s.Keys) if (k != "game_dir" && !keys.Contains(k)) keys.Add(k);
                var sb = new StringBuilder();
                sb.AppendLine("; " + Brand.Name + " launcher settings (saved on every change)");
                foreach (var k in keys) if (k != "native_aa") sb.AppendLine(k + " = " + Get(k));
                WriteAtomic(SettingsIni, sb.ToString());
                return true;
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
            return false;
        }

        internal static void WriteAtomic(string path, string text)
        {
            string temp = path + ".tmp";
            File.WriteAllText(temp, text, new UTF8Encoding(false));
            if (File.Exists(path)) File.Replace(temp, path, null);
            else File.Move(temp, path);
        }

        // ---------------------------------------------------------------- game folder

        public string GameDir { get { return NormalizeGameDir(Get("game_dir")); } }
        public bool RuntimeOk { get { return File.Exists(RuntimeExe); } }
        public string OptiRuntimeExe { get { return Path.Combine(BinDir, "OptiScalerRuntime", Brand.Exe); } }

        // exe, appdata0.rpf, ttdb_graphics.ttpf
        public bool[] GameFiles()
        {
            string dir = GameDir;
            if (dir.Length == 0 || !Directory.Exists(dir)) return new bool[5];
            return new[] {
                File.Exists(Path.Combine(dir, Brand.TitleExe)),
                File.Exists(Path.Combine(dir, "appdata0.rpf")),
                File.Exists(Path.Combine(dir, "data", "ttdb", "graphics", "ttdb_graphics.ttpf")),
                File.Exists(Path.Combine(dir, "shaders.rpf")),
                File.Exists(Path.Combine(dir, "MicrosoftGame.config"))
            };
        }

        public bool GameFolderOk() { return GameFiles().All(found => found) && RuntimeOk; }

        // ---------------------------------------------------------------- the game's settings.ini

        public static readonly string[][] GameSettingMap = new[]
        {
            new[] { "desired_fps", "desired_fps" },
            new[] { "lod_scale", "lod_scale" },
            new[] { "small_cull", "small_cull_threshold" },
            new[] { "grass", "grass_lod" },
            new[] { "trees", "tree_quality" },
            new[] { "vehicle_bias", "vehicle_lod_bias" },
            new[] { "vehicle_hd", "vehicle_hd_count" },
            new[] { "vehicle_tex", "vehicle_max_texture_quality" },
            new[] { "particles", "particle_quality" },
            new[] { "directional_shadow_quality", "directional_shadow_quality" },
            new[] { "taa", "taa" },
            new[] { "sharpen_intensity", "sharpen_intensity" },
            new[] { "hud_placement", "hud_placement" },
            new[] { "hud_scale", "hud_scale" },
            new[] { "first_person", "first_person" },
            new[] { "antilag2", "antilag2" },
            new[] { "reflex", "reflex" },
            new[] { "nvapi_cvv", "nvapi_cvv" },
            new[] { "texture_streaming_quality", "texture_streaming_quality" },
            new[] { "max_tex_upgrades", "max_tex_upgrades_per_frame" },
            new[] { "rt_sun_shadows", "rt_directional_shadows" },
            new[] { "rt_local_shadows", "rt_local_shadows" },
            new[] { "rt_lod_light_shadows", "rt_lod_light_shadows" },
            new[] { "rt_dynamic_shadows", "rt_dynamic_shadows" },
            new[] { "bvh_quality", "bvh_quality" },
            new[] { "reflection_quality", "reflection_quality" },
            new[] { "gi_quality", "global_illumination_quality" },
            new[] { "volumetrics_quality", "volumetrics_quality" },
            new[] { "volumetrics_lighting", "volumetrics_lighting_quality" },
            new[] { "volumetrics_full_res", "volumetrics_raymarch_resolution_unclamped" }
        }.Concat(Opts.EngineKeys.Select(k => new[] { k, k })).ToArray();

        // The game writes this file from its own menus: read what it chose.
        public void SyncGameGraphics()
        {
            var values = ReadGameValues();
            if (values == null) return;
            foreach (var m in GameSettingMap)
            {
                string v;
                _s[m[0]] = values.TryGetValue(m[1], out v) && !v.Equals("default", StringComparison.OrdinalIgnoreCase)
                    ? Normalize(Opts.Get(m[0]), v) : GameDefault(m[0]);
            }
            _s["light_rt"] = MatchesGroup(values, HighFpsGameIni) ? "1" : "0";
            _s["high_fps_detail"] = MatchesGroup(values, HighFpsDetailGameIni) ? "1" : "0";
        }

        public Dictionary<string, string> ReadGameValues()
        {
            try
            {
                if (!File.Exists(GameIni)) return null;
                var map = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
                foreach (string raw in File.ReadAllLines(GameIni))
                {
                    string trim = raw.Trim();
                    if (trim.Length == 0 || trim.StartsWith(";") || trim.StartsWith("#") || trim.StartsWith("[")) continue;
                    int eq = trim.IndexOf('=');
                    if (eq <= 0) continue;
                    // The runtime preserves end-of-line comments on F10 edits.
                    map[trim.Substring(0, eq).Trim()] = trim.Substring(eq + 1).Split(';', '#')[0].Trim();
                }
                return map;
            }
            catch (IOException) { return null; }
            catch (UnauthorizedAccessException) { return null; }
        }

        private static bool MatchesGroup(Dictionary<string, string> values, string[][] expected)
        {
            return expected.All(p => values.ContainsKey(p[0]) &&
                string.Equals(values[p[0]], p[1], StringComparison.OrdinalIgnoreCase));
        }

        private static readonly HashSet<string> PictureKeys = new HashSet<string>(StringComparer.OrdinalIgnoreCase) {
            "language", "resolution", "frame_rate", "upscaler", "upscaler_mode", "upscaler_sharpening",
            "hud_placement", "hud_scale", "exposure", "frame_generation", "frame_generator", "reflex",
            "antilag2", "texture_detail", "nvapi_cvv", "first_person", "scaling_mode", "taa",
            "motion_blur", "motion_blur_limit", "motion_blur_scale", "gamma", "sync_interval"
        };

        private static string GameDefault(string key)
        {
            return key == "gi_quality" ? Opts.Get(key).Default : Opts.InGame;
        }

        // Enforce the minimum in the file the game reads, including legacy and first-run profiles.
        public void EnsureGlobalIllumination()
        {
            var values = ReadGameValues();
            string value;
            if (values != null && values.TryGetValue("global_illumination_quality", out value)
                && value == Get("gi_quality")) return;
            UpdateGameSettingsIni(new[] { new[] { "global_illumination_quality", Get("gi_quality") } });
        }

        public void UpdateGameSettingsIni(string[][] pairs)
        {
            try
            {
                Directory.CreateDirectory(DataGameDir);
                var map = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
                foreach (var p in pairs) map[p[0]] = p[1];
                if (map.ContainsKey("global_illumination_quality"))
                    map["global_illumination_quality"] = Normalize(Opts.Get("gi_quality"), map["global_illumination_quality"]);
                var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
                var lines = File.Exists(GameIni) ? new List<string>(File.ReadAllLines(GameIni)) : new List<string>();
                for (int i = 0; i < lines.Count; i++)
                {
                    string trim = lines[i].Trim();
                    if (trim.Length == 0 || trim.StartsWith(";") || trim.StartsWith("#") || trim.StartsWith("[")) continue;
                    int eq = trim.IndexOf('=');
                    if (eq <= 0) continue;
                    string k = trim.Substring(0, eq).Trim();
                    string newVal;
                    if (map.TryGetValue(k, out newVal)) { lines[i] = k + " = " + newVal; seen.Add(k); }
                }
                foreach (var p in map)
                {
                    if (seen.Contains(p.Key)) continue;
                    string section = PictureKeys.Contains(p.Key) ? "[picture]" : "[untested]";
                    int at = lines.FindIndex(l => l.Trim().Equals(section, StringComparison.OrdinalIgnoreCase));
                    if (at < 0) { at = lines.Count; lines.Add(section); }
                    lines.Insert(at + 1, p.Key + " = " + p.Value);
                }
                WriteAtomic(GameIni, string.Join(Environment.NewLine, lines) + Environment.NewLine);
            }
            catch (IOException ex) { throw new IOException("Could not save game settings. " + ex.Message, ex); }
            catch (UnauthorizedAccessException ex) { throw new IOException("Cannot write game settings. " + ex.Message, ex); }
        }

        // A grouped switch keeps the player's own values while it is on, and puts them back when it
        // goes off. The game's F menus read and write the same file (settings/menu/easy.rs).
        private string SwitchFile { get { return Path.Combine(DataGameDir, "kxr-switches.tsv"); } }

        private string[][] SwitchFields(string key, string[][] group, bool on)
        {
            var now = ReadGameValues() ?? new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            if (MatchesGroup(now, group) == on) return new string[0][];
            var lines = File.Exists(SwitchFile) ? File.ReadAllLines(SwitchFile).Select(l => l.Split('\t'))
                .Where(c => c.Length == 3).ToList() : new List<string[]>();
            var own = lines.Where(c => c[0] == key).ToList();
            lines.RemoveAll(c => c[0] == key);
            string v;
            if (on) lines.AddRange(group.Select(p => new[] { key, p[0], now.TryGetValue(p[0], out v) ? v : "default" }));
            WriteAtomic(SwitchFile, string.Concat(lines.Select(c => string.Join("\t", c) + "\n")));
            if (on) return group;
            return group.Select(p => {
                var kept = own.LastOrDefault(c => c[1] == p[0]);
                return new[] { p[0], kept == null ? "default" : kept[2] };
            }).ToArray();
        }

        // A preset replaces the values the switches remembered.
        private void ForgetSwitches()
        {
            try { File.Delete(SwitchFile); }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        }

        // Standalone light RT and world detail toggles.
        private static readonly string[][] HighFpsGameIni =
        {
            new[] { "reflection_quality", "low" }, new[] { "rt_local_shadows", "low" }, new[] { "rt_lod_light_shadows", "off" },
            new[] { "rt_dynamic_shadows", "off" }, new[] { "volumetrics_quality", "low" }
        };

        private static readonly string[][] HighFpsDetailGameIni =
        {
            new[] { "lod_scale", "0.75" }, new[] { "small_cull_threshold", "1" }, new[] { "grass_lod", "0.75" },
            new[] { "tree_quality", "medium" }, new[] { "vehicle_lod_bias", "0.5" }, new[] { "vehicle_hd_count", "1" },
            new[] { "particle_quality", "medium" }
        };

        private void Apply(string[][] preset, string[][] gameIni)
        {
            foreach (var pair in preset) _s[pair[0]] = pair[1];
            if (gameIni != null)
            {
                UpdateGameSettingsIni(gameIni);
                SyncGameGraphics();
            }
            ResolveSettings(null);
            Save();
        }

        // ---------------------------------------------------------------- custom presets (presets\<name>.ini)

        private static bool Personal(string key)
        {
            // A preset never owns the physical output, tick rate or game location.
            switch (key.ToLowerInvariant()) {
                case "game_dir": case "setup_done": case "after_launch": case "discord": case "car_logos": case "hor_plus":
                case "resolution": case "ui_f10_resolution": case "tick_hz": case "vise_tick_hz":
                case "frame_rate": return true;
                default: return false;
            }
        }

        // Frozen graphics snapshot. Explicitly reset the fields that were on Game default
        // so switching from another preset does not leave its overrides behind.
        internal static readonly string[] ReflectionLayers = { "reflection_opaque", "reflection_glass", "reflection_water" };
        private static readonly string[][] RecommendedPicture = new[] {
            // Full reflections need ray tracing.
            new[] { "allow_rt", "1" }, new[] { "reflection_opaque", "full" }, new[] { "reflection_glass", "full" }, new[] { "reflection_water", "half" },
            new[] { "display_mode", "borderless" }, new[] { "fps", "off" },
            new[] { "hdr", "0" }, new[] { "hdr_paper_white", "150" },
            new[] { "hdr_peak", "auto" }, new[] { "renodx", "0" }, new[] { "upscaler", "fsr41" },
            new[] { "upscaler_mode", "native" }, new[] { "sharpening", "1" },
            new[] { "neural_rendering", "off" },
            new[] { "frame_generator", "xess" }, new[] { "frame_generation", "2x" },
            new[] { "mvfg_target", "off" }, new[] { "mvfg_strength", "0" }, new[] { "saturation", "1.00" }, new[] { "film_grain", "off" },
            new[] { "vignette", "off" }, new[] { "depth_of_field", "on" }, new[] { "heat_haze", Opts.InGame },
            new[] { "texture_detail", Opts.InGame }, new[] { "texture_streaming_quality", "ultra" },
            new[] { "aniso_16", "1" }, new[] { "reflection_quality", "ultra" },
            new[] { "gi_quality", "high" }, new[] { "volumetrics_quality", Opts.InGame },
            new[] { "volumetrics_lighting", Opts.InGame }, new[] { "motion_blur", "off" },
            new[] { "lighting_quality", "low" },
            new[] { "directional_shadow_quality", "low" }, new[] { "rt_sun_shadows", "low" },
            // The grouped light_rt switch would also force volumetrics to Low.
            new[] { "rt_local_shadows", "low" }, new[] { "light_rt", "0" },
            new[] { "high_fps_detail", "0" },
            new[] { "max_tex_upgrades", "5" }, new[] { "texture_bias", "off" },
            new[] { "hair_shadows", "0" }, new[] { "rt_lod_light_shadows", "off" },
            new[] { "rt_dynamic_shadows", "off" }, new[] { "world_height_shadow_quality", "1" },
            new[] { "map_msaa", "off" }
        }.Concat(new[] {
            "motion_blur_scale", "motion_blur_limit", "antilag2", "exposure",
            "taa", "sharpen_intensity", "bvh_quality", "volumetrics_full_res",
            "lod_scale", "small_cull", "grass", "trees",
            "vehicle_bias", "vehicle_hd", "vehicle_tex", "particles",
            "manual_mip_bias", "tex_lod_scale_global", "tex_lod_scale_buildings", "tex_lod_scale_objects",
            "tex_lod_scale_hd", "tex_lod_scale_orphan_hd", "tex_lod_scale_mat_high", "tex_lod_scale_mat_med",
            "tex_lod_scale_mat_low", "tex_lod_scale_lod", "tex_lod_scale_slod1", "tex_lod_scale_slod2",
            "tex_lod_scale_slod3", "tex_lod_scale_slod4", "ped_max_texture_quality", "ped_prop_max_texture_quality",
            "weapon_max_texture_quality", "decoration_resolution_shift", "local_shadow_quality", "shadow_soft_shadows",
            "directional_screen_space_shadow_quality", "shadow_alpha_shadow_quality", "shadow_alpha_tinted_shadows", "shadow_grass_shadows",
            "shadow_long_shadows", "shadow_particle_shadows", "water_quality", "water_lighting_quality",
            "water_simulation_quality", "water_surface_wave_sim_quality", "water_tessellation_quality", "water_reflection_res_x",
            "water_reflection_res_y", "water_reflection_ssr", "mirror_quality",
            "subsurface_scatter_quality", "tessellation", "tree_tessellation_enabled", "pom_quality",
            "alpha_transmission", "decal_quality", "deepsurface_quality", "imposter_quality",
            "damage_models_enabled", "fur_display_quality", "hair_gpu_memory_budget", "hair_simulation_quality",
            "vrs_enabled", "ssro_sample_count", "async_compute_enabled", "transfer_queues_enabled",
            "gamma", "lens_flares_screen_res_div_exponent", "timecycle_quality", "sync_interval",
            "scaling_mode", "graphics_quality_preset", "texture_quality", "desired_fps"
        }.Select(key => new[] { key, Opts.InGame })).ToArray();
        public bool RecommendedActive() { return PictureActive(RecommendedPicture, "ui_recommended_preset"); }
        public void ApplyRecommended() { ApplyPicture(RecommendedPicture, "ui_recommended_preset"); }
        // Which built-in preset was chosen. High FPS is told by its values alone.
        private bool ClearPresetMarks()
        {
            return _s.Remove("ui_console_preset") | _s.Remove("ui_ingame_preset")
                | _s.Remove("ui_recommended_preset") | _s.Remove("ui_ps5pro_preset");
        }
        private bool PictureActive(string[][] picture, string mark)
        {
            return Get(mark) == "1" && picture.All(p => Get(p[0]) == p[1] && Get("ui_f10_" + p[0]) != "1");
        }
        private void ApplyPicture(string[][] picture, string mark)
        {
            var fields = new List<string[]>();
            foreach (var p in picture) {
                var mapped = GameSettingMap.FirstOrDefault(m => m[0] == p[0]);
                if (mapped != null)
                    fields.Add(new[] { mapped[1], p[1] == Opts.InGame ? "default" : p[1] });
                else if ((p[0] == "exposure" || p[0] == "texture_detail") && p[1] == Opts.InGame)
                    fields.Add(new[] { p[0], "default" }); // an older F10 value must not win
                else if (p[0] == "neural_rendering")
                    fields.Add(new[] { p[0], p[1] });
            }
            UpdateGameSettingsIni(fields.ToArray());
            ForgetSwitches();
            foreach (var p in picture) {
                _s[p[0]] = p[1];
                _s.Remove("ui_f10_" + p[0]);
            }
            ClearPresetMarks();
            _s[mark] = "1";
            SyncGameGraphics();
            ResolveSettings(null);
            Save();
        }

        private static readonly string[][] ConsolePicture = {
            new[] { "reflection_opaque", "auto" }, new[] { "reflection_glass", "auto" }, new[] { "reflection_water", "auto" },
            new[] { "upscaler", "game" }, new[] { "upscaler_mode", Opts.InGame },
            new[] { "sharpening", "off" }, new[] { "frame_generator", Opts.Get("frame_generator").Default },
            new[] { "frame_generation", "off" },
            new[] { "mvfg_target", "off" }, new[] { "mvfg_strength", "0" }, new[] { "saturation", "1.00" }, new[] { "film_grain", "off" },
            new[] { "vignette", Opts.InGame }, new[] { "depth_of_field", Opts.InGame }, new[] { "heat_haze", Opts.InGame },
            new[] { "aniso_16", "0" }, new[] { "hair_shadows", "0" },
            new[] { "texture_bias", "raw" }, new[] { "texture_detail", Opts.InGame },
            new[] { "exposure", Opts.InGame }
        };
        private static IEnumerable<string[]> ConsoleFields()
        {
            return GameSettingMap.Where(m => m[0] != "first_person" && m[0] != "hud_placement"
                && m[0] != "hud_scale" && !Personal(m[0]) && !Personal(m[1]));
        }
        public bool ConsoleActive()
        {
            return Get("ui_console_preset") == "1" && ConsolePicture.All(p => Get(p[0]) == p[1])
                && ConsoleFields().All(m => Get(m[0]) == GameDefault(m[0]));
        }
        public void ApplyConsole()
        {
            // Let the game resolve its own X/S values. Never guess fixed PC quality levels.
            var fields = ConsoleFields().Select(m => new[] { m[1], "default" }).ToList();
            foreach (var k in new[] { "upscaler", "upscaler_mode", "upscaler_sharpening", "frame_generation",
                                     "frame_generator", "exposure", "texture_detail" })
                fields.Add(new[] { k, "default" });
            UpdateGameSettingsIni(fields.ToArray());
            ForgetSwitches();
            if (_s.Remove("ui_ingame_preset"))
                foreach (var key in AllMenuKeys) _s.Remove("ui_f10_" + key);
            foreach (var p in ConsolePicture) _s[p[0]] = p[1];
            foreach (var k in ConsolePicture.Concat(ConsoleFields()).Select(p => p[0]))
                _s.Remove("ui_f10_" + k);
            ClearPresetMarks();
            _s["ui_console_preset"] = "1";
            SyncGameGraphics();
            ResolveSettings(null);
            Save();
        }

        public static string SanitizePresetName(string raw)
        {
            if (string.IsNullOrWhiteSpace(raw)) return "";
            var sb = new StringBuilder();
            char[] bad = Path.GetInvalidFileNameChars();
            foreach (char ch in raw.Trim())
                if (Array.IndexOf(bad, ch) < 0 && ch != '.' && ch != '[' && ch != ']') sb.Append(ch);
            string s = sb.ToString().Trim();
            if (s.Length > 40) s = s.Substring(0, 40).Trim();
            return s;
        }

        public List<string> CustomPresets()
        {
            var names = new List<string>();
            try
            {
                if (!Directory.Exists(PresetsDir)) return names;
                foreach (string f in Directory.GetFiles(PresetsDir, "*.ini"))
                {
                    string n = Path.GetFileNameWithoutExtension(f);
                    if (!string.IsNullOrWhiteSpace(n)) names.Add(n);
                }
                names.Sort(StringComparer.OrdinalIgnoreCase);
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
            return names;
        }

        private IEnumerable<KeyValuePair<string, string[]>> ReadPreset(string name)
        {
            string path = Path.Combine(PresetsDir, name + ".ini");
            if (!File.Exists(path)) yield break;
            string section = "launcher";
            foreach (string raw in File.ReadAllLines(path))
            {
                string line = raw.Trim();
                if (line.Length == 0 || line.StartsWith(";") || line.StartsWith("#")) continue;
                if (line.StartsWith("[") && line.EndsWith("]")) { section = line.Substring(1, line.Length - 2).Trim().ToLowerInvariant(); continue; }
                int eq = line.IndexOf('=');
                if (eq <= 0) continue;
                string key = line.Substring(0, eq).Trim();
                if (Personal(key)) continue;
                if (key.Equals("perf_overlay", StringComparison.OrdinalIgnoreCase) || LabKey(key)) continue;
                // The [game] section holds the game's own fields, some with the same names.
                if (section == "launcher" && RetiredKey(key)) continue;
                yield return new KeyValuePair<string, string[]>(section, new[] { key, line.Substring(eq + 1).Trim() });
            }
        }

        public string ActiveCustomPreset()
        {
            if (ConsoleActive() || InGameActive() || RecommendedActive() || Ps5ProActive()) return null;
            foreach (string name in CustomPresets())
            {
                try
                {
                    int count = 0;
                    bool match = true;
                    foreach (var e in ReadPreset(name))
                    {
                        if (e.Key != "launcher") continue;
                        string k = e.Value[0].ToLowerInvariant();
                        if (k == "hor_plus" || k == "game_dir" || k == "setup_done") continue;
                        if (!string.Equals(Get(k), e.Value[1], StringComparison.OrdinalIgnoreCase)) { match = false; break; }
                        count++;
                    }
                    if (match && count > 0) return name;
                }
                catch (IOException) { }
            }
            return null;
        }

        private static bool ValidName(string name)
        {
            return !String.IsNullOrWhiteSpace(name) && SanitizePresetName(name) == name
                && !Regex.IsMatch(name, @"^(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])$", RegexOptions.IgnoreCase);
        }

        public string RenameCustomPreset(string name, string next)
        {
            if (!ValidName(name) || !ValidName(next)) return "Choose a valid preset name of up to 40 characters.";
            if (name == next) return null;
            try {
                string dest = Path.Combine(PresetsDir, next + ".ini");
                if (File.Exists(dest) && !String.Equals(name, next, StringComparison.OrdinalIgnoreCase))
                    return "That preset name is already in use.";
                File.Move(Path.Combine(PresetsDir, name + ".ini"), dest);
                return null;
            } catch (Exception ex) { return "Could not rename the preset. " + ex.Message; }
        }

        public string SaveCustomPreset(string rawName)
        {
            string name = SanitizePresetName(rawName);
            if (name.Length == 0) return "Give the preset a name first.";
            if (!ValidName(rawName.Trim()))
                return "Use a different name, up to 40 characters, without dots, brackets or file path symbols.";
            try
            {
                Directory.CreateDirectory(PresetsDir);
                var sb = new StringBuilder();
                sb.AppendLine("; KXR preset " + name);
                sb.AppendLine("[launcher]");
                foreach (var kv in Opts.ByKey)
                {
                    if (Personal(kv.Key)) continue;
                    sb.AppendLine(kv.Key + " = " + Get(kv.Key));
                    if (AllMenuKeys.Contains(kv.Key))
                        sb.AppendLine("ui_f10_" + kv.Key + " = " + (Get("ui_f10_" + kv.Key) == "1" ? "1" : "0"));
                }
                if (File.Exists(GameIni))
                {
                    sb.AppendLine();
                    sb.AppendLine("[game]");
                    foreach (string raw in File.ReadAllLines(GameIni))
                    {
                        string line = raw.Trim();
                        if (line.Length == 0 || line.StartsWith(";") || line.StartsWith("#") || line.StartsWith("[")) continue;
                        int eq = line.IndexOf('=');
                        if (eq > 0 && !Personal(line.Substring(0, eq).Trim())) sb.AppendLine(line);
                    }
                }
                WriteAtomic(Path.Combine(PresetsDir, name + ".ini"), sb.ToString());
                if (ClearPresetMarks()) Save();
                return null;
            }
            catch (Exception ex) { return "Could not save \"" + name + "\": " + ex.Message; }
        }

        public string LoadCustomPreset(string name)
        {
            try
            {
                var launcherPairs = new List<string[]>();
                var gamePairs = new List<string[]>();
                bool unavailable = false;
                foreach (var e in ReadPreset(SanitizePresetName(name)))
                {
                    string k = e.Value[0].ToLowerInvariant(), v = e.Value[1];
                    if (k == "frame_generator" && LabGenerator(v)) {
                        unavailable = true;
                        if (e.Key == "launcher") launcherPairs.Add(new[] { k, Opts.Get(k).Default });
                        continue;
                    }
                    if (e.Key == "launcher")
                    {
                        if (k == "hor_plus" || k == "game_dir" || k == "setup_done") continue;
                        Opt o;
                        launcherPairs.Add(new[] { k, Opts.ByKey.TryGetValue(k, out o) ? Normalize(o, v) : v });
                    }
                    else if (e.Key == "game") gamePairs.Add(new[] { e.Value[0], v });
                }
                if (unavailable) {
                    launcherPairs.Add(new[] { "frame_generation", "off" });
                    gamePairs.RemoveAll(p => p[0].Equals("frame_generation", StringComparison.OrdinalIgnoreCase));
                    gamePairs.Add(new[] { "frame_generation", "off" });
                }
                if (launcherPairs.Count == 0) return "That preset is empty.";
                if (!gamePairs.Any(p => p[0].Equals("global_illumination_quality", StringComparison.OrdinalIgnoreCase))) {
                    var gi = launcherPairs.LastOrDefault(p => p[0] == "gi_quality");
                    gamePairs.Add(new[] { "global_illumination_quality", gi == null ? GameDefault("gi_quality") : gi[1] });
                }
                ClearPresetMarks();
                foreach (var k in AllMenuKeys) if (!Personal(k)) _s.Remove("ui_f10_" + k);
                Apply(launcherPairs.ToArray(), gamePairs.Count > 0 ? gamePairs.ToArray() : null);
                ForgetSwitches();
                return null;
            }
            catch (Exception ex) { return "Could not load \"" + name + "\": " + ex.Message; }
        }

        public string DeleteCustomPreset(string name)
        {
            if (!ValidName(name)) return "Invalid preset name.";
            try
            {
                string path = Path.Combine(PresetsDir, SanitizePresetName(name) + ".ini");
                if (File.Exists(path)) Microsoft.VisualBasic.FileIO.FileSystem.DeleteFile(path,
                    Microsoft.VisualBasic.FileIO.UIOption.OnlyErrorDialogs, Microsoft.VisualBasic.FileIO.RecycleOption.SendToRecycleBin);
                return null;
            }
            catch (Exception ex) { return ex.Message; }
        }

        // ---------------------------------------------------------------- labels the game decides

        private void LoadGraphicsDefaults()
        {
            _defaultsX.Clear();
            _defaultsS.Clear();
            _defaultsX["reflection_quality"] = "low";
            _defaultsX["rt_local_shadows"] = "low";
            _defaultsX["rt_lod_light_shadows"] = "off";
            _defaultsX["rt_dynamic_shadows"] = "on";
            _defaultsX["volumetrics_quality"] = "4";
            foreach (string profile in new[] { "x", "s" })
            {
                var defaults = profile == "x" ? _defaultsX : _defaultsS;
                string path = Path.Combine(DataGameDir, "graphics-defaults-" + profile + ".ini");
                try
                {
                    if (!File.Exists(path)) continue;
                    foreach (string line in File.ReadLines(path))
                    {
                        var pair = line.Split(new[] { '=' }, 2);
                        if (pair.Length == 2 && Regex.IsMatch(pair[1], @"^[a-zA-Z0-9+./ -]{1,24}$")) defaults[pair[0]] = pair[1];
                    }
                }
                catch (IOException) { }
                catch (UnauthorizedAccessException) { }
            }
        }

        private string TitleDefault(string key)
        {
            var defaults = Get("console") == "Xbox Series S" ? _defaultsS : _defaultsX;
            string field = null;
            foreach (var m in GameSettingMap) if (key == m[0]) field = m[1];
            if (field == null) return null;
            string v;
            if (!defaults.TryGetValue(field, out v) || v.Length == 0) return "";
            return char.ToUpperInvariant(v[0]) + v.Substring(1);
        }

        public string ChoiceLabel(Opt o, Choice c)
        {
            if (c.Value == Opts.InGame)
            {
                if (o.Key == "desired_fps") return "Off";
                if (o.Key == "upscaler") return "Game default";
                string value = TitleDefault(o.Key);
                if (value != null) return value.Length == 0 ? "Game default" : "Default (" + value + ")";
                return c.Label;
            }
            if (o.Key != "upscaler_mode") return c.Label;
            double scale;
            if (!double.TryParse(Launch.UpscalerScaleValue(c.Value), System.Globalization.NumberStyles.Float,
                System.Globalization.CultureInfo.InvariantCulture, out scale) || scale <= 0) return c.Label;
            int w, h;
            OutputSize(out w, out h);
            int rw = ((int)Math.Round(w * scale) + 1) & ~1;
            int rh = ((int)Math.Round(h * scale) + 1) & ~1;
            return c.Label + " · " + rw + "×" + rh;
        }

        public void OutputSize(out int w, out int h)
        {
            w = 0; h = 0;
            string res = Get("resolution");
            int x = res.IndexOf('x');
            if (x > 0) { int.TryParse(res.Substring(0, x).Trim(), out w); int.TryParse(res.Substring(x + 1).Trim(), out h); }
            if (w <= 0 || h <= 0)
            {
                bool s = string.Equals(Get("console"), "Xbox Series S", StringComparison.OrdinalIgnoreCase);
                w = s ? 1920 : 3840; h = s ? 1080 : 2160;
            }
        }
    }
}
