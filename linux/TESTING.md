# Linux preview verification

## 0.4.0 annotation menus

Tested in an isolated Ubuntu 22.04 WSL 2 environment. All 13 unit tests, the full document verification suite, 20 independent PDF assertions and the virtual-print checks passed. Each of the eight pen/brush presets was rendered, saved, reopened, recoloured, erased and restored with Undo. Opaque strokes were checked for gaps between input segments.

The two annotation submenus were captured with Xvfb and Mesa software rendering. They overlay the reading canvas; no PDF layout shift is needed. Reduced motion and Lite/Eco bypass the rollout animation. The DEB installed successfully with its dependencies. The installed DEB, extracted RPM and portable archive reported 0.4.0 and contained the same executable. The pinned Arch recipe is included; this release has no new native Arch install test or prebuilt Arch binary.

GNOME/Hyprland/KWin integrations were not changed. The compositor screenshots and hardware benchmarks below are **0.3.0 results**, not a fresh 0.4.0 performance certification. Native Fedora installation, physical printers, sustained GPU performance and pen-tablet pressure remain unverified for this update.

## 0.3.0 GNOME and Hyprland preview

The Linux viewer passed 11 unit tests and its PDF verification suite. The shared Windows code passed 8 tests. The DEB installed on Ubuntu 26.04.1. The RPM, Arch and portable archives contained the same executable and reported version 0.3.0. Native Fedora and Arch installs remain untested for this version.

### Hardware rendering through WSL 2

The [Intel UHD Graphics report](benchmarks/0.3.0-intel-uhd/README.md) covers 16 runs on a Core i5-11400H. The [renderer log](benchmarks/0.3.0-intel-uhd/renderers.txt) confirms Intel D3D12 for both compositors and all 16 viewer starts. Desktop CPU usage changed by +5.15 percentage points of one logical core on GNOME and +0.53 on Hyprland. The Intel test used Windows 3D engine counters. Wattage was unavailable.

The [RTX 2050 report](benchmarks/0.3.0-rtx-2050/README.md) covers 16 timed runs with live desktop refraction off and on. The viewer and both compositors used Mesa D3D12. GNOME used a virtual display. Hyprland used a test adapter for offscreen rendering because importing the Linux display buffers failed. The [renderer log](benchmarks/0.3.0-rtx-2050/renderers.txt) records both graphics contexts and all 16 viewer starts.

The moving background received about 60 Wayland frame callbacks per second in both modes. Desktop CPU usage increased by 4.97 percentage points of one logical core on GNOME and 2.14 on Hyprland. The report includes per-run data and explains the different timing controls.

### Software rendering and functional checks

Tested on a virtual GNOME Shell 50.1 display and nested Hyprland 0.53.3 with the Ubuntu compositor ABI. Both used Wayland and software rendering. Hyprland ran under a virtual KWin output with the WSL virtual graphics device. The tests used a 1440 × 960 output and an 1120 × 720 LUMEN window.

- A moving GTK test window drew alternating orange and blue stripes behind the viewer. Six captures per desktop showed displaced stripe boundaries at the rim. The six central rows in the sampled toolbar column matched the unobstructed background. A 360 × 430 document sample stayed identical across all frames. GNOME captures used a test-only shell screenshot helper. Neither shipped add-on records the screen.
- On both desktops only Full connected. Lite and Eco stayed disconnected even with the opt-in set. Unloading each add-on disconnected the viewer without closing the PDF. The Hyprland plugin also loaded from configuration and survived window resizing.
- With the same document and a background update every 350 ms, three-second CPU samples were taken with glass off and then on. Process counters had 10 ms resolution. LUMEN itself accumulated zero additional ticks in the final idle and motion samples. GNOME Shell used 210 ms with glass off and 250 ms with it on during motion. Nested Hyprland used 2180 ms and 1610 ms respectively. The nested environment varied significantly between runs. These are short observations, not a speedup claim or a hardware GPU benchmark.
- Dedicated GPU time, high-refresh scrolling, multi-monitor scaling and physical battery usage remain unverified. Recheck on real hardware before enabling by default.

## 0.2.0 desktop glass preview

- Installed the viewer and separate effect DEBs together on an isolated Ubuntu 26.04.1 system. KWin 6.6.7 ran with a virtual 1440 × 960 Wayland output and Mesa llvmpipe. The installed effect activated in Full with explicit consent. It stayed inactive in Lite and Eco. Unloading it and reopening the viewer without it both left the viewer running.
- With a stationary viewer and moving coloured stripes behind it, an instrumented test build compared the compositor before and after the lens pass. All nine sampled frames had changes at the toolbar rim and zero differences in a central 110 × 2 strip and a separate 840 × 555 reading region. Frame capture was confined to the test build. The production effect has no capture code.
- Over a three-second idle sample per mode, the installed viewer and compositor each accumulated zero additional CPU ticks at 100 ticks per second. This short virtual test cannot establish physical GPU cost, power usage, frame pacing under load, multi-monitor behaviour or battery life.
- Passed 10 Linux unit tests, 8 Windows unit tests and the Linux PDF verification suite. Extracted the RPM, Arch and portable packages, checked the viewer binaries against the tested build and ran each version command. The new RPM and Arch packages still need native distribution install tests.

### Repeat the visual check

Open the sample guide and enable [LUMEN Glass](kwin/README.md). Put a moving striped window behind the toolbar and leave the pointer outside LUMEN. Verify that the stripes bend only around the rim and the PDF stays sharp. Move and resize LUMEN, switch between Full and Eco, then turn off the desktop effect while reading. The background should return to opaque. Re-enable the effect and toggle the setting in LUMEN to reconnect.

## 0.1.0 preview

All checks below used isolated Linux environments in WSL 2 on x86-64. The graphical sessions used virtual displays and software rendering.

| Environment | Result |
| --- | --- |
| Ubuntu 22.04 | Installed the DEB, reinstalled over the first build, opened PDFs and verified the portable launcher. |
| Fedora 44 | Installed the RPM, checked package files and ran the document and X11 UI tests in Eco mode. |
| Arch Linux | Built the package from the PKGBUILD with makepkg, installed with pacman and ran the document and X11 UI tests in Lite mode. |
| Weston Wayland and Xvfb | Opened settings, loaded and zoomed the guide, edited a page, checked scroll position, undid the edit, resized the window and opened print preview. |
| Keyring | Exercised a fresh GNOME keyring and a session without a keyring. The latter shows a warning and allows editing and manual saves. |

## Reproduce document and virtual print tests

From `linux/`, after building the release binary and staging the engine as described in [the guide](README.md), run the following with Python 3, pypdf, NumPy and Pillow available.

```bash
cargo test --release --locked
check=$(mktemp -d)
cp -r ../windows/tests/fixtures "$check/"
touch "$check/virtual-print"
LUMEN_RUST_DATA="$check/profile" ./target/release/lumen-pdf --verify "$check"
cat "$check/result.txt"
python3 ../windows/tests/verify.py "$check"
python3 ../windows/tests/verify_print.py "$check"
```

The Linux and Windows unit suites each passed eight tests. The independent PDF checks passed all 20 assertions. The virtual print checks verified grayscale, annotation visibility, page order, collated copies and cancelled output. Verification uses an ephemeral recovery key and does not need access to your keyring.

## Remaining coverage

Physical printers, native GNOME and Plasma sessions, fractional scaling across monitors, native Linux GPU performance, recovery after a real crash and the 4 GB dual-core target still need testing. Debian and other derivative distributions have not been tested individually. To report a problem, include the distribution, desktop, display protocol, graphics mode and steps to reproduce with the sample document.
