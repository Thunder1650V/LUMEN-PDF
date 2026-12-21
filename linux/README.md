# LUMEN PDF for Linux

**0.2.0 preview · x86-64 · Wayland and X11**

Read course material in tabs, annotate a page, make supported text edits, rearrange chapters and export notes. LUMEN uses the same Rust reader and PDFium engine as the Windows app.

<p align="center">
  <img src="../docs/images/linux-library.png" width="49%" alt="LUMEN library in light mode on Linux">
  <img src="../docs/images/linux-reader.png" width="46%" alt="Alpine Atlas open in a compact dark window with floating annotation tools on Wayland">
</p>

## Install

Pick one download from the [Linux preview](https://github.com/Thunder1650V/LUMEN-PDF/releases/tag/linux-v0.2.0). The packages are unsigned. Download [SHA256SUMS.txt](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.2.0/SHA256SUMS.txt) into the same folder and run `sha256sum -c SHA256SUMS.txt --ignore-missing`. Check that your chosen file is listed as OK.

| Desktop | Download | Install from the download directory |
| --- | --- | --- |
| Debian / Ubuntu | [DEB](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.2.0/lumen-pdf_0.2.0-1_amd64.deb) | `sudo apt install ./lumen-pdf_0.2.0-1_amd64.deb` |
| Fedora | [RPM](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.2.0/lumen-pdf-0.2.0-1.x86_64.rpm) | `sudo dnf install ./lumen-pdf-0.2.0-1.x86_64.rpm` |
| Arch Linux | [Arch package](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.2.0/lumen-pdf-bin-0.2.0-1-x86_64.pkg.tar.zst) | `sudo pacman -U ./lumen-pdf-bin-0.2.0-1-x86_64.pkg.tar.zst` |
| Other x86-64 glibc desktops | [Portable archive](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.2.0/lumen-pdf-0.2.0-linux-x86_64.tar.gz) | Extract the archive and run `./lumen-pdf` inside the resulting folder. Keep the folder together. |

The Arch [PKGBUILD](packaging/aur/PKGBUILD) and [.SRCINFO](packaging/aur/.SRCINFO) are hosted on GitHub. You can also [download both recipe files](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.2.0/lumen-pdf-bin-0.2.0-aur.tar.gz). There is no public AUR listing yet. To build the Arch package locally, install `base-devel`, review the recipe and run `makepkg -si` as a regular user in `linux/packaging/aur`. It fetches the pinned portable archive and checks its SHA-256 digest.

The packages add one launcher and a PDF **Open With** entry. Choose your default reader in desktop settings. Updates are manual. Remove with `sudo apt remove lumen-pdf`, `sudo dnf remove lumen-pdf` or `sudo pacman -R lumen-pdf-bin`.

## Live desktop refraction

![LUMEN PDF using the KWin effect in a virtual Plasma session](../docs/images/linux-kwin.png)

**Optional for KDE Plasma 6.6 on Wayland with OpenGL compositing.** The effect bends the desktop at the edges of the controls and keeps the document opaque. Other desktops can use the viewer on its own.

| Installed KWin | Add-on |
| --- | --- |
| Kubuntu 26.04 x86-64 with `libkwin6` version `4:6.6.7-0ubuntu0.1` | [KWin effect DEB](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.2.0/lumen-glass-kwin_0.2.0-1_amd64.deb) |
| Other KWin 6.6.x builds | [Effect source](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.2.0/lumen-glass-kwin-0.2.0-source.tar.gz) · Build against matching KWin headers. |

Follow the [KWin setup guide](kwin/README.md). Enable **LUMEN Glass** in KDE Desktop Effects, then select **Full → Liquid Glass** in LUMEN and turn on **Live desktop refraction**. Turn it off before screen sharing if you want to keep background windows private.

## First session

Open **Field guide** or pass local paths on the command line. Try a copy of [Alpine Atlas](../android/app/src/main/assets/Alpine%20Atlas.pdf).

- **Ctrl + O** opens files. **Ctrl + L** downloads a direct PDF link. Check external links before opening them.
- **Ctrl + K** searches commands. **Ctrl + F** searches a document. **F9** hides distractions.
- **Ctrl + Shift + S** saves a copy. Keep the original until you have checked your edits in another reader. Scans need separate OCR. This is not a secure redaction tool.
- **Ctrl + P** prepares the pages shown in LUMEN's preview. The Linux print portal handles the printer and copies. Choose all pages in the system dialog if you already selected a range in LUMEN. Printing rasterizes the selected pages. Use Save as for a searchable document.

### Performance and privacy

Use **Settings → Performance** to choose Auto, Full, Lite or Eco. For a single launch, try `lumen-pdf --eco`, `--lite` or `--full`. Full includes animated edge refraction over the page. Desktop glass is off by default. In 0.2.0 the optional KWin effect processes the desktop inside the compositor. Lite and Eco use solid controls. You can turn on reduced motion in Settings.

The preview targets glibc 2.35 or newer and a working OpenGL driver. File and print dialogs need a desktop portal backend such as GTK or KDE. Encrypted crash recovery needs `secret-tool` and an unlocked Secret Service keyring. If recovery is unavailable, save changes manually and restart after unlocking. Settings, history, encrypted snapshots and web downloads live in `$XDG_DATA_HOME/lumen-pdf`, normally `~/.local/share/lumen-pdf`. A save backup is a separate, ordinary `.bak` file beside the PDF.

## Build from source

Use a recent stable Rust toolchain (tested with 1.100.1), a C toolchain, pkg-config, curl and tar. From the repository root run

```bash
cd linux
bash fetch-pdfium.sh
cargo build --release --locked
cp pdfium/lib/libpdfium.so ../windows/assets/Welcome.pdf target/release/
./target/release/lumen-pdf
```

The Linux manifest builds the shared desktop entry point in `../windows/src/main.rs` with Linux modules in `src/`. Keep the repository layout intact. The Linux PDFium archive is checked against a pinned digest before extraction.

Run `bash package.sh` with Python 3 and desktop-file-utils. Install dpkg-deb for DEB output, rpmbuild for RPM output and makepkg for Arch metadata. Packages are written under `dist/`. Use a fresh build directory when preparing a new release. The generated `dist/aur/PKGBUILD` matches that specific build. The checked-in Arch recipe matches the published release.

See [verification notes](TESTING.md) and [licensing](../NOTICE.md).
