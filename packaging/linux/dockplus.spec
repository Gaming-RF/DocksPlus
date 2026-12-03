# RPM spec (Fedora 41+): daemon, CLI, Files app, unlock gate, user units, extension. Build: rpmbuild -bb with a source tarball.
Name:           dockplus
Version:        0.1.0
Release:        1%{?dist}
Summary:        Dock, island, widgets, files, tiling and clipboard for GNOME
License:        LicenseRef-Proprietary
URL:            https://github.com/Gaming-RF/DocksPlus
Source0:        %{name}-%{version}.tar.gz
BuildRequires:  cargo rust nodejs npm gtk4-devel libadwaita-devel glib2-devel
Requires:       gtk4 >= 4.14 libadwaita >= 1.5 dbus
Recommends:     gnome-shell >= 46 gjs vte291-gtk4
Suggests:       howdy gstreamer1-plugins-rs

%global uuid dockplus@gaming-rf.github.io

%description
DockPlus adds a dock, a dynamic island, desktop widgets, menu bar items, window tiling,
clipboard history and a fast file manager. All logic runs in a user daemon (dockplusd);
the GNOME Shell extension only draws. Face unlock is off by default and never edits PAM.

%prep
%autosetup

%build
cargo build --release -p dp-daemon -p dp-cli -p dp-unlock
(cd gnome/files-app && cargo build --release)
(cd gnome/extension && npm ci && node build.mjs)

%install
install -Dm755 target/release/dockplusd %{buildroot}%{_bindir}/dockplusd
install -Dm755 target/release/dockplus %{buildroot}%{_bindir}/dockplus
install -Dm755 gnome/files-app/target/release/dockplus-files %{buildroot}%{_bindir}/dockplus-files
install -Dm755 target/release/dockplus-unlock-gate %{buildroot}%{_libexecdir}/dockplus-unlock-gate
sed "s|@BINDIR@|%{_bindir}|" packaging/linux/dockplusd.service | install -Dm644 /dev/stdin %{buildroot}%{_userunitdir}/dockplusd.service
sed "s|@BINDIR@|%{_bindir}|" packaging/linux/org.dockplus.Core1.service | install -Dm644 /dev/stdin %{buildroot}%{_datadir}/dbus-1/services/org.dockplus.Core1.service
install -Dm644 gnome/files-app/data/io.github.gaming_rf.DockPlus.Files.desktop %{buildroot}%{_datadir}/applications/io.github.gaming_rf.DockPlus.Files.desktop
install -Dm644 gnome/files-app/data/io.github.gaming_rf.DockPlus.Files.metainfo.xml %{buildroot}%{_metainfodir}/io.github.gaming_rf.DockPlus.Files.metainfo.xml
install -Dm644 gnome/files-app/data/io.github.gaming_rf.DockPlus.Files.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/io.github.gaming_rf.DockPlus.Files.svg
mkdir -p %{buildroot}%{_datadir}/gnome-shell/extensions
cp -r gnome/extension/dist %{buildroot}%{_datadir}/gnome-shell/extensions/%{uuid}

%files
%doc packaging/linux/pam/README.md
%{_bindir}/dockplusd
%{_bindir}/dockplus
%{_bindir}/dockplus-files
%{_libexecdir}/dockplus-unlock-gate
%{_userunitdir}/dockplusd.service
%{_datadir}/dbus-1/services/org.dockplus.Core1.service
%{_datadir}/applications/io.github.gaming_rf.DockPlus.Files.desktop
%{_metainfodir}/io.github.gaming_rf.DockPlus.Files.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/io.github.gaming_rf.DockPlus.Files.svg
%{_datadir}/gnome-shell/extensions/%{uuid}

%changelog
* Wed Dec 02 2026 DockPlus maintainers - 0.1.0-1
- First package.
