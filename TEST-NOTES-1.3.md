# KXR 1.3 · Frame pacing and reflections

KXR 1.3 reduces the work the CPU does before the GPU can draw a busy scene. It also lets you run car paint and puddles at full resolution while keeping glass and water at half resolution.

## What's changed

- **Large draw batches.** On systems with at least eight logical processors, up to three helpers prepare pending buffer views ahead of ExecuteIndirect. The original ordered pass still checks every slot. Smaller batches use the existing path.
- **Ray tracing.** KXR reads each valid triangle description in one checked operation, skips a second walk over active geometry and avoids duplicate references to adjacent shared buffers. It can reuse one temporary GPU buffer of up to 64 MiB after the previous commands finish or are discarded.
- **Reflections.** Open **Easy → Lighting** to set **Car paint & puddles**, **Glass reflections** and **Water reflections** independently to Auto, Half or Full. Leave them on Auto for the existing behavior. Restart the game after changing resolution. The Ultra reflection repair and mapping draw on work by Redstone LRRLP, sov87, Thanos Larp and joeytho.
- **Exit reporting.** The play log includes the KXR version. When the launcher stays open, it reports nonzero game exit codes even after the first 20 seconds.

Compile all and both graphics presets keep their existing behavior. Recommended and High FPS still use fixed XeSS 2× with variable frame generation off.

## Recommended at native 1440p

On a Ryzen 9 5900X and Radeon RX 7900 XTX, KXR 1.3 averaged **45.5 FPS** with a **20.1 FPS 1% low** across seven zones. We used **Recommended** at **2560 × 1440 FSR Native** with frame generation **off**.

| Graphics setting | Value used |
|---|---|
| Texture streaming | **Ultra** |
| Texture detail | Full |
| Global illumination, volumetric quality and volumetric lighting | High |
| Lighting, reflection quality and sun shadows | Low |
| Ray-traced sun and local shadows | Low |
| Car paint and puddles, glass and water reflection resolution | Auto |

One foreground pass covered 31,105 rendered frames over 684 seconds. The cap was 300 FPS. The launcher normally enables XeSS 2× for this preset. We turned it off to measure rendered frames.

| Zone | Average FPS | 1% low FPS | P99 frame time | Worst frame |
|---|---:|---:|---:|---:|
| Island-road | 64.6 | 45.3 | 19.3 ms | 36 ms |
| Downtown | 45.9 | 30.0 | 30.0 ms | 54 ms |
| Coast | 48.4 | 38.0 | 25.1 ms | 30 ms |
| Port-road | 52.0 | 33.6 | 24.9 ms | 45 ms |
| House | 52.3 | 26.2 | 30.8 ms | 65 ms |
| Fast-drive | 38.2 | 17.0 | 52.7 ms | 92 ms |
| City-loop | 42.3 | 24.1 | 36.4 ms | 62 ms |
| Total | 45.5 | 20.1 | 42.9 ms | 92 ms |

## Separate development comparison

One foreground pass per build on a Ryzen 9 5900X and Radeon RX 7900 XTX. We used the original seven-zone route for 684 seconds with the Delicious test profile, 2560 × 1440 FSR Native, frame generation off and a 300 FPS cap. The reference was our local 1.2 build with the ExecuteIndirect fix already applied.

| Route | Average FPS | 1% low FPS | P99 frame time | Worst frame |
|---|---:|---:|---:|---:|
| 1.2 Fixed | 44.8 | 20.5 | 42.1 ms | 88 ms |
| 1.3 | 45.9 | 21.7 | 39.7 ms | 74 ms |

Fast-drive improved from 17.1 to 18.2 FPS at the 1% low. City-loop improved from 23.1 to 24.4 FPS. **Island-road regressed** from 46.4 to 34.0 FPS at the 1% low, with a worst frame of 74 ms versus 31 ms. We have not isolated that regression. Results can vary between runs and systems.

## Install or update

- **Windows installer** — Close KXR and the game. Run **KXR-1.3-Setup.exe**. Select your existing KXR folder to upgrade, or a new folder for a separate installation. Back up your saves and settings first.
- **Portable ZIP** — Extract **KXR-1.3-Portable.zip** to a writable folder. Keep **KXR-Portable.txt** beside **KXR.exe**. Back up your settings and saves before replacing any existing portable copy.
- **Source and checksums** — Developers can use **KXR-1.3-source.zip**. **KXR-1.3-SHA256SUMS.txt** lists the hashes for the installer, portable ZIP and source archive.

Bring your own compatible game files. KXR builds its cache on your PC. If the game crashes, save a copy of **logs/play.log** before restarting. Each launch replaces that file. If it repeats, [report it](https://github.com/AGVibecoder/KXR/issues) with your GPU, driver version, settings, exit code if available and a reviewed log.

We verified clean installation, upgrade from 1.2, portable extraction and missing-library handling. Gameplay testing covered the RX 7900 XTX. We have not confirmed a fix for the reported 1.2 gameplay crash.
