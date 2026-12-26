using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;

namespace KestrelLauncher
{
    // Both the launcher and the game consume these sections. Do not send file paths or tools.
    internal sealed class Advanced
    {
        public string id, t;
        public string[] keys;
        public bool tools, cache;
        public Advanced[] groups;
        private Advanced(string code, string title, params string[] settings)
        {
            id = code;
            t = title;
            keys = settings.Where(Opts.ByKey.ContainsKey).ToArray();
        }
        public static Advanced[] Categories(string gpu)
        {
            var re = System.Text.RegularExpressions.RegexOptions.IgnoreCase;
            bool amd = System.Text.RegularExpressions.Regex.IsMatch(gpu, "AMD|Radeon", re);
            bool nvidia = System.Text.RegularExpressions.Regex.IsMatch(gpu, "NVIDIA|GeForce|RTX", re);
            var engine = new Advanced("engine", "Engine", Opts.EngineKeys.Where(k =>
                k != "graphics_quality_preset" && k != "texture_quality").ToArray());
            var remaining = engine.keys.ToList();
            var sections = new List<Advanced>();
            foreach (var filter in new[] {
                new[] { "Textures & distance", "^tex_|mip|texture|decoration" },
                new[] { "Shadows", "shadow" },
                new[] { "Water", "^water" },
                new[] { "Lighting & materials", "lighting|mirror|subsurface|tessellation|pom|alpha_trans|decal|deepsurface|imposter|damage|fur|hair" },
                new[] { "Post & engine", ".*" }
            }) {
                var part = remaining.Where(k => System.Text.RegularExpressions.Regex.IsMatch(k, filter[1])).ToArray();
                if (part.Length > 0) sections.Add(new Advanced("engine", filter[0], part));
                remaining.RemoveAll(k => part.Contains(k));
            }
            engine.groups = sections.ToArray();
            return new[] {
                new Advanced("game", "Game", "game_dir", "console") { tools = true },
                new Advanced("display", "Display", "resolution", "display_mode", "fps", "hdr", "hdr_paper_white", "hdr_peak", "renodx"),
                new Advanced("hud", "HUD", "hud_placement", "hud_scale"),
                new Advanced("upscaling", "Upscaling & frames", "upscaler", "upscaler_mode", "sharpening", "neural_rendering", "frame_generator", "frame_generation", "mvfg_target", "mvfg_strength",
                    nvidia ? "" : "antilag2", amd ? "" : "reflex", amd ? "" : "nvapi_cvv"),
                new Advanced("picture", "Picture", "phone_exposure", "texture_detail", "texture_streaming_quality", "max_tex_upgrades", "texture_bias", "aniso_16", "saturation", "exposure", "taa", "sharpen_intensity", "film_grain", "vignette", "depth_of_field", "heat_haze"),
                new Advanced("rt", "Shadows & lighting", "sun_atlas", "directional_shadow_quality", "hair_shadows", "light_rt", "rt_sun_shadows", "rt_local_shadows", "rt_lod_light_shadows", "rt_dynamic_shadows", "bvh_quality", "reflection_quality", "reflection_opaque", "reflection_glass", "reflection_water", "gi_quality", "volumetrics_quality", "volumetrics_lighting", "volumetrics_full_res"),
                new Advanced("world", "World detail", "tree_mesh_range", "high_fps_detail", "lod_scale", "small_cull", "grass", "trees", "vehicle_bias", "vehicle_hd", "vehicle_tex", "particles"),
                engine,
                new Advanced("experimental", "Experimental", "buffer_reuse", "strict_shaders", "draw_threads", "base_quality_profile", "graphics_quality_preset", "texture_quality", "desired_fps"),
                new Advanced("shaders", "Shaders", "pipeline_mode", "preload_threads") { cache = true },
                new Advanced("controls", "Controls", "ds_speaker", "ds_touchpad", "controls", "prompts", "first_person"),
                new Advanced("launcher", "Launcher & mods", "after_launch", "discord", "check_updates", "mods_enabled", "car_logos")
            };
        }
        public static IEnumerable<Advanced> Pages(string gpu)
        {
            foreach (var cat in Categories(gpu))
                foreach (var section in cat.groups ?? new[] { cat })
                    yield return section;
        }
        public static bool Editable(string key)
        {
            return Opts.ByKey.ContainsKey(key) && Opts.Get(key).Choices != null &&
                Pages("").Any(p => p.keys.Contains(key));
        }
    }

    // One ordered list for the launcher, F10 and the return channel.
    internal static class Easy
    {
        public static readonly string[][] Sections = {
            new[] { "Display", "resolution", "display_mode", "fps", "hdr", "hdr_paper_white", "hdr_peak", "renodx" },
            new[] { "Picture", "upscaler", "upscaler_mode", "sharpening", "neural_rendering", "frame_generator", "frame_generation", "mvfg_target", "mvfg_strength",
                    "saturation", "texture_detail", "texture_streaming_quality", "aniso_16", "car_logos" },
            new[] { "Lighting", "lighting_quality", "reflection_quality", "gi_quality", "reflection_opaque", "reflection_glass", "reflection_water", "volumetrics_quality", "volumetrics_lighting" },
            new[] { "Camera effects", "film_grain", "vignette", "depth_of_field", "heat_haze", "motion_blur", "motion_blur_scale", "motion_blur_limit" },
            new[] { "Shadows & world", "directional_shadow_quality", "rt_sun_shadows", "rt_local_shadows", "light_rt", "high_fps_detail" },
            new[] { "Controls", "controls", "prompts" },
            new[] { "Launcher", "game_dir", "after_launch", "discord", "mods_enabled", "check_updates" }
        };

        public static bool Editable(string key)
        {
            return Sections.Any(s => s.Skip(1).Contains(key)) && Opts.ByKey.ContainsKey(key)
                && (Opts.Get(key).Kind == Kind.Choice || Opts.Get(key).Kind == Kind.Toggle);
        }

        public static string Label(string key)
        {
            switch (key) {
                case "light_rt": return "Lighter ray tracing";
                case "high_fps_detail": return "Lighter world detail";
                case "game_dir": return "Game folder";
                case "mods_enabled": return "Load mods";
                default: return Opts.Get(key).Label;
            }
        }
    }

    internal sealed partial class Store
    {
        public string MenuGpu = "";
        // Neural rendering needs files KXR does not come with. Without them it is off and not offered.
        public bool NeuralFiles { get { return File.Exists(Path.Combine(BinDir, "nr-dropin", "nvngx_dlssnr.dll")); } }
        public bool Offered(string key) { return key != "neural_rendering" || NeuralFiles; }
        private static bool GameControl(string key)
        {
            switch (key) {
                case "game_dir": case "console": case "after_launch": case "discord": case "car_logos": case "check_updates":
                case "mods_enabled": case "pipeline_mode": case "preload_threads":
                case "draw_threads":
                case "buffer_reuse": // read once when the game starts
                case "strict_shaders": // the same
                    return false;
                default:
                    return Opts.ByKey.ContainsKey(key) && Opts.Get(key).Choices != null
                        && Opts.Get(key).Choices.Length > 1;
            }
        }
        // The ui_f10_ prefix is kept for compatibility with existing named presets.
        // The runtime accepts an edit only when the row has multiple choices.
        public static string[] MenuKeys(string gpu)
        {
            return Easy.Sections.SelectMany(s => s.Skip(1))
                .Concat(Advanced.Pages(gpu).SelectMany(p => p.keys)).Distinct()
                .Where(GameControl).ToArray();
        }
        private static readonly HashSet<string> AllMenuKeys = new HashSet<string>(MenuKeys(""));
        public bool InGameActive()
        {
            return Get("ui_ingame_preset") == "1" && MenuKeys(MenuGpu).All(k => Get("ui_f10_" + k) == "1");
        }
        public void ApplyInGame()
        {
            // Keep the starting choices except for the common GI default and film grain, off in every preset.
            var before = new Dictionary<string, string>(_s);
            _s["gi_quality"] = GameDefault("gi_quality");
            _s["film_grain"] = "off";
            EnsureGlobalIllumination();
            foreach (var k in MenuKeys(MenuGpu)) _s["ui_f10_" + k] = "1";
            ClearPresetMarks();
            _s["ui_ingame_preset"] = "1";
            if (TrySave()) return;
            _s.Clear();
            foreach (var item in before) _s[item.Key] = item.Value;
            throw new IOException("Could not save the in-game preset.");
        }
        private string MenuChanges { get { return Path.Combine(DataGameDir, "kxr-f10.ini"); } }

        internal Dictionary<string,string> InheritedValues()
        {
            var result = new Dictionary<string,string>();
            var file = ReadGameValues();
            if (file != null) {
                foreach (string k in new[] { "upscaler", "frame_generation", "frame_generator" }) {
                    string v;
                    if (file.TryGetValue(k, out v) && v != "default") result[k] = v.ToLowerInvariant();
                }
            }
            return result;
        }

        public string AutoChanges = "";
        public bool ResolveSettings(string changed)
        {
            var inherited = InheritedValues();
            var watch = new[] { "reflection_opaque", "reflection_glass", "reflection_water", "upscaler", "upscaler_mode", "sharpening", "frame_generator", "frame_generation", "mvfg_target", "mvfg_strength", "antilag2", "taa", "sharpen_intensity" };
            var before = watch.ToDictionary(k => k, Get);
            bool dirty = PerformanceRules.Resolve(_s, changed, inherited);
            Func<string,string> current = k => Get(k) == Opts.InGame && inherited.ContainsKey(k) ? inherited[k] : Get(k);
            var game = new List<string[]>();
            if (current("frame_generation").EndsWith("x", StringComparison.Ordinal) && Get("antilag2") == "on")
                game.Add(new[] { "antilag2", "off" });
            if (new[] { "fsr", "fsr31", "fsr41", "dlss", "optiscaler" }.Contains(current("upscaler"))) {
                foreach (var k in new[] { "taa", "sharpen_intensity" }) {
                    if (Get(k) != Opts.InGame && Get(k) != "0")
                        game.Add(new[] { k, "default" });
                }
            }
            if (game.Count > 0) {
                UpdateGameSettingsIni(game.ToArray());
                SyncGameGraphics();
                dirty = true;
            }
            AutoChanges = String.Join(", ", watch.Where(k => before[k] != Get(k)).Select(k => {
                var opt = Opts.Get(k);
                var c = opt.Choices.FirstOrDefault(x => x.Value == Get(k));
                return opt.Label + " → " + (c == null ? Get(k) : ChoiceLabel(opt, c));
            }));
            return dirty;
        }

        // Game INI fields are written by the game. Launcher overrides and switches
        // travel back separately, including when the launcher exits on Play.
        private DateTime lastGameWrite, lastMenuWrite;
        public bool RefreshMenus()
        {
            // Read only changed files while the game owns them. Consume the return file on exit.
            try {
                var game = File.GetLastWriteTimeUtc(GameIni);
                var menu = File.GetLastWriteTimeUtc(MenuChanges);
                if (game == lastGameWrite && menu == lastMenuWrite) return false;
                if (game != lastGameWrite) SyncGameGraphics();
                if (menu != lastMenuWrite) ReadF10(false);
                lastGameWrite = game;
                lastMenuWrite = menu;
                return true;
            } catch (IOException) { return false; }
              catch (UnauthorizedAccessException) { return false; }
        }

        public void ReadF10(bool consume = true)
        {
            if (!File.Exists(MenuChanges)) return;
            try {
                string text = File.ReadAllText(MenuChanges);
                if (text.Length == 0 || text.Length > 65536) return;
                var lines = text.Split('\n');
                if (lines[0].TrimEnd('\r') != "KXR-F10-1") return;
                foreach (string line in lines.Skip(1)) {
                    var pair = line.TrimEnd('\r').Split('\t');
                    if (pair.Length != 2 || !(Easy.Editable(pair[0]) || Advanced.Editable(pair[0]))) continue;
                    string key = pair[0], value = pair[1] == "@default" ? Opts.InGame : pair[1];
                    if (GameSettingMap.Any(m => m[0] == key) || key == "light_rt" || key == "high_fps_detail") continue;
                    if (!LegacyScale(key, value) && !Opts.Get(key).Choices.Any(c => c.Value == value)) continue;
                    _s[key] = value;
                }
                if (!consume) return;
                ResolveSettings(null);
                if (TrySave() && File.ReadAllText(MenuChanges) == text)
                    WriteAtomic(MenuChanges, "");
            } catch (IOException) { }
              catch (UnauthorizedAccessException) { }
        }

        private static string Cell(string text) {
            return text.Replace('\t', ' ').Replace('\r', ' ').Replace('\n', ' ');
        }
        private static string Wire(string value) {
            return value == Opts.InGame ? "@default" : Cell(value);
        }

        public void WriteEasyMenu()
        {
            Directory.CreateDirectory(DataGameDir);
            var menu = new StringBuilder("KXR-EASY-1\n");
            var inherited = InheritedValues();
            if (LegacyScale("upscaler", Get("upscaler"))) inherited["upscaler"] = Get("upscaler");
            foreach (var p in inherited)
                menu.AppendLine("inherit\t" + p.Key + "\t" + Cell(p.Value));
            foreach (var r in PerformanceRules.Pairs) {
                // In-game conflict rules may only target a visible choice.
                var rule = LegacyScale(r[3], r[5]) ? r.Take(5).Concat(new[] { "@default" }).ToArray() : r;
                menu.AppendLine("rule\t" + String.Join("\t", rule));
            }
            foreach (var r in PerformanceRules.GamePairs)
                menu.AppendLine("rule\t" + String.Join("\t", r));
            AppendSections(menu, Easy.Sections, false);
            menu.AppendLine("advanced");
            AppendSections(menu, Advanced.Pages(MenuGpu).Select(p => new[] {
                p.id == "engine" ? "Engine / " + p.t : p.t
            }.Concat(p.keys).ToArray()), true);
            WriteAtomic(Path.Combine(DataGameDir, "kxr-easy.tsv"), menu.ToString());
        }

        private void AppendSections(StringBuilder menu, IEnumerable<string[]> sections, bool advanced)
        {
            foreach (var section in sections) {
                var keys = section.Skip(1).Where(GameControl).Where(Offered).ToArray();
                if (keys.Length == 0) continue;
                menu.Append("section\t").AppendLine(Cell(section[0]));
                foreach (string key in keys) {
                    var opt = Opts.Get(key);
                    var mapped = GameSettingMap.FirstOrDefault(m => m[0] == key);
                    string target = mapped != null ? mapped[1] : "-";
                    string[][] group = key == "light_rt" ? HighFpsGameIni : key == "high_fps_detail" ? HighFpsDetailGameIni : null;
                    if (group != null) target = String.Join(",", group.Select(p => p[0] + "=" + p[1]));
                    if (opt.Choices == null || opt.Choices.Length == 0) target = "!";
                    menu.AppendLine(String.Join("\t", "row", key, Cell(advanced ? opt.Label : Easy.Label(key)), target,
                        target == "!" ? "-" : Wire(MenuValue(key))));
                    if (advanced) {
                        var def = (opt.Choices ?? new Choice[0]).FirstOrDefault(c => c.Value == opt.Default);
                        menu.AppendLine(String.Join("\t", "about", Cell(opt.Help ?? ""),
                            def == null ? "" : Cell(ChoiceLabel(opt, def))));
                    }
                    if (target == "!") continue; // never send folder paths or arbitrary text
                    foreach (var c in opt.Choices) {
                        menu.AppendLine(String.Join("\t", "choice", Wire(c.Value), Cell(ChoiceLabel(opt, c))));
                    }
                }
            }
        }
    }
}
