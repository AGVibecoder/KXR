<p align="center"><img src="logo.png" width="84" alt="KXR"></p>
<h1 align="center">KXR</h1>
<p align="center"><strong>Kestrel × Ryuki</strong><br>Windows x64 · Direct3D 12</p>
<p align="center"><a href="BUILD.md">Build from source</a> · <a href="https://github.com/AGVibecoder/KXR/releases">Releases</a> · <a href="https://github.com/AGVibecoder/KXR/issues">Report a problem</a></p>

## Thanks to Sousa

**Thank you, Sousa, for reviewing KXR, sharing practical pointers and sending us fixes for v1.2.** We adapted these changes from the handoff.

- **FSR frame generation** — fixes for trails behind cars, double shadows and bright artifacts at the edges of the screen.
- **Lighting** — corrections for headlight illumination and local shadows, plus an AMD workaround for lamp artifacts.
- **Streaming and memory** — faster BCPack decoding, DirectStorage read-ahead, reuse of decompressed data, texture allocation retries and upscaler resource cleanup.
- **CPU and GPU work** — higher priority for graphics recording threads, more room for game tasks, 16-bit shader optimizations and ray-tracing build improvements.
- **Controls and stability** — tree draw distance, sun shadow resolution, base graphics profiles, phone camera exposure, PlayStation touchpad gestures and a guard against crashes from missing child entities.

## KXR changes in 1.2

- **MVFG** now uses the vehicle mask approach from the FSR fixes to handle moving cars, shadows and screen edges.
- **The native Windows launcher** replaces WebView2 and keeps the sunset skyline, presets and Easy and Advanced settings.
- **The portable ZIP** ships alongside the installer. Both include the same runtime and graphics libraries.
- **Recommended** now turns off vignetting, depth of field and motion blur. Select the preset again to apply those defaults to an existing profile.

KXR pairs Kestrel’s pipeline preparation with the Ryuki runtime in one Windows launcher. We built it around two moments you can feel while playing. The first is a hitch when you enter a busy area. The second is the uneven motion you get when your real frame rate changes faster than a fixed frame generator can follow.

## Download 1.2

[Windows installer · 118 MiB](https://github.com/AGVibecoder/KXR/releases/download/v1.2/KXR-1.2-Setup.exe) &nbsp; · &nbsp; [Portable ZIP · 217 MiB](https://github.com/AGVibecoder/KXR/releases/download/v1.2/KXR-1.2-Portable.zip)

Both packages include the same runtime and graphics libraries. The native launcher needs no WebView2. For the ZIP, extract the entire **KXR** folder to a writable location, keep **KXR-Portable.txt** beside the launcher and open **KXR.exe**. KXR verifies and prepares shared binaries locally. No separate graphics library download is required. The source archive is for developers.

## Prepare more of the world before you drive

The first time a game needs a particular combination of shaders and render settings, the graphics driver may need time to build a pipeline. If that happens halfway through a turn, you feel the wait.

KXR scans your local game files, remembers pipeline descriptions from earlier sessions and uses over **10,000 recorded rules** to anticipate related variants. It checks each rule against the shaders and render state before queuing the work. **Compile all** is on by default.

You can also run **Settings → Cache & tools → Build shader cache now** before you play. The preparation run exits when it finishes. KXR builds the cache on your PC, using your GPU and driver. New areas can still introduce unseen pipelines, and driver updates can require another build.

## Choose a frame rate and let generation adjust

With **Recommended**, XeSS can add up to one frame per rendered frame. KXR asks for fewer generated frames when your real FPS goes up and more when it drops. The target starts at **72 FPS**.

| Real FPS | Extra frames per second needed | Target output |
|---:|---:|---:|
| 50 | 22 | 72 FPS |
| 42 | 30 | 72 FPS |
| 36 | 36 | 72 FPS |
| 30 | 30 available at 2× | 60 FPS |

This is a target. Real FPS can exceed it. At 2×, dropping below 36 real FPS puts 72 out of reach. Generated frames can smooth motion while input still follows the game's real frame rate.

**XeSS** controls its own presentation timing. **FSR** also supports a variable target at 2×. **MVFG** supports up to 4× and offers optional variable strength, which can move between 2× and 3× with a delay to prevent rapid switching.

## Choose a starting point

| Preset | Picture | Frame generation |
|---|---|---|
| Recommended | FSR Native, full textures, high volumetrics, vignetting off, depth of field off and motion blur off | XeSS 2× · variable 72 FPS target |
| High FPS | FSR Quality and lighter world detail | XeSS 2× · variable 72 FPS target |
| Console Default | Game defaults with High global illumination | Off |
| Set settings ingame | Keep current choices and edit them in game | Player controlled |

Presets keep your chosen resolution. Save and name your own presets in Easy or Advanced. The 120 Hz game tick, the real FPS cap and the frame generation target are separate controls.

## Choose where the cache goes

In **KXR 1.2**, choose a folder during setup or open **Settings → Cache & tools**. You can see cache usage and free space there. KXR uses the installation folder by default. Choose **Browse** to put shaders, pipelines, streamed data and images in a dedicated **KXR Cache** folder on a local drive.

- **Move existing cache** starts on. KXR copies and checks files before removing verified originals. Turn it off to switch locations and keep the old files.
- **Reset location** returns to the installation folder. If a custom drive is unavailable, uncheck **Move existing cache** before resetting.
- **Clear KXR cache** removes the four cache categories. The next launch rebuilds them. Save files and launcher preferences stay in place.

**AMD driver cache is separate.** For a KXR-only change, leave the AMD option alone. The optional experimental move redirects the AMD DxcCache folder for **all games using it on your Windows account** via an NTFS junction. Close games and GPU applications first. Use a permanent local NTFS drive, keep it connected and choose **Restore AMD location** before uninstalling KXR or removing the drive. The move and restore were tested on a simulated cache. Live driver behavior still needs validation.

## Get started

1. Choose **KXR-1.2-Setup.exe** or **KXR-1.2-Portable.zip** from [KXR 1.2](https://github.com/AGVibecoder/KXR/releases/tag/v1.2). Install or extract the entire folder to a writable location. Open **KXR.exe**.
2. Select your compatible game build folder. KXR checks the required files. Import saves only if you want to.
3. Choose a preset, confirm your resolution and press **Play**. Give the first pipeline build time to finish.

> **First launch**
> The game may crash the first time you run it. Reopen KXR and press **Play** again. If it crashes again, [report the problem](https://github.com/AGVibecoder/KXR/issues) and tell us what you saw just before the crash.

You need 64-bit Windows 10 version 2004 or later, .NET Framework 4.8 or later, a compatible Direct3D 12 GPU and driver, and your own compatible game files. Hardware support varies by graphics feature. The 1.2 launcher runs on Windows desktop controls without a browser runtime.

| Key | In game |
|---|---|
| **F9** | Cycle through the performance panels. Full shows frame pacing and rendered versus generated output. |
| **F10** | Change Easy settings. Confirmed edits carry back to the launcher. |
| **F11** | Edit Advanced settings. Some changes take effect after a restart. |

## What we checked in 1.2

We tested installation and extraction in separate, clean folders on one Windows PC. Both launchers opened and closed twice, and both packages produced the same 310 application files. A live 1440p session on a Radeon RX 7900 XTX reached gameplay with XeSS frame generation. Its local pipeline history yielded 184,958 resident pipelines and no unexpected missing variant pairs. Your count depends on your files, driver and play history.

## Earlier development measurements

In one 2560 × 1440 gameplay sample on a Radeon RX 7900 XTX, XeSS reported **46.1 real + 25.1 generated = 71.2 FPS** on average. Seven of the first eight five-second intervals with generation active were between 71.2 and 72.1 FPS. One fell to 66.5 with missing and repeated inputs. These rates measure output. They cannot establish latency or even frame spacing.

An earlier N7 development build ran a seven-zone route at native 1440p with frame generation **off**. One foreground pass with a warm cache averaged **46.9 FPS**, with a **19.7 FPS 1% low**, **41.0 ms P99** and **109 ms worst frame**. The two tests used different workloads and cannot measure the gain from enabling frame generation.

## Explore the source

| Area | Start here |
|---|---|
| Launcher and settings | [Launcher logic](launcher/src) · [Interface](launcher/ui) · [High FPS](launcher/src/HighFps.cs) |
| Runtime | [Windows application](runtime/apps/larp) · [Rust crates](runtime/crates) · [Replacement shaders](runtime/shaders/replace) |
| Pipeline preparation | [Pipeline creation](runtime/crates/larp-gpu/src/pipeline/created.rs) · [Variant matching](runtime/crates/larp-gpu/src/pipeline/created/variants.rs) |
| Frame generation | [Variable target](runtime/crates/larp-gpu/src/mvfg_target.rs) · [XeSS](runtime/crates/larp-gpu/src/xefg.rs) · [MVFG](runtime/crates/larp-gpu/src/mvfg.rs) · [FSR](runtime/crates/larp-gpu/src/fsrfg.rs) |
| Build and test | [Windows build guide](BUILD.md) · [Installer](installer/KXR.iss) · [Preset checks](tests/presets.ps1) |

The launcher and runtime can be compiled without a prior KXR installation. A playable package also needs third-party binaries. The [component manifest](components.sha256) lists the exact files and checksums for the required third-party components.

## Feedback and credits

Use **Report a problem** to open a draft on [KXR Issues](https://github.com/AGVibecoder/KXR/issues). Include the scene, your settings and whether it happens with frame generation off. The draft link sends your description and system summary to GitHub when you open it.

Select **Include play log excerpt** to preview and edit recent lines from `logs/play.log`. If we need more context, choose **Save a longer log to attach…** and drag the saved text file into your issue. That file contains up to 400 recent lines, with automatic redactions applied before your edits. Check both the excerpt and the file for personal information. Posted issues and attachments are public. KXR never attaches your saves.

KXR builds on Kestrel, Ryuki, larp and the work of the contributors listed in the launcher’s **Credits** tab. Thank you to the staff and moderators of the GTA VI Modding Fluxer server for giving players and developers a place to compare results.

KXR is an independent community project. No game files are included. See [LICENSE](LICENSE) for the open-source code. Bundled third-party components have their own licenses.

