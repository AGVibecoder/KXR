KXR 1.8.5 gives the F menus the launcher's own look, finishes the crash fix from 1.8.4, fixes two switches that reset your graphics settings, and adds a second place to get updates.

## The F menus in KXR's own look

The performance panel (F9) and the settings menus (F10 and F11) now use the launcher's orange-red instead of green, with a larger KXR logo on each.

## Film grain

A new option under **Camera effects** in the launcher and F10: **Off**, **Light**, **Medium** or **Strong**. It adds fine moving grain over the picture, and is off by default and in every preset.

## One experimental option less

**Smoother reflections** is gone from the launcher. We never saw a difference with it. **Smoother driving** and **Corrected shaders** stay.

## KXR repairs its own Direct3D file

1.8.4 fixed the crash at every start with code **0xE06D7363**, by switching to Windows' own Direct3D when KXR's file did not work. That was not possible if an overlay or a mod had already loaded Direct3D.

Now the launcher checks the file before every start. If it is damaged or missing, it is made again from the second copy in your KXR folder, and the play log says so. A different Direct3D version that you put there yourself is left alone.

If both copies are broken, KXR still tries Windows' own Direct3D, and the play log asks you to reinstall.

## Lighter ray tracing and Lighter world detail

Turning one of these switches off used to set all of its settings to the game's default, so your own shadow, reflection and detail settings were lost. Now KXR remembers what you had when you turn the switch on, and puts it back when you turn it off. This works in the launcher and in the F menus. Choosing a preset still replaces everything.

If 1.8.4 or older already reset your settings, choose your preset again once.

## A second place for updates

If GitHub cannot be reached, **Check for updates** now uses our copy on GTAHub. You do not have to do anything. KXR only accepts an update from there if it is signed with our key, and checks that the download is exactly the signed file.

This works from 1.8.5 on. Older versions only look at GitHub.

## Updating

- **From 1.4 or later:** select **Check for updates** on Play and confirm. KXR verifies the download, updates the same folder and reopens.
- **From 1.2 or 1.3:** close the game and KXR, back up your saves and settings, then run **KXR-1.8.5-Setup.exe** and select your existing KXR folder.
- **Portable:** run the same installer over the portable folder and leave **KXR-Portable.txt** in place, or extract the complete **KXR-1.8.5-Portable.zip** to a new writable folder.

Your saves, settings, presets, mods and game path stay in place.

[Notes for 1.8.4](https://github.com/AGVibecoder/KXR/releases/tag/v1.8.4) and [1.8.3](https://github.com/AGVibecoder/KXR/releases/tag/v1.8.3)

You need your own compatible game files. PC requirements are in the [README](https://github.com/AGVibecoder/KXR#pc-specs). **KXR-1.8.5-source.zip** contains the source and build instructions. **KXR-1.8.5-SHA256SUMS.txt** lists the package hashes, and **KXR-1.8.5-update.txt** is the signed description the launcher reads on GTAHub.
