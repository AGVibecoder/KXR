# Build KXR on Windows x64

The code build compiles the Rust runtime, replacement shaders, C# launcher and embedded UI. A full distribution also needs separately licensed runtime components. The project includes their names and SHA-256 hashes in [components.sha256](components.sha256).

## Compile the code

Use PowerShell 7, the Visual Studio C++ build tools for x64, Windows SDK with DXC, .NET Framework 4.8 and rustup. The [toolchain file](runtime/rust-toolchain.toml) selects the Rust version. The first build needs the locked Cargo dependencies and the WebView2 developer package from NuGet. The build checks the package hash.

Run these commands from a short writable path.

~~~powershell
git clone https://github.com/AGVibecoder/KXR.git
Set-Location KXR
./build.ps1 -CodeOnly
powershell.exe -NoProfile -File ./tests/presets.ps1
powershell.exe -NoProfile -File ./tests/storage.ps1 -TestJunction
~~~

The outputs are in stage. The tests use temporary profiles and do not launch a game. The optional junction check runs only in an isolated mock folder on a local NTFS drive. The launcher can open with an installed WebView2 runtime. Code-only builds omit vendor graphics and game integration libraries. To build again, first move the previous stage directory out of the way.

The runtime can also be built on its own.

~~~powershell
Set-Location runtime
cargo build --locked --release -p larp
~~~

Set the DXC environment variable to the compiler path if the Windows SDK is in a custom location. See [shader replacement notes](runtime/shaders/replace/README.md) for the layouts and variants.

## Assemble a playable build

Use a fresh clone or move the previous stage directory first. The exact v1.1 dependency set can be restored from an unmodified KXR 1.1 installation when available. Run this before opening the installed copy. Replace the sample path with the folder containing KXR.exe.

~~~powershell
./restore-components.ps1 -Installed 'C:\KXR-clean'
./build.ps1 -StageOnly
~~~

The restore script verifies the listed files and copies only those files. Personal files and caches stay out of the build. The build overlays the tracked [defaults](defaults) and recompiles the launcher using the hash of the newly built runtime.

## Make the installer

Use Inno Setup 6 and place the [WebView2 Evergreen x64 standalone installer](https://go.microsoft.com/fwlink/p/?LinkId=2124701) in Tools as MicrosoftEdgeWebView2RuntimeInstallerX64.exe. The build checks its signature and the v1.1 SHA-256 pin. If the vendor publishes a new installer, verify its source and signature before updating the pin.

From a checkout with restored components and no existing stage directory, run the following command using your compiler path.

~~~powershell
./build.ps1 -Compiler 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
~~~

The output is dist/KXR-1.1-Setup.exe. The installer and third-party binaries are distributed separately from the source. Keep caches, saves, game files and personal paths out of commits.
