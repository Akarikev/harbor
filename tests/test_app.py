#!/usr/bin/env python3
import contextlib
import pathlib
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import unittest

from fake import port
from session import SERVICE, isolate, session

isolate()

SIZE = "1000x700"
WINDOW = "global.get_window_actors().map(a => a.meta_window).find(w => w.title === 'Harbor')"
WIDTH, EDGE, HEADER, ROW, FOOTER, BAR = 346, 6, 34, 52, 28, 40
STOP, OPEN = WIDTH - 27, WIDTH - 57
DETAILS = 143


class App:
    def __init__(self, run, *arguments):
        self.run = run
        self.environment = run.environment | {
            "WAYLAND_DISPLAY": "wayland-0", "XDG_CURRENT_DESKTOP": "test"}
        self.process = subprocess.Popen(["harbor", *arguments], env=self.environment)

    def launch_again(self, *arguments):
        subprocess.run(["harbor", *arguments], env=self.environment, check=True, timeout=10)

    def is_shown(self):
        return self.run.run(f"return !!{WINDOW}")

    def wait_until_shown(self):
        self.run.wait_for(f"!!{WINDOW}")
        self.run.run("await t.wait(300)")

    def frame(self):
        return self.run.run(f"const r = {WINDOW}.get_frame_rect(); return [r.x, r.y, r.height]")

    def wait_for_height(self, *parts):
        self.run.wait_for(f"{WINDOW}?.get_frame_rect().height === {EDGE * 2 + sum(parts)}")
        self.run.run("await t.wait(150)")

    def click(self, x, y, *keys):
        left, top, _ = self.frame()
        self.run.holding(keys, f"await t.clickAt({left + x}, {top + y})")
        self.run.run("await t.wait(150)")

    def click_row(self, index, *keys, x=90):
        self.click(x, EDGE + HEADER + ROW * index + ROW // 2, *keys)

    def keys(self, *names):
        pressed = "".join(f"await t.key(t.Clutter.KEY_{name});" for name in names)
        self.run.run(f"{pressed} await t.wait(250)")

    def shot(self, name):
        self.run.shot(name)

    def kill(self):
        self.process.kill()
        self.process.wait()


class Window(unittest.TestCase):
    def setUp(self):
        self.open_session(session("fake", size=SIZE, extension=False))

    def open_session(self, running):
        self.session = self.enterContext(running)

    def start(self, *arguments):
        app = App(self.session, *arguments)
        self.addCleanup(app.kill)
        return app

    def started(self):
        app = self.start()
        app.wait_until_shown()
        app.wait_for_height(HEADER, ROW * 4, FOOTER)
        return app

    def test_one_copy_runs(self):
        app = self.start("--hidden")
        time.sleep(1)
        self.assertFalse(app.is_shown())
        app.launch_again("--hidden")
        self.assertFalse(app.is_shown())
        app.launch_again()
        app.wait_until_shown()
        app.launch_again()
        self.session.run("await t.wait(500)")
        app.wait_until_shown()
        self.assertEqual(self.session.run(
            "return global.get_window_actors().filter(a => a.meta_window.title === 'Harbor').length"), 1)
        app.click(WIDTH - 24, app.frame()[2] - 18)
        self.assertEqual(app.process.wait(5), 0)

    def test_several_are_stopped_at_once(self):
        app = self.started()
        app.click_row(1, "Control_L")
        app.wait_for_height(HEADER, ROW * 4, BAR)
        app.click_row(3, "Shift_L")
        app.shot("app-select")
        app.keys("Escape")
        app.wait_for_height(HEADER, ROW * 4, FOOTER)
        self.assertTrue(app.is_shown())
        app.click_row(0)
        app.wait_for_height(HEADER, ROW * 4, DETAILS, FOOTER)
        app.click(90, EDGE + HEADER + ROW * 2 + DETAILS + ROW // 2, "Shift_L")
        app.wait_for_height(HEADER, ROW * 4, BAR)
        app.click(WIDTH - 125, app.frame()[2] - 18)
        app.wait_for_height(HEADER, ROW, FOOTER)
        [(processes, force)] = self.session.fake.kills
        self.assertEqual(sorted(processes), [(48213, 1000), (48214, 1000), (48215, 1000)])
        self.assertFalse(force)

    def test_everything_works_from_the_keyboard(self):
        app = self.started()
        app.keys("Tab", "Return")
        app.wait_for_height(HEADER, ROW * 7, FOOTER)
        app.keys("space")
        app.wait_for_height(HEADER, ROW * 4, FOOTER)
        app.keys("Down", "Return")
        self.session.wait_for(f"{WINDOW}.get_frame_rect().height > 350")
        app.shot("app-keyboard-open")
        app.keys("Tab", "Tab", "Tab", "Return")
        self.assertEqual(self.session.clipboard(), self.session.fake.ports[2][7])
        app.keys("Up")
        app.keys("Down", "Down", "Down", "Right", "Right", "Return")
        app.shot("app-keyboard-ask")
        app.keys("Return")
        self.session.run("await t.wait(300)")
        self.assertEqual(self.session.fake.kills, [([(48215, 1000)], False)])
        app.keys("Escape")
        self.session.wait_for(f"!{WINDOW}")

    def test_outcomes_are_shown(self):
        app = self.started()
        fake = self.session.fake
        fake.outcomes = {48216: "running", 48214: "denied"}
        fake.hold = True
        app.click_row(3, x=STOP)
        app.click_row(3, x=WIDTH - 125)
        fake.release()
        app.click_row(1, x=STOP)
        app.click_row(1, x=WIDTH - 125)
        fake.release()
        app.click_row(2, x=STOP)
        app.click_row(2, x=WIDTH - 125)
        app.shot("app-outcomes")
        self.assertEqual([kill[0][0][0] for kill in fake.kills], [48216, 48214, 48215])
        fake.outcomes = {}
        fake.release()
        app.wait_for_height(HEADER, ROW * 3, FOOTER)
        app.click_row(2, x=STOP - 20)
        self.assertEqual(fake.kills[-1], ([(48216, 1000)], True))

    def test_a_click_elsewhere_takes_the_question_back(self):
        app = self.started()
        fake = self.session.fake
        app.click_row(0)
        app.wait_for_height(HEADER, ROW * 4, DETAILS, FOOTER)
        pid = EDGE + HEADER + ROW + 2 + 36 + 20 * 2 + 8
        for place in ((90, EDGE + HEADER // 2), (95, pid), (90, app.frame()[2] - 18),
                      (90, EDGE + HEADER + ROW // 2)):
            app.click_row(0, x=STOP)
            app.click(*place)
            app.click_row(0, x=WIDTH - 125)
            app.wait_for_height(HEADER, ROW * 4, FOOTER)
            self.assertEqual(fake.kills, [], place)
            app.click_row(0)
            app.wait_for_height(HEADER, ROW * 4, DETAILS, FOOTER)
        app.click_row(0, x=STOP)
        app.click_row(0, x=WIDTH - 125)
        self.assertEqual(fake.kills, [([(48213, 1000)], False)])

    def test_details_can_be_selected(self):
        app = self.started()
        app.click_row(0)
        app.shot("app-details")
        pid = EDGE + HEADER + ROW + 2 + 36 + 20 * 2 + 8
        for _ in range(2):
            app.click(95, pid)
        self.session.holding(["Control_L"], "await t.key(t.Clutter.KEY_c)")
        self.session.run("await t.wait(200)")
        app.shot("app-selected-text")
        self.assertEqual(self.session.clipboard(), "48213")

    def test_full_text_shows_over_the_text_only(self):
        self.session.fake.ports = [
            port(3000, 1, "a very long process name " * 4, "/srv/deep/folder" * 8, 0.0, 9),
            port(3001, 2, "vite", "/srv", 0.0, 9), port(3002, 3, "vite", "/srv", 0.0, 9),
            port(3003, 4, "vite", "/srv", 0.0, 9)]
        app = self.started()
        x, y, _ = app.frame()

        def picture(at):
            path = pathlib.Path(self.session.environment["XDG_DATA_HOME"], "tooltip.png")
            self.session.run(
                "const seat = t.Clutter.get_default_backend().get_default_seat();"
                "globalThis.hand ??= seat.create_virtual_device("
                "t.Clutter.InputDeviceType.POINTER_DEVICE);"
                f"hand.notify_absolute_motion(t.GLib.get_monotonic_time(), {x + at}, {y + 66});"
                f"await t.wait(900); await t.screenshot('{path}')")
            return path.read_bytes()

        over_text = picture(120)
        app.shot("app-tooltip")
        self.assertNotEqual(over_text, picture(OPEN))
        app.shot("app-no-tooltip")

    def test_protected_programs_are_locked(self):
        self.session.fake.ports = [
            port(5054 + n, 700 + n, "ulauncher", "", 0.0, 60, protected=True) for n in range(4)]
        app = self.started()
        app.click_row(1, x=STOP)
        app.click_row(0, "Control_L")
        app.wait_for_height(HEADER, ROW * 4, FOOTER)
        self.assertEqual(self.session.fake.kills, [])



class Bundled(unittest.TestCase):
    def test_the_app_starts_the_service_it_carries(self):
        with session("none", size=SIZE, extension=False) as run, \
                tempfile.TemporaryDirectory() as bundle:
            service = pathlib.Path(bundle, "usr/libexec/harbor-service")
            service.parent.mkdir(parents=True)
            shutil.copy(SERVICE, service)
            server = subprocess.Popen(
                [sys.executable, "-m", "http.server", "8123", "--bind", "127.0.0.1"],
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            while server.poll() is None:
                with contextlib.suppress(ConnectionRefusedError):
                    socket.create_connection(("127.0.0.1", 8123)).close()
                    break
            run.environment["APPDIR"] = bundle
            app = App(run)
            try:
                app.wait_until_shown()
                app.wait_for_height(HEADER, ROW, FOOTER)
                app.shot("app-bundled")
                app.click_row(0, x=STOP)
                app.click_row(0, x=WIDTH - 125)
                self.assertIsNotNone(server.wait(8))
            finally:
                app.kill()
                server.kill()
                server.wait()


if __name__ == "__main__":
    unittest.main()
