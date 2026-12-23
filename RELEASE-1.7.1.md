KXR 1.7.1 adds **experimental neural rendering for AMD RDNA 3 graphics cards (Radeon RX 7000)**. Everything it needs is in the package.

## Neural rendering

A neural network rebuilds the finished picture before the interface is drawn. It is **off by default**.

1. Open **Settings > Picture > Neural rendering**, or press F10 in game.
2. Start with **50%**, the fastest choice. The percentage is the resolution the network works at.
3. Keep FSR upscaling on. The first seconds show the normal picture while the model loads.

- **RDNA 3 only (Radeon RX 7000).** It is built for the matrix units in these cards. On other cards, including RX 6000 and RX 9000, it stays off, and the rest of KXR works as before.
- **It lowers FPS.** On an RX 7900 XTX at 3440 x 1440 it adds about 5 ms to every real frame at 50% and 17 ms at 100%, measured outside the game. Smaller cards are slower.
- **The download is larger**, because the model is 213 MB.
- The Recommended preset turns it off again.

### Minimum and recommended settings

| | Minimum (estimate) | Recommended | Best quality |
|---|---|---|---|
| Graphics card | RX 7700 XT, 12 GB | RX 7900 XTX, 24 GB | RX 7900 XTX, 24 GB |
| Output | 1920 x 1080 | 3440 x 1440 or lower | 1920 x 1080 |
| Neural rendering | 50% | 50% | 100% |
| Upscaler | FSR | FSR | FSR |
| Time added to each real frame | about 5 ms | about 5 ms | about 7 ms |

Only the RX 7900 XTX was measured, outside the game. The RX 7700 XT column is calculated from its lower computing power and **has not been tested**. KXR itself needs 12 GB of video memory, so we do not recommend this on 8 GB cards. On every other RX 7000 card, start at 50%. If FPS drops too far or video memory runs out, turn neural rendering off.

## Also in 1.7

- **No hidden FPS limit.** If your output resolution was above your monitor's, KXR held every frame to the refresh rate. In a small test program at 3440 x 1440 on a 75 Hz monitor, removing that hold took presentation from 75 to 327 frames per second. This applies to monitors up to 120 Hz. Faster monitors keep the old behaviour, which protects against a "No Signal" screen on Alt+Enter.
- **Texture detail follows your video memory.** When the graphics card is full, KXR lowers streamed texture detail by itself and gives it back when there is room.
- **New preset: PS5 Pro style.** FSR 4.1 Quality with higher lighting, shadows and reflections. It is a community estimate, not Sony's settings.
- **Updated Recommended preset.** Ultra reflections, depth of field on, and volumetrics and texture detail at the game's default. Select **Apply** again to get the new values. Ultra reflections can lower your FPS.
- **F8 menu.** Go to your waypoint and change the time, weather, people and traffic. Nothing here is saved.
- **DualSense speaker.** Calls and radio play through the controller over USB. Turn it off under **Settings > Advanced > Controls**.
- **RX 7000: cleaner tree outlines.** Other cards keep the 1.6 behaviour.
- **Fewer slow moments from draw preparation.** KXR settles on the faster method sooner and re-checks it less often.

## Good to know

- **The first start takes longer**, because shaders are translated again after this update, also when you come from 1.7.
- **You may see tearing** now that frames are no longer held. Set the environment variable `LARP_NO_TEARING=1` to go back.
- **The variable frame generation target is not a hard limit.** Real FPS can exceed it.

## Updating

- **From 1.4 or later:** select **Check for updates** on Play and confirm. KXR verifies the download, updates the same folder and reopens.
- **From 1.2 or 1.3:** close the game and KXR, back up your saves and settings, then run **KXR-1.7.1-Setup.exe** and select your existing KXR folder.
- **Portable:** run the same installer over the portable folder and leave **KXR-Portable.txt** in place, or extract the complete **KXR-1.7.1-Portable.zip** to a new writable folder.

Your saves, settings, presets, game path and shader cache stay in place.

## Tested on

One Windows 11 PC with a Ryzen 9 5900X, a 24 GB Radeon RX 7900 XTX, 32 GB of memory and a 75 Hz monitor. **We have not tested other RX 7000 cards, other AMD cards, NVIDIA or Intel with this version.** If the game crashes, turn neural rendering off first. Then save **logs/play.log** before restarting and [report it](https://github.com/AGVibecoder/KXR/issues) with your graphics card, driver version and settings.

You need your own compatible game files. PC requirements are in the [README](https://github.com/AGVibecoder/KXR#pc-specs). **KXR-1.7.1-source.zip** contains the source and build instructions. **KXR-1.7.1-SHA256SUMS.txt** lists the package hashes.
