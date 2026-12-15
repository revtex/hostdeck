# Wraps the files scripts/package.sh has already built and stripped: it passes their folder as
# "staged" and the version as "package_version". rpmbuild adds the library dependencies itself.
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none

Name: hostdeck
Version: %{package_version}
Release: 1
Summary: Connection manager for SSH, RDP, VNC and more
License: GPL-3.0-or-later
URL: https://github.com/revtex/hostdeck
Suggests: mosh
Suggests: freerdp

%description
Hostdeck keeps servers and devices in one searchable tree and opens each one in a tab: SSH
terminals with a file browser and tunnels, RDP and VNC desktops, Telnet, serial ports, Mosh,
local shells, and Docker or Kubernetes containers.

%install
mkdir -p %{buildroot}
cp -a %{staged}/usr %{buildroot}/

%files
%license /usr/share/licenses/hostdeck/LICENSE
/usr/bin/hostdeck
/usr/share/applications/io.github.revtex.Hostdeck.desktop
/usr/share/icons/hicolor/scalable/apps/io.github.revtex.Hostdeck.svg
