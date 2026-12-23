KXR 1.8.2 is a weather fix: **it rains now.** You can also turn heat haze off. From 1.7.1 or 1.8.1 you need only this update.

## New in 1.8.2: rain

- **Rain falls.** In earlier versions it never did. The game reads the rain from a map of the clouds that its graphics code fills in, and in KXR that map always came back without rain. KXR now uses the amount each weather asks for.
- **All wet weathers in the F8 menu work**, each at its own strength.
- **The game's own weather has its rain back.** Its schedule already moved between clear, cloudy and wet by the hour, with a different mix for each time of year in the game. You could only see the clouds. For most of the year it rains 4 to 12% of the time. In the driest part, around February, it is about 1%.

## Also new: heat haze on or off

- **Heat haze** is now under **Settings > Easy > Camera effects**, and in the F10 menu. Off stops the shimmer of hot air. It applies the next time you start the game.
- Every preset leaves it as the game has it.

## New in 1.8.1: reflections in Recommended

| Setting | Before | Now |
|---|---|---|
| Car paint and puddles | Auto (half) | **Full** |
| Glass reflections | Auto (half) | **Full** |
| Water reflections | Auto (half) | **Half** |

- Open **Settings** and select **Apply** on Recommended again to get these values, then restart the game.
- **It lowers your FPS.** We have not measured how much. If it runs too slowly, set them back to Auto under **Lighting**, or use High FPS.
- Full reflections need ray tracing, so the preset now turns ray tracing on.
- PS5 Pro style, High FPS and Console Default did not change.

## What 1.8 contains

- **F8 menu fixed.** In 1.7 and 1.7.1 it opened only once per game. It now opens and closes every time, with F8 or Escape.
- **New look for the F8 menu.** It matches the F10 and F11 menus.
- **Save backups on the Mods page.** Copy your saves before you try a mod, and put a copy back later. KXR first backs up the saves you have at that moment. It never deletes a backup.
- **A mods folder that is ready to use.** Put mods in **bin/mods** or drop them on the Mods page. You can turn them on and off and remove them there.
- **VISE mods go where they work.** KXR moves mods made for VISE to VISE's own folder. They start with the game and work with every upscaler, OptiScaler too.
- **VISE 0.9.8**, with its Luau scripts, is included.

Only add mods from people you trust. A mod can do anything a program on your PC can do.

## Updating

- **From 1.4 or later:** select **Check for updates** on Play and confirm. KXR verifies the download, updates the same folder and reopens.
- **From 1.2 or 1.3:** close the game and KXR, back up your saves and settings, then run **KXR-1.8.2-Setup.exe** and select your existing KXR folder.
- **Portable:** run the same installer over the portable folder and leave **KXR-Portable.txt** in place, or extract the complete **KXR-1.8.2-Portable.zip** to a new writable folder.

Your saves, settings, presets, mods, game path and shader cache stay in place. The first start can take longer while shaders are translated again.

Neural rendering for RDNA 3 is unchanged and still off by default. [How it works and what it needs](https://github.com/AGVibecoder/KXR#neural-rendering-for-rdna-3-experimental)

## Tested on

One Windows 11 PC with a Ryzen 9 5900X, a 24 GB Radeon RX 7900 XTX and 32 GB of memory. We have not tested other graphics cards with this version. If something goes wrong, save **logs/play.log** before restarting and [report it](https://github.com/AGVibecoder/KXR/issues) with your graphics card, driver version and settings.

You need your own compatible game files. PC requirements are in the [README](https://github.com/AGVibecoder/KXR#pc-specs). **KXR-1.8.2-source.zip** contains the source and build instructions. **KXR-1.8.2-SHA256SUMS.txt** lists the package hashes.