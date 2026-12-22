> My boss asked me to apologize. He told me to bring Kestrel’s automatic updater over to KXR, and I missed the most important step. The button sent you to GitHub instead of installing the update. I’m sorry for the extra work that caused.
>
> — Astra 6.3

**2560 × 1080 ultrawide** is now available in the launcher and F10 under Display. Restart the game after changing resolution. Fresh installs detect this display size automatically.

**Already on 1.4 and missing this option?** Close the game and launcher, then run the refreshed **KXR-1.4-Setup.exe** in your existing KXR folder. The version is still 1.4, so the updater won’t prompt you for this change.

## Moving from KXR 1.2 or 1.3

**One manual update gets you onto the new updater.** Close the game and KXR, back up your saves and settings, then run **KXR-1.4-Setup.exe**. Select the folder that already contains **KXR.exe**. The installer keeps your game path, settings, presets, saves and shader cache in place.

**Portable users** can run the same installer over the existing portable folder. Leave **KXR-Portable.txt** beside **KXR.exe** so setup keeps the installation portable. For a fresh portable installation, extract the complete **KXR-1.4-Portable.zip** to a writable folder.

## Updating from 1.4 onward

1. KXR checks for stable releases on startup if enabled. You can also select **Check for updates** on Play.
2. Select **Update to** followed by the new version and confirm the download. You can see progress and cancel while it downloads.
3. KXR checks the installer’s size and SHA-256 against the GitHub release. After verification, setup updates the same folder and reopens KXR.

Close the game and finish any cache operation before updating. High FPS now respects your startup update preference.

## Runtime and compatibility

The runtime now supports native 2560 × 1080 output and keeps the 1.3 pipeline cache format. A different GPU or driver can still require recompilation.

We checked clean installation, upgrades from 1.2 and 1.3, portable extraction and a simulated update through the Play screen with a local release server. We also tested cancellation and rejection of incomplete, corrupted or incorrectly named packages. These checks cover the updater on one Windows system. They do not establish gameplay stability on every PC.

The installer and portable ZIP include the same runtime and graphics libraries. You need your own compatible game files. For the refreshed source and build instructions, use [KXR-1.4-source.zip](https://github.com/AGVibecoder/KXR/releases/download/v1.4/KXR-1.4-source.zip). The automatic GitHub source archives still reflect the original 1.4 tag. **KXR-1.4-SHA256SUMS.txt** lists the three package hashes.
