**1.6.1 fixes the launcher in 1.6.** After updating, it still called itself v1.5 and kept offering the same update. The game code is the same as in 1.6.

KXR 1.6 makes fast driving more even. On our test PC, frame-to-frame jitter dropped by about 21% and stutters by about 38%.

## What's new

- **Smoother driving, on by default.** KXR now prepares buffers on a helper thread while the game is still building the frame, so the frame waits less. You can turn it off under **Settings → Advanced → Experimental → Smoother driving**. Restart the game after changing it.
- **New keys.** Camera auto-center moved from F8 to **F1**, and first person from F7 to **F2**.

## Benchmark

We ran the same fast drive four times on the 1.6 runtime, twice with Smoother driving off and twice with it on. 2560 × 1440 FSR Native, frame generation off, on a Ryzen 9 5900X (no 3D V-Cache) and a Radeon RX 7900 XTX.

| Fast drive | Off | On |
|---|---:|---:|
| Frame-to-frame jitter | 4.04 / 4.10 ms | **3.22 / 3.21 ms** |
| Stutters | 106 / 124 | **64 / 78** |
| Wait for draw lists | 5.72 / 5.77 ms | **2.59 / 2.77 ms** |
| Average FPS | 44.3 / 44.6 | 43.2 / 44.6 |
| 1% low FPS | 20.5 / 21.2 | 21.1 / 21.5 |

**It does not raise FPS**, and we saw no improvement when standing still. These are two runs each way on one PC, so your results will vary.

## Please watch for

Smoother driving is new. Our four test drives had no crashes, but we have not checked the picture over a long play session. If you see flickering or missing objects, turn the option off and [tell us](https://github.com/AGVibecoder/KXR/issues).

## PC specs

| Part | Minimum | Recommended |
|---|---|---|
| Processor | 6 cores | 6 cores or more. No 3D V-Cache needed |
| Graphics card | 12 GB of video memory | 16 GB of video memory |
| Memory | 16 GB | 32 GB |
| Storage | SSD | SSD for the game and KXR, plus about 5 GB for the shader cache |

You also need 64-bit Windows 10 version 2004 or later, .NET Framework 4.8 and a compatible Direct3D 12 graphics card and driver.

**The minimum is an estimate we have not tested.** We have only run KXR 1.6 on one PC, with a Ryzen 9 5900X (no 3D V-Cache), a 24 GB Radeon RX 7900 XTX and 32 GB of memory, and KXR is tuned on that processor. At 2560 × 1440 FSR Native with Ultra texture streaming, KXR 1.5 used up to 16 GB of video memory and 12 to 17 GB of system memory.

Near the minimum, close other programs and start with the **High FPS** preset or a lower resolution.

## Updating

- **From 1.4, 1.5 or 1.6:** select **Check for updates** on Play and confirm. KXR verifies the download, updates the same folder and reopens.
- **From 1.2 or 1.3:** close the game and KXR, back up your saves and settings, then run **KXR-1.6.1-Setup.exe** and select your existing KXR folder.
- **Portable:** run the same installer over the portable folder and leave **KXR-Portable.txt** in place, or extract the complete **KXR-1.6.1-Portable.zip** to a new writable folder.

Your saves, settings, presets, game path and shader cache stay in place.

## Tested on

One Windows 11 PC with the hardware above. **We have not tested NVIDIA, Intel or other AMD cards with this version.** If the game crashes, save **logs/play.log** before restarting and [report it](https://github.com/AGVibecoder/KXR/issues) with your graphics card, driver version and settings.

You need your own compatible game files. **KXR-1.6.1-source.zip** contains the source and build instructions. **KXR-1.6.1-SHA256SUMS.txt** lists the package hashes.
