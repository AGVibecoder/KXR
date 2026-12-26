KXR 1.8.7 brings back the game's power poles and power lines.

## Power lines

Earlier versions left the power poles and distant power lines out, because drawing them could freeze RX 7000 cards. They are back, on every card.

- **RX 7000:** KXR draws the lines at full thickness and makes each of their draws wait for the one before, which avoids the freeze. In another build this cost 0.3 to 0.9 ms per frame near the lines.
- **Other cards** draw them the way the game does.

We have only tested an RX 7900 XTX.

To change it, close KXR, edit **LARP_POWER_LINES** in **runtime.env** in the KXR folder, and start again:

- **full** is the default.
- **thin** costs nothing on RX 7000, but distant lines are thinner and can flicker while you drive.
- **0** leaves the lines out, as before.

If your card still freezes near power lines, please open an issue with your card and driver version.

Thank you to CuriousDominick and the Victory Bogdy contributors, who found the cause, to BoogieWoogie23 and the larp-amd contributors for the full thickness lines, and to the Sauce contributors.

## Defaults

New installs start on the **Recommended** preset, with **Corrected shaders** on. If that is too heavy for your PC, choose **High FPS** under the presets. If you already use KXR, your own settings stay as they are.

## Updating

- **From 1.4 or later:** select **Check for updates** on Play and confirm. KXR verifies the download, updates the same folder and reopens.
- **From 1.2 or 1.3:** close the game and KXR, back up your saves and settings, then run **KXR-1.8.7-Setup.exe** and select your existing KXR folder.
- **Portable:** run the same installer over the portable folder and leave **KXR-Portable.txt** in place, or extract the complete **KXR-1.8.7-Portable.zip** to a new writable folder.

Your saves, settings, presets, mods and game path stay in place.

[Notes for 1.8.6](https://github.com/AGVibecoder/KXR/releases/tag/v1.8.6) and [1.8.5](https://github.com/AGVibecoder/KXR/releases/tag/v1.8.5)

You need your own compatible game files. PC requirements are in the [README](https://github.com/AGVibecoder/KXR#pc-specs). **KXR-1.8.7-source.zip** contains the source and build instructions. **KXR-1.8.7-SHA256SUMS.txt** lists the package hashes.
