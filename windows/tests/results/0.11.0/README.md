# 0.11.0 development checks

`move.json`, `motion.json`, `status.txt` and `hardware.txt` come from the final higher-resolution motion run. Each move row is `[elapsed microseconds, SetWindowPos duration microseconds, horizontal offset]`; the duration excludes the preceding synchronous move notification. Each motion row is `[elapsed seconds, live sample serial, interpolation fraction, PDF raster count]`. These are diagnostic counters, not display frame times or a controlled hardware benchmark.

`optics-clear-hires.json` is the higher-resolution Clear check. The other three optical files were collected earlier, before the sampling-quality refinement. They are retained as development evidence, not fresh measurements of all finishes in the final build.

Each optical row contains mean rim RGB, mean centre RGB and renderer status, in order: red backdrop, blue backdrop, bent edge, refraction disabled and explicit blur fallback. Only aggregate values are saved; no desktop images or window titles are recorded.
