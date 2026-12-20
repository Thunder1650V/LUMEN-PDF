# Linux preview verification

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
