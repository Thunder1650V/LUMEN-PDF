# LUMEN Glass for GNOME Shell 50

Use a Wayland session with GNOME Shell 50 and LUMEN PDF 0.3.0 for Linux. This add-on does not require a separate native library or screen recording.

1. Download the [GNOME Shell 50 extension](https://github.com/Thunder1650V/LUMEN-PDF/releases/download/linux-v0.3.0/lumen-glass-gnome-50.shell-extension.zip) and run the install command from the download folder. If you are building from a checkout, run `bash package-glass.sh` from `linux/` first and open `dist/`.
   ```sh
   gnome-extensions install --force ./lumen-glass-gnome-50.shell-extension.zip
   ```
2. Sign out and back in so GNOME detects the new extension. Enable **LUMEN Glass** in Extensions or run
   ```sh
   gnome-extensions enable lumen-glass@thunder1650v.github.io
   ```
3. Open LUMEN Settings. Select **Full → Liquid Glass**, raise **Edge refraction** above zero and enable **Live desktop refraction (GNOME)**. Toggle it again if you opened the app before enabling the extension.

The toolbar, sidebar and lower controls refract moving windows behind the viewer. The document stays opaque. Switch off live refraction before screen sharing if background windows should stay private. Desktop glass is disabled for Lite, Eco and Solid. The viewer falls back to opaque if the connection closes.

## Remove

```sh
gnome-extensions disable lumen-glass@thunder1650v.github.io
gnome-extensions uninstall lumen-glass@thunder1650v.github.io
```

This extension runs in GNOME Shell. It attaches a Clutter effect only to a matching normal window with the socket peer's process ID. It uses Cogl to copy the damaged rim regions and shade them before painting the window. The viewer sends geometry and refraction strength. It never receives the desktop texture. No animation timer runs at rest. The extension is licensed under GPL-2.0-or-later.
