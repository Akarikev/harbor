import time

from gi.repository import Gio, GLib

from bus import NAME, PATH, connect, own

XML = f"""<node><interface name="{NAME}">
<method name="List"><arg type="a(qasbsutssstb)" direction="out"/>
<arg type="a(dt)" direction="out"/></method>
<method name="Kill"><arg type="a(ut)" direction="in"/><arg type="b" direction="in"/>
<arg type="a(uts)" direction="out"/></method></interface></node>"""
HOME = GLib.get_home_dir()


def port(number, pid, name, path, cpu, memory, owner=None, command=None,
         protected=False):
    return (number, ["127.0.0.1"], owner is None, owner or "me", pid, 1000, name,
            command or name, path, int(time.time()) - 8045, protected, cpu, memory * 10**6)


def design():
    return [
        port(22, 900, "sshd", "", 0.0, 8, "root"),
        port(631, 901, "cupsd", "", 0.0, 12, "root"),
        port(3000, 48213, "next dev", f"{HOME}/code/shop", 1.2, 184,
             command=f"node {HOME}/code/shop/node_modules/.bin/next dev --port 3000"),
        port(5173, 48214, "vite", f"{HOME}/code/docs", 12.0, 96),
        port(5432, 902, "postgres", "", 0.1, 34, "postgres"),
        port(8000, 48215, "python http.server", f"{HOME}/Downloads", 0.0, 18),
        port(20241, 48216, "cloudflared", HOME, 98.0, 41),
    ]


class Power:
    PROFILES = ("org.freedesktop.UPower.PowerProfiles", "net.hadess.PowerProfiles")
    PORTAL = "org.freedesktop.portal.Desktop"

    def __init__(self, address):
        self.saver = False
        self.bus = connect(address)
        for name in self.PROFILES:
            self.serve(name, "/" + name.replace(".", "/"), name, "ActiveProfile", "s", self.profile)
        self.serve(self.PORTAL, "/org/freedesktop/portal/desktop",
                   "org.freedesktop.portal.PowerProfileMonitor", "power-saver-enabled", "b",
                   lambda: GLib.Variant("b", self.saver))

    def profile(self):
        return GLib.Variant("s", "power-saver" if self.saver else "balanced")

    def serve(self, name, path, interface, member, kind, read):
        info = Gio.DBusNodeInfo.new_for_xml(
            f'<node><interface name="{interface}"><property name="{member}" type="{kind}" '
            'access="read"/></interface></node>').interfaces[0]
        self.bus.register_object(path, info, None, lambda *_: read(), None)
        own(self.bus, name)

    def set(self, saver):
        self.saver = saver
        for name in self.PROFILES:
            changed = (name, {"ActiveProfile": self.profile()}, [])
            self.bus.emit_signal(None, "/" + name.replace(".", "/"),
                                 "org.freedesktop.DBus.Properties", "PropertiesChanged",
                                 GLib.Variant("(sa{sv}as)", changed))


class Fake:
    def __init__(self, address):
        self.ports = design()
        self.scan_error = None
        self.outcomes = {}
        self.held = []
        self.hold = False
        self.kills = []
        self.lists = 0
        self.bus = connect(address)
        interface = Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0]
        self.bus.register_object(PATH, interface, self.on_call, None, None)
        own(self.bus, NAME)

    def on_call(self, _bus, _sender, _path, _interface, method, parameters, invocation):
        if method == "List":
            self.lists += 1
            if self.scan_error:
                invocation.return_dbus_error(f"{NAME}.Error.ScanFailed", self.scan_error)
            else:
                ports = [row[:11] for row in self.ports]
                usage = [row[11:] for row in self.ports]
                reply = GLib.Variant("(a(qasbsutssstb)a(dt))", (ports, usage))
                invocation.return_value(reply)
            return
        self.kills.append(parameters.unpack())
        self.held.append((invocation, parameters.unpack()[0]))
        if not self.hold:
            self.release()

    def release(self):
        for invocation, processes in self.held:
            results = [(pid, start, self.outcomes.get(pid, "stopped")) for pid, start in processes]
            stopped = {pid for pid, _, outcome in results if outcome == "stopped"}
            self.ports = [row for row in self.ports if row[4] not in stopped]
            invocation.return_value(GLib.Variant("(a(uts))", (results,)))
        self.held = []
