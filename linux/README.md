# LUMEN PDF for Linux

**0.4.0 preview · x86-64 · Wayland and X11**

[Download 0.4.0](https://github.com/Thunder1650V/LUMEN-PDF/releases/tag/linux-v0.4.0) for Debian, Ubuntu, Fedora or Arch, or choose the portable build. This update adds nested glass annotation menus, eight pen and brush presets, and downward rollout animations. The existing optional GNOME, Hyprland and KDE desktop-glass add-ons remain supported.

Read course material in tabs, annotate a page, make supported text edits, rearrange chapters and export notes. LUMEN uses the same Rust reader and PDFium engine as the Windows app.

<p align="center">
  <img src="../docs/images/linux-library.png" width="49%" alt="LUMEN library in light mode on Linux">
  <img src="../docs/images/linux-reader.png" width="46%" alt="Alpine Atlas open in a compact dark window with floating annotation tools on Wayland">
</p>

## Install

Pick one download from the [Linux preview](https://github.com/Thunder1650V/LUMEN-PDF/releases/tag/linux-v0.4.0). The packages are unsigned. Download [SHA256SUMS.txt](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.4.0/SHA256SUMS.txt) into the same folder and run `sha256sum -c SHA256SUMS.txt --ignore-missing`. Check that your chosen file is listed as OK.

| Desktop | Download | Install from the download directory |
| --- | --- | --- |
| Debian / Ubuntu | [DEB](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.4.0/lumen-pdf_0.4.0-1_amd64.deb) | `sudo apt install ./lumen-pdf_0.4.0-1_amd64.deb` |
| Fedora | [RPM](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.4.0/lumen-pdf-0.4.0-1.x86_64.rpm) | `sudo dnf install ./lumen-pdf-0.4.0-1.x86_64.rpm` |
| Arch Linux | [Pinned AUR recipe](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.4.0/lumen-pdf-bin-0.4.0-aur.tar.gz) | Extract, review `PKGBUILD`, then run `makepkg -si` as a regular user. |
| Other x86-64 glibc desktops | [Portable archive](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.4.0/lumen-pdf-0.4.0-linux-x86_64.tar.gz) | Extract the archive and run `./lumen-pdf` inside the resulting folder. Keep the folder together. |

The Arch [PKGBUILD](packaging/aur/PKGBUILD) and [.SRCINFO](packaging/aur/.SRCINFO) are hosted on GitHub. You can also [download both recipe files](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.4.0/lumen-pdf-bin-0.4.0-aur.tar.gz). There is no public AUR listing yet. To build the Arch package locally, install `base-devel`, review the recipe and run `makepkg -si` as a regular user in `linux/packaging/aur`. It fetches the pinned portable archive and checks its SHA-256 digest.

The packages add one launcher and a PDF **Open With** entry. Choose your default reader in desktop settings. Updates are manual. Remove with `sudo apt remove lumen-pdf`, `sudo dnf remove lumen-pdf` or `sudo pacman -R lumen-pdf-bin`.

## Live desktop refraction

Install the add-on for your Wayland desktop, then choose **Full → Liquid Glass** in LUMEN Settings. Raise **Edge refraction** above zero and enable **Live desktop refraction**. Each desktop has its own switch, off by default. Toggle it again after reloading an add-on.

The desktop stays visible through the controls while the page stays opaque. Turn the effect off before sharing your screen to keep background windows private. Lite, Eco and Solid use opaque controls.

### GNOME Shell 50

[![The Alpine Atlas sample in light mode on GNOME Shell 50](../docs/images/linux-gnome.png)](../docs/images/linux-gnome.png)

[Download the extension ZIP](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.3.0/lumen-glass-gnome-50.shell-extension.zip) and follow the [GNOME setup guide](gnome/README.md). Sign out and back in, then enable **LUMEN Glass** in Extensions.

### Hyprland 0.53.3

[![The Alpine Atlas sample in dark mode on Hyprland 0.53.3](../docs/images/linux-hyprland.png)](../docs/images/linux-hyprland.png)

[Download the plugin source](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.3.0/lumen-glass-hyprland-0.3.0-source.tar.gz) and [build it against your installed Hyprland](hyprland/README.md). The [prebuilt plugin](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.3.0/lumen-glass-hyprland-0.53.3-ubuntu-26.04-amd64.so) is only for Ubuntu 26.04 amd64 with Hyprland `0.53.3+ds-4` and matching libraries.

### KDE Plasma 6.6

![LUMEN PDF using the KWin effect in a virtual Plasma session](../docs/images/linux-kwin.png)

Use a Plasma Wayland session with OpenGL compositing. The 0.2.0 KWin effect works with the 0.3.0 viewer.

| Installed KWin | Add-on |
| --- | --- |
| Kubuntu 26.04 x86-64 with `libkwin6` version `4:6.6.7-0ubuntu0.1` | [KWin effect DEB](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.3.0/lumen-glass-kwin_0.2.0-1_amd64.deb) |
| Other KWin 6.6.x builds | [Effect source](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.3.0/lumen-glass-kwin-source.tar.gz) · Build against matching KWin headers. |

Follow the [KWin setup guide](kwin/README.md) and enable **LUMEN Glass** in KDE Desktop Effects.

## Annotation menus

The floating dock now groups drawing under **Annotate**. Its second tile contains Pen, Brush, Highlight, Free highlight, Eraser, stroke size and colour. Pen and Brush each open a third tile with four presets and stroke previews. Menus roll out downwards without moving the PDF. Escape closes one level at a time; click outside or choose a preset to return to the page. Reduced motion skips the animation. Lite and Eco retain solid controls.

Pens: **Monoline, Fountain, Fineliner, Chisel**. Brushes: **Round, Flat, Soft, Dry**. Each stroke stays one editable PDF ink annotation across save/reopen, recolouring and erasing. Undo preserves its appearance. The presets do not include stylus pressure, imported brush packs or painting layers.

## First session

Open **Field guide** or pass local paths on the command line. Try a copy of [Alpine Atlas](../android/app/src/main/assets/Alpine%20Atlas.pdf).

- **Ctrl + O** opens files. **Ctrl + L** downloads a direct PDF link. Check external links before opening them.
- **Ctrl + K** searches commands. **Ctrl + F** searches a document. **F9** hides distractions.
- **Ctrl + Shift + S** saves a copy. Keep the original until you have checked your edits in another reader. Scans need separate OCR. This is not a secure redaction tool.
- **Ctrl + P** prepares the pages shown in LUMEN's preview. The Linux print portal handles the printer and copies. Choose all pages in the system dialog if you already selected a range in LUMEN. Printing rasterizes the selected pages. Use Save as for a searchable document.

### Performance and privacy

Use **Settings → Performance** to choose Auto, Full, Lite or Eco. For a single launch, try `lumen-pdf --eco`, `--lite` or `--full`. Full includes animated edge refraction over the page. Desktop glass is off by default. The viewer sends pane geometry and refraction strength only when the layout or strength changes. Lite and Eco use solid controls. You can turn on reduced motion in Settings.

The preview targets glibc 2.35 or newer and a working OpenGL driver. File and print dialogs need a desktop portal backend such as GTK or KDE. Encrypted crash recovery needs `secret-tool` and an unlocked Secret Service keyring. If recovery is unavailable, save changes manually and restart after unlocking. Settings, history, encrypted snapshots and web downloads live in `$XDG_DATA_HOME/lumen-pdf`, normally `~/.local/share/lumen-pdf`. A save backup is a separate, ordinary `.bak` file beside the PDF.

### Live glass benchmarks

Across 32 WSL 2 trials, a moving background kept updating about 60 times per second with live desktop refraction off and on. The table shows the change in the 95th percentile interval between Wayland callbacks. Each report includes CPU measurements, GPU telemetry and raw trial data.

| GPU and test report | GNOME Shell 50.1 | Hyprland 0.53.3 |
| --- | ---: | ---: |
| [Intel UHD Graphics](benchmarks/0.3.0-intel-uhd/README.md) | +0.57 ms | +0.03 ms |
| [NVIDIA GeForce RTX 2050](benchmarks/0.3.0-rtx-2050/README.md) | +0.21 ms | +0.20 ms |

GNOME used a virtual display and Hyprland rendered offscreen. Physical display performance on native Linux remains untested.

## Build from source

Use a recent stable Rust toolchain (tested with 1.101.0), a C toolchain, pkg-config, curl and tar. From the repository root run

```bash
cd linux
bash fetch-pdfium.sh
cargo build --release --locked
cp pdfium/lib/libpdfium.so ../windows/assets/Welcome.pdf target/release/
./target/release/lumen-pdf
```

The Linux manifest builds the shared desktop entry point in `../windows/src/main.rs` with Linux modules in `src/`. Keep the repository layout intact. The Linux PDFium archive is checked against a pinned digest before extraction.

Run `bash package.sh` with Python 3 and desktop-file-utils. Install dpkg-deb for DEB output, rpmbuild for RPM output and makepkg for Arch metadata. Packages are written under `dist/`. Use a fresh build directory when preparing a new release. The generated `dist/aur/PKGBUILD` matches that specific build. The checked-in Arch recipe matches the published release.

Run `bash package-glass.sh` with Python 3, zip and tar for the GNOME extension and the compositor source archives. Build the Hyprland binary locally using the [plugin instructions](hyprland/README.md).

See [verification notes](TESTING.md) and [licensing](../NOTICE.md).
