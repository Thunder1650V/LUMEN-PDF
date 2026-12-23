# Licensing and credits

The optional [KWin effect](linux/kwin/), [GNOME Shell extension](linux/gnome/) and [Hyprland plugin](linux/hyprland/) are separate GPL-2.0-or-later components. See [COPYING](linux/kwin/COPYING). The Windows and Linux desktop application code uses the [MIT license](windows/LICENSE). The Android application and original artwork have no separate permission grant in this release. Their authors retain their rights. Third-party materials keep their own terms.

## Rendering and editing

- Windows uses PDFium. The [pinned build](windows/pdfium/SOURCE.json), [PDFium license](windows/pdfium/LICENSE) and [component notices](windows/pdfium/licenses/) accompany the runtime. The [Rust dependency notices](windows/licenses/Rust-dependencies.txt) cover the desktop dependencies.
- Linux uses the [pinned Linux PDFium archive](linux/fetch-pdfium.sh). Packages include its licenses and the Linux Rust dependency notices in `share/licenses/lumen-pdf`.
- Android uses [PdfBox-Android](https://github.com/TomRoush/PdfBox-Android) and Bouncy Castle. See the [Android notices](android/app/src/main/assets/NOTICE.txt), [Apache 2.0 license](android/app/src/main/assets/Apache-2.0.txt) and [Bouncy Castle license](android/app/src/main/assets/BouncyCastle.txt).

## Glass

The optics draw on [rust-glass](https://github.com/MasterKPG/rust-glass) by Mohammad Amara. See the [Windows](windows/licenses/RUST-GLASS-MIT.txt) and [Android](android/app/src/main/assets/Rust-Glass-MIT.txt) notices and the [PyGlass license](windows/licenses/PYGLASS-MIT.txt).
