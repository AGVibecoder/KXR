# KXR · Kestrel × Ryuki

## Credits

KXR brings together the work of people who wrote the original runtime, improved rendering, tracked down crashes, translated menus and tested builds on their own machines. Thank you to everyone who shared code, measurements and time.

### Kestrel and Ryuki

- **@AGVibecoder · Kestrel** — The Kestrel launcher design, game setup and pipeline preparation workflow. KXR builds on these with shared Easy and F10 settings.
- **ryuki / YukiRyuu · Ryuki V1** — The runtime behind KXR. We use the v1.3 base and the frame pacing display from v1.4.

### Runtime and rendering

- **Redstone LRRLP, sov87, Thanos Larp and joeytho** contributed the reflection mapping, Ultra repair and per-surface resolution work adapted for KXR.

- **CNF and the larp contributors** — Loading the program, emulating system services, translating graphics commands to Direct3D 12 and translating shaders.
- **Marvisak and the VIctory contributors** — The original codebase behind larp.
- **tyr0nsur and the Darner contributors** — Work on HDR10, controller support, input prompts and camera controls that carries through to this build.
- **Mitto** — The design for remembering which graphics pipelines were used during play so they can be prioritized on subsequent runs.
- **[LarpCity contributors](https://git.larpcity.xyz/larpcity/larp)** — Graphics resource bindings and pipeline handling that KXR draws on. LarpCity is also upstream of Sousa’s larp fork. The fix for stepped outlines above trees on AMD cards is larp #3535, taken from [redline](https://github.com/xSavunBeyHD/redline) (`GPL-3.0`), which also found the shaders it has to leave out.
- **larp-more-better** — The texture bias and anisotropic filtering options, and the optional hair shadow fix.

### Frame generation and related projects

- **[Sousa · Sousa’s larp](https://git.gtahub.st/sousanamain/larp/releases)** — Reviewed KXR and shared fixes for vehicle ghosting, lighting and streaming. KXR adapted its XeSS frame generation from Sousa’s larp v1.3.0 RC 5.
- **[Thanos Larp · LovelyCrybaby and TheDoc](https://git.gtahub.st/github/LovelyCrybaby--thanos-larp)** — Sousa adapted the XeSS implementation from Thanos Larp v5.5.1. LovelyCrybaby hosted the original project and TheDoc contributed development and testing.
- **[Thanos Doomsday · Thanontos, TheDoc and Corn](https://git.gtahub.st/TheDoc/ThanosV6.0.0.-Doomsday/releases)** — Thanontos and TheDoc built the Doomsday launcher. TheDoc and Corn contributed code, testing, presets and release updates.

### Neural rendering

- **nr-dropin contributors** — The neural rendering module and its model. The RX 7000 version was made for KXR.
- **maan** — open-dlss (`MIT`), which parts of the module build on.

### Benchmarking and research

- **cuddlyblanket** — larp-frontier, shader research and the route benchmark used for performance comparisons.
- **letilav0** — VISE, the VI Script Extender used for benchmark routes and the F8 menu.

### GTA VI Modding · Fluxer

Thank you to the staff and moderators of the GTA VI Modding Fluxer server for keeping a space where players, testers and developers can compare results, report bugs and help each other.
