# LUMEN PDF 0.3.0 | Live desktop refraction

## NVIDIA GeForce RTX 2050 on Windows through WSL 2

This test measures the extra cost of switching on **Live desktop refraction** while reading. The PDF stayed still and an animated striped window moved behind it. Both settings used Full mode and the same in-app glass effects.

The viewer and both Wayland compositors used NVIDIA GeForce RTX 2050 via Mesa 26.2.4 D3D12. GNOME Shell 50.1 used a virtual display. Hyprland 0.53.3 used an offscreen GPU render target because the Windows graphics bridge could not import the normal Linux display buffers. The display allocator used software-backed buffers for the nested host. A test-only adapter routed Hyprland rendering to an RTX renderbuffer. Neither the viewer binary nor the Hyprland plugin was rebuilt for this test.

Compare off and on **within each desktop**. The two display paths have different pacing. These results do not measure native Linux scanout, mouse-to-screen latency or scrolling performance.

## GNOME Shell 50.1

| Metric | Off | On | Change |
| --- | ---: | ---: | ---: |
| Wayland callbacks per second | 59.94 | 59.95 | +0.01 |
| 95th percentile interval | 17.27 ms | 17.48 ms | +0.21 ms |
| Intervals over 25 ms | 0.10% | 0.21% | +0.10 pp |
| Desktop CPU, one core | 17.21% | 22.18% | +4.97 pp |
| LUMEN CPU, one core | 0.31% | 0.34% | +0.03 pp |
| Whole GPU busy | 29.04% | 28.04% | -1.00 pp |
| Graphics clock | 403 MHz | 420 MHz | +17 MHz |
| GPU power reading | 5.68 W | 5.77 W | +0.09 W |

3,850 callback timestamps recorded. The compositor set the 60 Hz pace.

## Hyprland 0.53.3

| Metric | Off | On | Change |
| --- | ---: | ---: | ---: |
| Wayland callbacks per second | 60.00 | 59.99 | -0.01 |
| 95th percentile interval | 17.52 ms | 17.72 ms | +0.20 ms |
| Intervals over 25 ms | 0.00% | 0.00% | +0.00 pp |
| Desktop CPU, one core | 14.18% | 16.32% | +2.14 pp |
| LUMEN CPU, one core | 0.37% | 0.40% | +0.03 pp |
| Whole GPU busy | 33.04% | 29.00% | -4.04 pp |
| Graphics clock | 387 MHz | 420 MHz | +33 MHz |
| GPU power reading | 5.42 W | 5.68 W | +0.26 W |

3,858 callback timestamps recorded. The test client limited the moving background to 60 updates per second. The plugin copied narrow strips along the control edges from a 1440 × 960 framebuffer.

## Test data

| Desktop | Trial results | Averages | Raw timing and GPU samples |
| --- | --- | --- | --- |
| GNOME Shell | [8 trials](gnome-trials.csv) | [Off and on](gnome-summary.csv) | [JSON Lines](gnome-runs.jsonl) |
| Hyprland | [8 trials](hyprland-trials.csv) | [Off and on](hyprland-summary.csv) | [JSON Lines](hyprland-runs.jsonl) |

[Renderer log](renderers.txt) · [Tested release](https://github.com/Thunder1650V/LUMEN-PDF/releases/tag/linux-v0.3.0) · [Linux testing notes](../../TESTING.md)

## Reading the numbers

- LUMEN Linux 0.3.0 from the released DEB. Same 1120 x 720 viewer, 1440 x 960 output, Alpine Atlas page 3, sidebar visible, edge refraction 22. Only the desktop glass switch changed.
- Eight runs per desktop in off/on/on/off/on/off/off/on order. Four runs per setting, about eight measured seconds each after startup. Each table shows averages of the four trial statistics. Wayland frame callbacks measure how often the background client could update. They do not prove how many frames reached a physical screen.
- CPU time came from process counters. 100% equals one logical core. Changes in percentages are expressed in percentage points (pp).
- NVIDIA management library readings were polled approximately every 125 ms. They cover the entire RTX GPU, including other activity. Clock speeds varied. A lower busy percentage with a higher clock does not establish an efficiency gain. Small power differences are noisy and do not predict battery life.
- The raw JSON Lines files contain monotonic callback times in seconds and GPU samples as [busy percent, watts, clock MHz]. In the CSV files, fps is the Wayland callback rate, median_ms and p95_ms describe callback intervals, and over25 is the percentage of intervals above 25 ms. The desktop_cpu and app_cpu columns use one logical core as 100%. The gpu, power and clock columns show mean device readings in percent, watts and MHz. Changes use unrounded means. Renderer logs include the compositor and viewer graphics contexts.

## Validation

All trials used the same released Linux viewer. The [renderer log](renderers.txt) records all 16 viewer starts and the two compositor contexts. A separate Hyprland validation pass sampled the rendered buffers outside the timed runs. A 270 x 285 pixel document region was identical across two frames while colours in the sidebar changed. GNOME reported four active refraction layouts during the four enabled runs. The test-only monitor bridge and renderer logging were confined to the temporary Linux environment.

For this 60 Hz workload, the biggest consistent change was extra compositor CPU time. The mean 95th percentile interval rose by about 0.2 ms on each test path. These figures cannot establish a zero-cost effect or predict how an integrated GPU, a high refresh display or a native Linux driver will behave.
