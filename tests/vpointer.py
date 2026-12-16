#!/usr/bin/python3
"""A pointer for the hidden test session (tests/nested-shot.sh), which has
no input devices: a minimal Wayland client, standard library only, for
the wlr-virtual-pointer protocol (sway and SwayFX have it). It connects to
$WAYLAND_DISPLAY in $XDG_RUNTIME_DIR, so only ever to the session it runs
in.

Usage: tests/vpointer.py ACTION...    actions, in order:
    move X Y     put the pointer at X,Y (logical pixels of the layout)
    click        left button down and up
    down / up    left button down, or up (a held click)
    wait S       sleep S seconds (the device stays connected meanwhile)
Example: tests/vpointer.py move 900 20 wait 1.5 click wait 3
The device exists while this runs; it ends after the last action.
"""

import os
import socket
import struct
import sys
import time

BTN_LEFT = 0x110


class Wayland:
    def __init__(self):
        path = os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ.get("WAYLAND_DISPLAY", "wayland-0"))
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.connect(path)
        self.next_id = 2
        self.buf = b""

    def new_id(self):
        self.next_id += 1
        return self.next_id - 1

    def send(self, obj, opcode, args=b""):
        self.sock.sendall(struct.pack("<II", obj, (8 + len(args)) << 16 | opcode) + args)

    @staticmethod
    def string(s):
        b = s.encode() + b"\0"
        return struct.pack("<I", len(b)) + b + b"\0" * (-len(b) % 4)

    def events(self):
        """Yield (object, opcode, payload) until the socket is drained."""
        while True:
            while len(self.buf) < 8:
                chunk = self.sock.recv(65536)
                if not chunk:
                    return
                self.buf += chunk
            obj, word = struct.unpack("<II", self.buf[:8])
            size = word >> 16
            while len(self.buf) < size:
                self.buf += self.sock.recv(65536)
            payload, self.buf = self.buf[8:size], self.buf[size:]
            yield obj, word & 0xFFFF, payload


def main(actions):
    wl = Wayland()
    registry, done = wl.new_id(), wl.new_id()
    wl.send(1, 1, struct.pack("<I", registry))  # wl_display.get_registry
    wl.send(1, 0, struct.pack("<I", done))      # wl_display.sync
    manager_name, layout = None, [0, 0]
    for obj, op, payload in wl.events():
        if obj == registry and op == 0:          # wl_registry.global
            name, n = struct.unpack("<II", payload[:8])
            interface = payload[8:8 + n - 1].decode()
            if interface == "zwlr_virtual_pointer_manager_v1":
                manager_name = name
        elif obj == 1 and op == 0:               # wl_display.error
            sys.exit(f"wayland error: {payload!r}")
        elif obj == done:
            break
    if manager_name is None:
        sys.exit("no zwlr_virtual_pointer_manager_v1 here")
    manager = wl.new_id()
    wl.send(registry, 0, struct.pack("<I", manager_name) + wl.string("zwlr_virtual_pointer_manager_v1")
            + struct.pack("<II", 1, manager))   # wl_registry.bind
    pointer = wl.new_id()
    wl.send(manager, 0, struct.pack("<II", 0, pointer))  # create_virtual_pointer(seat=null)

    width, height = (int(v) for v in os.environ.get("VPOINTER_LAYOUT", "1707x1067").split("x"))
    stamp = lambda: int(time.monotonic() * 1000) & 0xFFFFFFFF  # noqa: E731
    i = 0
    while i < len(actions):
        a = actions[i]
        if a == "move":
            x, y = int(actions[i + 1]), int(actions[i + 2])
            i += 3
            wl.send(pointer, 1, struct.pack("<IIIII", stamp(), x, y, width, height))  # motion_absolute
            wl.send(pointer, 4)                                                       # frame
        elif a == "click":
            i += 1
            for state in (1, 0):
                wl.send(pointer, 2, struct.pack("<III", stamp(), BTN_LEFT, state))   # button
                wl.send(pointer, 4)
                time.sleep(0.05)
        elif a in ("down", "up"):
            i += 1
            wl.send(pointer, 2, struct.pack("<III", stamp(), BTN_LEFT, 1 if a == "down" else 0))
            wl.send(pointer, 4)
        elif a == "wait":
            time.sleep(float(actions[i + 1]))
            i += 2
        else:
            sys.exit(f"unknown action {a!r}")
    wl.send(pointer, 8)  # destroy


if __name__ == "__main__":
    main(sys.argv[1:])
