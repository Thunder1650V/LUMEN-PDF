# Live desktop refraction on Intel UHD Graphics

**LUMEN PDF 0.3.0 · Core i5-11400H · Intel driver 32.0.101.7095 · WSL 2**

How much extra work does live glass add while you read? In 16 trials the same PDF stayed still while a striped window moved behind it. Full mode, in-app Liquid Glass and the annotation controls stayed on. Only **Live desktop refraction** changed.

The viewer and both Wayland compositors reported Intel UHD Graphics through Mesa 26.2.4 D3D12. Compare the off and on columns within each desktop. These are virtual display tests. Physical monitor FPS, scrolling and input latency remain unmeasured.

## GNOME Shell 50.1

GNOME paced the background on a virtual 60 Hz display.

| Metric | Off | On | Change |
| --- | ---: | ---: | ---: |
| Wayland callbacks per second | 59.91 | 59.88 | -0.03 |
| Median callback interval | 16.65 ms | 16.65 ms | 0.00 ms |
| 95th percentile interval | 17.21 ms | 17.78 ms | +0.57 ms |
| Intervals above 25 ms | 0.16% | 0.37% | +0.21 pp |
| Desktop CPU, one core | 14.98% | 20.13% | +5.15 pp |
| LUMEN CPU, one core | 0.00% | 0.00% | 0.00 pp |
| Intel 3D engine busy | 33.63% | 35.48% | +1.85 pp |
| Clock, positive samples only | 1431 MHz | 1407 MHz | -24 MHz |

3,836 callback timestamps. The driver returned a positive clock reading for 164 of 475 samples. GPU power in watts was unavailable.

[Eight trials](gnome-trials.csv) · [Averages](gnome-summary.csv) · [Raw data](gnome-runs.jsonl)

## Hyprland 0.53.3

Hyprland used an offscreen GPU target. The test client capped background updates at 60 per second.

| Metric | Off | On | Change |
| --- | ---: | ---: | ---: |
| Wayland callbacks per second | 60.00 | 60.00 | 0.00 |
| Median callback interval | 16.66 ms | 16.67 ms | +0.02 ms |
| 95th percentile interval | 17.24 ms | 17.27 ms | +0.03 ms |
| Intervals above 25 ms | 0.00% | 0.00% | 0.00 pp |
| Desktop CPU, one core | 8.99% | 9.52% | +0.53 pp |
| LUMEN CPU, one core | 0.00% | 0.00% | 0.00 pp |
| Intel 3D engine busy | 37.72% | 38.53% | +0.81 pp |
| Clock, positive samples only | 938 MHz | 997 MHz | +59 MHz |

3,847 callback timestamps. The driver returned a positive clock reading for 168 of 471 samples. GPU power in watts was unavailable.

[Eight trials](hyprland-trials.csv) · [Averages](hyprland-summary.csv) · [Raw data](hyprland-runs.jsonl)

## How to read the results

- **Setup.** The [released DEB](https://github.com/Thunder1650V/LUMEN-PDF/releases/tag/linux-v0.3.0) ran on Ubuntu 26.04.1 with a 1440 × 960 output and a 1120 × 720 viewer. Each run showed page 3 of Alpine Atlas with the sidebar visible and edge refraction set to 22.
- **Order.** Each desktop ran off, on, on, off, on, off, off, on. Each trial measured about eight seconds after startup. Tables show the mean of four trial results per setting, including the mean of the four 95th percentiles. Changes use unrounded values. Differences in percentages use percentage points (pp).
- **Timing.** The fps field counts Wayland callbacks per second for the moving window. The median_ms and p95_ms fields describe intervals between callbacks. The over25 field gives the percentage of intervals above 25 ms. Callback cadence can stay near the limit even when rendering costs rise.
- **CPU.** The desktop_cpu and app_cpu fields use process CPU time. One logical core equals 100%. The counters advance in 10 ms steps, so a zero reading can hide short bursts of work.
- **GPU.** Windows sampled Intel 3D engine 0 about every 125 ms. The engine_3d field uses the change in running time divided by elapsed time. It includes other desktop activity. The [RTX 2050 test](../0.3.0-rtx-2050/README.md) used a whole-device NVIDIA counter, so the two GPU percentages have different scopes.
- **Telemetry limits.** The clock_mhz field averages positive frequency readings only. Zero readings remain in the raw data. Treat the clock as indicative because samples are incomplete. The Intel telemetry API reported an unsupported platform and Windows provided no usable wattage reading. No power or battery-life estimate is inferred.
- **Raw files.** Each JSON line contains one trial. The times array holds monotonic callback timestamps in seconds. Each samples entry holds seconds since trial start, cumulative 3D engine running time in 100 ns ticks since the first sample, and clock MHz.

## Validation and limits

The [renderer log](renderers.txt) records the graphics contexts and glass activity. Each trial checked the live desktop connection before and after timing. GNOME logged four active layouts. Its shell also logged a dash icon error during the first enabled trial. That trial is included. Hyprland used the released plugin with a test-only adapter to render into GPU buffers offscreen because WSL could not import the usual Linux display buffers. The nested host used software-backed display buffers. A separate Hyprland check outside the timed runs found that a 270 × 285 pixel region of the PDF stayed identical across two frames while the sidebar colours changed.

The Intel 3D engine samples varied across trials. Changes in background activity and GPU clock speed can affect these small differences. Native Linux GPU drivers, high refresh rates, long reading sessions and physical battery draw still need testing. See the [Linux verification notes](../../TESTING.md).
