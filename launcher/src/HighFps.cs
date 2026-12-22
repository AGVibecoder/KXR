using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

namespace KestrelLauncher
{
    internal sealed partial class Store
    {
        // Frozen High FPS candidate. Do not inherit settings from another preset.
        // Screen resolution, installation paths and setup state belong to this PC.
        private static readonly string[][] HighFpsValues = {
            new[] { "reflection_opaque", "auto" }, new[] { "reflection_glass", "auto" }, new[] { "reflection_water", "auto" },
            new[] { "console", "Xbox Series X" },
            new[] { "hud_placement", Opts.InGame },
            new[] { "hud_scale", Opts.InGame },
            new[] { "hud_edge", "100%" },
            new[] { "hud_bottom", "0%" },
            new[] { "display_mode", "borderless" },
            new[] { "fps", "off" },
            new[] { "desired_fps", Opts.InGame },
            new[] { "vsync", "0" },
            new[] { "hdr", "0" },
            new[] { "hdr_paper_white", "150" },
            new[] { "hdr_peak", "auto" },
            new[] { "upscaler", "fsr" },
            new[] { "upscaler_mode", "quality" },
            new[] { "title_taa", "off" },
            new[] { "sharpening", "1" },
            new[] { "frame_generation", "2x" },
            new[] { "frame_generator", "xess" },
            new[] { "mvfg_target", "off" }, new[] { "mvfg_strength", "0" },
            new[] { "texture_detail", Opts.InGame },
            new[] { "texture_streaming_quality", "ultra" },
            new[] { "max_tex_upgrades", "5" },
            new[] { "exposure", Opts.InGame },
            new[] { "texture_bias", "off" },
            new[] { "aniso_16", "0" },
            new[] { "hair_shadows", "0" },
            new[] { "directional_shadow_quality", "low" },
            new[] { "taa", Opts.InGame },
            new[] { "sharpen_intensity", Opts.InGame },
            new[] { "antilag2", Opts.InGame },
            new[] { "reflex", Opts.InGame },
            new[] { "nvapi_cvv", Opts.InGame },
            new[] { "graphics_quality_preset", Opts.InGame },
            new[] { "texture_quality", Opts.InGame },
            new[] { "contrast", Opts.InGame },
            new[] { "saturation", Opts.InGame },
            new[] { "low_latency", Opts.InGame },
            new[] { "vignette", Opts.InGame },
            new[] { "heat_haze", Opts.InGame },
            new[] { "depth_of_field", Opts.InGame },
            new[] { "allow_rt", "1" },
            new[] { "light_rt", "1" },
            new[] { "rt_sun_shadows", "low" },
            new[] { "rt_local_shadows", "low" },
            new[] { "rt_lod_light_shadows", "off" },
            new[] { "rt_dynamic_shadows", "off" },
            new[] { "bvh_quality", Opts.InGame },
            new[] { "reflection_quality", "low" },
            new[] { "gi_quality", "high" },
            new[] { "volumetrics_quality", "low" },
            new[] { "volumetrics_lighting", "low" },
            new[] { "volumetrics_full_res", Opts.InGame },
            new[] { "weather_recovery", "0" },
            new[] { "neural", "off" },
            new[] { "neural_card", "amd" },
            new[] { "neural_sync", Opts.InGame },
            new[] { "neural_style", Opts.InGame },
            new[] { "neural_strength", Opts.InGame },
            new[] { "neural_preset", Opts.InGame },
            new[] { "neural_follow", Opts.InGame },
            new[] { "manual_mip_bias", "-0.5" },
            new[] { "tex_lod_scale_global", "0.75" },
            new[] { "tex_lod_scale_buildings", Opts.InGame },
            new[] { "tex_lod_scale_objects", Opts.InGame },
            new[] { "tex_lod_scale_hd", Opts.InGame },
            new[] { "tex_lod_scale_orphan_hd", Opts.InGame },
            new[] { "tex_lod_scale_mat_high", Opts.InGame },
            new[] { "tex_lod_scale_mat_med", Opts.InGame },
            new[] { "tex_lod_scale_mat_low", Opts.InGame },
            new[] { "tex_lod_scale_lod", Opts.InGame },
            new[] { "tex_lod_scale_slod1", Opts.InGame },
            new[] { "tex_lod_scale_slod2", Opts.InGame },
            new[] { "tex_lod_scale_slod3", Opts.InGame },
            new[] { "tex_lod_scale_slod4", Opts.InGame },
            new[] { "ped_max_texture_quality", Opts.InGame },
            new[] { "ped_prop_max_texture_quality", Opts.InGame },
            new[] { "weapon_max_texture_quality", Opts.InGame },
            new[] { "decoration_resolution_shift", Opts.InGame },
            new[] { "local_shadow_quality", Opts.InGame },
            new[] { "shadow_soft_shadows", Opts.InGame },
            new[] { "directional_screen_space_shadow_quality", Opts.InGame },
            new[] { "shadow_alpha_shadow_quality", Opts.InGame },
            new[] { "shadow_alpha_tinted_shadows", Opts.InGame },
            new[] { "shadow_grass_shadows", Opts.InGame },
            new[] { "shadow_long_shadows", Opts.InGame },
            new[] { "shadow_particle_shadows", Opts.InGame },
            new[] { "world_height_shadow_quality", "1" },
            new[] { "lighting_quality", "low" },
            new[] { "mirror_quality", "low" },
            new[] { "subsurface_scatter_quality", "low" },
            new[] { "tessellation", Opts.InGame },
            new[] { "tree_tessellation_enabled", "off" },
            new[] { "pom_quality", Opts.InGame },
            new[] { "alpha_transmission", Opts.InGame },
            new[] { "decal_quality", Opts.InGame },
            new[] { "deepsurface_quality", Opts.InGame },
            new[] { "imposter_quality", Opts.InGame },
            new[] { "damage_models_enabled", Opts.InGame },
            new[] { "fur_display_quality", "low" },
            new[] { "hair_gpu_memory_budget", "low" },
            new[] { "hair_simulation_quality", "low" },
            new[] { "water_quality", Opts.InGame },
            new[] { "water_lighting_quality", Opts.InGame },
            new[] { "water_simulation_quality", Opts.InGame },
            new[] { "water_surface_wave_sim_quality", Opts.InGame },
            new[] { "water_tessellation_quality", Opts.InGame },
            new[] { "water_reflection_res_x", Opts.InGame },
            new[] { "water_reflection_res_y", Opts.InGame },
            new[] { "water_reflection_ssr", Opts.InGame },
            new[] { "vrs_enabled", Opts.InGame },
            new[] { "ssro_sample_count", "1" },
            new[] { "async_compute_enabled", Opts.InGame },
            new[] { "transfer_queues_enabled", Opts.InGame },
            new[] { "motion_blur", "off" },
            new[] { "motion_blur_limit", Opts.InGame },
            new[] { "motion_blur_scale", Opts.InGame },
            new[] { "gamma", Opts.InGame },
            new[] { "lens_flares_screen_res_div_exponent", Opts.InGame },
            new[] { "timecycle_quality", Opts.InGame },
            new[] { "map_msaa", "off" },
            new[] { "sync_interval", Opts.InGame },
            new[] { "scaling_mode", Opts.InGame },
            new[] { "language", Opts.InGame },
            new[] { "chunks", "0" },
            new[] { "chunks_active", "0" },
            new[] { "chunks_release", "0" },
            new[] { "chunks_lead", "1" },
            new[] { "tex_links", "0" },
            new[] { "midlayer_budget", "0" },
            new[] { "vram_line", "0" },
            new[] { "shader_d2", "0" },
            new[] { "fixed_state_cache", "1" },
            new[] { "host_ia_cache", "1" },
            new[] { "delta_root_constants", "1" },
            new[] { "empty_work_skip", "1" },
            new[] { "entry_cache", "1" },
            new[] { "upload_pool", "1" },
            new[] { "wddm_batch", "1" },
            new[] { "dma_copy_coalesce", "1" },
            new[] { "compute_chain", "0" },
            new[] { "compute_chain_tex", "1" },
            new[] { "barrier_coalesce", "0" },
            new[] { "sync_after_compute", "1" },
            new[] { "narrow_indirect", "1" },
            new[] { "scoped_copy_barrier", "1" },
            new[] { "deep_barriers", "1" },
            new[] { "copy_batch_barriers", "1" },
            new[] { "opt_barrier_dedup", "1" },
            new[] { "opt_draw_fast", "1" },
            new[] { "opt_gpu_upload_staging", "1" },
            new[] { "kestrel_rt_sites", "1" },
            new[] { "larp_texture_at_cache", "1" },
            new[] { "larp_copy_memo", "1" },
            new[] { "larp_descriptor_stripes", "1" },
            new[] { "rt_narrow_barriers", "1" },
            new[] { "rt_parallel_blas", "1" },
            new[] { "smart_split", "1" },
            new[] { "chunks_atlas", "0" },
            new[] { "tex_atlas", "auto" },
            new[] { "chunks_max", "8000" },
            new[] { "pipeline_mode", "compile-all" },
            new[] { "preload_threads", "high" },
            new[] { "pipeline_wait", "0" },
            new[] { "native_f16", "auto" },
            new[] { "fast_permute", "1" },
            new[] { "shader_loop_exit", "auto" },
            new[] { "shader_join_edges", "auto" },
            new[] { "one_queue", "0" },
            new[] { "stream_budget", "default" },
            new[] { "high_fps_detail", "1" },
            new[] { "lod_scale", "0.75" },
            new[] { "small_cull", "1" },
            new[] { "grass", "0.75" },
            new[] { "trees", "medium" },
            new[] { "vehicle_bias", "0.5" },
            new[] { "vehicle_hd", "1" },
            new[] { "vehicle_tex", Opts.InGame },
            new[] { "particles", "medium" },
            new[] { "controls", "auto" },
            new[] { "prompts", "auto" },
            new[] { "direct_mouse", "1" },
            new[] { "mouse_sens", "0.0015" },
            new[] { "first_person", Opts.InGame },
            new[] { "kb_driving", "0" },
            new[] { "ds_triggers", "1" },
            new[] { "diag_log", "0" },
            new[] { "diag_frames", "0" },
            new[] { "cpu_profile", "0" },
            new[] { "overrides", "" },
            new[] { "kestrel_gpu_memory", "1" },
            new[] { "after_launch", "close" },

            new[] { "mods_enabled", "0" },
        };
        private static readonly HashSet<string> HighFpsInGame = new HashSet<string>(StringComparer.OrdinalIgnoreCase) {
            "controls", "prompts", "after_launch", "mods_enabled", "console", "hud_placement", "hud_scale", "language", "preload_threads", "first_person"
        };
        // Raw game options outside GameSettingMap. Mirror active launcher overrides
        // so an older value on disk cannot win after a restart.
        private static readonly string[][] HighFpsExtraFields = {
            new[] { "frame_rate", "300" },
            new[] { "upscaler", "fsr" },
            new[] { "upscaler_mode", "quality" },
            new[] { "upscaler_sharpening", "1" },
            new[] { "exposure", "default" },
            new[] { "frame_generation", "2x" },
            new[] { "frame_generator", "xess" },
            new[] { "texture_detail", "default" },
            new[] { "keep_graphics_pipelines", "default" },
            new[] { "neural_rendering", "default" },
            new[] { "neural_sync", "default" },
            new[] { "neural_style", "default" },
            new[] { "neural_strength", "default" },
            new[] { "neural_preset", "default" },
            new[] { "neural_follow_motion", "default" },
            new[] { "low_latency", "default" },
            new[] { "vignette", "default" },
            new[] { "heat_haze", "default" },
            new[] { "depth_of_field", "default" },
        };

        public bool HighFpsActive()
        {
            return HighFpsValues.All(p => Get(p[0]) == p[1]
                && (Get("ui_f10_" + p[0]) == "1") == HighFpsInGame.Contains(p[0]));
        }

        public void ApplyHighFps()
        {
            // Consume pending F10/F11 changes first, including the player's resolution.
            ReadF10();
            var profile = HighFpsValues.ToDictionary(p => p[0], p => p[1]);
            var fields = GameSettingMap.Where(m => profile.ContainsKey(m[0]))
                .Select(m => new[] { m[1], profile[m[0]] == Opts.InGame ? "default" : profile[m[0]] })
                .Concat(HighFpsExtraFields).ToArray();
            UpdateGameSettingsIni(fields);
            foreach (var p in HighFpsValues) {
                _s[p[0]] = p[1];
                var owner = "ui_f10_" + p[0];
                if (HighFpsInGame.Contains(p[0])) _s[owner] = "1";
                else _s.Remove(owner);
            }
            _s.Remove("ui_console_preset");
            _s.Remove("ui_ingame_preset");
            _s.Remove("ui_recommended_preset");
            SyncGameGraphics();
            ResolveSettings(null);
            if (!TrySave()) throw new IOException("Could not save the High FPS preset.");
        }
    }
}
