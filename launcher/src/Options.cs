// Kestrel launcher: the settings table and the rules between settings.
// Carried over unchanged from the classic launcher (launcher/Launcher.cs) so
// both launchers read and write launcher-settings.ini the same way.
using System;
using System.Collections.Generic;
using System.Linq;

namespace KestrelLauncher
{
    internal static class Brand
    {
        public const string Name = "KXR";
        public const string Exe = "kxr37-n7.exe";
        public const string RuntimeHash = "B9428FE956C8F712D6E10C08F21DBB9A420A28789B1FE624D67C26A6B79CF94F";
        public const string TitleExe = "game_scarlett_master.exe";
        public const string Repo = "AGVibecoder/KXR";
        public const string Version = "v1.3";
        public const string AssetName = "KXR-Setup.exe";
    }
    internal enum Kind { Choice, Toggle, Text, Folder }

    internal class Choice
    {
        public readonly string Label;
        public readonly string Value;
        public Choice(string label, string value) { Label = label; Value = value; }
    }

    // One setting: its ini key, what the user reads, and its choices.
    internal class Opt
    {
        public string Key;
        public string Label;
        public string Help;
        public Kind Kind;
        public Choice[] Choices;
        public string Default;
    }

    internal static class Opts
    {
        // Keep the legacy serialized value for existing profiles. No launcher override.
        public const string InGame = "In-game (F10)";
        public const string DefaultFpsCap = "120";
        public static readonly Dictionary<string, Opt> ByKey = new Dictionary<string, Opt>();

        private static Choice C(string label, string value) { return new Choice(label, value); }
        private static Choice C(string both) { return new Choice(both, both); }
        private static Choice G() { return new Choice("Game default", InGame); }

        private static void Add(string key, string label, Kind kind, string def, string help, params Choice[] choices)
        {
            ByKey[key] = new Opt { Key = key, Label = label, Kind = kind, Default = def, Help = help, Choices = choices };
        }

        private static void Toggle(string key, string label, bool def, string help)
        {
            Add(key, label, Kind.Toggle, def ? "1" : "0", help, C("Off", "0"), C("On", "1"));
        }

        public static readonly List<string> EngineKeys = new List<string>();
        private static void AddEngine(string key, string label, string help, params Choice[] choices)
        {
            EngineKeys.Add(key);
            var all = new List<Choice> { G() };
            all.AddRange(choices);
            Add(key, label, Kind.Choice, InGame, help + " (saved to settings.ini).", all.ToArray());
        }
        private static void AddEngineQuality(string key, string label, string help)
        {
            AddEngine(key, label, help, C("Low", "low"), C("Medium", "medium"), C("High", "high"), C("Ultra", "ultra"));
        }
        private static void AddEngineSwitch(string key, string label, string help)
        {
            AddEngine(key, label, help, C("Off", "off"), C("On", "on"));
        }
        private static void AddEngineVals(string key, string label, string help, params string[] vals)
        {
            AddEngine(key, label, help, vals.Select(v => C(v)).ToArray());
        }

        public static Opt Get(string key) { return ByKey[key]; }
        public static readonly List<string> AtlasKeys = new List<string>();
        private static void AtlasToggle(string key, bool def)
        {
            AtlasKeys.Add(key);
            string label = key.Replace('_', ' ');
            Toggle(key, char.ToUpperInvariant(label[0]) + label.Substring(1), def, "Atlas Package option LARP_" + key.ToUpperInvariant());
        }

        static Opts()
        {
            // Game
            Add("game_dir", "Game files / exe", Kind.Folder, "",
                "Pick " + Brand.TitleExe + " directly or choose the folder holding your unpacked game files.");
            Add("console", "Console profile", Kind.Choice, "Xbox Series X",
                "Which console the game believes it runs on. Series S uses lighter settings in the game itself.",
                C("Series X", "Xbox Series X"), C("Series S", "Xbox Series S"));

            // Display
            Add("resolution", "Resolution", Kind.Choice, "Title Default",
                "For extra sharpness, try one step up from your screen. More pixels cost FPS, so go one step at a time.\n1920×1080 → 2560×1440      •      2560×1440 → 3840×2160      •      2560×1080 → 3440×1440",
                C("Game default", "Title Default"), C("1280 x 720", "1280x720"), C("1664 x 936", "1664x936"),
                C("1920 x 1080", "1920x1080"), C("2560 x 1440", "2560x1440"), C("3440 x 1440", "3440x1440"),
                C("3840 x 2160", "3840x2160"), C("5120 x 1440", "5120x1440"));
            Add("hud_placement", "HUD placement", Kind.Choice, InGame,
                "Experimental LarpCity radar layout. Applies on next launch at ultrawide resolutions.",
                G(), C("Centered","centered"), C("Screen edges","screen edges"));
            Add("hud_scale", "HUD scale", Kind.Choice, InGame,
                "Size of the lower-left radar on ultrawide displays.",
                G(), C("50%","50%"),C("75%","75%"),C("100%","100%"),C("125%","125%"),C("150%","150%"));
            Add("hud_edge", "Custom - towards edge", Kind.Choice, "100%",
                "Custom HUD only. 0% keeps the radar in the centered 16:9 area. 100% moves it to the left edge.",
                C("0%","0%"),C("25%","25%"),C("50%","50%"),C("75%","75%"),C("100%","100%"));
            Add("hud_bottom", "Custom - bottom margin", Kind.Choice, "0%",
                "Custom HUD only. Raise the radar by a percentage of the screen height.",
                C("0%","0%"),C("2%","2%"),C("4%","4%"),C("6%","6%"),C("8%","8%"),C("10%","10%"));
            Add("display_mode", "Display mode", Kind.Choice, "borderless",
                "Borderless is a window the size of the screen: quick to alt-tab out of.",
                C("Borderless", "borderless"), C("Fullscreen", "fullscreen"), C("Windowed", "windowed"));
            Add("fps", "FPS cap", Kind.Choice, DefaultFpsCap,
                "Choose a frame rate limit. Max requests 300 FPS. This leaves the VISE tick rate unchanged.",
                C("30 FPS", "30"), C("40 FPS", "40"), C("60 FPS", "60"),
                C("120 FPS", DefaultFpsCap), C("240 FPS", "240"), C("Max (300 FPS)", "off"));
            Add("desired_fps", "Desired FPS", Kind.Choice, InGame,
                "Off leaves the game's preference unchanged. A selected value applies on launch. Its effect on performance is unverified.",
                C("Off", InGame), C("30 fps", "30"), C("40 fps", "40"), C("60 fps", "60"));
            Toggle("vsync", "V-Sync", false, "No tearing; caps the frame rate at the screen's refresh rate.");
            Toggle("hdr", "HDR", false, "HDR10 output requires Windows HDR. Restart the game after changing HDR settings.");
            Add("hdr_paper_white", "HDR interface brightness", Kind.Choice, "150",
                "Brightness of the interface in nits on HDR output. Applies at startup.",
                C("80"), C("100"), C("150"), C("200"), C("250"), C("300"), C("400"), C("500"));
            Add("hdr_peak", "HDR peak brightness", Kind.Choice, "auto",
                "Peak luminance reported to the game in nits. Auto uses the Windows display reading at startup.",
                C("Auto", "auto"), C("400"), C("600"), C("800"), C("1000"), C("1400"), C("2000"), C("4000"));

            // Graphics
            Add("upscaler", "Upscaler", Kind.Choice, "fsr",
                "Auto lets the driver and runtime choose an FSR version. FSR 3.1 uses conventional upscaling. FSR 4.1 Neural uses a newer FSR 4 model that also runs on older Radeon GPUs.\n\nRX 6000 (RDNA 2) and RX 7000 (RDNA 3) use INT8. RX 9000 (RDNA 4) uses FP8. Selected Ryzen AI and Z2 Extreme chips (RDNA 3.5) and Z2 A (RDNA 2) also support INT8.\n\nIf the requested version is unavailable, KXR uses Auto. Restart to apply. OptiScaler uses XeSS input and its own sharpening controls.",
                G(), C("AMD FSR · Auto", "fsr"), C("FSR 3.1", "fsr31"), C("FSR 4.1 Neural", "fsr41"), C("OptiScaler (XeSS input)", "optiscaler"), C("DLSS (NVIDIA)", "dlss"));
            Add("upscaler_mode", "Upscaler quality", Kind.Choice, InGame,
                "Render size while upscaling: native 1.0, ultra quality 0.77, quality 0.67, balanced 0.58, performance 0.5, ultra performance 0.33.",
                G(), C("Native", "native"), C("Ultra quality", "ultra quality"), C("Quality", "quality"),
                C("Balanced", "balanced"), C("Performance", "performance"), C("Ultra performance", "ultra performance"));
            Add("title_taa", "Game TAA", Kind.Choice, "off",
                "Temporal anti-aliasing smooths edges across frames. Enabling this switches away from external upscaling. Applies on next launch.",
                C("Off", "off"), C("On", "on"));
            Add("sharpening", "Sharpening", Kind.Choice, InGame, "How much the upscaled picture is sharpened.",
                G(), C("Off", "off"), C("0.1"), C("0.2"), C("0.3"), C("0.4"), C("0.5"), C("0.6"), C("0.7"), C("0.8"), C("0.9"), C("1"));
            Add("frame_generation", "Frame generation", Kind.Choice, InGame,
                "We recommend Off for the most responsive controls. Choose 2× or higher for smoother motion with a compatible upscaler.",
                G(), C("Off", "off"), C("2x"), C("3x"), C("4x"));
            Add("frame_generator", "Frame generator", Kind.Choice, "fsr",
                "Recommended and High FPS use Intel XeSS FG at 2x. Restart when switching to or from XeSS. AMD FSR supports 2x. MVFG supports up to 4x.",
                C("Intel XeSS FG (2x)", "xess"), C("MVFG (up to 4x)", "mvfg"), C("AMD FSR", "fsr"));
            Add("mvfg_target", "Variable framegen FPS target", Kind.Choice, "off",
                "Choose a target for real and generated frames combined. Real FPS can exceed it. FSR and XeSS add at most one frame per real frame. XeSS experimentally skips some interpolations and controls its own timing. Off uses the selected multiplier.",
                C("Off", "off"), C("60 FPS", "60"), C("72 FPS", "72"), C("75 FPS", "75"), C("80 FPS", "80"), C("90 FPS", "90"),
                C("100 FPS", "100"), C("120 FPS", "120"), C("144 FPS", "144"), C("165 FPS", "165"), C("180 FPS", "180"), C("240 FPS", "240"));
            Toggle("mvfg_strength", "Variable framegen strength", false,
                "With Built-in MVFG at 2x and a target selected, allow up to 3x after 0.3 seconds below half the target. At 75 FPS, return to 2x after 1.5 seconds above 40.5 real FPS. Extra frames cost GPU time.");
            Add("texture_detail", "Texture detail", Kind.Choice, InGame,
                "Coarser streamed textures save video memory: each level down takes about 3/4 off the nearest textures.",
                G(), C("Full", "full"), C("One level down", "1 level down"), C("Two levels down", "2 levels down"));
            Add("texture_streaming_quality", "Texture streaming quality", Kind.Choice, "ultra",
                "How aggressively high-resolution world textures stream in. Ultra reduces pop-in (saved to settings.ini).",
                G(), C("Low", "low"), C("Medium", "medium"), C("High", "high"), C("Ultra", "ultra"));
            Add("max_tex_upgrades", "Texture upgrades / frame", Kind.Choice, "5",
                "Maximum texture detail upgrades the streamer makes per frame. Lower values spread upgrades across frames.",
                G(), C("1"), C("2"), C("5"), C("10"), C("20"), C("40"));
            Add("exposure", "Brightness (EV)", Kind.Choice, InGame, "Shifts the picture's exposure.",
                G(), C("-2.0"), C("-1.5"), C("-1.0"), C("-0.75"), C("-0.5"), C("-0.25"), C("0.0"), C("+0.25"), C("+0.5"), C("+0.75"), C("+1.0"), C("+1.5"), C("+2.0"));
            Add("texture_bias", "Texture sharpness", Kind.Choice, "off", "Console includes the second texture bias. Softer reduces that bias based on render size.",
                C("Default", "off"), C("Console", "raw"), C("Softer", "auto"));
            // Legacy profiles use 1 for the 16x override and 0 to keep each sampler's own value.
            Add("aniso_16", "Anisotropic filtering", Kind.Choice, "0",
                "Game default keeps each sampler’s own level. A fixed level replaces it on eligible textures after restarting. Look at roads and floors in the distance.",
                C("Game default", "0"), C("2×", "2"), C("4×", "4"), C("8×", "8"), C("16×", "1"));
            Add("tree_mesh_range", "Tree mesh distance", Kind.Choice, "1",
                "Keep detailed trees farther away. Higher levels use more GPU time and memory. Restart required.",
                C("Game default", "1"), C("1.5×", "1.5"), C("2×", "2"), C("3×", "3"), C("5×", "5"), C("10×", "10"));
            Add("sun_atlas", "Sun shadow atlas", Kind.Choice, "off",
                "Sharper distant shadows use about 216 MB more video memory. Restart required.",
                C("Game default", "off"), C("4096 px", "high"));
            Add("base_quality_profile", "Base graphics profile", Kind.Choice, "default",
                "Chooses the game's starting graphics profile. Your individual settings still apply. Restart required.",
                C("Game default", "default"), C("Series X", "sx"), C("Series S", "ss"), C("PS5", "ps5"), C("PS5 Pro", "ps5pro"));
            Toggle("phone_exposure", "Steady phone exposure", false, "Keep scene brightness stable when opening and closing the phone. Restart required.");
            Add("ds_touchpad", "PlayStation touchpad", Kind.Choice, "off",
                "Use the controller's native input for map pan and pinch zoom. Full adds directional swipes. Split also maps a right-side click to Menu. Restart required.",
                C("Off", "off"), C("Map only", "map"), C("Full", "on"), C("Split click", "split"));
            Toggle("hair_shadows", "Hair in sun shadows", false, "Include hair in tiled sun shadows on game version 1.0.2.1.");
            Add("directional_shadow_quality", "Sun shadow quality", Kind.Choice, InGame, "Controls ordinary sun shadows independently of ray-traced sun shadows.",
                G(), C("Low","low"), C("Medium","medium"), C("High","high"), C("Ultra","ultra"));
            Add("taa", "Temporal anti-aliasing", Kind.Choice, InGame, "Game anti-aliasing level. An external upscaler can override it.",
                G(), C("Off","0"), C("1"), C("2"));
            Add("sharpen_intensity", "Game sharpening", Kind.Choice, InGame, "Game sharpening strength. Upscaler sharpening is separate.",
                G(), C("0"), C("0.25"), C("0.5"), C("0.75"), C("1"), C("1.25"), C("1.5"), C("2"));
            Add("antilag2", "AMD Anti-Lag 2", Kind.Choice, InGame, "Reduce input latency on supported AMD cards. Inactive with frame generation.",
                G(), C("Off","off"), C("On","on"));
            Add("reflex", "NVIDIA Reflex", Kind.Choice, InGame, "Reduce input latency on supported NVIDIA cards.",
                G(), C("Off","off"), C("On","on"), C("Boost","boost"));
            Add("nvapi_cvv", "NVIDIA CPU-visible VRAM", Kind.Choice, InGame, "Requires compatible NVIDIA hardware and Resizable BAR. Applies at startup.",
                G(), C("Off","off"), C("On","on"));
            AddEngineVals("graphics_quality_preset", "Graphics quality index (experimental)", "The game accepts this index. A visual effect has not been confirmed.", "0","1","2","3");
            AddEngineQuality("texture_quality", "Texture quality (experimental)", "The game accepts this value. A visual effect has not been confirmed. Use Texture detail for streaming resolution.");
            Add("contrast", "Contrast", Kind.Choice, InGame, "Validated picture contrast multiplier (0.75 to 1.25). Works in both SDR and HDR10.",
                G(), C("0.85"), C("0.90"), C("0.95"), C("1.00"), C("1.05"), C("1.10"), C("1.15"), C("1.20"));
            Add("saturation", "Saturation", Kind.Choice, InGame, "Adjust colour intensity in SDR and HDR10. 1.00 keeps the original colours. Recommended uses 1.20. Unavailable in the separate OptiScaler runtime.",
                G(), C("0.75"), C("0.85"), C("0.95"), C("1.00"), C("1.10"), C("1.20"), C("1.30"), C("1.40"));
            Add("low_latency", "Low latency (Anti-Lag 2)", Kind.Choice, InGame,
                "Cross-vendor predictive frame pacing (AMD Anti-Lag 2 control law) for AMD, Intel, and NVIDIA GPUs. Anti-Lag cuts render queue lag while preserving FPS; GPU Wait gives lowest latency (saved to settings.ini).",
                G(), C("Off", "off"), C("Anti-Lag 2", "anti_lag"), C("GPU Wait", "gpu_wait"));
            Add("vignette", "Vignetting", Kind.Choice, InGame,
                "Darkens the edges of the picture. Off removes the final vignette. Changes apply on the next launch.",
                G(), C("On", "on"), C("Off", "off"));
            Add("heat_haze", "Heat haze", Kind.Choice, InGame,
                "Atmospheric hot-air distortion pass. Off skips the full-screen HeatHaze GPU pass live (build 1.0.2.1; saved to settings.ini).",
                G(), C("On", "on"), C("Off", "off"));
            Add("depth_of_field", "Depth of field", Kind.Choice, InGame,
                "Blurs objects outside the camera focus distance. Off keeps more of the scene in focus. Changes apply on the next launch.",
                G(), C("On", "on"), C("Off", "off"));

            // Ray tracing & volumetrics
            Toggle("allow_rt", "Ray tracing", true,
                "On: allows hardware ray tracing. Off: disables DXR/BVH ray tracing completely (LARP_NO_RT=1) and turns Light RT off too (may darken GI/reflections).");
            Toggle("light_rt", "Light RT & Volumetrics", false,
                "Lowers reflections, volumetrics and local RT shadows. Disables distant and moving RT shadows. Switching this off restores game defaults for these five values.");
            Add("rt_sun_shadows", "RT sun shadows", Kind.Choice, InGame, "Ray-traced shadows of the sun (saved to settings.ini).",
                G(), C("Low", "low"), C("Medium", "medium"), C("High", "high"), C("Ultra", "ultra"));
            Add("rt_local_shadows", "RT local shadows", Kind.Choice, InGame, "Ray-traced shadows of local lights (saved to settings.ini).",
                G(), C("Low", "low"), C("Medium", "medium"), C("High", "high"), C("Ultra", "ultra"));
            Add("rt_lod_light_shadows", "RT distant light shadows", Kind.Choice, InGame, "Ray-traced shadows of distant lights (saved to settings.ini).",
                G(), C("Off", "off"), C("On", "on"));
            Add("rt_dynamic_shadows", "RT moving shadows", Kind.Choice, InGame, "Ray-traced shadows of moving objects (saved to settings.ini).",
                G(), C("Off", "off"), C("On", "on"));
            Add("bvh_quality", "RT structure quality (BVH)", Kind.Choice, InGame, "Quality of ray-tracing acceleration structures (saved to settings.ini).",
                G(), C("Low", "low"), C("Medium", "medium"), C("High", "high"), C("Ultra", "ultra"));
            Add("reflection_quality", "Reflection quality", Kind.Choice, InGame, "Choose Default to use the game’s reflection quality, or select a specific level.",
                G(), C("Low", "low"), C("Medium", "medium"), C("High", "high"), C("Ultra", "ultra"));
            Add("reflection_opaque", "Car paint & puddles", Kind.Choice, "auto",
                "Reflection resolution for opaque surfaces including car paint and puddles. Auto uses half resolution with High GI and full resolution with Ultra GI. Half uses half the render width and height. Full uses the render resolution and costs more GPU time. Restart the game to apply.",
                C("Auto", "auto"), C("Half", "half"), C("Full", "full"));
            Add("reflection_glass", "Glass reflections", Kind.Choice, "auto",
                "Reflection resolution for glass and windows. Auto uses half resolution with High GI and full resolution with Ultra GI. Half uses half the render width and height. Full uses the render resolution and costs more GPU time. Restart the game to apply.",
                C("Auto", "auto"), C("Half", "half"), C("Full", "full"));
            Add("reflection_water", "Water reflections", Kind.Choice, "auto",
                "Reflection resolution for water and pools. Auto uses half resolution with High GI and full resolution with Ultra GI. Half uses half the render width and height. Full uses the render resolution and costs more GPU time. Restart the game to apply.",
                C("Auto", "auto"), C("Half", "half"), C("Full", "full"));
            Add("gi_quality", "Global illumination", Kind.Choice, "high", "High is the minimum to avoid lighting artifacts.",
                C("High", "high"), C("Ultra", "ultra"));
            Add("volumetrics_quality", "Volumetrics quality", Kind.Choice, InGame, "Quality of volumetric fog and light shafts (saved to settings.ini).",
                G(), C("Low", "low"), C("Medium", "medium"), C("High", "high"), C("Ultra", "ultra"));
            Add("volumetrics_lighting", "Volumetric lighting", Kind.Choice, InGame, "Quality of lighting inside volumetric effects (saved to settings.ini).",
                G(), C("Low", "low"), C("Medium", "medium"), C("High", "high"), C("Ultra", "ultra"));
            Add("volumetrics_full_res", "Volumetric full resolution", Kind.Choice, InGame, "Ray-march volumetrics at unclamped full resolution (saved to settings.ini).",
                G(), C("Off", "off"), C("On", "on"));
            Toggle("weather_recovery", "Dynamic weather recovery", false, "Restore the weather cycle when scripted weather stays stuck. Experimental on supported game builds. Restart to apply. This does not force rain.");
            Add("neural", "Neural rendering", Kind.Choice, InGame,
                "DLSS 5 neural rendering over the upscaled picture, on AMD through the dlss5nr runtime. The number is the network's share of the picture's size: lower is faster. Needs an upscaler on.",
                G(), C("Off", "off"), C("0.25"), C("0.33"), C("0.5"), C("0.75"), C("1"));
            Add("neural_card", "Neural rendering for", Kind.Choice, "amd",
                "Which version of DLSS 5 neural rendering is used. AMD: the dlss5nr port for Radeon cards. NVIDIA: a placeholder, not supported yet, so neural rendering stays off. The normal DLSS upscaler for NVIDIA cards is under Upscaler.",
                C("AMD", "amd"), C("NVIDIA (not ready yet)", "nvidia"));
            Add("neural_sync", "Neural sync", Kind.Choice, InGame,
                "Every frame waits for the neural network, so nothing trails behind what moves. Costs frame rate: a lower neural resolution or the small network brings it back up.",
                G(), C("On", "on"), C("Off", "off"));
            Add("neural_style", "Neural style", Kind.Choice, InGame, "The look of the neural rendering.",
                G(), C("Default", "default"), C("Natural", "natural"), C("Cinematic", "cinematic"));
            Add("neural_strength", "Neural detail strength", Kind.Choice, InGame, "How strongly the network's detail is laid over the picture (1 = its own).",
                G(), C("0.25"), C("0.5"), C("0.75"), C("1"), C("1.25"), C("1.5"), C("2"));
            Add("neural_preset", "Neural network size", Kind.Choice, InGame, "Large: more detail, slower refreshes. Small: faster refreshes.",
                G(), C("Default", "default"), C("Large", "large"), C("Small", "small"));
            Add("neural_follow", "Neural follows motion", Kind.Choice, InGame, "Between refreshes the result follows the scene's motion (off: it trails behind moving things).",
                G(), C("On", "on"), C("Off", "off"));

            // Engine (all remaining changeable title settings from settings.rs -> settings.ini)
            // Textures & Distance LOD
            AddEngineVals("manual_mip_bias", "Texture level bias (mip bias)", "Manual texture mip bias (below 0 sharper, above 0 blurrier).", "-2", "-1", "-0.5", "0", "0.5", "1");
            AddEngineVals("tex_lod_scale_global", "Texture distance, all", "Texture detail distance scale for all textures.", "0.25", "0.5", "0.75", "1", "1.5", "2", "4");
            AddEngineVals("tex_lod_scale_buildings", "Texture distance, buildings", "Texture detail distance scale for buildings.", "0.25", "0.5", "0.75", "1", "1.5", "2", "4");
            AddEngineVals("tex_lod_scale_objects", "Texture distance, objects", "Texture detail distance scale for objects.", "0.25", "0.5", "0.75", "1", "1.5", "2", "4");
            AddEngineVals("tex_lod_scale_hd", "Texture distance, HD models", "Texture detail distance scale for high-detail models.", "0.25", "0.5", "0.75", "1", "1.5", "2", "4");
            AddEngineVals("tex_lod_scale_orphan_hd", "Texture distance, lone HD", "Texture detail distance scale for high-detail models without a parent.", "0.25", "0.5", "0.75", "1", "1.5", "2", "4");
            AddEngineVals("tex_lod_scale_mat_high", "Texture distance, high mat.", "Texture detail distance scale for high-detail materials.", "0.0625", "0.125", "0.1875", "0.25", "0.375", "0.5", "1");
            AddEngineVals("tex_lod_scale_mat_med", "Texture distance, medium mat.", "Texture detail distance scale for medium-detail materials.", "0.125", "0.25", "0.375", "0.5", "0.75", "1", "2");
            AddEngineVals("tex_lod_scale_mat_low", "Texture distance, low mat.", "Texture detail distance scale for low-detail materials.", "0.25", "0.5", "0.75", "1", "1.5", "2", "4");
            AddEngineVals("tex_lod_scale_lod", "Texture distance, distant", "Texture detail distance scale for distant models.", "0.5", "1", "1.5", "2", "3", "4", "8");
            AddEngineVals("tex_lod_scale_slod1", "Texture distance, far 1", "Texture detail distance scale for far models, level 1.", "1", "2", "3", "4", "6", "8", "16");
            AddEngineVals("tex_lod_scale_slod2", "Texture distance, far 2", "Texture detail distance scale for far models, level 2.", "2", "4", "6", "8", "12", "16", "32");
            AddEngineVals("tex_lod_scale_slod3", "Texture distance, far 3", "Texture detail distance scale for far models, level 3.", "4", "8", "12", "16", "24", "32", "64");
            AddEngineVals("tex_lod_scale_slod4", "Texture distance, far 4", "Texture detail distance scale for far models, level 4.", "8", "16", "24", "32", "48", "64", "128");
            AddEngineQuality("ped_max_texture_quality", "People texture limit", "Highest texture quality of people.");
            AddEngineQuality("ped_prop_max_texture_quality", "People props texture limit", "Highest texture quality of people's props.");
            AddEngineQuality("weapon_max_texture_quality", "Weapon texture limit", "Highest texture quality of weapons.");
            AddEngineVals("decoration_resolution_shift", "Decoration texture shift", "Resolution of decoration textures as a power-of-two shift down.", "0", "1", "2", "3");
            // Shadows
            AddEngineQuality("local_shadow_quality", "Local shadow quality", "Quality of the shadows of local lights.");
            AddEngineQuality("shadow_soft_shadows", "Soft shadows", "Quality of soft shadows.");
            AddEngineVals("directional_screen_space_shadow_quality", "Sun screen-space shadows", "Quality of the sun's screen-space shadows.", "0", "1", "2", "3");
            AddEngineQuality("shadow_alpha_shadow_quality", "See-through shadow quality", "Quality of shadows of see-through surfaces.");
            AddEngineSwitch("shadow_alpha_tinted_shadows", "Tinted see-through shadows", "Tinted shadows of see-through surfaces.");
            AddEngineQuality("shadow_grass_shadows", "Grass shadows", "Quality of grass shadows.");
            AddEngineSwitch("shadow_long_shadows", "Long shadows", "Enables long shadows.");
            AddEngineSwitch("shadow_particle_shadows", "Particle shadows", "Enables shadows cast by particles.");
            AddEngineVals("world_height_shadow_quality", "Height-map shadow quality", "Quality of the world height-map shadows.", "0", "1", "2", "3");
            // Lighting, Materials & Geometry
            AddEngineQuality("lighting_quality", "Lighting quality", "Overall lighting quality.");
            AddEngineQuality("mirror_quality", "Mirror quality", "Quality of mirror reflections.");
            AddEngineQuality("subsurface_scatter_quality", "Subsurface scattering", "Quality of subsurface scattering (skin and similar materials).");
            AddEngineQuality("tessellation", "Tessellation", "Overall tessellation level.");
            AddEngineSwitch("tree_tessellation_enabled", "Tree tessellation", "Enables tessellation on trees.");
            AddEngineQuality("pom_quality", "Parallax occlusion quality", "Quality of parallax occlusion mapping.");
            AddEngineQuality("alpha_transmission", "Light through thin surfaces", "Quality of light passing through thin surfaces (leaves, cloth).");
            AddEngineQuality("decal_quality", "Decal quality", "Quality of decals.");
            AddEngineQuality("deepsurface_quality", "Deep surface quality", "Quality of deformable deep surfaces (snow, mud, sand).");
            AddEngineQuality("imposter_quality", "Imposter quality", "Quality of distant object imposters.");
            AddEngineSwitch("damage_models_enabled", "Damage models", "Damage models of vehicles and objects.");
            AddEngineQuality("fur_display_quality", "Fur display quality", "Quality of fur rendering.");
            AddEngineQuality("hair_gpu_memory_budget", "Hair memory budget", "GPU memory budget allocated for hair.");
            AddEngineQuality("hair_simulation_quality", "Hair simulation quality", "Quality of hair simulation.");
            // Water
            AddEngineQuality("water_quality", "Water quality", "Overall water quality.");
            AddEngineQuality("water_lighting_quality", "Water lighting quality", "Quality of water lighting.");
            AddEngineQuality("water_simulation_quality", "Water simulation quality", "Quality of water simulation.");
            AddEngineQuality("water_surface_wave_sim_quality", "Water wave simulation", "Quality of water surface wave simulation.");
            AddEngineQuality("water_tessellation_quality", "Water tessellation", "Quality of water tessellation.");
            AddEngineVals("water_reflection_res_x", "Water reflection width", "Horizontal resolution of water reflections.", "256", "512", "1024", "2048");
            AddEngineVals("water_reflection_res_y", "Water reflection height", "Vertical resolution of water reflections.", "128", "256", "512", "1024");
            AddEngineSwitch("water_reflection_ssr", "Water screen-space reflection", "Screen-space reflections on water.");
            // Shading, Post-FX & Engine Queues
            AddEngineSwitch("vrs_enabled", "Variable-rate shading (VRS)", "Hardware variable-rate shading for extra GPU headroom.");
            AddEngineVals("ssro_sample_count", "Screen-space samples (SSRO)", "Samples for screen-space reflection and occlusion (lower = faster GPU).", "1", "2", "4", "8");
            AddEngineSwitch("async_compute_enabled", "Asynchronous compute", "Lets the title run work on its asynchronous compute queue.");
            AddEngineSwitch("transfer_queues_enabled", "Transfer queues", "Lets the title use its transfer queues.");
            AddEngineSwitch("motion_blur", "Motion blur", "Blur moving objects and camera movement. Changing this in F10 can trigger a graphics reset.");
            AddEngineVals("motion_blur_limit", "Motion blur limit", "Caps the length of the blur. The game default is 16.", "4", "8", "12", "16", "24", "32");
            AddEngineVals("motion_blur_scale", "Motion blur strength", "Adjusts how much blur you see. The game default is 1.", "0.25", "0.5", "0.75", "1", "1.5", "2");
            AddEngineVals("gamma", "Gamma", "Picture gamma from 0 to 30. The default 15 corresponds to 2.4.", Enumerable.Range(0,31).Select(n => n.ToString()).ToArray());
            AddEngineVals("lens_flares_screen_res_div_exponent", "Lens flare resolution shift", "Lens flare resolution as a power-of-two division of the screen.", "0", "1", "2", "3", "4");
            AddEngineQuality("timecycle_quality", "Time-of-day quality", "Quality of time-of-day lighting and atmospheric effects.");
            AddEngineSwitch("map_msaa", "Map multisampling (MSAA)", "Multisampling of the in-game map.");
            AddEngineVals("sync_interval", "Sync interval", "Display refreshes per frame (used when frame-rate cap is 0).", "1", "2", "3", "4");
            AddEngineVals("scaling_mode", "Render scale (title's)", "The title's internal render scale when DLSS/FSR are off.", "1/1", "1/2", "2/3", "3/4", "4/5", "5/6", "7/8", "9/10", "11/12", "14/15", "29/30");
            AddEngine("language", "Overlay & menu language", "Language for the game menu and performance panel.",
                C("English", "en"), C("Deutsch", "de"), C("Français", "fr"), C("Polski", "pl"),
                C("Türkçe", "tr"), C("简体中文", "zh-CN"), C("繁體中文", "zh-TW"), C("Español", "es"), C("Português (BR)", "pt-BR"));

            // Performance
            AtlasKeys.Add("chunks");
            Toggle("chunks", "Chunks", false, "Build nearby pipelines while moving. Turning this on switches Compile all to Standard. Selecting Compile all turns Chunks off.");
            AtlasKeys.Add("chunks_active");
            Toggle("chunks_active", "Chunk activity logs", false, "Records use over time. Works independently of the chunk loader.");
            AtlasKeys.Add("chunks_release");
            Toggle("chunks_release", "Release distant chunks", false, "Enables Chunks and releases distant pipelines. Enabling Chunks starts with release on.");
            AtlasToggle("chunks_lead", true);
            AtlasToggle("tex_links", false);
            AtlasToggle("midlayer_budget", false);
            AtlasToggle("vram_line", false);
            AtlasToggle("shader_d2", false);
            AtlasToggle("fixed_state_cache", true);
            AtlasToggle("host_ia_cache", true);
            AtlasToggle("delta_root_constants", true);
            AtlasToggle("empty_work_skip", true);
            AtlasToggle("entry_cache", true);
            AtlasToggle("upload_pool", true);
            AtlasToggle("wddm_batch", true);
            AtlasToggle("dma_copy_coalesce", true);
            AtlasKeys.Add("compute_chain");
            Toggle("compute_chain", "Compute chain", false, "Basic compute barriers. Replaces Compute chain tex.");
            AtlasKeys.Add("compute_chain_tex");
            Toggle("compute_chain_tex", "Compute chain tex", true, "Extends Compute chain to compatible textures. Replaces the basic mode.");
            AtlasKeys.Add("barrier_coalesce");
            Toggle("barrier_coalesce", "Barrier coalesce", false, "Merge consecutive barriers without deferred graphics sync. Replaces Sync after compute.");
            AtlasKeys.Add("sync_after_compute");
            Toggle("sync_after_compute", "Sync after compute", true, "Includes barrier coalescing and defers graphics sync. Replaces Barrier coalesce.");
            AtlasToggle("narrow_indirect", true);
            AtlasToggle("scoped_copy_barrier", true);
            AtlasToggle("deep_barriers", true);
            AtlasToggle("copy_batch_barriers", true);
            Toggle("opt_barrier_dedup", "Deduplicate global barriers", true, "Deduplicates and coalesces redundant global barriers per BarrierX call to cut amdxc64 flush overhead (LARP_OPT_BARRIER_DEDUP).");
            Toggle("opt_draw_fast", "Fast draw path (PSO & layout cache)", true, "Dedupes descriptor seqlock reads, caches static layout shape, and skips duplicate PSO keeps per command list (LARP_OPT_DRAW_FAST).");
            Toggle("opt_gpu_upload_staging", "4 MiB GPU_UPLOAD staging arenas", true, "Uses 4 MiB GPU_UPLOAD VRAM arenas sized for RDNA 3 Infinity Cache instead of 16 MiB system arenas (LARP_OPT_GPU_UPLOAD_STAGING).");
            Toggle("kestrel_rt_sites", "RT site tables (58 of 64)", true, "Use Thanontos’ tables for 58 programs. Six stay on bundled shaders to avoid crashes. Off restores all replacements.");
            Toggle("larp_texture_at_cache", "Texture lookup cache", true, "Reuse recent texture lookups on each CPU thread.");
            Toggle("larp_copy_memo", "Buffer lookup cache", true, "Reuse buffer lookups within each command list.");
            Toggle("larp_descriptor_stripes", "Descriptor lock striping", true, "Spread descriptor updates over more locks to reduce CPU contention.");
            AtlasKeys.Add("rt_narrow_barriers");
            Toggle("rt_narrow_barriers", "RT Narrow Barriers", true,
                "Uses scoped ray tracing build barriers. Turning this off also turns off Parallel BLAS.");
            AtlasKeys.Add("rt_parallel_blas");
            Toggle("rt_parallel_blas", "RT Parallel BLAS", true,
                "Allows independent ray tracing structures to build in parallel. Enables Ray tracing and RT Narrow Barriers.");
            AtlasToggle("smart_split", true);
            AtlasKeys.Add("chunks_atlas");
            Add("chunks_atlas", "Atlas pipeline tables", Kind.Choice, "0", "On and Atlas only enable Chunks and switch Compile all to Standard. Atlas only ignores learned cells.", C("Off", "0"), C("On", "1"), C("Atlas only", "only"));
            AtlasKeys.Add("chunks_max");
            AtlasKeys.Add("tex_atlas");
            Add("tex_atlas", "Atlas texture map", Kind.Choice, "auto", "On enables the Mid-Layer budget for texture ranking. Automatic follows the budget switch.", C("Automatic", "auto"), C("On", "1"), C("Off", "0"));
            Add("chunks_max", "Chunk pipeline limit", Kind.Text, "8000", "Maximum pipelines prepared for nearby cells.");
            Add("pipeline_mode", "Shader compiling", Kind.Choice, "compile-all",
                "KXR retains known graphics pipelines and their predicted variants. New content can still introduce new pipelines.",
                C("Compile all", "compile-all"));
            Add("preload_threads", "Compile threads", Kind.Choice, "high",
                "How many CPU threads build shaders at the start.",
                C("High", "high"), C("Max", "max"), C("Medium", "medium"), C("Low", "low"));
            Toggle("pipeline_wait", "Anti-hitch shader wait", false, "Waits up to 8 ms for a shader being built instead of a longer stall.");
            // Atlas Package v2.2 (Atlas, Mid-Layer, Loom; GPL-3.0-or-later): shader options and queue mode.
            Add("native_f16", "Native FP16 math", Kind.Choice, "auto",
                "Use native half precision for compatible operations on supported GPUs. Auto enables it on AMD. Changing this rebuilds shaders.",
                C("Auto (AMD)", "auto"), C("On", "on"), C("Off", "off"));
            Toggle("fast_permute", "Fast byte and register selection", true,
                "Use SAS 1.6 shader translation for byte permutations and indexed reads. Changing this rebuilds shaders.");
            Add("shader_loop_exit", "Shader loop exits", Kind.Choice, "auto",
                "LARP_LOOP_EXIT: a loop stopped by its iteration limit leaves through its own exit, not a return inside the loop, so AMD's shader compiler keeps fewer registers live. " +
                "Auto turns it on for AMD cards. Changing it recompiles shaders once.",
                C("Auto (on for AMD)", "auto"), C("On", "on"), C("Off", "off"));
            Add("shader_join_edges", "Shader join edges", Kind.Choice, "auto",
                "LARP_JOIN_EDGES: empty edge blocks are dropped so a loop has one exit block, as Microsoft's compiler writes it. Exact: nothing else changes. " +
                "Auto turns it on for AMD cards. Changing it recompiles shaders once.",
                C("Auto (on for AMD)", "auto"), C("On", "on"), C("Off", "off"));
            Toggle("one_queue", "Single GPU queue", false,
                "LARP_ONE_QUEUE: the game's compute work runs on the graphics queue in submit order instead of a second queue. " +
                "The Atlas Package recommends it on PC (measured on NVIDIA); off keeps Kestrel's two queues.");
            Add("stream_budget", "Stream budget (MB)", Kind.Text, "default", "Memory for streamed assets; \"default\" lets the game choose.");
            Toggle("high_fps_detail", "Lighter world detail", false,
                "Sets object and grass distance to 0.75, small object culling to 1, trees and particles to medium, vehicle bias to 0.5 and detailed cars to 1. Switching off restores game defaults for these seven values.");
            Add("lod_scale", "Object detail distance", Kind.Choice, InGame, "How far detailed models are drawn (1 = game default). Lower means fewer draws; pop-in comes closer.",
                G(), C("0.25"), C("0.5"), C("0.75"), C("1"), C("1.5"), C("2"));
            Add("small_cull", "Small object cull", Kind.Choice, InGame, "Objects smaller than this are not drawn (1 = game default). Higher means fewer draws.",
                G(), C("0"), C("0.5"), C("1"), C("2"), C("4"));
            Add("grass", "Grass distance", Kind.Choice, InGame, "How far grass detail reaches (1 = game default).",
                G(), C("0.25"), C("0.5"), C("0.75"), C("1"), C("1.5"), C("2"), C("4"));
            Add("trees", "Tree quality", Kind.Choice, InGame, "Quality of trees.",
                G(), C("Low", "low"), C("Medium", "medium"), C("High", "high"), C("Ultra", "ultra"));
            Add("vehicle_bias", "Vehicle detail bias", Kind.Choice, InGame, "Higher: lower-detail car models sooner. Helps in traffic and chases.",
                G(), C("-1"), C("-0.5"), C("0"), C("0.5"), C("1"));
            Add("vehicle_hd", "High-detail vehicles", Kind.Choice, InGame, "How many cars may be in full detail at once.",
                G(), C("0"), C("1"), C("2"), C("3"), C("4"), C("6"), C("8"));
            Add("vehicle_tex", "Vehicle textures", Kind.Choice, InGame, "Highest texture quality of cars.",
                G(), C("Low", "low"), C("Medium", "medium"), C("High", "high"), C("Ultra", "ultra"));
            Add("particles", "Particle quality", Kind.Choice, InGame, "Smoke, sparks, police lights, explosions.",
                G(), C("Low", "low"), C("Medium", "medium"), C("High", "high"), C("Ultra", "ultra"));

            // Controls
            Add("controls", "Input", Kind.Choice, "auto", "Which input the game listens to.",
                C("Automatic", "auto"), C("Mouse and keyboard", "mnk"), C("Controller", "pad"));
            Add("prompts", "Button prompts", Kind.Choice, "auto", "Which buttons the game shows.",
                C("Automatic", "auto"), C("Keyboard", "keys"), C("Xbox", "xbox"), C("PlayStation", "playstation"));
            Toggle("direct_mouse", "Direct mouse camera", true, "The camera follows the mouse 1:1, with no stick smoothing.");
            Add("mouse_sens", "Mouse sensitivity", Kind.Text, "0.0015", "Camera turn per mouse count for the direct mouse camera.");
            Add("first_person", "First-person view", Kind.Choice, InGame, "F7 switches the view in game version 1.0.2.1.", G(), C("Off","off"), C("On","on"));
            Toggle("kb_driving", "Keyboard driving", false, "W and S for gas and brake.");
            Toggle("ds_triggers", "DualSense adaptive triggers", true, "Trigger resistance on a PlayStation 5 controller.");

            // Advanced
            Add("fsr_dir", "FSR folder", Kind.Folder, "", "Folder with the FSR runtime DLLs (amd_fidelityfx_*.dll). Empty: bin\\fsr.");
            Add("dlss_dir", "DLSS folder (NVIDIA)", Kind.Folder, "", "Folder with NVIDIA's DLSS upscaler and frame generation DLLs, for GeForce RTX cards. Empty: bin\\dlss.");
            Add("neural_dir", "Neural rendering folder (AMD)", Kind.Folder, "", "Folder of the dlss5nr runtime (dlss5nr_runtime.dll) or the package above it. Empty: bin\\dlss5nr.");
            Add("neural_dir_nvidia", "Neural rendering folder (NVIDIA)", Kind.Folder, "", "Placeholder: not supported yet. For NVIDIA's own DLSS 5 files later on. Empty: bin\\dlss5-nvidia.");
            Toggle("diag_log", "Diagnostic log", false, "Writes logs\\diag-*.log: one line a second and every hitch.");
            Toggle("diag_frames", "Diagnostic log: every frame", false, "A line for every frame in the diagnostic log.");
            Toggle("cpu_profile", "CPU profile", false, "Writes where CPU time goes into the diagnostic log every 30 seconds. Costs a few % of one core.");
            Add("overrides", "Extra launch variables", Kind.Text, "", "KEY=VALUE; KEY2=VALUE2. Performance rules still apply. Parallel BLAS enables RT Narrow Barriers. Alias sharing stays disabled.");

            // New in the Kestrel launcher. The classic launcher keeps these as unknown keys.
            Toggle("kestrel_gpu_memory", "GPU memory pool", true,
                "Writes eligible geometry straight into a CPU-visible VRAM pool (AMD cards with 19 GiB or more and GPU upload heaps). Turn it off if you see instability or graphical issues.");
            Add("after_launch", "When the game starts", Kind.Choice, "close",
                "What the launcher does once the game is running. The game keeps writing logs\\play.log either way.",
                C("Close the launcher", "close"), C("Minimize", "minimize"), C("Stay open", "stay"));
            Toggle("check_updates", "Check for KXR updates at startup", true,
                "Check the latest stable KXR release on GitHub. You choose whether to download it.");
            Toggle("mods_enabled", "Load mods", true,
                "Loads every .dll and .asi in the mods folder when the game starts. Off passes LARP_NO_MODS=1.");
            Add("mods_host_name", "Host name for mods", Kind.Text, "",
                "Optional. Some mods only start inside a program they recognise: the game goes by this file name while mods load (LARP_HOST_NAME).");
        }
    }
    internal static class PerformanceRules
    {
        // Ordered rules, also exported to F10. Trigger, condition key and allowed values,
        // affected key and conflicting values, replacement. A single pass is idempotent.
        internal static readonly string[][] Pairs = {
            new[] { "*", "allow_rt", "0", "reflection_opaque", "half,full", "auto" },
            new[] { "*", "allow_rt", "0", "reflection_glass", "half,full", "auto" },
            new[] { "*", "allow_rt", "0", "reflection_water", "half,full", "auto" },
            new[] { "antilag2", "antilag2", "on", "frame_generation", "*", "off" },
            new[] { "taa", "taa", "1,2", "upscaler", "fsr,fsr31,fsr41,dlss,optiscaler", "off" },
            new[] { "sharpen_intensity", "sharpen_intensity", "0.25,0.5,0.75,1,1.25,1.5,2", "upscaler", "fsr,fsr31,fsr41,dlss,optiscaler", "off" },
            new[] { "frame_generation", "frame_generation", "2x,3x,4x", "upscaler", "off,game", "fsr" },
            new[] { "upscaler_mode", "upscaler_mode", "ultra quality,quality,balanced,performance,ultra performance", "upscaler", "off,game", "fsr" },
            new[] { "sharpening", "sharpening", "0.1,0.2,0.3,0.4,0.5,0.6,0.7,0.8,0.9,1", "upscaler", "off,game,optiscaler", "fsr" },
            // These rules also drive F10. Only one generator can own presentation.
            new[] { "frame_generator", "frame_generator", "xess", "frame_generation", "*", "2x" },
            new[] { "frame_generator", "frame_generator", "xess", "upscaler", "off,game", "fsr" },
            new[] { "frame_generator", "frame_generator", "mvfg,xess", "upscaler", "optiscaler", "fsr" },
            new[] { "frame_generation", "frame_generation", "3x,4x", "upscaler", "optiscaler", "fsr" },
            new[] { "*", "upscaler", "optiscaler", "frame_generator", "mvfg,xess", "fsr" },
            new[] { "*", "upscaler", "optiscaler", "frame_generation", "3x,4x", "2x" },
            new[] { "*", "upscaler", "optiscaler", "sharpening", "0.1,0.2,0.3,0.4,0.5,0.6,0.7,0.8,0.9,1", "off" },
            new[] { "*", "upscaler", "off,game", "frame_generation", "*", "off" },
            new[] { "*", "upscaler", "off,game", "sharpening", "*", "off" },
            new[] { "*", "upscaler", "off", "upscaler_mode", "*", "native" },
            new[] { "*", "upscaler", "game", "upscaler_mode", "*", "@default" },
            new[] { "frame_generation", "frame_generation", "3x,4x", "frame_generator", "fsr,xess", "mvfg" },
            new[] { "*", "frame_generator", "fsr,xess", "frame_generation", "3x,4x", "2x" },
            new[] { "*", "frame_generator", "fsr,xess", "mvfg_strength", "1", "0" },
            new[] { "*", "upscaler", "optiscaler", "mvfg_strength", "1", "0" },
            new[] { "*", "frame_generation", "off", "mvfg_target", "*", "off" },
            new[] { "*", "frame_generation", "3x,4x", "mvfg_strength", "1", "0" },
            new[] { "*", "mvfg_target", "off", "mvfg_strength", "1", "0" }
        };
        internal static readonly string[][] GamePairs = {
            new[] { "*", "frame_generation", "2x,3x,4x", "antilag2", "on", "off" },
            new[] { "*", "upscaler", "fsr,fsr31,fsr41,dlss,optiscaler", "taa", "1,2", "@default" },
            new[] { "*", "upscaler", "fsr,fsr31,fsr41,dlss,optiscaler", "sharpen_intensity", "0.25,0.5,0.75,1,1.25,1.5,2", "@default" }
        };
        private static bool Matches(string list, string value)
        {
            return list == "*" || list.Split(',').Contains(value == Opts.InGame ? "@default" : value);
        }
        // A saved file has no click order. Preserve full preload and the
        // effective barrier paths that the runtime would already have used.
        internal static bool Resolve(Dictionary<string, string> settings, string changed, Dictionary<string,string> inherited)
        {
            bool dirty = false;
            Func<string, string> get = k => settings.ContainsKey(k) ? settings[k] : Opts.Get(k).Default;
            Func<string, string> current = k => get(k) == Opts.InGame && inherited.ContainsKey(k) ? inherited[k] : get(k);
            Action<string, string> put = (k, v) => {
                if (get(k) != v) { settings[k] = v; dirty = true; }
            };
            if (settings.Remove("native_aa")) dirty = true;
            // Migrate old profiles once. Only the frame generation selector owns the switch.
            string legacy;
            if (settings.TryGetValue("no_frame_gen", out legacy)) {
                if (changed == null && (legacy == "1" || string.Equals(legacy, "on", StringComparison.OrdinalIgnoreCase)))
                    put("frame_generation", "off");
                settings.Remove("no_frame_gen");
                dirty = true;
            }
            foreach (var r in Pairs)
                if ((r[0] == "*" || r[0] == changed) && Matches(r[2], current(r[1])) && Matches(r[4], current(r[3])))
                    put(r[3], r[5] == "@default" ? Opts.InGame : r[5]);
            // A direct click takes priority. A saved RT-off profile must stay RT-off.
            if ((changed == "rt_parallel_blas" || changed == "rt_narrow_barriers") && get(changed) == "1")
                put("allow_rt", "1");
            if (get("allow_rt") == "0") {
                put("rt_narrow_barriers", "0");
                put("rt_parallel_blas", "0");
            } else if (get("rt_parallel_blas") == "1" && get("rt_narrow_barriers") == "0") {
                if (changed == "rt_narrow_barriers") put("rt_parallel_blas", "0");
                else put("rt_narrow_barriers", "1");
            }
            // Only the Mid-Layer ranker consumes the Atlas texture map.
            if (get("tex_atlas") == "1" && get("midlayer_budget") != "1") {
                if (changed == "midlayer_budget") put("tex_atlas", "auto");
                else put("midlayer_budget", "1");
            }
            bool child = (changed == "chunks_atlas" && get("chunks_atlas") != "0")
                      || (changed == "chunks_release" && get("chunks_release") == "1");
            if (child && get("chunks") != "1") {
                put("chunks", "1");
                put("chunks_release", "1");
            }
            if (changed == "chunks" && get("chunks") == "1") put("chunks_release", "1");
            if (get("pipeline_mode") == "compile-all" && get("chunks") == "1") {
                if (child || changed == "chunks") put("pipeline_mode", "default");
                else put("chunks", "0");
            }
            if (get("chunks") != "1") {
                put("chunks_release", "0");
                put("chunks_atlas", "0");
            } else if (!settings.ContainsKey("chunks_release")) put("chunks_release", "1");
            // barriers.rs uses chain || chain_tex and coalesce || sync_after_compute.
            if (get("compute_chain") == "1" && get("compute_chain_tex") == "1")
                put(changed == "compute_chain" ? "compute_chain_tex" : "compute_chain", "0");
            if (get("barrier_coalesce") == "1" && get("sync_after_compute") == "1")
                put(changed == "barrier_coalesce" ? "sync_after_compute" : "barrier_coalesce", "0");
            return dirty;
        }

        internal static string Configure21(System.Collections.Specialized.StringDictionary env, Func<string, string> get)
        {
            var note = "Kestrel 3.6.0";
            foreach (string key in new[] { "KESTREL_RT_SITES", "LARP_TEXTURE_AT_CACHE", "LARP_COPY_MEMO", "LARP_DESCRIPTOR_STRIPES" })
            {
                env[key] = get(key.ToLowerInvariant()) == "0" ? "0" : "1";
                note += " " + key + "=" + env[key];
            }
            return note + Environment.NewLine;
        }

        internal static string Prepare(System.Collections.Specialized.StringDictionary env, bool preloadOnly)
        {
            Func<string, bool> on = k => {
                string v = (env["LARP_" + k] ?? "").Trim();
                return v == "1" || v.Equals("on", StringComparison.OrdinalIgnoreCase);
            };
            // Reconcile custom overrides after they have been merged into the launch environment.
            // (Alias sharing is off in the runtime itself since 2.0: cardmem::share_pool.)
            string noRt = (env["LARP_NO_RT"] ?? "").Trim().ToLowerInvariant();
            if (on("NO_RT") || noRt == "true" || noRt == "yes") {
                env["LARP_RT_PARALLEL_BLAS"] = "0";
                env["LARP_RT_NARROW_BARRIERS"] = "0";
            } else if (on("RT_PARALLEL_BLAS")) {
                env["LARP_RT_NARROW_BARRIERS"] = "1";
            }
            if (on("TEX_ATLAS") || env["LARP_TEX_ATLAS"] == "true")
                env["LARP_MIDLAYER_BUDGET"] = "1";
            if (preloadOnly || on("PRELOAD") || on("PIPELINE_KEEP_ALL") || on("PIPELINE_BUILD_ALL"))
                env["LARP_CHUNKS"] = "0";
            if (!on("CHUNKS")) {
                env["LARP_CHUNKS_RELEASE"] = "0";
                env["LARP_CHUNKS_ATLAS"] = "0";
            }
            if (on("COMPUTE_CHAIN_TEX")) env["LARP_COMPUTE_CHAIN"] = "0";
            if (on("SYNC_AFTER_COMPUTE")) env["LARP_BARRIER_COALESCE"] = "0";
            // Only record known performance flags. Never log arbitrary environment values.
            string[] keys = { "PIPELINE_KEEP_ALL", "PIPELINE_BUILD_ALL", "PIPELINE_USED_ONLY",
                "CHUNKS", "CHUNKS_RELEASE", "CHUNKS_ACTIVE", "CHUNKS_ATLAS", "CHUNKS_LEAD",
                "COMPUTE_CHAIN", "COMPUTE_CHAIN_TEX", "BARRIER_COALESCE", "SYNC_AFTER_COMPUTE",
                "RT_NARROW_BARRIERS", "RT_PARALLEL_BLAS",
                "SHADER_D2", "MIDLAYER_BUDGET", "TEX_LINKS", "NATIVE_F16", "FAST_PERMUTE" };
            return "Performance settings: " + string.Join(" ", keys.Select(k =>
                k + "=" + (env["LARP_" + k] == null ? "auto" :
                (env["LARP_" + k] == "only" ? "only" : (on(k) ? "1" : "0")))).ToArray()) + Environment.NewLine;
        }
    }
}


