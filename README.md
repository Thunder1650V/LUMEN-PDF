<p align="center">
  <img src="docs/images/lumen.svg" alt="LUMEN PDF — Read, annotate and edit PDFs on Windows, Linux and Android" width="100%">
</p>

<p align="center">
  <strong>Made specifically for students who want to study from PDFs without the clutter.</strong><br>
  Read a chapter, highlight key ideas, annotate diagrams and bookmark pages for revision.<br>
  The tools float over the page when you need them, so you never lose your place.
</p>

<p align="center">
  <a href="https://github.com/Thunder1650V/LUMEN-PDF/releases/download/launch/LUMEN-PDF-Windows-x64-Setup.exe"><img src="docs/images/setup.svg" width="24%" alt="Download Windows x64 installer"></a>
  <a href="https://github.com/Thunder1650V/LUMEN-PDF/releases/download/launch/LUMEN-PDF-Windows-x64-Portable.zip"><img src="docs/images/portable.svg" width="24%" alt="Download Windows x64 portable ZIP"></a>
  <a href="https://github.com/Thunder1650V/LUMEN-PDF/releases/tag/linux-v0.1.0"><img src="docs/images/linux.svg" width="24%" alt="Linux preview downloads for Debian, Fedora and Arch"></a>
  <a href="https://github.com/Thunder1650V/LUMEN-PDF/releases/download/launch/LUMEN-PDF-Android.apk"><img src="docs/images/android.svg" width="24%" alt="Download Android APK for phones and tablets"></a>
</p>

<p align="center">
  <a href="https://github.com/Thunder1650V/LUMEN-PDF/releases/latest">Release notes</a> &nbsp; · &nbsp;
  <a href="#android">Android</a> &nbsp; · &nbsp;
  <a href="#windows">Windows</a> &nbsp; · &nbsp;
  <a href="#linux">Linux</a> &nbsp; · &nbsp;
  <a href="#build-from-source">Build from source</a> &nbsp; · &nbsp;
  <a href="#credits">Credits</a> &nbsp; · &nbsp;
  <a href="https://github.com/Thunder1650V/LUMEN-PDF/issues/new/choose">Give feedback</a>
</p>

## Start reading

| Device | Get LUMEN | First launch |
| :--- | :--- | :--- |
| **Windows x64** · 0.10.3 | [Installer](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/launch/LUMEN-PDF-Windows-x64-Setup.exe) or [portable ZIP](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/launch/LUMEN-PDF-Windows-x64-Portable.zip) | Accept the suggested performance mode or pick your own. For portable use, extract the entire ZIP and open `LumenPDF.exe`. |
| **Linux x86-64** · 0.1.0 preview | [DEB, RPM, Arch and portable](https://github.com/Thunder1650V/LUMEN-PDF/releases/tag/linux-v0.1.0) | Follow the [Linux install guide](linux/README.md#install) and open **Field guide**. |
| **Android 8+** · 0.3.0 preview | [Phone and tablet APK](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/launch/LUMEN-PDF-Android.apk) | Install the APK and open **Alpine Atlas** in the library. The same app adapts to both screen sizes. |

Windows builds are unsigned and were tested on Windows 11 x64 with OpenGL. The Android preview uses a test signing certificate. [Check Windows and Android hashes](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/launch/SHA256SUMS.txt) before installing. For your first edit, try a copy of [Alpine Atlas](android/app/src/main/assets/Alpine%20Atlas.pdf).

## Android

<p align="center">
  <a href="docs/images/phone.png"><img src="docs/images/phone.png" width="22%" alt="Phone with an open annotation dock, highlighted text and zoom controls"></a>
  &nbsp;
  <a href="docs/images/tablet.png"><img src="docs/images/tablet.png" width="72%" alt="Tablet showing Alpine Atlas between page thumbnails and a notes panel"></a>
</p>

**Pull the edge arrow inward.** A floating dock opens over the page. Highlight a sentence, sketch in the margin, or tap the colour ring to mix a shade. While drawing, use two fingers to move the page.

**Make a correction.** Use **T** to replace a supported line or **T+** to add text. Set the font, weight and underline. Drop in a photo, drag the crop grid, then position the image on the page.

**Take the edits with you.** Choose **More → Save a copy** to write a new PDF. Share and Print include your latest changes. Export before uninstalling or clearing the app's data.

[Landscape view](docs/images/landscape.png) &nbsp; · &nbsp; [Text editor](docs/images/text.png) &nbsp; · &nbsp; [Photo crop](docs/images/crop.png) &nbsp; · &nbsp; [Android guide](android/README.md)

## Windows

<p align="center">
  <a href="docs/images/windows.png"><img src="docs/images/windows.png" width="50%" alt="Windows reader in Lite mode with thumbnails, pen tools and page navigation"></a>
  &nbsp;
  <a href="docs/images/print.png"><img src="docs/images/print.png" width="45%" alt="Windows print preview with pages 1 and 3 selected"></a>
</p>

| When you want to… | Try this |
| :--- | :--- |
| Read without distractions | Press **F9** for focus mode. Use **Ctrl + 0** to fit the page. |
| Open a PDF from the web | Press **Ctrl + L** and paste a direct PDF link. LUMEN saves a local copy. |
| Find an editing tool | Press **Ctrl + K** to search commands. Add notes, draw a signature or export highlights to Markdown. |
| Assemble a document | Open **Organize pages** to reorder, rotate, merge, split or extract pages. |
| Print just the marked chapter | Press **Ctrl + P**, choose a range and preview it with annotations on or off. |

[Windows guide](windows/README.md) &nbsp; · &nbsp; [Print options](windows/README.md#print) &nbsp; · &nbsp; [Local storage and recovery](windows/README.md#local-data-and-release-scope)

## Linux

<p align="center">
  <a href="docs/images/linux-library.png"><img src="docs/images/linux-library.png" width="49%" alt="LUMEN library on Linux"></a>
  <a href="docs/images/linux-reader.png"><img src="docs/images/linux-reader.png" width="46%" alt="Alpine Atlas on Wayland with a floating annotation toolbar"></a>
</p>

The Linux preview shares the Windows reader and editor. Open PDFs in tabs, mark up a chapter and export your notes. Choose **Full** for animated glass over the page or **Eco** for a smaller cache. The Linux version leaves the desktop behind the window private.

[Installation and checksums](linux/README.md#install) &nbsp; · &nbsp; [Arch recipe](linux/packaging/aur/PKGBUILD) &nbsp; · &nbsp; [Testing notes](linux/TESTING.md)

## Glass and performance

**Full** lets the edges of the controls bend the view underneath. On Android, the glass follows the page. On Windows, it can also show the live desktop around the reading area. Choose **Solid** before screen sharing to hide the desktop behind the controls.

**Lite** keeps smooth scrolling and switches to solid controls. **Eco** reduces memory use further. The Windows installer weighs CPU, RAM, GPU type and dedicated video memory when recommending a mode. Change it later in **Settings → Performance**.

> **Editing limits**  
> Existing text must be encoded in a supported font and layout. Scans need OCR before their text can be edited. LUMEN does not include OCR or secure redaction. A drawn signature is a visual mark.

## Build from source

```sh
git clone https://github.com/Thunder1650V/LUMEN-PDF.git
cd LUMEN-PDF
```

| Project | Toolchain | Run from the project directory |
| :--- | :--- | :--- |
| [`windows/`](windows/README.md#build-and-verify) | Rust on Windows x64, pinned PDFium included | `cargo build --release --locked --bin LumenPDF` |
| [`linux/`](linux/README.md#build-from-source) | Rust on x86-64 Linux, C toolchain, pkg-config | `bash fetch-pdfium.sh && cargo build --release --locked` |
| [`android/`](android/README.md#development) | JDK 17, Android SDK 35, Gradle 8.9 | `gradle :app:assembleDebug` |

## Testing

The [Android testing notes](android/TESTING.md) cover a **vivo Y39 running Android 15** and phone and tablet layouts on the Android 15 emulator. The [Windows checks](windows/TESTING.md) cover PDF editing and glass rendering.

## Credits

| Contributor | Role | Contribution |
| :--- | :--- | :--- |
| [**@Thunder1650V**](https://github.com/Thunder1650V) | **Lead Developer** | Created LUMEN PDF for Windows, Linux, Android phones and tablets. |
| **The Goated Dumbass 16** | **Secondary Developer** · **Android Tester** · **Bug Reporter** | Tested LUMEN on a vivo Y39 and reported the Android bugs that shaped this release. |

---

<p align="center">
  <a href="CONTRIBUTING.md">Contribute</a> &nbsp; · &nbsp;
  <a href="NOTICE.md">Licenses and third-party credits</a>
</p>

