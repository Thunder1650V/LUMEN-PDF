# LUMEN Glass for Hyprland 0.53.3

This optional Wayland plugin works with LUMEN PDF 0.3.0 on Linux. It runs inside Hyprland. Native plugins must match the compositor and its dependency ABI. Use the same compiler and development headers as your installed Hyprland. Rebuild after upgrades. This preview targets **0.53.3** and checks the Hyprland ABI string before enabling rendering.

## Build and load

Install CMake, pkg-config, a C++23 compiler, matching Hyprland development packages, json-c and OpenGL ES development files. On Ubuntu 26.04 the build uses `build-essential cmake pkg-config hyprland-dev libjson-c-dev libgles-dev`. Check `hyprctl version` against `pkg-config --modversion hyprland`.

Download and extract the [plugin source](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.3.0/lumen-glass-hyprland-0.3.0-source.tar.gz). From the extracted folder, or inside `linux/` in a checkout, run

```bash
cmake -S hyprland -B build-hyprland -DCMAKE_BUILD_TYPE=Release
cmake --build build-hyprland -j2
install -Dm755 build-hyprland/lumen-glass.so "$HOME/.local/lib/lumen-pdf/lumen-glass.so"
hyprctl plugin load "$HOME/.local/lib/lumen-pdf/lumen-glass.so"
hyprctl plugin list
```

The source archive includes `kwin/lens.h` for the shared optical shader. KDE is not required. The [precompiled plugin](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.3.0/lumen-glass-hyprland-0.53.3-ubuntu-26.04-amd64.so) was built against Ubuntu x86-64 `hyprland 0.53.3+ds-4`. Only use that file with the same build and libraries. For other installations build from source. Leave it unloaded on unsupported versions.

Choose **Full → Liquid Glass** in LUMEN Settings, set **Edge refraction** above zero and enable **Live desktop refraction (Hyprland)**. If the viewer was already open, toggle the switch again. The plugin can be loaded for one session. For automatic loading after you test it, add a `plugin =` line with the absolute path to the library in your Hyprland configuration.

## Privacy and removal

Background windows can appear in screen shares. Turn off the switch for privacy. Lite, Eco and Solid keep opaque surfaces. Remove any startup entry you added, then run

```bash
hyprctl plugin unload "$HOME/.local/lib/lumen-pdf/lumen-glass.so"
```

The plugin checks local peer credentials and matches the process to the app ID. It inserts one render pass before the viewer, skips duplicate popup passes and limits texture copies and drawing to damaged rim regions. The desktop stays on the compositor side. No additional blur passes, screen recording or continuous timer are requested. GPL-2.0-or-later.
