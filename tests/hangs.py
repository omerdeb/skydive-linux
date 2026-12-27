"""A program that has said it is there and then answers nobody, as one that hangs does."""
import os
import signal

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import GLib, Gtk  # noqa: E402

GLib.set_prgname("skydive-hangs")
Gtk.init(None)
# Only a program with a window is known to the others.
window = Gtk.Window(title="Hangs")
window.set_default_size(60, 40)
window.show_all()
GLib.timeout_add(700, lambda: (print("hangs", flush=True), os.kill(os.getpid(), signal.SIGSTOP)))
Gtk.main()
