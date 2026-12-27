#!/bin/sh
# Installs Skydive Linux for you alone, without root: ./install.sh, and ./install.sh --remove to take it away.
set -eu
from=$(dirname "$(readlink -f "$0")")
dest="$HOME/.local/opt/skydive-linux"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
menu="$data/applications/skydive-linux.desktop"
icon="$data/icons/hicolor/512x512/apps/skydive-linux.png"
link="$HOME/.local/bin/skydive-linux"
if [ "${1:-}" = --remove ]; then
  rm -rf "$dest"
  rm -f "$menu" "$icon" "$link"
  echo "Removed. Your settings are still in ${XDG_CONFIG_HOME:-$HOME/.config}/skydive-linux."
  exit 0
fi
# KWin lets the program act when Exec is its very path, without quotes.
case "$dest" in *[!A-Za-z0-9/._-]*) echo "The path must have no spaces: $dest" >&2; exit 1 ;; esac
missing=$(ldd "$from/usr/lib/skydive-linux/skydive-linux" | awk '/not found/ {print "  " $1}')
if [ -n "$missing" ]; then
  echo "These libraries are missing. Install them with your package manager and run this again:" >&2
  echo "$missing" >&2
  exit 1
fi
command -v parec >/dev/null || echo "Note: parec (pulseaudio-utils, libpulse) is missing, so it cannot hear you." >&2
mkdir -p "$(dirname "$dest")" "$(dirname "$menu")" "$(dirname "$icon")" "$(dirname "$link")"
rm -rf "$dest.new"
cp -a "$from/usr/lib/skydive-linux" "$dest.new"
# Without it the bar and the arrow cannot stay over the windows of Wayland.
if ! PATH="$PATH:/usr/sbin:/sbin" ldconfig -p 2>/dev/null | grep -q 'libgtk-layer-shell\.so\.0 .*x86-64'; then cp "$from"/lib/libgtk-layer-shell.* "$dest.new/.runtime/"; fi
rm -rf "$dest"
mv "$dest.new" "$dest"
sed "s|^Exec=.*|Exec=$dest/skydive-linux|" "$from/usr/share/applications/skydive-linux.desktop" > "$menu"
install -m644 "$from/usr/share/icons/hicolor/512x512/apps/skydive-linux.png" "$icon"
ln -sf "$dest/skydive-linux" "$link"
if command -v kbuildsycoca6 >/dev/null; then kbuildsycoca6 2>/dev/null || true; fi
echo "Installed. Start it from the menu, or with $link"
