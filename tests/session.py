import contextlib
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import threading
import time

from gi.repository import Gio, GLib

from bus import BUILD, ROOT, connect, private_bus, stop
from fake import Fake, Power

HERE = pathlib.Path(__file__).resolve().parent
SHOTS = os.environ.get("HARBOR_SHOTS")
INSTALLED = bool(os.environ.get("HARBOR_INSTALLED"))
SERVICE = "/usr/libexec/harbor-service" if INSTALLED else BUILD / "harbor-service"
UUID = "harbor@io.harbor.app"


def isolate():
    if os.environ.get("HARBOR_ISOLATED"):
        return
    os.execvp("bwrap", [
        "bwrap", "--dev-bind", "/", "/", "--tmpfs", "/usr/share/gnome-shell/extensions",
        "--unshare-net", "--unshare-pid", "--proc", "/proc",
        "--die-with-parent", "--setenv", "HARBOR_ISOLATED", "1", sys.executable, *sys.argv,
    ])


threading.Thread(target=GLib.MainLoop().run, daemon=True).start()


class Session:
    def __init__(self, bus, log):
        self.bus = bus
        self.log = log
        self.fake = None

    def errors(self):
        lines = self.log.read_text().splitlines()
        return [line for line in lines if "JS ERROR" in line or UUID in line or "St-" in line]

    def run(self, code):
        reply = self.bus.call_sync("test.Driver", "/test/Driver", "test.Driver", "Run",
                                   GLib.Variant("(s)", (code,)), None, 0, 30_000, None)
        return json.loads(reply.unpack()[0])

    def holding(self, keys, code):
        down = "".join(f"await t.press(t.Clutter.KEY_{key}, true);" for key in keys)
        up = "".join(f"await t.press(t.Clutter.KEY_{key}, false);" for key in keys)
        self.run(f"{down} {code}; {up}")

    def clipboard(self):
        return self.run("return await new Promise(done => t.St.Clipboard.get_default()"
                        ".get_text(t.St.ClipboardType.CLIPBOARD, (_c, text) => done(text)))")

    def shot(self, name):
        if SHOTS:
            pathlib.Path(SHOTS).mkdir(parents=True, exist_ok=True)
            self.run(f"await t.wait(150); await t.screenshot('{SHOTS}/{name}.png')")

    def wait_for(self, code, seconds=8):
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if result := self.run(f"return {code}"):
                return result
            time.sleep(0.05)
        raise AssertionError(f"never true: {code}\ntexts: {self.run('return t.texts()')}")


@contextlib.contextmanager
def session(service="real", style="prefer-dark", size="1280x900", settings=(),
            extension=True, power=False, monitors=1):
    with tempfile.TemporaryDirectory(prefix="harbor-test-") as root:
        root = pathlib.Path(root)
        extensions = root / "data/gnome-shell/extensions"
        extensions.mkdir(parents=True)
        runtime = root / "run"
        runtime.mkdir(mode=0o700)
        if not INSTALLED:
            install(root / "data")
        shutil.copytree(HERE / "driver", extensions / "driver@harbor.test")

        environment = {
            key: value for key, value in os.environ.items()
            if key in ("PATH", "HOME", "LANG", "USER", "LOGNAME")
        } | {
            "PATH": f"{BUILD}:{os.environ['PATH']}",
            "XDG_CONFIG_HOME": str(root / "config"), "XDG_DATA_HOME": str(root / "data"),
            "XDG_CACHE_HOME": str(root / "cache"), "XDG_STATE_HOME": str(root / "state"),
            "XDG_RUNTIME_DIR": str(runtime), "GSETTINGS_BACKEND": "keyfile",
            "XDG_CURRENT_DESKTOP": "GNOME", "XDG_SESSION_TYPE": "wayland",
        }
        program = SERVICE if service == "real" else None
        with private_bus(root, program, environment) as address:
            environment["DBUS_SESSION_BUS_ADDRESS"] = address
            saver = Power(address) if power else None
            if power:
                environment["DBUS_SYSTEM_BUS_ADDRESS"] = address
            enabled = ["driver@harbor.test", *([UUID] if extension else [])]
            for value in (
                ("org.gnome.shell", "enabled-extensions", str(enabled)),
                ("org.gnome.shell", "welcome-dialog-last-shown-version", "'999'"),
                ("org.gnome.desktop.interface", "color-scheme", f"'{style}'"),
                ("org.gnome.desktop.interface", "enable-hot-corners", "false"),
                ("org.gnome.desktop.notifications", "show-banners", "false"),
                *settings,
            ):
                subprocess.run(["gsettings", "set", *value], check=True, env=environment)
            log = root / "shell.log"
            with open(log, "w") as output:
                shell = subprocess.Popen(
                    ["gnome-shell", "--force-animations", "--headless", "--no-x11",
                     *["--virtual-monitor", size] * monitors],
                    stdout=output, stderr=output, env=environment)
            try:
                running = Session(connect(address), log)
                running.shell = shell.pid
                running.power = saver
                running.environment = environment
                if service == "fake":
                    running.fake = Fake(address)
                wait_until_started(running, shell, extension)
                yield running
            finally:
                stop(shell)


def install(data):
    extension = data / "gnome-shell/extensions" / UUID
    shutil.copytree(ROOT / "extension", extension)
    subprocess.run(["glib-compile-schemas", extension / "schemas"], check=True)
    for file, folder in (("harbor.desktop", "applications"),
                         ("harbor.svg", "icons/hicolor/scalable/apps")):
        (data / folder).mkdir(parents=True)
        shutil.copy(ROOT / "packaging" / file, data / folder)


def wait_until_started(running, shell, extension):
    indicator = "!!t.indicator" if extension else "true"
    deadline = time.monotonic() + 30
    while True:
        with contextlib.suppress(GLib.Error):
            if running.run(f"return !t.Main.layoutManager._startingUp && {indicator}"):
                break
        if time.monotonic() > deadline or shell.poll() is not None:
            raise RuntimeError(running.log.read_text())
        time.sleep(0.1)
    running.run("await t.Main.overview.hide(); await t.wait(400)")
