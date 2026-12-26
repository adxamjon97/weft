#!/usr/bin/env python3
"""Reads the window of a program as a screen reader does, through AT-SPI, and presses in it:

    dbus-run-session xvfb-run python3 scripts/live/reader.py program [args]

The program is examples/apps/tasks built with `--features weft-ui/accessibility`. Needs the packages
at-spi2-core, python3-pyatspi and xdotool.
"""
import subprocess
import sys
import time

import pyatspi
from gi.repository import Gio, GLib


def inside(e):
    yield e
    for i in range(e.childCount):
        yield from inside(e.getChildAtIndex(i))


def shown(e):
    r = e.queryComponent().getExtents(pyatspi.XY_WINDOW)
    states = [pyatspi.stateToString(s) for s in e.getState().getStates()]
    kept = [s for s in states if s in ("focused", "checked", "expanded", "selected", "sensitive")]
    return f"{e.getRoleName()} {e.name!r} {e.description!r} {[r.x, r.y, r.width, r.height]} {' '.join(kept)}"


def until(what, find):
    for _ in range(100):
        try:
            found = find()
        except Exception:  # the element has gone while it was asked
            found = None
        if found:
            return found
        time.sleep(0.1)
    sys.exit(f"not found: {what}")


def program_window(pid):
    for app in pyatspi.Registry.getDesktop(0):
        if app and app.get_process_id() == pid and app.childCount:
            return app.getChildAtIndex(0)


def find(window, role, name):
    return next((e for e in inside(window) if e.getRoleName() == role and e.name == name), None)


def press(e):
    assert e.queryAction().doAction(0), f"cannot press {e.name!r}"


# What a screen reader tells the system when it starts: until then programs keep silent.
Gio.bus_get_sync(Gio.BusType.SESSION).call_sync(
    "org.a11y.Bus", "/org/a11y/bus", "org.freedesktop.DBus.Properties", "Set",
    GLib.Variant("(ssv)", ("org.a11y.Status", "ScreenReaderEnabled", GLib.Variant("b", True))),
    None, Gio.DBusCallFlags.NONE, -1, None)

program = subprocess.Popen(sys.argv[1:])
try:
    window = until("the window", lambda: program_window(program.pid))
    until("the text", lambda: find(window, "label", "Vazifalar: 2"))
    print("\n".join(shown(e) for e in inside(window)))
    assert "sensitive" not in shown(find(window, "push button", "Qöşiş")).split(), "nothing to add yet"
    field = next(e for e in inside(window) if e.getRoleName() == "entry")
    assert field.name == "Yangi vazifa"
    # Under a bare X server no window has the keyboard until it is given.
    subprocess.run(["xdotool", "search", "--name", "Vazifalar", "windowfocus", "--sync"], check=True)
    field.queryComponent().grabFocus()
    until("the focus", lambda: "focused" in shown(field).split())
    subprocess.run(["xdotool", "type", "un"], check=True)
    until("what was typed", lambda: field.queryText().getText(0, -1) == "un")
    assert field.queryText().caretOffset == 2
    until("a button to press", lambda: "sensitive" in shown(find(window, "push button", "Qöşiş")).split())
    press(find(window, "push button", "Öçiriş"))
    until("one task less", lambda: find(window, "label", "Vazifalar: 1"))
    assert not find(window, "label", "non"), "the first one was removed"
    print("a window for screen readers: ok")
finally:
    program.kill()
