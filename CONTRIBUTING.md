# Helping improve LUMEN PDF

An easy place to start is the [Alpine Atlas sample](android/app/src/main/assets/Alpine%20Atlas.pdf). It gives everyone the same eight pages to try.

## Report a problem

[Open an issue](https://github.com/Thunder1650V/LUMEN-PDF/issues/new/choose) with the platform, version, performance mode and a short sequence of steps. Include a page number if possible. On Android, mention orientation and whether you're using a phone or tablet. On Linux, mention the distribution, desktop environment and whether you use Wayland or X11. On Windows, include the display scale if the problem involves layout.

Keep private documents, desktop content, recent file names and account details out of screenshots. For a document-specific issue, share a minimal example you created and have permission to publish.

## Propose a change

1. Check the [Windows guide](windows/README.md#build-and-verify), [Linux guide](linux/README.md#build-from-source) or [Android guide](android/README.md#development) for the toolchain.
2. Keep the change focused. For document edits, export a copy and reopen it in another viewer. For controls, check Full, Lite, Eco and reduced motion.
3. Describe the result and what you tested. The [Windows checks](windows/TESTING.md) and [Android checks](android/TESTING.md) are useful starting points.

Keep build output, local configuration and signing material out of commits. See [licensing and credits](NOTICE.md) for each platform's terms.
