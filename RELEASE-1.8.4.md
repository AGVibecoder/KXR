KXR 1.8.4 is a hotfix for one crash. Everything else is the same as 1.8.3.

## Fixed: the game closes at every start

The launcher said **The game closed (code -529697949, 0xE06D7363)** and the play log mentioned **D3D12SerializeVersionedRootSignature**. Starting again did not help. [Reported in issue 1](https://github.com/AGVibecoder/KXR/issues/1)

Windows refused to run Direct3D 12 for KXR. We found two ways this can happen, and fixed both:

- **KXR's own Direct3D file is damaged or blocked.** KXR now notices this before the game starts and uses the Direct3D that comes with Windows instead.
- **Something loads Direct3D before KXR does**, such as an overlay or a file placed beside the game program. KXR then asked Windows for the wrong version, and nothing worked after that.

If the play log says that KXR's own Direct3D is damaged or blocked, reinstall KXR to repair it. If the crash stays, turn off your mods and overlays and [tell us](https://github.com/AGVibecoder/KXR/issues) with your **logs/play.log**.

We reproduced both causes outside the game and tested the fix there. We have not been able to test it on the PC of the player who reported it.

## Updating

- **From 1.4 or later:** select **Check for updates** on Play and confirm. This also works if the game itself no longer starts. KXR verifies the download, updates the same folder and reopens.
- **From 1.2 or 1.3:** close the game and KXR, back up your saves and settings, then run **KXR-1.8.4-Setup.exe** and select your existing KXR folder.
- **Portable:** run the same installer over the portable folder and leave **KXR-Portable.txt** in place, or extract the complete **KXR-1.8.4-Portable.zip** to a new writable folder.

Your saves, settings, presets, mods and game path stay in place.

New in 1.8.3, and included here: two experimental options and faster shader building on slow disks. [Notes for 1.8.3](https://github.com/AGVibecoder/KXR/releases/tag/v1.8.3)

You need your own compatible game files. PC requirements are in the [README](https://github.com/AGVibecoder/KXR#pc-specs). **KXR-1.8.4-source.zip** contains the source and build instructions. **KXR-1.8.4-SHA256SUMS.txt** lists the package hashes.
