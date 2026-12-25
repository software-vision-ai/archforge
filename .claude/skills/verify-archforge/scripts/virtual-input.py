#!/usr/bin/env python3
"""A mouse and a keyboard for the headless sway that verify-archforge starts on Linux.

A headless compositor has no input devices, so an app on it gets no clicks. This process creates a
virtual pointer and a virtual keyboard, holds them until the compositor goes away, and plays the
steps it is sent. It speaks the Wayland wire protocol itself, so it needs Python and nothing else.

    virtual-input.py <socket> <width> <height>            serve, for a screen of this size
    virtual-input.py <socket> --send "<step>; <step>..."  play steps, return when they are done

Steps: move X Y | down BUTTON | up BUTTON | scroll DX DY (wheel notches) | mods NAME... | wait MS
BUTTON is left, right or middle. mods holds exactly the named keys (ctrl, shift, alt), none lets go.

Why not `swaymsg seat - cursor`: it moves nothing while a button is down, so a drag never happens.
The held keyboard also keeps text whole: without one, each wtype call adds and removes the seat's
only keyboard, and the app misses the first character of about half of them.
"""
import array, os, select, socket, struct, sys, time

BUTTONS = {"left": 0x110, "right": 0x111, "middle": 0x112}
MODS = {"shift": 1, "ctrl": 4, "alt": 8}  # the modifier bits of the keymap below
KEYMAP = (b'xkb_keymap { xkb_keycodes { include "evdev+aliases(qwerty)" }; xkb_types { include "complete" }; '
          b'xkb_compat { include "complete" }; xkb_symbols { include "pc+us+inet(evdev)" }; };\0')
# A new object takes the next free number, so these follow the order of the requests in main.
DISPLAY, REGISTRY, SYNC, SEAT, POINTERS, POINTER, KEYBOARDS, KEYBOARD = range(1, 9)


class Wayland:
    def __init__(self):
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"]))
        self.buf = b""

    def send(self, obj, opcode, fmt="", *args, fd=None):
        body = struct.pack("=" + fmt, *args)
        data = struct.pack("=II", obj, (len(body) + 8) << 16 | opcode) + body
        rights = [] if fd is None else [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array("i", [fd]))]
        self.sock.sendmsg([data], rights)

    def bind(self, name, iface, new):
        text = iface.encode() + b"\0"
        padded = len(text) + -len(text) % 4
        self.send(REGISTRY, 0, f"II{padded}sII", name, len(text), text, 1, new)

    def read(self):
        """The events that have arrived; exits once the compositor is gone or refuses a request."""
        try:
            chunk = self.sock.recv(65536)
        except ConnectionResetError:
            chunk = b""
        if not chunk:
            sys.exit(0)
        self.buf += chunk
        events = []
        while len(self.buf) >= 8:
            obj, word = struct.unpack_from("=II", self.buf)
            if len(self.buf) < word >> 16:
                break
            events.append((obj, word & 0xFFFF, self.buf[8:word >> 16]))
            self.buf = self.buf[word >> 16:]
        for obj, op, body in events:
            if obj == DISPLAY and op == 0:
                sys.exit(f"virtual-input: the compositor refused a request: {body[12:].rstrip(bytes(1)).decode(errors='replace')}")
        return events


def now():
    return time.monotonic_ns() // 1_000_000 & 0xFFFFFFFF


held = set()


def play(way, size, steps):
    try:
        run(way, size, steps)
    except Exception:
        # A refused step must not leave a button or a key down for the next request.
        for button in list(held):
            run(way, size, f"up {button}")
        run(way, size, "mods")
        raise


def run(way, size, steps):
    for step in filter(None, (s.split() for s in steps.split(";"))):
        verb, args = step[0], step[1:]
        if verb == "move":
            x, y = (round(float(a)) for a in args)
            if not (0 <= x < size[0] and 0 <= y < size[1]):
                raise ValueError(f"({x}, {y}) is outside the {size[0]}x{size[1]} screen")
            way.send(POINTER, 1, "IIIII", now(), x, y, *size)  # motion_absolute
            way.send(POINTER, 4)  # frame
        elif verb in ("down", "up"):
            way.send(POINTER, 2, "III", now(), BUTTONS[args[0]], int(verb == "down"))
            (held.add if verb == "down" else held.discard)(args[0])
            way.send(POINTER, 4)
        elif verb == "scroll":
            for axis, notches in ((1, int(args[0])), (0, int(args[1]))):
                for _ in range(abs(notches)):
                    sign = 1 if notches > 0 else -1
                    way.send(POINTER, 5, "I", 0)  # axis_source: wheel
                    way.send(POINTER, 7, "IIii", now(), axis, sign * 15 * 256, sign)  # axis_discrete
                    way.send(POINTER, 4)
                    time.sleep(0.03)
        elif verb == "mods":
            way.send(KEYBOARD, 2, "IIII", sum(MODS[a] for a in args), 0, 0, 0)
        elif verb == "wait":
            time.sleep(int(args[0]) / 1000)
        else:
            raise ValueError(f"no step {verb!r}")


def serve(path, size):
    way = Wayland()
    way.send(DISPLAY, 1, "I", REGISTRY)  # get_registry
    way.send(DISPLAY, 0, "I", SYNC)
    names, synced = {}, False
    while not synced:
        for obj, op, body in way.read():
            if obj == REGISTRY and op == 0:
                name, length = struct.unpack_from("=II", body)
                names.setdefault(body[8:8 + length - 1].decode(), name)
            synced = synced or obj == SYNC
    pointers, keyboards = "zwlr_virtual_pointer_manager_v1", "zwp_virtual_keyboard_manager_v1"
    for iface in ("wl_seat", pointers, keyboards):
        if iface not in names:
            sys.exit(f"virtual-input: the compositor has no {iface}")
    way.bind(names["wl_seat"], "wl_seat", SEAT)
    way.bind(names[pointers], pointers, POINTERS)
    way.send(POINTERS, 0, "II", SEAT, POINTER)
    way.bind(names[keyboards], keyboards, KEYBOARDS)
    way.send(KEYBOARDS, 0, "II", SEAT, KEYBOARD)
    keymap = os.memfd_create("keymap")
    os.write(keymap, KEYMAP)
    way.send(KEYBOARD, 0, "II", 1, len(KEYMAP), fd=keymap)

    server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    server.bind(path)
    server.listen()
    while True:
        ready, _, _ = select.select([way.sock, server], [], [])
        if way.sock in ready:
            way.read()
        if server in ready:
            client, _ = server.accept()
            with client:
                try:
                    play(way, size, client.makefile().readline())
                    answer = "ok"
                except (ValueError, KeyError, IndexError, TypeError) as e:
                    answer = f"refused: {e}"
                try:
                    client.sendall(answer.encode())
                except BrokenPipeError:
                    pass


if len(sys.argv) == 4 and sys.argv[2] == "--send":
    client = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    client.connect(sys.argv[1])
    client.sendall(sys.argv[3].encode() + b"\n")
    answer = client.makefile().read()
    if answer != "ok":
        sys.exit(f"virtual-input: {answer or 'the input process stopped'}")
elif len(sys.argv) == 4:
    serve(sys.argv[1], (int(sys.argv[2]), int(sys.argv[3])))
else:
    sys.exit(__doc__)
