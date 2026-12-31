# LUMEN PDF 0.11.0

A Windows x64 reader and PDF editor. The window, interaction logic, scrolling, editing commands, storage, print path and background worker are written in Rust. The program links to the pinned native PDFium engine. It uses Windows networking for web PDFs and the default browser for external sites. It requires no .NET installation or embedded browser.

## Run

Extract the portable ZIP before launching LumenPDF.exe. Keep pdfium.dll, Welcome.pdf and the license notices with it. The optional per-user installer offers optional PDF integration for your Windows account. The build is unsigned. Windows 11 x64 and a working OpenGL driver are the tested configuration.

Drop PDFs into the library, use Ctrl+O or pass paths at startup. The library lists recent files and lets you pin favourites. Ctrl+T opens the library, Ctrl+Tab cycles open documents, Ctrl+W closes the active tab, and Ctrl+Shift+T reopens the most recently closed file.

## Custom setup

Setup preselects the recommended Full, Lite or Eco mode based on the CPU, usable RAM, active GPU type and dedicated VRAM. You can keep that choice, select another mode, or choose Auto to check the hardware at each launch. The recommendation stays visible as you change your selection. Choose an install folder and optional desktop or Open with shortcuts. Press Install. Setup installs for the current account. Choose Open LUMEN on completion or launch from Start later. Use Windows Settings → Apps to uninstall.

**Set as default PDF viewer and editor** is off by default. Select it to include Open with and open Windows Default apps after installation. Choose .pdf, select LUMEN PDF and confirm. You can reopen Default apps from the completion screen. Open with alone leaves your current default in place. Only .pdf is registered. The Windows Open command starts the viewer, Edit selects the text editor on editable files, and Print opens a preview for confirmation. On Windows 11, additional commands may appear under Show more options.

Setup stores the selected default mode in Lumen.mode. The first launch after installation or upgrade applies it once, preserving other settings. To change it later, use Settings → Performance. The installer includes the offline Inno Setup package. If the graphics driver cannot display the custom interface, Setup can offer the standard installer. The reader itself still needs working OpenGL.

## Online PDFs and links

- Press Ctrl+L or use Open URL in the library. With a document open, use the globe button when space permits or choose Open PDF from URL in Commands (Ctrl+K).
- Paste a direct HTTP or HTTPS link and choose Open PDF. The download runs in the background and can be cancelled. LUMEN follows up to five redirects, rejects HTTPS downgrades and limits each download to 100 MiB with a two-minute time limit. Connections do not use browser login cookies. Login pages and online viewers that serve HTML require a direct PDF link instead.
- LUMEN keeps downloaded files in %LOCALAPPDATA%\LumenRust\Web PDFs and adds the local path to Recents. Existing copies keep their names. Ctrl+S updates the local copy. Use Save as to put it elsewhere. Remove local copies manually when no longer needed. Website URLs are not added to Recents.
- With Select active, hover over a link or click it. Internal destinations jump to the target page. HTTP and HTTPS destinations show the website and full URL before opening. Choose Copy link, Open in browser or Open as PDF. PDFium can also identify some printed URLs in selectable text. Image-only scans require an embedded link annotation. File, executable and JavaScript links are ignored.

## Performance

Open Settings → Performance to change modes while a PDF is open.

- **Auto** is the portable default and an option in Setup. It recomputes the recommendation each launch. Setup preselects a specific mode unless you choose Auto. A manual choice takes priority.
- **CPU and RAM** select Eco at up to 4 GiB of usable RAM, two physical cores or two logical processors. Otherwise, up to 8 GiB or four logical processors select Lite. Higher specifications allow Full.
- **Graphics** can lower the recommendation. Software rendering or a dedicated card below 1 GiB selects Eco. Integrated graphics, unknown adapters and dedicated cards below 2 GiB limit the recommendation to Lite. A dedicated card with at least 2 GiB allows Full. The memory thresholds allow 16 MiB for driver reservations. These are application defaults, not measured hardware limits.
- LUMEN matches its active OpenGL renderer to Windows DXCore adapters. Integrated graphics use shared system memory, which is excluded from dedicated VRAM. On a hybrid computer, Setup displays the active adapter first and an additional GPU when detected. Hover for details. Windows can assign different GPUs to Setup and the viewer. Choose Auto for detection when the viewer starts. Selecting Full does not force Windows to switch adapters.
- **Eco** targets 4 GB dual-core systems with shared graphics memory. It uses a smaller starting window, solid controls, lower-resolution thumbnails and print previews, a 6 MiB page image cache target and 320-pixel tiles on larger pages. Eco keeps smooth scrolling available. New edits keep up to five undo snapshots with a 16 MiB target, retaining at least the latest snapshot even for a large document. Large scans, many open files and print jobs may need more memory.
- **Lite** uses solid controls, skips live desktop capture and glass rendering, and removes decorative transitions. Smooth scrolling stays available. Lumen targets a 12 MiB page image cache, skips speculative next-page rendering and clears inactive tab images. A large zoomed page loads as a small preview with sharp 512-pixel tiles over the visible area. On very large displays, Lite limits raster density. Final print resolution is unchanged across all modes.
- **Full** restores your selected appearance, including Liquid Glass, and uses a 48 MiB page image cache target.

The Start menu contains one LUMEN PDF shortcut. Upgrades remove the old Lite and Eco shortcuts. Choose Auto, Full, Lite or Eco in Settings → Performance. The portable viewer also accepts --eco or --lite for one session.

All modes reuse page positions when scrolling. Cache targets apply to rendered page images. Images that are on screen stay available even when they exceed the target. Windows, graphics drivers, PDF data, undo history and print jobs use additional memory. Close unused tabs to free document data. Integrated graphics with a working OpenGL driver are supported.

## Window and reading

- Drag the document name, space between the buttons or blank sidebar header to move the window. Double-click to maximize or restore. Drag an inactive tab to reorder it, or hold Ctrl to drag the active tab.
- The upper-left circles close, minimize and maximize. Drag the sidebar edge to resize it. F9 toggles focus mode and F11 toggles fullscreen.
- The page number jumps to a page. The view button cycles continuous, single and two-page modes. Ctrl+0 fits a page. Ctrl+wheel zooms. Ctrl+F searches the current document. Ctrl+D toggles a local bookmark.
- Wheel input glides to a target and stops. Pixel input tracks touchpad movement directly. Reduce motion overrides Smooth scrolling. Both switches are under Settings → Reading.
- In Full mode, go to Settings → Appearance and choose Liquid Glass and Clear, Regular or Thick. The centre uses the live background with no added blur. Tint adjusts the colour overlay. Edge refraction controls the bend. Reduce motion disables spring transitions, press waves and the moving light.
- The desktop can show through the sidebar, top bar and bottom controls. The floating editing tools refract the document beneath them. The reading surface itself stays opaque.
- Native window moves and resizing keep the same Liquid Glass renderer. Desktop sampling continues on its background worker with one latest frame and a bounded capture budget; moving the window no longer deliberately replaces the lens with frosted glass. Idle sampling still slows down, and capture can lag fast movement. Windows may disable transparency or prevent capture of some content.
- Clear glass uses finer, desktop-aligned backdrop samples to reduce pixelation and shimmer. Dragging temporarily avoids a blocking graphics refresh wait, then restores it on release. Reused CPU buffers and rotating GPU textures limit allocation and upload stalls. These changes reduce common stalls; they do not guarantee stutter-free movement on every GPU.
- Refract the live desktop is on by default in Liquid Glass. Windows supplies an in-memory view of the area behind the app. Lumen reduces the colour data around the controls and skips the central reading area when making the shader texture. The app does not save these samples or send them anywhere. Background content may be visible in screenshots or when sharing the app. Disable this switch to use Windows blur without desktop sampling. Choose Solid to hide the backdrop.

## Print

Open the print preview with Ctrl+P, the printer button in the document toolbar or Print in the command palette.

1. Select an installed printer. Properties opens its paper, orientation and other document settings. Changes apply to this job. The preview uses the printer’s reported paper size and printable area. The Windows dialog option remains available for drivers that need it.
2. Choose All, Current or Custom. Enter ranges such as 1, 3–5. Overlaps are merged, and pages print in document order. Odd and Even refer to the original document page numbers. Reverse order reverses the filtered list.
3. Choose Colour or Grayscale and whether to include PDF annotations. Text or images added to the underlying page remain part of it. Reading filters never affect print colours. Preview arrows step through selected pages without scrolling your document.
4. Set copies from 1 to 99. Each copy contains a complete set. The count in the footer includes copies. Windows dialog mode delegates copies to Windows.
5. Press Print to submit to the displayed device. Microsoft Print to PDF prompts for a destination. While pages are being prepared, Cancel job requests cancellation. Already printed pages cannot be recalled. Cancelling the device dialog or file prompt keeps your preview settings.

LUMEN fits each page to the printable area without changing its aspect ratio. The preview represents the page layout before printer-specific effects, such as N-up, booklet mode or additional colour management. Output uses up to 3,200 pixels on the long side. Restricted print quality is capped at 150 pixels per PDF inch. Use Save as to preserve searchable text and editable PDF structure.

## Glass annotation menus

Choose **Annotate** in the floating dock to open a second tile. It groups Pen, Brush, Highlight, Free highlight, Eraser, stroke size and colour. Pen and Brush open a third tile with previews. Both menus roll out downwards and stay above the document without shifting it. Escape closes the preset tile first, then the annotation tile. Choosing a tool or clicking outside dismisses them. Reduced motion skips the rollout; Lite and Eco keep solid controls.

| Pens | Brushes |
| --- | --- |
| Monoline | Round brush |
| Fountain | Flat brush |
| Fineliner | Soft brush |
| Chisel | Dry brush |

The preset is remembered. Width tapering and directional strokes use the same geometry in the live preview and PDF. Each finished stroke remains one editable ink annotation, including the layered soft and dry brushes. Save, reopen, recolour, eraser and undo preserve the appearance. These are eight built-in presets; stylus pressure, imported brush packs and painting layers are not included.

## Editing

- Ctrl+K searches commands and tools. The floating dock holds selection, hand scrolling, Annotate, text, signature and notes. More tools includes shapes, underlining, strikeout and cropping. The colour control opens the palette.
- Select text on one page and choose Copy or Highlight. Ctrl+C respects copy permission. Highlights lists annotations and lets you edit notes, recolour and remove marks. Export notes writes Markdown or plain text.
- Added text uses printable ASCII. Existing text can be edited for supported top-level objects with verified glyphs in the original font. There is no paragraph reflow or OCR. Signatures are visual drawings or imported PNG/JPEG images. They are stored in the document when placed. No cryptographic signing or signature verification is performed.
- Organize pages accepts page numbers and ranges. Rotate, delete, move, duplicate, insert blank pages, merge another PDF or extract pages. Split writes separate page files. Drag thumbnails to reorder individual pages.
- Ctrl+Z and Ctrl+Y undo and redo. Ctrl+S saves and Ctrl+Shift+S saves a copy. Unsaved edits can be discarded at close. Signed and password-protected documents are read-only and save as exact copies. Ctrl+P opens the print preview.

## Local data and release scope

Settings, history and encrypted recovery copies use %LOCALAPPDATA%\LumenRust. Reopen a file after an interrupted edit to check for its recovery copy. Backups can be disabled in Settings. Save uses a temporary file in the destination folder after validating the edited document with PDFium. Editing large files can require substantial memory for the current bytes and undo history.

Separate custom glass popup windows, a dedicated blur mode, reusable signature library and typed signature mode are not included. Commands and preferences are in-window sheets. Physical printers, physical touchpad handling, multi-monitor DPI transitions and long-duration GPU or thermal behaviour still need hardware testing.

## Build and verify

Use a Windows x64 Rust toolchain. For GNU builds, place MinGW binutils including as, dlltool and windres on PATH. Run cargo build --release --locked from this directory. To build the custom installer, use installer/Build.ps1 -Compiler followed by the path to the Inno Setup compiler ISCC.exe. The script stages the application, builds the inner package and embeds it into the Rust setup interface. The build script embeds the icon and stages the engine and guide in the target directory. The prebuilt PDFium package and provenance are in pdfium. The Rust dependency list and licenses are under licenses.

Run LumenPDF.exe --verify with a new empty test directory as the following argument. The executable writes PDFs and result.txt there. For independent verification run python tests/verify.py followed by that directory with pypdf available. The extended signed, password, malformed, scan, rotated and 300-page tests run when the generated fixtures folder is present. Do not use your document folder for tests.

See [TESTING.md](TESTING.md) for verification steps.

