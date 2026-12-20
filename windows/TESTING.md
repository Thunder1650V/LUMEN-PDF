# Windows verification for LUMEN PDF 0.10.3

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
