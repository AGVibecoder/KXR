KXR 1.8.3 adds two experimental options, **both off by default**, and builds shaders faster after an update on slow disks.

## Experimental, off by default

Turn them on under **Settings > Advanced > Experimental**, then restart the game.

- **Smoother reflections.** KXR's own last cleaning step for ray-traced reflections, made for less grain on wet roads, metal and paint. It needs ray tracing. In the one place we compared up close, we could not see a difference yet and it cost no measurable FPS. Tell us if you see one.
- **Corrected shaders.** Corrects how 81 of the game's shaders are described to DirectX, so they pass Microsoft's shader check. Expect no visible change or FPS gain. The first start after switching it takes longer.

Neither is tied to one graphics card, but we have only tested them on a Radeon RX 7900 XTX.

## Benchmark: higher lows

Measured with both new options **on** and draw preparation set to **Always helper threads**. The 1% lows are higher than in 1.5 in all seven zones. Average FPS is a little lower in three zones and 1 FPS higher over the whole route.

| Zone | Average FPS, 1.5 → 1.8.3 | 1% low FPS, 1.5 → 1.8.3 | Worst frame, 1.5 → 1.8.3 |
|---|---:|---:|---:|
| Island-road | 65.2 → 64.8 | 48.0 → **50.9** | 26 → 27 ms |
| Downtown | 46.8 → 46.8 | 33.4 → **35.9** | 35 → 35 ms |
| Coast | 49.6 → 49.7 | 38.8 → **39.5** | 31 → 31 ms |
| Port-road | 53.4 → 52.9 | 39.0 → **40.3** | 28 → 29 ms |
| House | 54.3 → 53.5 | 27.0 → **27.1** | 50 → 52 ms |
| Fast-drive | 42.9 → 44.3 | 21.9 → **22.9** | 69 → 76 ms |
| City-loop | 42.7 → 45.0 | 26.1 → **27.7** | 54 → 78 ms |
| **Total** | 47.3 → 48.3 | 25.2 → **26.3** | 69 → 78 ms |

This is one pass per version, at 2560 × 1440 FSR Native with frame generation off and the same graphics settings. It covers everything that changed since 1.5, not only this update. Differences of about 1 FPS can be chance, and the single worst frame got longer in some zones. We have not run the route with the new options off.

## Also changed

- **Faster shader building on slow disks.** KXR waited for the disk after every shader it saved. On a slow drive that was about 50 ms each, for some 26,000 shaders. It no longer waits. Damaged files are found by a checksum and made again. On a fast SSD you may notice little.
- **Better freeze reports.** When the game stops responding, KXR's report now also says what the graphics card was still working on.

## Updating

- **From 1.4 or later:** select **Check for updates** on Play and confirm. KXR verifies the download, updates the same folder and reopens.
- **From 1.2 or 1.3:** close the game and KXR, back up your saves and settings, then run **KXR-1.8.3-Setup.exe** and select your existing KXR folder.
- **Portable:** run the same installer over the portable folder and leave **KXR-Portable.txt** in place, or extract the complete **KXR-1.8.3-Portable.zip** to a new writable folder.

Your saves, settings, presets, mods and game path stay in place. **The first start takes longer**, because all shaders are translated again.

Rain, heat haze and everything else from 1.8.2 is included. [Notes for 1.8.2](https://github.com/AGVibecoder/KXR/releases/tag/v1.8.2)

## Tested on

One Windows 11 PC with a Ryzen 9 5900X, a 24 GB Radeon RX 7900 XTX and 32 GB of memory. We have not tested other graphics cards with this version. If something goes wrong, save **logs/play.log** before restarting and [report it](https://github.com/AGVibecoder/KXR/issues) with your graphics card, driver version and settings.

You need your own compatible game files. PC requirements are in the [README](https://github.com/AGVibecoder/KXR#pc-specs). **KXR-1.8.3-source.zip** contains the source and build instructions. **KXR-1.8.3-SHA256SUMS.txt** lists the package hashes.
