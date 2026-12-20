#!/usr/bin/env bash
# Run as an ordinary user on x86_64 Linux after fetching PDFium.
set -euo pipefail
cd "$(dirname "$0")"
export LC_ALL=C.UTF-8
version=$(awk -F '"' '/^version =/{print $2;exit}' Cargo.toml)
name=lumen-pdf
id=io.github.Thunder1650V.LumenPDF
base=$name-$version-linux-x86_64
out="$PWD/dist"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
tree=$work/$base
lib=$tree/lib/$name
licenses=$tree/share/licenses/$name
mkdir -p "$lib" "$licenses" "$out/aur"
cargo build --locked --release
target=$(cargo metadata --no-deps --locked --format-version=1 | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')
install -m755 "$target/release/$name" "$lib/"
install -m644 pdfium/lib/libpdfium.so ../windows/assets/Welcome.pdf "$lib/"
install -Dm644 packaging/$id.desktop "$tree/share/applications/$id.desktop"
desktop-file-validate "$tree/share/applications/$id.desktop"
install -Dm644 packaging/$id.metainfo.xml "$tree/share/metainfo/$id.metainfo.xml"
install -Dm644 ../windows/assets/lumen.png "$tree/share/icons/hicolor/256x256/apps/$id.png"
install -m644 ../windows/LICENSE ../windows/licenses/Rust-dependencies.txt ../windows/licenses/{PYGLASS-MIT,RUST-GLASS-MIT}.txt "$licenses/"
install -m644 pdfium/LICENSE "$licenses/PDFium.txt"
cp -r pdfium/licenses "$licenses/pdfium"
python3 packaging/notices.py "$licenses/Linux-dependencies.txt"
printf '%s\n' '#!/bin/sh' 'exec "$(dirname "$(readlink -f "$0")")/lib/lumen-pdf/lumen-pdf" "$@"' > "$tree/lumen-pdf"
chmod 755 "$tree/lumen-pdf"
env -u LD_LIBRARY_PATH "$tree/lumen-pdf" --version
archive=$base.tar.gz
tar -C "$work" --sort=name --mtime="@${SOURCE_DATE_EPOCH:-0}" --owner=0 --group=0 --numeric-owner -czf "$out/$archive" "$base"
hash=$(sha256sum "$out/$archive" | cut -d' ' -f1)
sed -e "s/@SHA256@/$hash/" -e "s/^pkgver=.*/pkgver=$version/" packaging/aur/PKGBUILD.in > "$out/aur/PKGBUILD"
if command -v makepkg >/dev/null; then (cd "$out/aur" && makepkg --printsrcinfo >.SRCINFO); fi

if command -v dpkg-deb >/dev/null; then
    deb=$work/deb
    mkdir -p "$deb/DEBIAN" "$deb/usr/bin"
    cp -a "$tree/lib" "$tree/share" "$deb/usr/"
    ln -s ../lib/$name/$name "$deb/usr/bin/$name"
    sed "s/@VERSION@/$version/g" packaging/debian/control > "$deb/DEBIAN/control"
    install -Dm644 ../windows/LICENSE "$deb/usr/share/doc/$name/copyright"
    dpkg-deb --root-owner-group -Zxz -z5 --build "$deb" "$out/${name}_${version}-1_amd64.deb"
fi
if command -v rpmbuild >/dev/null; then
    mkdir -p "$work/rpm"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
    cp "$out/$archive" "$work/rpm/SOURCES/"
    sed "s/^Version:.*/Version: $version/" packaging/rpm/lumen-pdf.spec > "$work/rpm/SPECS/$name.spec"
    rpmbuild --define "_topdir $work/rpm" --define "_buildhost lumen-build" -bb "$work/rpm/SPECS/$name.spec"
    cp "$work/rpm/RPMS/x86_64/$name-$version-1.x86_64.rpm" "$out/"
fi
(cd "$out"; sha256sum *"$version"* >SHA256SUMS.txt)
