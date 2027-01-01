import contextlib
import pathlib
import subprocess

from gi.repository import Gio, GLib

NAME = "io.harbor.Service"
PATH = "/io/harbor/Service"
ROOT = pathlib.Path(__file__).resolve().parent.parent
BUILD = ROOT / "target/release"

CONFIG = """<busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen>
<servicedir>{}</servicedir><policy context="default">
<allow send_destination="*"/><allow receive_sender="*"/><allow own="*"/></policy></busconfig>"""


@contextlib.contextmanager
def private_bus(directory, service=None, environment=None):
    services = pathlib.Path(directory, "services")
    services.mkdir(exist_ok=True)
    if service:
        text = (ROOT / f"service/{NAME}.service").read_text()
        text = text.replace("/usr/libexec/harbor-service", str(service))
        (services / f"{NAME}.service").write_text(text)
    config = pathlib.Path(directory, "bus.conf")
    config.write_text(CONFIG.format(services))
    daemon = subprocess.Popen(
        ["dbus-daemon", f"--config-file={config}", "--nofork", "--print-address"],
        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, env=environment)
    try:
        yield daemon.stdout.readline().strip()
    finally:
        stop(daemon)
        daemon.stdout.close()


def stop(process):
    process.terminate()
    try:
        process.wait(10)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()


def connect(address):
    flags = (Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT
             | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION)
    return Gio.DBusConnection.new_for_address_sync(address, flags, None, None)


def own(bus, name):
    bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                  "RequestName", GLib.Variant("(su)", (name, 0)), None, 0, -1, None)


def pss(pid):
    lines = pathlib.Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines()
    return next(int(line.split()[1]) for line in lines if line.startswith("Pss:")) / 1000
