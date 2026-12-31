# Windows verification for LUMEN PDF 0.11.0

## Annotation and document checks

All 10 unit tests passed. The full document verification suite and 20 independent PDF assertions passed with malformed, protected, signed, rotated, scanned and large fixtures. Every new pen/brush preset was rendered, saved, reopened, recoloured, erased and restored with Undo. The opaque presets also pass a segment-continuity check, guarding against gaps at joins. New menu screenshots use the bundled Field guide and an isolated profile.

## Native window movement

The renderer retains the same glass lens during caption dragging. Desktop sampling continues on its worker; latest-frame delivery avoids a backlog. During the native move loop, window paints are paced and the OpenGL swap interval is temporarily nonblocking, then restored on release. No global display setting is changed.

The final short motion run on Intel UHD Graphics recorded 45 successful native position changes: median 1.318 ms, 95th percentile 13.024 ms, maximum 13.818 ms. Live sample serials advanced from 3 to 52 while the PDF render count stayed at 6. These are durations of position calls, **not display frame times**, and exclude the preceding synchronous move notification. They do not establish stutter-free rendering: residual stutter was reported in the earlier preview and sustained manual testing remains necessary. See the [raw measurements](tests/results/0.11.0/move.json).

Backdrop sampling now uses 2×2 source pixels on ordinary displays, with a bounded texture budget on larger displays. Its sampling grid is anchored to desktop coordinates to reduce shimmer during movement. CPU buffers are reused and desktop texture uploads rotate through three slots. The high-resolution Clear optical check passed live red/blue transmission, a 98-level rim change when refraction was disabled, unchanged central pixels, and the explicit Windows blur fallback. No desktop screenshots were stored by these tests.

For reproduction, set `LUMEN_TEST_DIR` and `LUMEN_RUST_DATA` to the same fresh folder, write Full/Liquid Glass preferences, and create a file named `motion`. Launch the viewer with the bundled guide. It writes `motion.json`, `move.json`, `status.txt` and `hardware.txt`, then exits. Optional `motion-wait` pauses the test until `motion-ready` exists, allowing the test window to be brought to the foreground. `capture-diagnostics` records only the capture status, without desktop pixels or window titles.

Run python tests/glass_windows.py with the path to LumenPDF.exe on a Windows desktop with transparency enabled. Keep the test window uncovered. A temporary profile and a test pattern behind the viewer isolate the optical check. The test compares colour changes in the centre of the toolbar against the rim, then switches refraction down and checks that the rim changes while the centre stays stable. The final frame checks the Windows blur fallback. Only aggregate colours are recorded.

## Document tests

From the Windows source directory, build the reader as described in README.md. Run the following in PowerShell with Python and pypdf installed. Use a fresh test directory for each run.

```powershell
cargo test --release --locked --bin LumenPDF
$check = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString()))
Copy-Item tests/fixtures $check.FullName -Recurse
$viewer = Join-Path (cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json).target_directory 'release/LumenPDF.exe'
$process = Start-Process -FilePath $viewer -ArgumentList @('--verify', ('"' + $check.FullName + '"')) -Wait -PassThru
Get-Content "$check/result.txt"
if ($process.ExitCode -ne 0) { throw 'Reader verification failed' }
python tests/verify.py $check.FullName
```

The fixtures include deliberately malformed, protected, rotated, signed, scanned and large documents. The signature is a test fixture. Keep private documents out of the test directory.

## Hardware checks

Check printing with a physical printer, trackpad scrolling, screen changes at different scaling settings and sustained performance on the intended hardware. Automated file checks do not exercise those paths.
