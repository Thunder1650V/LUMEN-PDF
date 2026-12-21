Name:           lumen-pdf
Version:        0.2.0
Release:        1
Summary:        Read, highlight and annotate PDF documents
License:        MIT
URL:            https://github.com/Thunder1650V/LUMEN-PDF
Source0:        %{name}-%{version}-linux-x86_64.tar.gz
ExclusiveArch:  x86_64
Requires:       glibc >= 2.35, libgcc, libX11, libXcursor, libXi, libXrandr, libXfixes
Requires:       libglvnd-glx, libglvnd-egl, libxkbcommon, libxkbcommon-x11
Requires:       libwayland-client, libwayland-cursor, libwayland-egl
Requires:       ca-certificates, libsecret, xdg-utils, xdg-desktop-portal
# Both ELFs are already stripped. The private PDFium library is not a system provider.
AutoReqProv:    no
%global debug_package %{nil}
%global __os_install_post %{nil}

%description
Native Rust reader and editor for PDF study materials.

%prep
%setup -q -n %{name}-%{version}-linux-x86_64

%build

%install
mkdir -p %{buildroot}/usr/bin %{buildroot}/usr/lib
cp -a lib/lumen-pdf %{buildroot}/usr/lib/
cp -a share %{buildroot}/usr/
ln -s ../lib/lumen-pdf/lumen-pdf %{buildroot}/usr/bin/lumen-pdf

%files
/usr/bin/lumen-pdf
/usr/lib/lumen-pdf
/usr/share/applications/io.github.Thunder1650V.LumenPDF.desktop
/usr/share/metainfo/io.github.Thunder1650V.LumenPDF.metainfo.xml
/usr/share/icons/hicolor/256x256/apps/io.github.Thunder1650V.LumenPDF.png
/usr/share/licenses/lumen-pdf
