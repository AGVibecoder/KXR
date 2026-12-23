KXR 1.7 removes a hidden FPS limit, handles full video memory better and updates the Recommended preset.

## What's new

- **No hidden FPS limit.** If your output resolution was above your monitor's, KXR held every frame to the refresh rate. In a small test program at 3440 x 1440 on a 75 Hz monitor, removing that hold took presentation from 75 to 327 frames per second. This applies to monitors up to 120 Hz. Faster monitors keep the old behaviour, which protects against a "No Signal" screen on Alt+Enter.
- **Texture detail follows your video memory.** When the graphics card is full, KXR lowers streamed texture detail by itself and gives it back when there is room.
- **New preset: PS5 Pro style.** FSR 4.1 Quality with higher lighting, shadows and reflections. It is a community estimate, not Sony's settings.
- **Updated Recommended preset.** Ultra reflections, depth of field on, and volumetrics and texture detail at the game's default. Select **Apply** again to get the new values. Ultra reflections can lower your FPS.
- **F8 menu.** Go to your waypoint and change the time, weather, people and traffic. Nothing here is saved.
- **DualSense speaker.** Calls and radio play through the controller over USB. Turn it off under **Settings > Advanced > Controls**.
- **RX 7000: cleaner tree outlines.** Other cards keep the 1.6 behaviour.
- **Fewer slow moments from draw preparation.** KXR settles on the faster method sooner and re-checks it less often.

## Good to know

- **The first start takes longer**, because shaders are translated again after this update.
- **You may see tearing** now that frames are no longer held. Set the environment variable `LARP_NO_TEARING=1` to go back.
- **The variable frame generation target is not a hard limit.** Real FPS can exceed it.

## Updating

- **From 1.4 or later:** select **Check for updates** on Play and confirm. KXR verifies the download, updates the same folder and reopens.
- **From 1.2 or 1.3:** close the game and KXR, back up your saves and settings, then run **KXR-1.7-Setup.exe** and select your existing KXR folder.
- **Portable:** run the same installer over the portable folder and leave **KXR-Portable.txt** in place, or extract the complete **KXR-1.7-Portable.zip** to a new writable folder.

Your saves, settings, presets, game path and shader cache stay in place.

## Tested on

One Windows 11 PC with a Ryzen 9 5900X, a 24 GB Radeon RX 7900 XTX, 32 GB of memory and a 75 Hz monitor. The build passed 945 automated tests, plus clean install, portable and 1.6.1 update tests.

**We have not tested NVIDIA, Intel or other AMD cards with this version.** If the game crashes, save **logs/play.log** before restarting and [report it](https://github.com/AGVibecoder/KXR/issues) with your graphics card, driver version and settings. You can go back by installing [KXR 1.6.1](https://github.com/AGVibecoder/KXR/releases/tag/v1.6.1) in the same folder.

You need your own compatible game files. PC requirements are in the [README](https://github.com/AGVibecoder/KXR#pc-specs). **KXR-1.7-source.zip** contains the source and build instructions. **KXR-1.7-SHA256SUMS.txt** lists the package hashes.
