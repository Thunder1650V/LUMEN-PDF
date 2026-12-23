# LUMEN Glass for KDE Plasma

This optional desktop effect works with **LUMEN PDF 0.2.0 or 0.3.0**, **KWin 6.6.x**, a Plasma Wayland session and OpenGL compositing. It is off by default. The PDF stays on its own opaque canvas. A separate page effect handles the annotation bar over the document.

## Enable desktop refraction

1. Install the viewer or unpack its portable archive. Install the effect using one of the methods below.
2. In KDE System Settings, search for **Desktop Effects**, enable **LUMEN Glass** and apply. If KDE was already running when you installed the effect, sign out and back in if it isn't listed.
3. In LUMEN Settings, choose **Full**, then **Liquid Glass**. Set **Edge refraction** above zero and switch on **Live desktop refraction (KDE Plasma)**.
4. Move a contrasting window behind the sidebar. The edge should bend its colours as it moves. If LUMEN was already open when you enabled the effect, toggle the setting off and on to reconnect.

Anything behind the translucent areas may be visible when sharing a screen. Turn off the switch for private reading. Lite, Eco and Solid keep the desktop hidden. Without a working connection, LUMEN keeps its ordinary opaque background. GNOME, Hyprland and other compositors can still use the viewer.

## Install on Kubuntu 26.04 x86-64

The optional DEB was built with Ubuntu's `libkwin6` version `4:6.6.7-0ubuntu0.1`. Check `dpkg-query -W libkwin6` first. If it differs, use the source build with your matching 6.6 development packages. Don't downgrade KWin for the effect.

```bash
sudo apt install ./lumen-pdf_0.3.0-1_amd64.deb ./lumen-glass-kwin_0.2.0-1_amd64.deb
```

Disable LUMEN Glass in Desktop Effects before removing the add-on with `sudo apt remove lumen-glass-kwin`.

## Build on other Plasma 6.6 systems

Use your distribution's C++20 compiler, CMake, extra-cmake-modules, KWin development headers, Qt 6 development tools, libepoxy, libdrm, Wayland and KDE Frameworks development files. On Kubuntu these include `build-essential cmake extra-cmake-modules kwin-dev qt6-base-dev qt6-base-private-dev qt6-declarative-dev libdrm-dev libepoxy-dev libwayland-dev`. Run inside the extracted effect source or the repository's `linux/kwin` directory.

```bash
cmake -S . -B build -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build build -j2
sudo cmake --install build
```

This installs one native plug-in into the system Qt 6 KWin effects directory. Review `build/install_manifest.txt` for its exact location. Disable it in Desktop Effects before removing that file. Rebuild against matching KWin headers after KWin upgrades. The effect uses KWin's internal C++ interfaces. Other release series are outside this preview.

## Rendering and privacy

The app sends up to five rounded rectangles, the viewport dimensions and the lens strength over a user-only Unix socket. The effect checks the peer UID and PID against a LUMEN window. Only layout changes produce messages. KWin retains a separate texture for each visible pane and output, updates damaged areas, and samples the curved rim before painting the window. The clear interior of large panes is excluded. The viewer receives no desktop pixels. The shipped effect does no screen recording, readback or timed redraws.

The effect is licensed under GPL-2.0-or-later. See [COPYING](COPYING). The viewer is a separate process.
