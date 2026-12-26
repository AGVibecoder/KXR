<p align="center"><img src="logo.png" width="84" alt="KXR"></p>
<h1 align="center">KXR</h1>
<p align="center"><strong>Kestrel × Ryuki</strong><br>Windows x64 · Direct3D 12</p>
<p align="center"><a href="BUILD.md">Build from source</a> · <a href="https://github.com/AGVibecoder/KXR/releases">Releases</a> · <a href="https://github.com/AGVibecoder/KXR/issues">Report a problem</a></p>

KXR pairs Kestrel’s pipeline preparation with the Ryuki runtime in one Windows launcher. We built it around two moments you can feel while playing. The first is a hitch when you enter a busy area. The second is the uneven motion you get when your real frame rate changes faster than a fixed frame generator can follow.

## Download 1.8.7

[Windows installer](https://github.com/AGVibecoder/KXR/releases/download/v1.8.7/KXR-1.8.7-Setup.exe) &nbsp; · &nbsp; [Portable ZIP](https://github.com/AGVibecoder/KXR/releases/download/v1.8.7/KXR-1.8.7-Portable.zip) &nbsp; · &nbsp; [Release notes and checksums](https://github.com/AGVibecoder/KXR/releases/tag/v1.8.7)

**Already on 1.4 or later?** Select **Check for updates** on Play and confirm. KXR downloads, verifies and installs 1.8.7 in the same folder, then reopens.

**On 1.2 or 1.3?** Close KXR and the game. Back up your saves and settings, then run **KXR-1.8.7-Setup.exe** once and select your existing KXR folder. Keep **KXR-Portable.txt** in place if you use the portable edition. Your saves, settings, custom presets, game path and cache stay in place.

KXR 1.8.7 keeps the 1.3 pipeline cache format. Coming from 1.8.2 or older, it translates shaders again, so expect the first start to take longer. GPU or driver changes can still require new pipelines.

Both packages include the same runtime and graphics libraries. The native launcher needs no WebView2. For the ZIP, extract the entire **KXR** folder to a writable location, keep **KXR-Portable.txt** beside the launcher and open **KXR.exe**. KXR verifies and prepares shared binaries locally. No separate graphics library download is required. The source archive is for developers.

## PC specs

| Part | Minimum | Recommended |
|---|---|---|
| Processor | 6 cores | 6 cores or more. No 3D V-Cache needed |
| Graphics card | 12 GB of video memory | 16 GB of video memory |
| Memory | 16 GB | 32 GB |
| Storage | SSD | SSD for the game and KXR, plus about 5 GB for the shader cache |

You also need 64-bit Windows 10 version 2004 or later, .NET Framework 4.8 and a compatible Direct3D 12 graphics card and driver.

**The minimum is an estimate we have not tested.** We have only run KXR on one PC, with a Ryzen 9 5900X (no 3D V-Cache), a 24 GB Radeon RX 7900 XTX and 32 GB of memory, and KXR is tuned on that processor. At 2560 × 1440 FSR Native with Ultra texture streaming, KXR 1.5 used up to 16 GB of video memory and 12 to 17 GB of system memory.

Near the minimum, close other programs and start with the **High FPS** preset or a lower resolution.

## Neural rendering for RDNA 3 (experimental)

KXR can rebuild the finished picture with a neural network before the interface is drawn. Everything it needs is in the package. It is **off by default** and runs on **AMD RDNA 3 graphics cards (Radeon RX 7000) only**. On other cards, including RX 6000 and RX 9000, it stays off.

Turn it on under **Settings → Picture → Neural rendering**, or in game with F10. It needs FSR upscaling. The percentage is the resolution the network works at, so lower is faster. These are the times for the whole step on an RX 7900 XTX, measured outside the game:

| Output | 100% | 75% | 50% |
|---|---:|---:|---:|
| 1920 × 1080 | 7.4 ms | 4.6 ms | 2.9 ms |
| 3440 × 1440 | 16.9 ms | 10.3 ms | 5.1 ms |

### Minimum and recommended settings for neural rendering

| | Minimum (estimate) | Recommended | Best quality |
|---|---|---|---|
| Graphics card | RX 7700 XT, 12 GB | RX 7900 XTX, 24 GB | RX 7900 XTX, 24 GB |
| Output | 1920 x 1080 | 3440 x 1440 or lower | 1920 x 1080 |
| Neural rendering | 50% | 50% | 100% |
| Upscaler | FSR | FSR | FSR |
| Time added to each real frame | about 5 ms | about 5 ms | about 7 ms |

Only the RX 7900 XTX was measured, outside the game. The RX 7700 XT column is calculated from its lower computing power and **has not been tested**. KXR itself needs 12 GB of video memory, so we do not recommend this on 8 GB cards. On every other RX 7000 card, start at 50%. If FPS drops too far or video memory runs out, turn neural rendering off.

That time is added to every real frame, so FPS drops. Smaller cards are slower, and we have not tested them. The module's code is under the MIT licence in **bin/nr-dropin**. That licence does not cover the model files.

## New in 1.8.7

- **Power lines are back.** KXR draws the game's power poles and power lines again. It used to leave them out because drawing them could freeze RX 7000 cards. On those cards their draws now wait for each other, which avoids the known cause. [Details](RELEASE-1.8.7.md)
- **New installs start on Recommended.** Corrected shaders are on too. If you already use KXR, your settings stay as they are.

## New in 1.8.6

- **Real cars.** Vehicles show real car brands: logos, raised 3D badges, and names in all 13 languages, without a mod. The badge files make the download bigger (about 660 MB), and the first start prepares them once (about a minute, 1.4 GB). Your game files are not changed. Turn them off with **Real car logos**. [Where they come from](#note-on-the-car-logos)
- **HDR colours by RenoDX (experimental).** With HDR on, KXR can use RenoDX's HDR colours in place of the game's own. Off by default.
- **KXR on Discord.** Your Discord profile shows "GTA 6 on KXR" while you play. Turn it off with **Show on Discord**. [Details](RELEASE-1.8.6.md)
- **Map waypoints with a controller** now land where you point.

## New in 1.8.5

- **The F menus look like KXR now.** F9, F10 and F11 use the launcher's orange-red instead of green, with a larger KXR logo.
- **Film grain** is a new option under **Camera effects**: Off, Light, Medium or Strong. It is off by default and in every preset, and changes at once in F10.
- **Smoother reflections is gone from the experimental options.** We never saw a difference with it. **Corrected shaders** stays.
- **KXR repairs its own Direct3D file.** Before every start the launcher checks it, and makes a damaged or missing one again from KXR's second copy. 1.8.4 could only switch to Windows' own Direct3D, and not when an overlay or a mod had loaded Direct3D first.
- **Lighter ray tracing and Lighter world detail give your own values back.** Turning either switch off used to set several settings to the game's default. Now it restores what you had, in the launcher and in the F menus.
- **A second place for updates.** When GitHub cannot be reached, **Check for updates** uses our copy on GTAHub. KXR only accepts an update from there if we signed it. [Details](RELEASE-1.8.5.md)

## New in 1.8.4 hotfix

- **Fixes a crash at every start** with code **0xE06D7363** and "D3D12SerializeVersionedRootSignature" in the play log. It happened when KXR's own Direct3D file was damaged or blocked, or when an overlay or a mod loaded Direct3D before KXR did. KXR now uses Windows' own Direct3D if its own does not load, and says so in the play log. [Details](RELEASE-1.8.4.md)

## New in 1.8.3

- **Two experimental options, both off by default**, under **Settings > Advanced > Experimental**. **Smoother reflections** is KXR's own last cleaning step for ray-traced reflections. We could not see a difference yet in the one place we compared up close. **Corrected shaders** makes 81 more of the game's shaders pass Microsoft's shader check, with no visible change expected. Both were only tested on a Radeon RX 7900 XTX.
- **Higher 1% lows than 1.5** in all seven zones of our route, 25.2 → 26.3 FPS in total, with both options on. Average FPS is a little lower in three zones and 1 FPS higher in total. This is one pass per version. [The full table](RELEASE-1.8.3.md)
- **Faster shader building after an update on slow disks.** KXR no longer waits for the disk after every shader.

## New in 1.8.2

- **It rains.** Rain never fell in earlier versions, neither from the F8 menu nor from the game's own weather. Drizzle, showers, rain and storms now all rain, each at its own strength.
- **Weather changes with rain in it.** The game's own weather schedule moves from clear to clouds to rain and back by the hour, different for each time of year. The rain in it is now visible.
- **Heat haze on or off.** Under **Settings > Easy > Camera effects** and in the F10 menu. It applies the next time you start the game. Every preset leaves it as the game has it.

## New in 1.8.1

- **Sharper reflections in Recommended.** Car paint, puddles and glass now use full resolution, water stays at half. Select **Apply** again to get the new values. This costs FPS and needs ray tracing, which the preset turns on. PS5 Pro style keeps Auto.
- **The F8 menu opens every time.** In 1.7 and 1.7.1 it worked only once per game. It also has the look of the F10 menu now.
- **Save backups.** On the **Mods** page you can copy your saves and put a copy back. KXR keeps what you had before a restore.
- **Mods go where they work.** Drop a file on the Mods page or in **bin/mods**. Mods made for VISE are moved to VISE's own folder, and work with every upscaler. VISE is updated to 0.9.8.

## New in 1.7

- **No hidden FPS limit.** With an output resolution above your monitor's, KXR 1.6 held every frame to the refresh rate. That no longer happens on monitors up to 120 Hz. You may see tearing. Set the environment variable `LARP_NO_TEARING=1` to bring the hold back.
- **Texture detail that follows your video memory.** When the graphics card is full, KXR lowers streamed texture detail by itself and gives it back when there is room.
- **PS5 Pro style preset**, an F8 menu for time, weather and traffic, and calls and radio through the DualSense speaker over USB.
- **Updated Recommended preset.** Ultra reflections, depth of field on, and volumetrics and texture detail at the game's default. Apply it again to get the new values.

## Smoother driving in 1.6

KXR now prepares buffers on a helper thread while the game is still building the frame, and skips repeated work on ones that did not change. The frame then waits less for that step.

We compared the same 1.6 build with this on and off, two fast drives each, at **2560 × 1440 FSR Native** with frame generation **off**:

| Fast drive | Off | On |
|---|---:|---:|
| Frame-to-frame jitter | 4.04 / 4.10 ms | **3.22 / 3.21 ms** |
| Stutters | 106 / 124 | **64 / 78** |
| Wait for draw lists | 5.72 / 5.77 ms | **2.59 / 2.77 ms** |
| Average FPS | 44.3 / 44.6 | 43.2 / 44.6 |

It makes fast driving more even. It does not raise FPS, and we saw no improvement when standing still. This feature is new: if you see flickering or missing objects, turn off **Settings → Advanced → Experimental → Smoother driving** and restart the game.

## Fewer spikes in 1.5

KXR 1.5 cuts the frame spikes that show up while new parts of the city stream in. Geometry and texture updates now do less work on the thread that every frame waits for.

We ran the same seven-zone route on 1.3 and 1.5 at **2560 × 1440 FSR Native** with frame generation **off**, on a Ryzen 9 5900X (no 3D V-Cache) and a Radeon RX 7900 XTX.

| Zone | Average FPS, 1.3 → 1.5 | 1% low FPS, 1.3 → 1.5 | Worst frame, 1.3 → 1.5 |
|---|---:|---:|---:|
| Island-road | 64.6 → 65.2 | 45.3 → 48.0 | 36 → 26 ms |
| Downtown | 45.9 → 46.8 | 30.0 → 33.4 | 54 → 35 ms |
| Coast | 48.4 → 49.6 | 38.0 → 38.8 | 30 → 31 ms |
| Port-road | 52.0 → 53.4 | 33.6 → 39.0 | 45 → 28 ms |
| House | 52.3 → 54.3 | 26.2 → 27.0 | 65 → 50 ms |
| Fast-drive | 38.2 → 42.9 | 17.0 → 21.9 | 92 → 69 ms |
| City-loop | 42.3 → 42.7 | 24.1 → 26.1 | 62 → 54 ms |
| **Total** | **45.5 → 47.3** | **20.1 → 25.2** | **92 → 69 ms** |

This is one pass per version on one PC. Differences of about 1 FPS can be chance, and your results will vary.

## Rendering and benchmarks from 1.3

KXR 1.3 reduces the work the CPU does before the GPU can draw a busy scene. It also lets you run car paint and puddles at full resolution while keeping glass and water at half resolution.

- **Frame pacing.** KXR shares the preparation of large draw batches across CPU threads and avoids repeating work when it updates ray-tracing geometry.
- **Reflections.** In **Easy → Lighting**, choose Auto, Half or Full for each reflection group. With ray tracing enabled, restart the game to apply changes. Auto keeps the existing behavior.
- **Crash reports.** The play log now identifies the KXR version. If you leave the launcher open, it shows the exit code when the game exits with an error, even after startup.

### Recommended at native 1440p

On a Ryzen 9 5900X and Radeon RX 7900 XTX, KXR 1.3 averaged **45.5 FPS** with a **20.1 FPS 1% low** across seven zones. We used **Recommended** at **2560 × 1440 FSR Native** with frame generation **off**.

| Graphics setting | Value used |
|---|---|
| Texture streaming | **Ultra** |
| Texture detail | Full |
| Global illumination, volumetric quality and volumetric lighting | High |
| Lighting, reflection quality and sun shadows | Low |
| Ray-traced sun and local shadows | Low |
| Car paint and puddles, glass and water reflection resolution | Auto |

In a separate comparison against our 1.2 development build, 1% lows improved on Fast-drive and City-loop and dropped on Island-road. [See the settings, results for all seven zones and comparison limits](TEST-NOTES-1.3.md).

## Prepare more of the world before you drive

The first time a game needs a particular combination of shaders and render settings, the graphics driver may need time to build a pipeline. If that happens halfway through a turn, you feel the wait.

KXR scans your local game files, remembers pipeline descriptions from earlier sessions and uses over **10,000 recorded rules** to anticipate related variants. It checks each rule against the shaders and render state before queuing the work. **Compile all** is on by default.

You can also run **Settings → Cache & tools → Build shader cache now** before you play. The preparation run exits when it finishes. KXR builds the cache on your PC, using your GPU and driver. New areas can still introduce unseen pipelines, and driver updates can require another build.

## Choose a frame rate and let generation adjust

**Recommended** and **High FPS** use fixed **XeSS 2×**. Both variable frame generation settings start **Off**. If you want to reset an older configuration to these defaults, select the preset again.

To use a variable target, choose **Variable framegen FPS target** in Easy settings or F10. KXR asks for fewer generated frames when your real FPS goes up and more when it drops. Here is an example with a **72 FPS** target.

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
| Recommended | FSR Native, Ultra reflections with car paint and glass at full resolution, depth of field on, vignetting off and motion blur off | Fixed XeSS 2× |
| High FPS | FSR 4.1 Quality and lighter world detail | Fixed XeSS 2× |
| PS5 Pro style | FSR 4.1 Quality with higher lighting, shadows and reflections. A community estimate, not Sony's settings | Fixed XeSS 2× |
| Console Default | Game defaults with High global illumination | Off |
| Set settings ingame | Keep current choices and edit them in game | Player controlled |

Presets keep your chosen resolution. Save and name your own presets in Easy or Advanced. The 120 Hz game tick, the real FPS cap and the frame generation target are separate controls.

## Choose where the cache goes

Choose a folder during setup or open **Settings → Cache & tools**. You can see cache usage and free space there. KXR uses the installation folder by default. Choose **Browse** to put shaders, pipelines, streamed data and images in a dedicated **KXR Cache** folder on a local drive.

- **Move existing cache** starts on. KXR copies and checks files before removing verified originals. Turn it off to switch locations and keep the old files.
- **Reset location** returns to the installation folder. If a custom drive is unavailable, uncheck **Move existing cache** before resetting.
- **Clear KXR cache** removes the four cache categories. The next launch rebuilds them. Save files and launcher preferences stay in place.

**AMD driver cache is separate.** For a KXR-only change, leave the AMD option alone. The optional experimental move redirects the AMD DxcCache folder for **all games using it on your Windows account** via an NTFS junction. Close games and GPU applications first. Use a permanent local NTFS drive, keep it connected and choose **Restore AMD location** before uninstalling KXR or removing the drive. The move and restore were tested on a simulated cache. Live driver behavior still needs validation.

## Get started

1. Install or extract the entire package to a writable location. Open **KXR.exe**.
2. Select your compatible game build folder. KXR checks the required files. Import saves only if you want to.
3. Choose a preset, confirm your resolution and press **Play**. Give the first pipeline build time to finish.

> **First launch**
> If the game crashes, save a copy of **logs/play.log** before restarting. Each launch replaces that file. Reopen KXR and press **Play** again. If it crashes again, [report the problem](https://github.com/AGVibecoder/KXR/issues) and tell us what you saw just before the crash.

You need 64-bit Windows 10 version 2004 or later, .NET Framework 4.8 or later, a compatible Direct3D 12 GPU and driver, and your own compatible game files. Hardware support varies by graphics feature. The launcher runs on Windows desktop controls without a browser runtime.

| Key | In game |
|---|---|
| **F9** | Cycle through the performance panels. Full shows frame pacing and rendered versus generated output. |
| **F10** | Change Easy settings. Confirmed edits carry back to the launcher. |
| **F11** | Edit Advanced settings. Some changes take effect after a restart. |

## What we checked in 1.3

We verified a clean Windows install, an upgrade from 1.2 with sample saves and settings, and a fresh portable extraction. Both packages produced the same 310 application files. We also checked missing game files, missing XeSS libraries, cache moves and launcher error reporting. Gameplay testing covered one RX 7900 XTX system. Other GPU models and driver versions may behave differently.

## What we checked in 1.2

Most of the updates in KXR 1.2 came from **Sousa’s review** and the fixes shared in the handoff. [See what changed in 1.2](https://github.com/AGVibecoder/KXR/releases/tag/v1.2).

We tested installation and extraction in separate, clean folders on one Windows PC. Both launchers opened and closed twice, and both packages produced the same 310 application files. A live 1440p session on a Radeon RX 7900 XTX reached gameplay with XeSS frame generation.

With **Compile all** enabled on the game build we tested, KXR prepared approximately **185,000 pipelines** by the time the world loaded. The 1.2 validation run had 184,958 resident pipelines and no unexpected missing variant pairs. KXR builds the cache locally on each PC. The first loading screen can show a lower count while the game prepares the next batch. KXR remembers additional pipelines it encounters during play.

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

## Credits

KXR brings together the work of people who wrote the original runtime, improved rendering, tracked down crashes, translated menus and tested builds on their own machines. Thank you to everyone who shared code, measurements and time.

### Kestrel and Ryuki

- **@AGVibecoder · Kestrel** — The Kestrel launcher design, game setup and pipeline preparation workflow. KXR builds on these with shared Easy and F10 settings.
- **ryuki / YukiRyuu · Ryuki V1** — The runtime behind KXR. We use the v1.3 base and the frame pacing display from v1.4.

### Runtime and rendering

- **Redstone LRRLP, sov87, Thanos Larp and joeytho** contributed the reflection mapping, Ultra repair and per-surface resolution work adapted for KXR.

- **CNF and the larp contributors** — Loading the program, emulating system services, translating graphics commands to Direct3D 12 and translating shaders.
- **Marvisak and the VIctory contributors** — The original codebase behind larp.
- **Carlos Lopez Jr. (clshortfuse) and the RenoDX contributors** — The HDR curve and hue handling behind HDR colours by RenoDX (MIT).
- **The maker of the car logos mod (Vrais Logos Voitures 1.9)** — The real car logos, 3D badges and names. Thank you! See the [note on the car logos](#note-on-the-car-logos).
- **tyr0nsur and the Darner contributors** — Work on HDR10, controller support, input prompts and camera controls that carries through to this build.
- **Mitto** — The design for remembering which graphics pipelines were used during play so they can be prioritized on subsequent runs.
- **[LarpCity contributors](https://git.larpcity.xyz/larpcity/larp)** — Graphics resource bindings and pipeline handling that KXR draws on. LarpCity is also upstream of Sousa’s larp fork.
- **larp-more-better** — The texture bias and anisotropic filtering options, and the optional hair shadow fix.

### Note on the car logos

The real car logos, 3D badges and names come from the fan mod **Vrais Logos Voitures 1.9** (real car logos). KXR shows them itself, without the mod's own files. Some logos are a little altered. The mod's maker did not state terms for using them, and did not say that it wasn't allowed. If you made the mod, or a logo in it, and want something changed or taken out, open an issue and we will do it.

The mod's own credits name Wikimedia Commons and logo sites as references for its drawings, and GTA V mods by Gta5KoRn, Scrapper13, tk0wnz, Rmod, Vsoreny, SaleeN and gt@Cool + EVC for some textures. All names and logos belong to their owners. KXR is not connected to any of these brands. Turn the logos off with **Real car logos** in the settings.

### Frame generation and related projects

- **[Sousa · Sousa’s larp](https://git.gtahub.st/sousanamain/larp/releases)** — Reviewed KXR and shared fixes for vehicle ghosting, lighting and streaming. KXR adapted its XeSS frame generation from Sousa’s larp v1.3.0 RC 5.
- **[Thanos Larp · LovelyCrybaby and TheDoc](https://git.gtahub.st/github/LovelyCrybaby--thanos-larp)** — Sousa adapted the XeSS implementation from Thanos Larp v5.5.1. LovelyCrybaby hosted the original project and TheDoc contributed development and testing.
- **[Thanos Doomsday · Thanontos, TheDoc and Corn](https://git.gtahub.st/TheDoc/ThanosV6.0.0.-Doomsday/releases)** — Thanontos and TheDoc built the Doomsday launcher. TheDoc and Corn contributed code, testing, presets and release updates.

### Benchmarking and research

- **cuddlyblanket** — larp-frontier, shader research and the route benchmark used for performance comparisons.
- **letilav0** — VISE, the VI Script Extender used for benchmark routes.

### GTA VI Modding · Fluxer

Thank you to the staff and moderators of the GTA VI Modding Fluxer server for keeping a space where players, testers and developers can compare results, report bugs and help each other.

See the [full upstream contributor list](runtime/CREDITS.md) for additional credits.

KXR is an independent community project and is not affiliated with Rockstar Games, Take-Two or Microsoft. No game files are included or provided. See [LICENSE](LICENSE) for the open-source code. Bundled third-party components have their own licenses.
