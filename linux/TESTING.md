# Linux preview verification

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

Physical printers, native GNOME and Plasma sessions, fractional scaling across monitors, hardware GPU performance, recovery after a real crash and the 4 GB dual-core target still need testing. Debian and other derivative distributions have not been tested individually. To report a problem, include the distribution, desktop, display protocol, graphics mode and steps to reproduce with the sample document.
