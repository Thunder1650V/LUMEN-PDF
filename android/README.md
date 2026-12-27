# LUMEN PDF for Android · 0.4.0 preview

[Download the phone and tablet update](https://github.com/Thunder1650V/LUMEN-PDF/releases/tag/android-v0.4.0).

## Annotate with three glass tiles

The main dock holds **Hand, Annotate, Edit text, Add text, Image, Comment, Colour, Undo and Collapse**. Tap Annotate to open a second glass tile over the page. Choose Pen or Brush to roll out a third tile with stroke previews. Highlight, Eraser, stroke size and eraser size are in the second tile.

| Pens | Brushes |
| --- | --- |
| Monoline | Round brush |
| Fountain | Flat brush |
| Fineliner | Soft brush |
| Chisel | Dry brush |

Fountain and round brush widths taper along the stroke. Chisel and flat brush widths follow direction. Soft brush uses continuous translucent layers, while dry brush uses narrow bristle lines. These are built-in drawing presets inspired by painting tools. Pressure sensitivity, imported brush packs and a full painting layer system are outside this release.

Each menu reveals downward with a moving fold highlight. Back closes the third tile, then the second tile. Selecting a preset closes the menus so you can draw. The page stays in place. Scroll a menu when space is limited. Left-handed mode mirrors the tiles. Reduced motion opens them immediately. Full mode uses the existing live glass surface, and Lite and Eco use solid surfaces.

The selected preset is remembered. Saved marks and PDF exports preserve the style. Existing pen marks open as Monoline. Eraser still removes whole local strokes and objects. Undo restores the previous edit.

This single native APK supports phones and tablets running Android 8.0 (API 26) or later. The package name is com.lumenpdf.reader. The app does not request network access or broad file access. The supplied APK uses the same preview signing certificate as 0.1.0, 0.2.0 and 0.3.0. Install it over that build to preserve local edits.

## Library and system actions

- Open the Alpine Atlas field guide or use **Open PDF**. Android's picker gives access to the chosen file. PDFs can also be opened from compatible file managers.
- Use **⋮ → Remove from home** to remove a Recent or Pinned entry. Confirm to remove its library shortcut. The original and local edits are retained. The sample can also be removed.
- **Rename PDF** changes the actual file name where supported. For a read-only source or the bundled sample, choose a destination for a renamed copy.
- **Share PDF** and **Print** are available from the library and the reader. They prepare a snapshot with current edits. Choose a destination in Android's share sheet or a printer in the Android print dialog. The system also supports Save as PDF and selecting page ranges. Printing requires an available Android print service.

## Editing

1. Tap the edge chevron or pull it inward and release. A short pull springs back. Choose the hand to scroll. While drawing, use two fingers to move the page. Short screens have a scrollable toolbar.
2. Choose **Annotate → Highlight** to tap a line or drag a highlight. Open **Annotate → Pen** or **Annotate → Brush** and choose a preset. Use **Annotate → Stroke size** to select a width from 1 to 24. The size applies to future strokes.
3. Tap the colour dot for five presets and a sixth rainbow ring. **Customized selector** lets you drag on the hue and saturation wheel, adjust brightness or type a six-digit HEX colour. Confirm with **Use colour**.
4. Choose **T** to edit existing text or **T+** to add text. Tap the page, set the point size, choose a font and toggle bold, italic or underline. Swipe through the font row for more options. Apply an empty replacement to remove the source line. Original uses the source font when its encoding supports the requested characters. Each insertion fits on one line.
5. Choose the image icon, tap the page, and pick an image. Use **Crop photo** to drag the corners or edges. Move the grid by dragging inside. Tap Crop, reposition on the page preview, then tap **Insert image**. Select the image tool again to adjust, reset cropping or tap the × at the top right of a placed photo to remove it. The source photo remains unchanged.
6. Choose **Annotate → Eraser**. Use **Annotate → Eraser size** for a diameter between 6 and 72 dp. Drag across local strokes or objects to remove them. Undo restores the last drag in the current session. Erasing a text replacement restores the underlying PDF line.
7. Choose **More → Save a copy** to write changes to a separate PDF. Export before clearing app data or uninstalling. Local edits are associated with document contents. Identical files can share local edits.
8. The page pill opens navigation. Use pinch, double tap or the circular zoom controls. Full performance mode enables clear, untinted glass in the reader and library. The centre has no resting fill. Only the refractive edges and touch response draw over the backdrop. Icons and labels switch contrast according to the content behind them. Android 13 and newer use a hardware shader when supported. Older versions use a bitmap mesh. Landscape uses a 0.75× interface scale on both phones and tablets. This does not change the document zoom setting. Phone landscape keeps the document wide and groups the tools in a compact grid. Lite and Eco use solid controls. Settings also offers left-handed tools and reduced motion.

## Scope

Replacement targets ordinary, horizontal, directly encoded text on unrotated pages. The export rewrites supported PDF text operations and inserts the new line. Android previews approximate uncommon fonts. Missing glyphs, style changes or unsupported encodings may cause font substitution. Spacing and reading order may change. Complex layouts, embedded forms, rotated text, text outlines and scans may only support adding text. This is not a redaction tool. Unsupported scripts may export as rendered images. Images are downsampled to at most 1600 pixels on their longest edge. Exported images, pen strokes and highlights become page content. Sticky notes remain PDF comments. Annotations already embedded in the source are outside the local eraser's scope.

No OCR, password entry or digital signing is included. Search shows up to 100 matching pages. Signed or protected files may be read-only. Use copies of important documents for testing.

## Development

Open the android directory in Android Studio with Android SDK 35, JDK 17 and Gradle 8.9. The project declares Android Gradle Plugin 8.7.3 and PdfBox-Android 2.0.27.0. With Gradle installed, run `gradle :app:assembleDebug`. Use your own Gradle installation. Signing keys are excluded from the repository.

The preview APK was compiled using Android SDK command-line tools. A build signed with another key requires a separate installation or removal of the preview after exporting edits. Use a dedicated release signing key for distribution.

- MainActivity handles adaptive layout, library actions, settings and file pickers.
- AnnotationMenus handles the nested glass tiles and rollout. Ink shares the pen and brush geometry between the canvas previews and PDF export.
- PageCanvas, PullTools, Glass and lens.agsl handle drawing, gestures and live edge refraction. CropView implements the crop grid.
- Book, Editor and TextEdit handle document state, annotations, text operations and PDF output.
- ColourWheel implements the custom selector. PdfPrint and SharedPdf connect to Android's print and share services.

Third-party notices are in app/src/main/assets. See TESTING.md for the verification scope.



