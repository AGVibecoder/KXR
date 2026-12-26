# Build KXR on Windows x64

The code build compiles the Rust runtime, replacement shaders, C# launcher and embedded UI. A full distribution also needs separately licensed runtime components. The project includes their names and SHA-256 hashes in [components.sha256](components.sha256).

## Compile the code

Use PowerShell 7, the Visual Studio C++ build tools for x64, Windows SDK with DXC, .NET Framework 4.8 and rustup. The [toolchain file](runtime/rust-toolchain.toml) selects the Rust version. The first build needs the locked Cargo dependencies.

Run these commands from a short writable path.

~~~powershell
git clone https://github.com/AGVibecoder/KXR.git
Set-Location KXR
./build.ps1 -CodeOnly
powershell.exe -NoProfile -STA -File ./tests/native.ps1 -Build ./stage
powershell.exe -NoProfile -File ./tests/presets.ps1
powershell.exe -NoProfile -File ./tests/storage.ps1 -TestJunction
~~~

The outputs are in stage. The tests use temporary profiles and do not launch a game. The optional junction check runs only in an isolated mock folder on a local NTFS drive. Code-only builds omit vendor graphics and game integration libraries. To build again, first move the previous stage directory out of the way.

The runtime can also be built on its own.

~~~powershell
Set-Location runtime
cargo build --locked --release -p larp
~~~

Set the DXC environment variable to the compiler path if the Windows SDK is in a custom location. See [shader replacement notes](runtime/shaders/replace/README.md) for the layouts and variants.

## Assemble a playable build

Use a fresh clone or move the previous stage directory first. The required vendor libraries can be restored from an unmodified KXR 1.1, 1.2, 1.3, 1.4, 1.5 or 1.6 installation. If using the portable package, let the launcher finish its first startup before restoring components. Replace the sample path with the folder containing KXR.exe.

~~~powershell
./restore-components.ps1 -Installed 'C:\KXR-clean'
./build.ps1 -StageOnly
~~~

The restore script verifies the listed files and copies only those files. Personal files and caches stay out of the build. The build overlays the tracked [defaults](defaults) and recompiles the launcher using the hash of the newly built runtime.

## Make the installer

Use Inno Setup 6. The native launcher uses the Windows desktop assemblies from .NET Framework 4.8.

From a checkout with restored components and no existing stage directory, run the following command using your compiler path.

~~~powershell
./build.ps1 -Compiler 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
~~~

The outputs are dist/KXR-1.8.6-Setup.exe and dist/KXR-1.8.6-Portable.zip. The build hashes the runtime, groups identical binaries by digest, and embeds a fixed map of their required paths in the launcher. Inno Setup installs all paths. The portable ZIP needs one copy of each binary. Opening the portable launcher checks and copies missing duplicates locally. Keep KXR-Portable.txt in place.

To test a fresh install or extracted ZIP, run the following against a clean copy before opening it. This verifies all files and prepares the portable duplicates.

~~~powershell
powershell.exe -NoProfile -File ./tests/verify-package.ps1 -Source ./stage -Installed 'D:\KXR test'
~~~

The skyline is an embedded native drawing in launcher/ui/skyline.xaml. The optional generator launcher/skyline.js reproduces the drawing with Node. Neither the launcher nor the build requires Node.
 The installer and third-party binaries are distributed separately from the source. Keep caches, saves, game files and personal paths out of commits.

## Test the updater

Run the offline checks in Windows PowerShell. Add **-Online** to check the live release metadata without installing an update.

~~~powershell
powershell.exe -NoProfile -File ./tests/update.ps1 -Build ./stage
~~~

For a stable release tagged **vX.Y** or **vX.Y.Z**, upload **KXR-X.Y-Setup.exe** or **KXR-X.Y.Z-Setup.exe** to the matching GitHub release before marking it Latest. KXR requires the exact package name, repository URL, byte count and SHA-256 digest. The installer must keep support for the relaunch and launcher mutex arguments and detect the portable marker.

When GitHub cannot be reached, the launcher looks at the copy of this repository on GTAHub (**MirrorRepo** in launcher/src/Options.cs). It takes an installer from there only with **KXR-X.Y.Z-update.txt** beside it in the same release: name, version, size and SHA-256 digest, signed with a private key that is not in this repository. A build of your own needs its own key and its public half in **UpdateKey**.

~~~powershell
powershell.exe -NoProfile -File ./installer/sign-update.ps1 -Key 'C:\keys\update-key.xml' -NewKey
powershell.exe -NoProfile -File ./installer/sign-update.ps1 -Key 'C:\keys\update-key.xml' -Setup ./dist/KXR-1.8.6-Setup.exe
powershell.exe -NoProfile -File ./tests/mirror.ps1 -Build ./stage
powershell.exe -NoProfile -File ./tests/repair.ps1 -Build ./stage
~~~

Before publishing, check an upgrade in a disposable copy. Confirm the launcher closes, setup finishes and KXR reopens with the new version. Verify the update leaves the game path, presets, saves and caches in place and preserves portable mode.
