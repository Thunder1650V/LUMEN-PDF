#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Run on a Debian-family KWin 6.6 build host with matching development packages.
set -euo pipefail
cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
version=$(dpkg-query -W -f='${Version}' libkwin6)
arch=$(dpkg --print-architecture)
out=../dist
mkdir -p "$out"
cmake -S . -B "$work/build" -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build "$work/build" -j2
tree=$work/package
DESTDIR="$tree" cmake --install "$work/build" --strip
mkdir -p "$tree/DEBIAN" "$tree/usr/share/doc/lumen-glass-kwin"
install -m644 COPYING "$tree/usr/share/doc/lumen-glass-kwin/copyright"
install -m644 README.md "$tree/usr/share/doc/lumen-glass-kwin/"
cat >"$tree/DEBIAN/control" <<EOF
Package: lumen-glass-kwin
Version: 0.2.0-1
Section: kde
Priority: optional
Architecture: $arch
Maintainer: Thunder1650V <168309202+Thunder1650V@users.noreply.github.com>
Depends: libkwin6 (= $version), kwin-wayland (= $version), libqt6network6, libepoxy0
Recommends: lumen-pdf (>= 0.2.0)
Description: Optional live desktop refraction for LUMEN PDF on Plasma 6.6
 Enable LUMEN Glass in KDE Desktop Effects and in LUMEN PDF settings.
EOF
dpkg-deb --root-owner-group --build "$tree" "$out/lumen-glass-kwin_0.2.0-1_$arch.deb"
