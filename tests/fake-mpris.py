#!/usr/bin/python3
"""A stand-in media player for tests/nested-shot.sh: says on the (nested)
session bus that "Test Song" by "Test Artist" is playing, so the bar's
media pill shows up. Runs until killed. Usage: tests/fake-mpris.py
"""

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

XML = """
<node>
  <interface name="org.mpris.MediaPlayer2">
    <property name="Identity" type="s" access="read"/>
    <property name="CanQuit" type="b" access="read"/>
    <property name="CanRaise" type="b" access="read"/>
    <property name="HasTrackList" type="b" access="read"/>
    <property name="SupportedUriSchemes" type="as" access="read"/>
    <property name="SupportedMimeTypes" type="as" access="read"/>
  </interface>
  <interface name="org.mpris.MediaPlayer2.Player">
    <method name="Next"/><method name="Previous"/><method name="Pause"/>
    <method name="PlayPause"/><method name="Stop"/><method name="Play"/>
    <property name="PlaybackStatus" type="s" access="read"/>
    <property name="Metadata" type="a{sv}" access="read"/>
    <property name="Position" type="x" access="read"/>
    <property name="Volume" type="d" access="read"/>
    <property name="CanGoNext" type="b" access="read"/>
    <property name="CanGoPrevious" type="b" access="read"/>
    <property name="CanPlay" type="b" access="read"/>
    <property name="CanPause" type="b" access="read"/>
    <property name="CanControl" type="b" access="read"/>
  </interface>
</node>
"""

PROPS = {
    "Identity": GLib.Variant("s", "Fake"),
    "CanQuit": GLib.Variant("b", False),
    "CanRaise": GLib.Variant("b", False),
    "HasTrackList": GLib.Variant("b", False),
    "SupportedUriSchemes": GLib.Variant("as", []),
    "SupportedMimeTypes": GLib.Variant("as", []),
    "PlaybackStatus": GLib.Variant("s", "Playing"),
    "Metadata": GLib.Variant("a{sv}", {
        "mpris:trackid": GLib.Variant("o", "/org/mpris/MediaPlayer2/track/1"),
        "xesam:title": GLib.Variant("s", "Test Song"),
        "xesam:artist": GLib.Variant("as", ["Test Artist"]),
        "mpris:length": GLib.Variant("x", 180_000_000),
    }),
    "Position": GLib.Variant("x", 42_000_000),
    "Volume": GLib.Variant("d", 1.0),
    "CanGoNext": GLib.Variant("b", True),
    "CanGoPrevious": GLib.Variant("b", True),
    "CanPlay": GLib.Variant("b", True),
    "CanPause": GLib.Variant("b", True),
    "CanControl": GLib.Variant("b", True),
}


def on_bus(conn, _name):
    node = Gio.DBusNodeInfo.new_for_xml(XML)
    for iface in node.interfaces:
        conn.register_object(
            "/org/mpris/MediaPlayer2", iface,
            lambda *a: a[-1].return_value(None),           # methods: do nothing
            lambda c, s, p, i, prop: PROPS.get(prop),      # properties
            None)


Gio.bus_own_name(Gio.BusType.SESSION, "org.mpris.MediaPlayer2.fake",
                 Gio.BusNameOwnerFlags.NONE, on_bus, None, None)
GLib.MainLoop().run()
