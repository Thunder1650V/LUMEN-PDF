# Android 0.3.0 preview verification

## Physical device

A friend of the project maintainer tested LUMEN on a **vivo Y39 running Android 15** and submitted the Android bug reports. The detailed checks and measurements below come from the emulator and exported PDFs.

## Build and emulator

The SDK command-line build used Java 17, Android platform 35 and build tools 34.0.0. The signed update installed over 0.2.0 on an Android 15 x86_64 emulator configured for two CPU cores and 2 GB RAM. The emulator used Full performance mode. Signature checks passed for v2 and v3.

## Emulator and export checks

- Opened the sample from the existing library. Local text, note, highlight, pen and image edits from 0.2.0 were preserved.
- Used two corner drags to change both dimensions of the crop, applied the crop and checked that tapping the corner × removed the photo. Undo restored it. Selected a new eraser diameter from the preview slider.
- Tapped the existing text tool and selected a line. The dialog identified Times-Roman. Entered a replacement, added a separate line in Courier, and enabled bold, italic and underline.
- Tested a short pull, a full inward pull and a tap on the right-edge control. Confirmed that a short pull returned to the closed state. The page stayed in place when the dock opened.
- Checked the portrait phone, 1280 × 720 and 1640 × 800 phone landscape layouts and 1280 × 800 tablet layout. Rechecked the tablet collapse control after fixing an initial inset issue. Confirmed that an open text draft survived a change from portrait to landscape. The phone used a compact grid and the tablet showed the navigation and notes panels.
- Verified the hardware shader loaded on the emulator with no fallback warning. Compared the reader bar before and after scrolling. Its backdrop changed with the page.
- Reinstalled the editing build and exported the annotated sample. PDFium independently verified eight pages, removal of the replaced phrase from extracted page text, Times-Roman on the replacement, Courier-BoldOblique on the new text, an underline path, and a cropped 202 × 214 image object.

## Untinted glass update

Compared screenshots at the same location with the floating dock closed and open. A 51 × 27 pixel area in the clear centre matched exactly across all RGB channels. The paper stayed at RGB (255, 254, 250) and the dark page gap at (15, 15, 22). The original Android elevation shadow had darkened both and was removed. The active tool remains coloured for selection feedback. Landscape uses 0.75× controls independently of zoom.

## Remaining checks

Physical tablet and printer testing is still pending. No frame pacing or thermal measurements are recorded for the vivo Y39. Manufacturer-specific gestures, Android 8–12 mesh rendering and uncommon PDF font encodings need further testing. Android Studio and a separate clean Gradle build have not been tested.

