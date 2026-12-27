# Packs what tools/stage laid out: see tools/build-rpm.
%global debug_package %{nil}
%global __strip /bin/true
%global _build_id_links none
%global _binary_payload w1T0.zstdio
Name:           skydive-linux
Version:        %{wanted}
Release:        1
Summary:        Tell your desktop what to do, by voice or by typing
License:        Apache-2.0
URL:            https://github.com/omerdeb/skydive-linux
# The libraries it is linked with are found by themselves; these are opened while it runs. By file, so that the names of other systems fit too.
Requires:       libgtk-layer-shell.so.0()(64bit)
Requires:       libxkbcommon.so.0()(64bit)
Requires:       /usr/bin/parec
Requires:       at-spi2-core
Recommends:     /usr/bin/gst-launch-1.0
Recommends:     /usr/bin/spd-say
Recommends:     pipewire-gstreamer
Recommends:     gstreamer1-plugins-good

%description
Skydive sees the screen, clicks, types and answers. Speech is written down on
this computer with Whisper, simple commands need no model, and it asks before
it does what cannot be taken back. For Plasma, GNOME, Xfce, Cinnamon, MATE,
Sway and other desktops, on Wayland and X11.

%install
cp -a %{staged}/. %{buildroot}/

%files
/usr/bin/skydive-linux
/usr/lib/skydive-linux
/usr/share/applications/skydive-linux.desktop
/usr/share/icons/hicolor/512x512/apps/skydive-linux.png
%doc /usr/share/doc/skydive-linux
