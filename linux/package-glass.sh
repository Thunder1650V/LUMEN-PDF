#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-or-later
# Build the GNOME extension and self-contained source bundles. Hyprland binaries
# are built separately against the target compositor's exact headers.
set -euo pipefail
cd "$(dirname "$0")"
out="$PWD/dist"
mkdir -p "$out"
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
version=$(awk -F '"' '/^version =/{print $2;exit}' Cargo.toml)
uuid=$(python3 -c 'import json;print(json.load(open("gnome/metadata.json"))["uuid"])')
cp gnome/{metadata.json,extension.js,README.md} kwin/COPYING "$stage/"
(cd "$stage" && zip -q -X "$stage/$uuid.shell-extension.zip" metadata.json extension.js README.md COPYING)
cp "$stage/$uuid.shell-extension.zip" "$out/lumen-glass-gnome-50.shell-extension.zip"
base="lumen-glass-hyprland-$version"
mkdir -p "$stage/$base/kwin" "$stage/$base/hyprland"
cp kwin/lens.h "$stage/$base/kwin/"
cp kwin/COPYING hyprland/README.md "$stage/$base/"
cp hyprland/{plugin.cpp,gpu.hpp,CMakeLists.txt} "$stage/$base/hyprland/"
tar --owner=0 --group=0 -czf "$out/$base-source.tar.gz" -C "$stage" "$base"
tar --owner=0 --group=0 -czf "$out/lumen-glass-kwin-source.tar.gz" kwin/{CMakeLists.txt,README.md,COPYING,effect.cpp,metadata.json,lens.h,package-deb.sh}
