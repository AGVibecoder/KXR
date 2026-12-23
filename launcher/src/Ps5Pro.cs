using System.Linq;

namespace KestrelLauncher
{
    internal sealed partial class Store
    {
        // Community estimate of the PS5 Pro picture, not Sony's settings. A value is here when most of
        // these name it: larp's PS5 Pro preset (Kelvaroq, Sousa), VODKA's (tequila, LMB), larp-more-better's
        // (in Ryuki) and Sauce's Pro. Where they disagree, the game's own Series X level is used.
        // Upscaling, frame generation and everything not listed follow Recommended.
        private static readonly string[][] Ps5ProChanges = {
            new[] { "upscaler", "fsr41" }, new[] { "upscaler_mode", "quality" },
            new[] { "frame_generator", "xess" }, new[] { "frame_generation", "2x" },
            new[] { "allow_rt", "1" }, new[] { "base_quality_profile", "default" },
            // Ray tracing and reflections.
            new[] { "reflection_opaque", "auto" }, new[] { "reflection_glass", "auto" }, new[] { "reflection_water", "auto" },
            new[] { "gi_quality", "high" }, new[] { "reflection_quality", "high" }, new[] { "mirror_quality", "high" },
            new[] { "bvh_quality", "ultra" }, new[] { "rt_sun_shadows", "low" }, new[] { "rt_local_shadows", "low" },
            new[] { "rt_lod_light_shadows", "on" }, new[] { "rt_dynamic_shadows", "on" },
            // Light and shadow.
            new[] { "lighting_quality", "high" }, new[] { "directional_shadow_quality", "high" },
            new[] { "local_shadow_quality", "high" }, new[] { "shadow_soft_shadows", "high" },
            new[] { "directional_screen_space_shadow_quality", "2" }, new[] { "shadow_alpha_shadow_quality", "high" },
            new[] { "shadow_alpha_tinted_shadows", "on" }, new[] { "shadow_grass_shadows", "high" },
            new[] { "shadow_long_shadows", "on" }, new[] { "shadow_particle_shadows", "on" },
            new[] { "world_height_shadow_quality", Opts.InGame },
            new[] { "volumetrics_quality", Opts.InGame }, new[] { "volumetrics_lighting", "medium" },
            new[] { "volumetrics_full_res", "on" }, new[] { "timecycle_quality", "medium" },
            // Surfaces, people and water.
            new[] { "particles", "high" }, new[] { "subsurface_scatter_quality", "high" }, new[] { "pom_quality", "high" },
            new[] { "tessellation", "high" }, new[] { "tree_tessellation_enabled", "off" }, new[] { "decal_quality", "high" },
            new[] { "deepsurface_quality", "high" }, new[] { "damage_models_enabled", "on" }, new[] { "fur_display_quality", "high" },
            new[] { "hair_gpu_memory_budget", "high" }, new[] { "hair_simulation_quality", "high" },
            new[] { "water_lighting_quality", "high" }, new[] { "water_simulation_quality", "high" },
            new[] { "water_surface_wave_sim_quality", "high" }, new[] { "vehicle_hd", "2" },
            // Textures.
            new[] { "texture_quality", "high" }, new[] { "texture_streaming_quality", "medium" },
            new[] { "ped_max_texture_quality", "high" }, new[] { "ped_prop_max_texture_quality", "high" },
            new[] { "vehicle_tex", "ultra" }, new[] { "weapon_max_texture_quality", "medium" },
            new[] { "decoration_resolution_shift", "0" }, new[] { "async_compute_enabled", "on" },
            // Camera effects as on the console.
            new[] { "motion_blur", Opts.InGame }, new[] { "depth_of_field", Opts.InGame }, new[] { "vignette", Opts.InGame },
            new[] { "heat_haze", Opts.InGame }
        };
        // Built at first use: static fields of the other files of this class may not be set before.
        private static string[][] _ps5Pro;
        private static string[][] Ps5ProPicture
        {
            get {
                return _ps5Pro ?? (_ps5Pro = RecommendedPicture
                    .Where(p => Ps5ProChanges.All(c => c[0] != p[0])).Concat(Ps5ProChanges).ToArray());
            }
        }

        public bool Ps5ProActive() { return PictureActive(Ps5ProPicture, "ui_ps5pro_preset"); }
        public void ApplyPs5Pro() { ApplyPicture(Ps5ProPicture, "ui_ps5pro_preset"); }
    }
}