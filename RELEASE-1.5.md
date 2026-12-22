KXR 1.5 makes driving smoother. On our test PC it cut the frame spikes you get while new parts of the city stream in, and raised the 1% low by 25% over 1.3.

## What's new

- **Fewer spikes while driving.** Geometry and texture updates now do less work on the thread that every frame waits for.
- **75 FPS cap** in the launcher and F10. It limits real frames only and generated frames come on top.
- **2560 × 1080 ultrawide** in the launcher and in F10 under Display. Restart the game after changing resolution.
- **FSR 4.1 is now the base for the Recommended and High FPS presets.** If you use one of them with FSR on Auto, KXR moves you once. You can switch back to Auto. If your graphics card refuses FSR 4.1, KXR falls back to a version the runtime picks.
- **The F9 panel** no longer holds up a frame each time it redraws.
- **Cleaner launcher.** Settings that never reached the game are gone. The low memory warning no longer appears with plenty of memory free.

## Benchmark

Same seven-zone route, 2560 × 1440 FSR Native, Recommended settings, frame generation off. Ryzen 9 5900X (no 3D V-Cache) and Radeon RX 7900 XTX.

| | KXR 1.3 | KXR 1.5 |
|---|---:|---:|
| Average FPS | 45.5 | **47.3** |
| 1% low FPS | 20.1 | **25.2** |
| P99 frame time | 42.9 ms | **34.9 ms** |
| Fast-drive average | 38.2 | **42.9** |
| Fast-drive 1% low | 17.0 | **21.9** |

One pass per version on one PC. Differences of about 1 FPS can be chance, and your results will vary.

## PC specs

| Part | Minimum | Recommended |
|---|---|---|
| Processor | 6 cores | 6 cores or more. No 3D V-Cache needed |
| Graphics card | 12 GB of video memory | 16 GB of video memory |
| Memory | 16 GB | 32 GB |
| Storage | SSD | SSD for the game and KXR, plus about 5 GB for the shader cache |

You also need 64-bit Windows 10 version 2004 or later, .NET Framework 4.8 and a compatible Direct3D 12 graphics card and driver.

**The minimum is an estimate we have not tested.** We have only run KXR 1.5 on one PC, with a Ryzen 9 5900X (no 3D V-Cache), a 24 GB Radeon RX 7900 XTX and 32 GB of memory, and KXR is tuned on that processor. At 2560 × 1440 FSR Native with Ultra texture streaming, it used up to 16 GB of video memory and 12 to 17 GB of system memory.

Near the minimum, close other programs and start with the **High FPS** preset or a lower resolution.

## Updating

- **From 1.4:** select **Check for updates** on Play and confirm. KXR verifies the download, updates the same folder and reopens.
- **From 1.2 or 1.3:** close the game and KXR, back up your saves and settings, then run **KXR-1.5-Setup.exe** and select your existing KXR folder.
- **Portable:** run the same installer over the portable folder and leave **KXR-Portable.txt** in place, or extract the complete **KXR-1.5-Portable.zip** to a new writable folder.

Your saves, settings, presets, game path and shader cache stay in place.

## Tested on

One Windows 11 PC with the hardware above. **We have not tested NVIDIA, Intel or other AMD cards with this version.** If the game crashes, save **logs/play.log** before restarting and [report it](https://github.com/AGVibecoder/KXR/issues) with your graphics card, driver version and settings.

You need your own compatible game files. **KXR-1.5-source.zip** contains the source and build instructions. **KXR-1.5-SHA256SUMS.txt** lists the package hashes.
