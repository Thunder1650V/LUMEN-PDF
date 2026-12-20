#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
archive=$(mktemp)
trap 'rm -f "$archive"' EXIT
curl --proto '=https' --proto-redir '=https' -fLsS --retry 3 \
 https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/8193/pdfium-linux-x64.tgz -o "$archive"
echo "36c4e0662cd8189e43a67632dc39ed895ff80d68d51213058f17cc2d186845d3  $archive" | sha256sum --check -
mkdir -p pdfium
tar --no-same-owner -xzf "$archive" -C pdfium
test -s pdfium/lib/libpdfium.so
