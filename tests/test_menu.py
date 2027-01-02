#!/usr/bin/env python3
import subprocess
import sys
import time
import unittest

from fake import port
from session import isolate, session

isolate()

OPEN = "await t.click(t.indicator); await t.wait(400)"
PANEL_FOCUSED = ("(p => !!p?.mapped && p.contains(global.stage.get_key_focus() ?? global.stage)"
                 ")(t.indicator?.menu.panel)")
DRAWER = """await t.Main.overview.showApps(); await t.wait(500);
const {default: Shell} = await import('gi://Shell');
Shell.AppSystem.get_default().lookup_app('harbor.desktop').activate(); t.Main.overview.hide()"""
WINDOW = """import gi
gi.require_version("Gtk", "4.0")
from gi.repository import GLib, Gtk
Gtk.init()
Gtk.Window(default_width=400, default_height=300).present()
GLib.MainLoop().run()"""


SIZE = ("const b = t.indicator.menu.actor.get_transformed_extents();"
        "return [b.size.width, b.size.height]")


def row(port):
    return (f"t.find(a => a.has_style_class_name?.('harbor-row-button') && "
            f"a.accessible_name.endsWith('port {port}'))[0]")


def click(run, target, *keys):
    run.holding(keys, f"await t.click({target})")
    run.run("await t.wait(120)")


def unpin(run):
    run.run(OPEN)
    click(run, "t.named('Unpin from the top bar')")
    run.wait_for("t.indicator.menu.panel?.mapped")
    run.run("await t.key(t.Clutter.KEY_Escape)")
    run.wait_for("!t.indicator.menu.panel.mapped")


def activate(run):
    run.run("""await new Promise((done, failed) => t.Gio.DBus.session.call(
        'io.harbor.app', '/io/harbor/app', 'org.freedesktop.Application', 'Activate',
        new t.GLib.Variant('(a{sv})', [{}]), null, 0, 2000, null, (bus, result) => {
            try {
                done(bus.call_finish(result));
            } catch (error) {
                failed(error);
            }
        }));""")


def pill(label):
    return f"t.find(a => a.label === '{label}')[0]"


def label(text):
    return f"t.find(a => a instanceof t.St.Label && a.text === '{text}')[0]"


def classes(run, port):
    return run.run(f"return {row(port)}.get_parent().style_class")


class Design(unittest.TestCase):
    def test_screens(self):
        for style in ("prefer-dark", "prefer-light"):
            with self.subTest(style), session("fake", style, "480x720") as run:
                self.screens(run, style)
                self.assertEqual(run.errors(), [])

    def screens(self, run, style):
        fake = run.fake
        run.run(OPEN)
        run.wait_for("t.texts().includes('4 open')")
        self.assertNotIn("sshd", run.run("return t.texts()"))
        for port_number, level in ((3000, "low"), (5173, "medium"), (20241, "high")):
            self.assertIn(f"harbor-{level}", run.run(
                f"return {label(f':{port_number}')}.style_class").split())
        run.shot(f"{style}-1-list")

        click(run, "t.named('System ports')")
        texts = run.run("return t.texts()")
        self.assertIn("7 open", texts)
        self.assertEqual(texts.count("sys"), 3)
        self.assertTrue(run.run("return !!t.named('Owned by postgres, cannot be stopped')"))
        run.shot(f"{style}-2-system")
        click(run, row(5432))
        self.assertIn("Owner", run.run("return t.texts()"))
        click(run, "t.named('System ports')")

        click(run, row(3000))
        texts = run.run("return t.texts()")
        for text in ("node ~/code/shop/node_modules/.bin/next dev --port 3000",
                     "localhost:3000", "48213", "2h 14m", "Energy", "Low"):
            self.assertIn(text, texts)
        self.assertNotIn("Owner", texts)
        left = "{}.get_transformed_position()[0]"
        for above, below in ((":3000", "Address"), ("next dev", "48213")):
            gap = run.run(f"return {left.format(label(above))} - {left.format(label(below))}")
            self.assertLess(abs(gap), 1, (above, below))
        run.shot(f"{style}-3-details")
        self.assertEqual(run.run("return t.find(a => a instanceof t.St.Entry).length"), 0)
        click(run, "t.named('Copy command')")
        run.shot(f"{style}-3b-copied")
        shown = ("t.named('Copy command').child.gicon.file.get_basename()")
        self.assertEqual(run.run(f"return {shown}"), "harbor-check-symbolic.svg")
        run.wait_for(f"{shown} === 'harbor-copy-symbolic.svg'")
        self.assertEqual(run.clipboard(), fake.ports[2][7])
        run.run("const pid = t.find(a => a instanceof t.St.Label && a.text === '48213')[0];"
                "pid.grab_key_focus()")
        run.holding(["Control_L"], "await t.key(t.Clutter.KEY_c)")
        self.assertEqual(run.clipboard(), "48213")
        click(run, row(3000))
        run.wait_for("!t.texts().includes('Address')")

        click(run, row(3000))
        click(run, row(5173), "Shift_L")
        run.wait_for("!t.texts().includes('Address')")
        self.assertIn("harbor-selected-first", classes(run, 3000))
        self.assertIn("harbor-selected-last", classes(run, 5173))
        run.run("await t.key(t.Clutter.KEY_Escape); await t.wait(100)")

        click(run, row(5173), "Control_L")
        click(run, row(20241), "Shift_L")
        self.assertIn("3 selected", run.run("return t.texts()"))
        self.assertIn("harbor-selected-first", classes(run, 5173))
        self.assertIn("harbor-selected-middle", classes(run, 8000))
        self.assertIn("harbor-selected-last", classes(run, 20241))
        run.shot(f"{style}-4-select")
        run.run("await t.key(t.Clutter.KEY_Escape); await t.wait(100)")
        self.assertNotIn("3 selected", run.run("return t.texts()"))
        self.assertTrue(run.run("return t.indicator.menu.isOpen"))

        fake.outcomes = {48216: "running", 48214: "denied"}
        click(run, "t.named('Stop :20241')")
        click(run, pill("Stop"))
        run.wait_for("t.texts().includes('Still running')")
        fake.hold = True
        click(run, "t.named('Stop :8000')")
        click(run, pill("Stop"))
        self.assertIn("Stopping", run.run("return t.texts()"))
        click(run, "t.named('Stop :3000')")
        run.shot(f"{style}-5-stopping")
        run.run("await t.key(t.Clutter.KEY_Escape); await t.wait(100)")
        self.assertTrue(run.run("return !!t.named('Stop :3000')"))
        fake.hold = False
        fake.release()
        run.wait_for("t.texts().includes('3 open')")

        click(run, "t.named('Stop :5173')")
        click(run, pill("Force stop"))
        run.wait_for('t.texts().includes("Couldn\'t stop")')
        self.assertEqual(fake.kills[-1], ([(48214, 1000)], True))
        self.assertTrue(run.run("return !!t.named('Stop :5173')"))
        run.shot(f"{style}-5b-refused")

        fake.scan_error = "no netlink"
        run.wait_for('t.texts().includes("Couldn\'t read ports")')
        run.shot(f"{style}-8-failed")
        fake.scan_error = None
        fake.ports = []
        run.wait_for("t.texts().includes('No ports open')")
        run.shot(f"{style}-9-empty")

        run.run("await t.key(t.Clutter.KEY_Escape); await t.wait(400)")
        self.assertFalse(run.run("return t.indicator.menu.isOpen"))
        before = fake.lists
        time.sleep(2.5)
        self.assertEqual(fake.lists, before)

    def test_long_list_with_keyboard(self):
        with session("fake", size="480x720") as run:
            run.fake.ports = [
                port(4000 + n, 100 + n, f"server {n}", "/srv", 0.0, 10) for n in range(40)]
            run.run(OPEN)
            run.wait_for("t.texts().includes('40 open')")
            bottom = ("(() => { const b = t.indicator.menu.actor.get_transformed_extents();"
                      "return b.origin.y + b.size.height; })()")
            self.assertLessEqual(run.run(f"return {bottom}"), 488)
            run.shot("prefer-dark-6-long")

            run.run("await t.key(t.Clutter.KEY_Tab); await t.key(t.Clutter.KEY_Tab);"
                    "for (let i = 0; i < 90; i++) await t.key(t.Clutter.KEY_Tab);"
                    "await t.wait(400)")
            inside = run.run(
                "const f = global.stage.get_key_focus().get_transformed_extents();"
                "const v = t.find(a => a instanceof t.St.ScrollView)[0].get_transformed_extents();"
                "return [v.origin.y <= f.origin.y + 1,"
                "f.origin.y + f.size.height <= v.origin.y + v.size.height + 1, f.origin.y]")
            self.assertEqual(inside[:2], [True, True], inside)

            run.run(f"{row(4000)}.grab_key_focus(); await t.key(t.Clutter.KEY_Return);"
                    "await t.wait(100)")
            self.assertIn("localhost:4000", run.run("return t.texts()"))

            run.run("t.Main.extensionManager.disableExtension('harbor@io.harbor.app');"
                    "await t.wait(300)")
            before = run.fake.lists
            time.sleep(2.5)
            self.assertEqual(run.fake.lists, before)
            self.assertEqual(run.errors(), [])

    def test_size_stays_put(self):
        with session("fake", size="480x720") as run:
            def ports(cpu, memory):
                return [port(3000, 1, "a very long process name " * 4, "/srv/deep/folder" * 8,
                             cpu, memory, command="node server.js " * 40),
                        port(3001, 2, "vite", "/srv", cpu, memory)]
            run.fake.ports = ports(-1.0, 9)
            run.run(OPEN)
            run.wait_for("t.texts().includes('2 open')")
            size = run.run(SIZE)
            self.assertLess(size[0], 350)
            for cpu, memory, text in ((0.0, 101, "101 MB"), (100.0, 12_345, "12.3 GB")):
                run.fake.ports = ports(cpu, memory)
                run.wait_for(f"t.texts().includes('{text}')")
                self.assertEqual(run.run(SIZE), size)
            run.shot("prefer-dark-6b-truncated")
            tooltip = ("t.Main.uiGroup.get_children().find("
                       "a => a.has_style_class_name?.('harbor-tooltip'))")
            run.run(f"await t.move({row(3001)}); await t.wait(500)")
            self.assertFalse(run.run(f"return !!{tooltip}"))
            run.run(f"await t.move({row(3000)}); await t.wait(500)")
            text = run.run(f"return {tooltip}.text")
            self.assertEqual(text, "a very long process name " * 4 + "\n" + "/srv/deep/folder" * 8)
            run.shot("prefer-dark-6d-tooltip")
            run.run("const {showFullTextOnHover} = await import("
                    "`${t.Main.extensionManager.lookup('harbor@io.harbor.app').dir.get_uri()}"
                    "/ui/tooltip.js`);"
                    "const label = t.find(a => a.has_style_class_name?.('harbor-name'))[0];"
                    "const area = new t.St.Widget(); showFullTextOnHover(area, [label]);"
                    "t.Main.uiGroup.add_child(area);"
                    "const id = t.Main.uiGroup.connect('child-added', () => {"
                    "t.Main.uiGroup.disconnect(id); Promise.resolve().then(() => area.destroy()); });"
                    "area.hover = true; await t.wait(500)")
            self.assertEqual(run.errors(), [])
            for button in ("Open :3000 in browser", "Stop :3000"):
                run.run(f"await t.move(t.named('{button}')); await t.wait(500)")
                self.assertFalse(run.run(f"return !!{tooltip}"), button)
            run.run("await t.move(t.named('System ports')); await t.wait(100)")
            self.assertFalse(run.run(f"return !!{tooltip}"))
            height = f"return {row(3001)}.height"
            before = run.run(height)
            click(run, row(3000))
            opened = run.run(SIZE)
            self.assertEqual(opened[0], size[0])
            self.assertLess(opened[1], 340)
            run.shot("prefer-dark-6c-truncated-open")
            click(run, row(3000))
            run.fake.ports = [port(22, 3, "sshd", "", 0.0, 5, "root"),
                              port(53, 4, "systemd-resolved", "", 0.0, 5, "root"),
                              port(68, 5, "a-system-service-with-a-long-name", "", 0.0, 5,
                                   "root")]
            click(run, "t.named('System ports')")
            run.wait_for("t.texts().includes('sshd')")
            tags = ("return t.find(a => a instanceof t.St.Label && a.text === 'sys')"
                    ".map(a => a.x + a.width <= a.get_parent().width)")
            cut = ("return t.find(a => a instanceof t.St.Label && a.text === 'systemd-resolved')[0]"
                   ".clutter_text.get_layout().is_ellipsized()")
            self.assertEqual((run.run(tags), run.run(cut)), ([True] * 3, True))
            run.shot("prefer-dark-6e-tags")
            run.run(f"await t.move({row(53)}); await t.wait(500)")
            self.assertEqual((run.run(tags), run.run(cut)), ([True, False, True], False))
            self.assertFalse(run.run(f"return !!{tooltip}"))
            run.shot("prefer-dark-6f-tags-hover")
            run.run(f"await t.move({row(68)}); await t.wait(500)")
            self.assertEqual((run.run(tags), run.run(cut)), ([True] * 3, True))
            self.assertEqual(run.run(f"return {tooltip}.text"),
                             "a-system-service-with-a-long-name")
            run.shot("prefer-dark-6g-tags-tooltip")
            run.run("await t.move(t.named('System ports')); await t.wait(100)")
            click(run, "t.named('System ports')")
            run.fake.ports = ports(0.0, 5)
            run.wait_for("t.texts().includes('vite')")
            click(run, row(3000))
            run.fake.ports = ports(0.0, 5) + [
                port(4000 + n, 100 + n, f"server {n}", "/srv", 0.0, 10) for n in range(20)]
            run.wait_for("t.texts().includes('22 open')")
            self.assertEqual(run.run(height), before)
            self.assertEqual(run.errors(), [])

    def test_blurred_unless_saving_power(self):
        surface = "t.indicator._surface"
        solid = f"return {surface}.has_style_class_name('harbor-solid')"
        blurred = f"{surface}.get_n_children() === 2 && !{solid[7:]}"
        color = "const c = t.indicator._popup.get_theme_node().get_background_color(); return c.alpha"
        frames = ("let frames = 0; const id = global.stage.connect('after-paint', () => frames++);"
                  "await t.wait(700); global.stage.disconnect(id); return frames")
        with session("fake", size="1000x700", power=True) as run:
            run.run(OPEN)
            run.wait_for("t.texts().includes('4 open')")
            run.run("await t.wait(300)")
            for turn in range(4):
                for place in ("menu", "panel"):
                    with self.subTest(turn=turn, place=place):
                        run.wait_for(blurred)
                        self.assertEqual(run.run(color), 204)
                        self.assertLess(run.run(frames), 10)
                    action = "Unpin from the top bar" if place == "menu" else "Pin to the top bar"
                    click(run, f"t.named('{action}')")
                    run.run("await t.wait(400)")
            run.power.set(True)
            run.wait_for(solid.removeprefix("return "))
            self.assertEqual(run.run(color), 255)
            run.power.set(False)
            run.wait_for(blurred)
            self.assertEqual(run.errors(), [])

    def test_the_blur_moves_with_the_panel(self):
        behind = "t.indicator._surface.get_first_child()"
        # On every frame drawn during a drag, the copy behind Harbor lines up with the screen.
        record = (f"globalThis.misses = 0; globalThis.blurWatch = global.stage.connect('after-paint', () => {{"
                  f"const b = {behind}; const scene = b.get_first_child().get_first_child();"
                  f"const [x, y] = b.get_transformed_position();"
                  f"if (scene.translation_x !== -x || scene.translation_y !== -y) globalThis.misses++; }})")
        with session("fake", size="1000x700") as run:
            unpin(run)
            run.run(OPEN)
            run.wait_for("t.indicator.menu.panel?.mapped")
            run.run(record)
            run.run("await t.drag(t.indicator._popup.handle, -300, 150)")
            self.assertEqual(run.run("global.stage.disconnect(blurWatch); return misses"), 0)
            self.assertEqual(run.errors(), [])

    def test_quit(self):
        manager = "const m = t.Main.extensionManager; const u = 'harbor@io.harbor.app';"
        gone = "!t.indicator"
        opened = ("(m => !!m && (m.panel ? m.panel.mapped : m.isOpen)"
                  " && !t.Main.overview.visible)(t.indicator?.menu)")
        with session("fake", size="1000x700") as run:
            for place in ("menu", "panel"):
                with self.subTest(place):
                    run.run(OPEN)
                    run.wait_for("t.texts().includes('4 open')")
                    if place == "panel":
                        click(run, "t.named('Unpin from the top bar')")
                        run.run("await t.wait(300)")
                    corner = run.run(
                        "const q = t.indicator._popup._footer.get_first_child();"
                        "const {origin: a, size: s} = q.get_transformed_extents();"
                        "const {origin: b, size: p} = t.indicator._popup.get_transformed_extents();"
                        "return [b.x + p.width - a.x - s.width, b.y + p.height - a.y - s.height]")
                    self.assertTrue(all(0 <= gap <= 12 for gap in corner), corner)
                    run.shot(f"quit-{place}")
                    click(run, "t.indicator._popup._footer.get_first_child()")
                    run.wait_for(gone)
                    run.run(DRAWER)
                    run.wait_for(opened)
                    run.wait_for("t.texts().includes('4 open')")
                    run.shot(f"reopened-{place}")
                    run.run("await t.key(t.Clutter.KEY_Escape)")
                    run.wait_for(f"!{opened}")
                    run.run(DRAWER)
                    run.wait_for(opened)
                    click(run, "t.indicator._popup._footer.get_first_child()")
                    run.wait_for(gone)
                    run.run(f"{manager} m.disableExtension(u); await t.wait(300);"
                            "m.enableExtension(u); await t.wait(600)")
                    run.wait_for('!!t.indicator')
            self.assertEqual(run.errors(), [])

    def test_the_panel_opens_from_the_drawer_over_a_window(self):
        focused = ("(p => !!p?.mapped && p.contains(global.stage.get_key_focus())"
                   " && !t.Main.overview.visible)(t.indicator?.menu.panel)")
        with session("fake", size="1000x700") as run:
            run.run(OPEN)
            click(run, "t.named('Unpin from the top bar')")
            run.run("await t.key(t.Clutter.KEY_Escape)")
            run.wait_for("t.indicator.menu.panel && !t.indicator.menu.panel.mapped")
            other = subprocess.Popen([sys.executable, "-c", WINDOW],
                                     env=run.environment | {"WAYLAND_DISPLAY": "wayland-0"})
            self.addCleanup(other.wait)
            self.addCleanup(other.kill)
            run.wait_for("global.display.focus_window?.appears_focused")
            run.run(DRAWER)
            run.wait_for(focused)
            run.run("await t.wait(500)")
            self.assertTrue(run.run(f"return {focused}"))
            run.run("await t.key(t.Clutter.KEY_Escape)")
            run.wait_for("!t.indicator.menu.panel.mapped")
            self.assertEqual(run.errors(), [])

    def test_the_panel_opens_over_a_full_screen_window(self):
        with session("fake", size="1000x700") as run:
            unpin(run)
            other = subprocess.Popen(
                [sys.executable, "-c", WINDOW.replace(
                    "default_height=300).present()", "default_height=300, fullscreened=True).present()")],
                env=run.environment | {"WAYLAND_DISPLAY": "wayland-0"})
            self.addCleanup(other.wait)
            self.addCleanup(other.kill)
            run.wait_for("global.display.focus_window?.appears_focused"
                         " && t.Main.layoutManager.primaryMonitor.inFullscreen")
            activate(run)
            run.wait_for(PANEL_FOCUSED)
            run.run("await t.key(t.Clutter.KEY_Escape)")
            run.wait_for("!t.indicator.menu.panel.mapped")
            self.assertEqual(run.errors(), [])

    def test_the_panel_replaces_another_open_menu(self):
        clock = "t.Main.panel.statusArea.dateMenu"
        with session("fake", size="1000x700") as run:
            unpin(run)
            run.run(f"await t.click({clock})")
            run.wait_for(f"{clock}.menu.isOpen")
            activate(run)
            run.wait_for(f"!{clock}.menu.isOpen && {PANEL_FOCUSED}")
            run.run("await t.key(t.Clutter.KEY_Escape)")
            run.wait_for("!t.indicator.menu.panel.mapped")
            self.assertEqual(run.errors(), [])

    def test_locking_closes_the_panel_and_unlocking_brings_harbor_back(self):
        with session("fake", size="1000x700") as run:
            unpin(run)
            run.run(OPEN)
            run.wait_for(PANEL_FOCUSED)
            run.run("""for (const [delay, change] of [[200, 'pushMode'], [1500, 'popMode']])
                t.GLib.timeout_add(0, delay, () => {
                    t.Main.sessionMode[change]('unlock-dialog');
                    return false;
                });""")
            time.sleep(2)
            run.wait_for("!!t.indicator && !t.Main.sessionMode.isLocked")
            self.assertFalse(run.run("return !!t.indicator.menu.panel?.mapped"))
            run.run(OPEN)
            run.wait_for(PANEL_FOCUSED)
            self.assertEqual(run.errors(), [])

    def test_the_panel_stays_on_the_second_monitor(self):
        place = "(p => [p.x, p.y, p.x + p.width, p.y + p.height])(t.indicator.menu.panel)"
        with session("fake", size="1000x700", monitors=2) as run:
            self.assertEqual(run.run("return t.Main.layoutManager.monitors.length"), 2)
            unpin(run)
            run.run(OPEN)
            run.wait_for(PANEL_FOCUSED)
            second = ("t.Main.layoutManager.monitors[1 - t.Main.layoutManager.primaryIndex]")
            run.run(f"const m = {second}; t.indicator.menu.panel.moveTo(m.x + 900, m.y + 100)")
            left = run.run(f"return {second}.x")
            before = run.run(f"return {place}")
            self.assertGreaterEqual(before[0], left)
            self.assertLessEqual(before[2], left + 1000)
            run.run("await t.key(t.Clutter.KEY_Escape)")
            run.wait_for("!t.indicator.menu.panel.mapped")
            run.run(OPEN)
            run.wait_for(PANEL_FOCUSED)
            self.assertEqual(run.run(f"return {place}"), before)
            self.assertEqual(run.errors(), [])

    def test_a_panel_left_on_a_missing_monitor_comes_back(self):
        with session("fake", size="1000x700") as run:
            unpin(run)
            run.run("""const {GLib, indicator} = t;
                indicator._settings.set_value('panel-position', new GLib.Variant('(ii)', [1500, 100]));
                t.Main.extensionManager.disableExtension('harbor@io.harbor.app');
                await t.wait(200);
                t.Main.extensionManager.enableExtension('harbor@io.harbor.app')""")
            run.wait_for("!!t.indicator")
            run.run(OPEN)
            run.wait_for(PANEL_FOCUSED)
            left, right = run.run("return (p => [p.x, p.x + p.width])(t.indicator.menu.panel)")
            self.assertGreaterEqual(left, 0)
            self.assertLessEqual(right, 1000)
            self.assertEqual(run.errors(), [])

    def test_expansion_is_animated(self):
        with session("fake", size="1000x700") as run:
            run.run(OPEN)
            run.wait_for("t.texts().includes('4 open')")
            run.fake.ports.append(port(9000, 300, "late", "/srv/late", 0.0, 5))
            late = "t.find(a => a.text === '/srv/late' && a.has_style_class_name)[0]"
            run.wait_for(f"!!{late}")
            self.assertIsNone(run.run(f"return {late}.get_transition('height')"))
            line = f"{row(3000)}.get_parent()"
            watch = (f"const row = {line}; const seen = []; const start = t.GLib.get_monotonic_time();"
                     "const id = global.stage.connect('after-update', () => seen.push("
                     "[(t.GLib.get_monotonic_time() - start) / 1000, row.height]));")
            toggle = f"{row(3000)}.emit('clicked', 1);"
            done = "await t.wait(500); global.stage.disconnect(id); return seen"
            closed = run.run(f"return {line}.height")
            opening = [height for _, height in run.run(f"{watch} {toggle} {done}")]
            opened = opening[-1]
            self.assertGreater(opened, closed + 80)
            self.assertEqual(opening, sorted(opening))
            self.assertGreater(len({h for h in opening if closed < h < opened}), 1)

            halfway = (closed + opened) / 2
            seen = run.run(f"{watch} {toggle} while (row.height > {halfway}) await t.wait(1);"
                           f"{toggle} {done}")
            lowest = min(height for _, height in seen)
            self.assertTrue(closed < lowest < opened)
            self.assertEqual(seen[-1][1], opened)

            closing = [height for _, height in run.run(f"{watch} {toggle} {done}")]
            self.assertEqual(closing, sorted(closing, reverse=True))
            self.assertEqual(closing[-1], closed)
            self.assertGreater(len({h for h in closing if closed < h < opened}), 1)
            self.assertNotIn("2h 14m", run.run("return t.texts()"))

            run.run("t.St.Settings.get().inhibit_animations(); return 1")
            still = {height for _, height in run.run(f"{watch} {toggle} {done}")}
            self.assertLessEqual(still, {closed, opened})
            self.assertEqual(run.errors(), [])

    def test_the_scroll_bar_only_shows_when_the_list_is_too_long(self):
        watch = ("const list = t.find(a => a.has_style_class_name?.('harbor-list'))[0], seen = [];"
                 "const id = global.stage.connect('after-update', () =>"
                 " seen.push(list.vscrollbar_visible));"
                 f"await t.click({row(3000)}); await t.wait(500);"
                 "global.stage.disconnect(id); return seen")
        with session("fake", size="1000x700") as run:
            design = run.fake.ports
            run.fake.ports = [port for port in design if port[0] == 3000]
            run.run(OPEN)
            run.wait_for("t.texts().includes('1 open')")
            for _ in ("open", "close"):
                seen = run.run(watch)
                self.assertGreater(len(seen), 5)
                self.assertFalse(any(seen), seen)
            run.fake.ports = design + [(9000 + n, *design[2][1:4], 50000 + n, *design[2][5:])
                                       for n in range(8)]
            run.wait_for("t.texts().includes('12 open')")
            self.assertTrue(run.run(watch)[-1])
            self.assertEqual(run.errors(), [])

    def test_closing_keeps_the_open_row_until_hidden(self):
        with session("fake", size="1000x700") as run:
            run.run(OPEN)
            run.wait_for("t.texts().includes('4 open')")
            line = f"{row(3000)}.get_parent()"
            closed = run.run(f"return {line}.height")
            click(run, row(3000))
            run.run("await t.wait(300)")
            opened = run.run(f"return {line}.height")
            seen = run.run(
                f"const row = {line}, menu = t.indicator.menu, seen = [];"
                "t.St.Settings.get().slow_down_factor = 5;"
                "const id = global.stage.connect('after-update', () =>"
                " menu.actor.visible && seen.push(row.height));"
                "await t.click(t.indicator); while (menu.actor.visible) await t.wait(20);"
                "global.stage.disconnect(id); t.St.Settings.get().slow_down_factor = 1;"
                "return seen")
            self.assertGreater(len(seen), 1)
            self.assertEqual(set(seen), {opened})
            self.assertFalse(run.run("return t.indicator.menu.actor.visible"))
            run.run(OPEN)
            self.assertEqual(run.run(f"return {line}.height"), closed)

            click(run, row(3000))
            run.run("await t.wait(300); t.St.Settings.get().slow_down_factor = 5;"
                    "t.indicator.menu.toggle(); await t.wait(40);"
                    "t.indicator.menu.toggle(); t.St.Settings.get().slow_down_factor = 1;"
                    "await t.wait(500)")
            self.assertTrue(run.run("return t.indicator.menu.isOpen"))
            self.assertEqual(run.run(f"return {line}.height"), opened)
            lists = run.fake.lists
            run.wait_for("t.texts().includes('Address')")
            time.sleep(2.5)
            self.assertGreater(run.fake.lists, lists)
            self.assertEqual(run.errors(), [])

    def test_a_click_elsewhere_takes_the_question_back(self):
        with session("fake", size="1000x700") as run:
            run.run(OPEN)
            run.wait_for("t.texts().includes('4 open')")
            click(run, row(3000))
            run.run("await t.wait(300)")
            places = (label("Harbor"), label("48213"), "t.named('Copy command')",
                      "t.named('System ports')", row(3000), row(5173))
            for place in places:
                click(run, "t.named('Stop :3000')")
                self.assertTrue(run.run(f"return !!{pill('Force stop')}"), place)
                click(run, place)
                self.assertFalse(run.run(f"return !!{pill('Force stop')}"), place)
                self.assertTrue(run.run("return !!t.named('Stop :3000')"), place)
                self.assertEqual(run.run("return t.texts().includes('Address')"), True, place)
            self.assertEqual(run.fake.kills, [])
            click(run, "t.named('Stop :3000')")
            click(run, pill("Stop"))
            self.assertEqual(run.fake.kills, [([(48213, 1000)], False)])
            self.assertEqual(run.errors(), [])

    def test_expansion_can_be_cut_short(self):
        count = "t.find(a => a.has_style_class_name?.('{}')).length"
        left = "return [" + ", ".join(
            count.format(f"harbor-{name}") for name in ("opened", "details", "moving")) + "]"
        with session("fake", size="1000x700") as run:
            run.run(OPEN)
            run.wait_for("t.texts().includes('4 open')")
            line = f"{row(3000)}.get_parent()"
            closed = run.run(f"return {line}.height")
            toggle = f"{row(3000)}.emit('clicked', 1);"
            move = "t.indicator._settings.set_boolean('popped-out', {});"
            run.run(f"{toggle} await t.wait(400); {toggle} await t.wait(60);"
                    f"{move.format('true')} await t.wait(500)")
            self.assertEqual(run.run(left), [0, 0, 0])
            self.assertEqual(run.run(f"return {line}.height"), closed)
            path = "t.find(a => a.text === '~/code/shop' && a.has_style_class_name)[0]"
            self.assertEqual(run.run(f"return {path}.opacity"), 255)

            run.run(f"{toggle} await t.wait(60); {move.format('false')} await t.wait(500)")
            self.assertEqual(run.run(f"return {line}.height"), closed)

            run.run(f"{toggle} await t.wait(60)")
            run.fake.ports = [entry for entry in run.fake.ports if entry[0] != 3000]
            run.wait_for("t.texts().includes('3 open')")
            run.run(f"{row(8000)}.emit('clicked', 1); await t.wait(60);"
                    "t.Main.extensionManager.disableExtension('harbor@io.harbor.app');"
                    "await t.wait(400)")
            self.assertEqual(run.errors(), [])

    def test_pin_names_its_action(self):
        with session("fake", size="1000x700") as run:
            run.run(OPEN)
            run.wait_for("t.texts().includes('4 open')")
            tip = ("return t.Main.uiGroup.get_children()"
                   ".filter(a => a.has_style_class_name?.('harbor-tooltip')).map(a => a.text)")
            for name, other in (("Unpin from the top bar", "Pin to the top bar"),
                                ("Pin to the top bar", "Unpin from the top bar")):
                run.run(f"await t.move(t.named('{name}')); await t.wait(600)")
                self.assertEqual(run.run(tip), [name])
                run.shot(f"pin-{name.split()[0].lower()}")
                click(run, f"t.named('{name}')")
                run.run("await t.wait(400)")
                self.assertTrue(run.run(f"return !!t.named('{other}')"))
            self.assertEqual(run.errors(), [])

    def test_pop_out(self):
        panel = "t.indicator.menu.panel"
        place = f"return [{panel}.x, {panel}.y]"
        with session("fake", size="1000x700") as run:
            run.run(OPEN)
            run.wait_for("t.texts().includes('4 open')")
            click(run, "t.named('Unpin from the top bar')")
            run.run("await t.wait(300)")
            self.assertFalse(run.run("return t.indicator.menu.isOpen"))
            self.assertTrue(run.run(f"return {panel}.mapped"))
            run.shot("pop-out")

            before = run.run(place)
            run.run("await t.drag(t.indicator._popup.handle, -300, 150)")
            after = run.run(place)
            self.assertEqual([after[0] - before[0], after[1] - before[1]], [-300, 150])
            click(run, row(3000))
            self.assertIn("2h 14m", run.run("return t.texts()"))
            run.shot("pop-out-moved")
            run.run("await t.drag(t.indicator._popup.handle, -900, 900)")
            fits = run.run(f"const b = {panel}.get_transformed_extents();"
                           "return b.origin.x >= 0 && b.origin.y + b.size.height <= 700")
            self.assertTrue(fits)

            run.run("await t.click(t.indicator); await t.wait(300)")
            self.assertFalse(run.run(f"return {panel}.mapped"))
            stays = run.run(place)
            run.run("await t.click(t.indicator); await t.wait(300)")
            self.assertTrue(run.run(f"return {panel}.mapped"))
            self.assertEqual(run.run(place), stays)

            reload = "const m = t.Main.extensionManager; const u = 'harbor@io.harbor.app';"
            run.run(f"{reload} m.disableExtension(u); await t.wait(300);"
                    "m.enableExtension(u); await t.wait(600)")
            self.assertFalse(run.run(f"return !!{panel}.mapped"))
            again = "await t.click(t.indicator); await t.wait(300)"
            run.run(again)
            self.assertEqual(run.run(place), stays)
            run.wait_for("t.texts().includes('4 open')")

            click(run, row(3000))
            run.run("await t.press(t.Clutter.KEY_Tab, true); await t.press(t.Clutter.KEY_Tab, false)")
            self.assertTrue(run.run(f"return {panel}.mapped"))
            for leave in ("await t.clickAt(980, 400)",
                          "await t.click(t.Main.panel.statusArea.dateMenu)",
                          "t.Main.overview.show()"):
                run.run(f"{leave}; await t.wait(400)")
                self.assertFalse(run.run(f"return {panel}.mapped"), leave)
                run.run("t.Main.panel.statusArea.dateMenu.menu.close(); t.Main.overview.hide();"
                        f"await t.wait(600); {again}")
                self.assertTrue(run.run(f"return {panel}.mapped"), leave)

            click(run, "t.named('Pin to the top bar')")
            run.run("await t.wait(400)")
            self.assertTrue(run.run("return t.indicator.menu.isOpen"))
            self.assertIn("4 open", run.run("return t.texts()"))
            run.shot("pop-out-back")
            self.assertEqual(run.errors(), [])

    def test_service_missing(self):
        with session(None, size="480x720") as run:
            run.run(OPEN)
            run.wait_for("""t.texts().includes("Harbor's service isn't installed")""")
            texts = run.run("return t.texts()")
            self.assertNotIn("System", texts)
            self.assertIn("Download Harbor", texts)
            run.shot("prefer-dark-7-missing")
            self.assertEqual(run.errors(), [])

    def test_long_command_scrolls(self):
        command = ("const text = t.find(a => a.text?.startsWith('node '))[0];"
                   "const scroll = t.find(a => a.has_style_class_name?.("
                   "'harbor-command-scroll'))[0];")
        state = "return [scroll.hadjustment.value, scroll.hadjustment.upper > scroll.width]"
        with session("fake", size="1000x700") as run:
            run.run(OPEN)
            run.wait_for("t.texts().includes('4 open')")
            click(run, row(3000))
            run.run("await t.wait(300)")
            self.assertEqual(
                run.run(f"{command} return text.clutter_text.get_layout().get_line_count()"), 1)
            self.assertEqual(run.run(f"{command} {state}"), [0, True])
            for _ in range(12):
                run.run(f"{command} await t.scroll(scroll, t.Clutter.ScrollDirection.DOWN)")
            end = run.run(f"{command} const a = scroll.hadjustment;"
                          "return [a.value, a.upper - a.page_size]")
            self.assertAlmostEqual(end[0], end[1], delta=1)
            for _ in range(12):
                run.run(f"{command} await t.scroll(scroll, t.Clutter.ScrollDirection.UP)")
            self.assertEqual(run.run(f"{command} {state}")[0], 0)
            self.assertEqual(run.errors(), [])

    def test_the_command_turns_harbor_on(self):
        manager = "const m = t.Main.extensionManager; const u = 'harbor@io.harbor.app';"
        opened = "!!t.indicator?.menu.isOpen"

        def harbor(*arguments):
            subprocess.run(["harbor", *arguments], env=run.environment, check=True, timeout=10)

        with session("fake", size="1000x700") as run:
            run.run(f"{manager} m.disableExtension(u); await t.wait(400)")
            harbor("--hidden")
            self.assertTrue(run.run("return !t.indicator"))
            harbor()
            run.wait_for(opened)
            run.run("t.indicator.menu.close(); await t.wait(300)")
            harbor("--hidden")
            self.assertFalse(run.run(f"return {opened}"))
            harbor()
            run.wait_for(opened)
            self.assertEqual(run.errors(), [])

    def test_protected_programs_are_locked(self):
        with session("fake", size="1000x700") as run:
            run.fake.ports = [port(5054, 700, "ulauncher", "", 0.0, 60, protected=True),
                              port(3000, 701, "vite", "", 0.0, 60)]
            run.run(OPEN)
            run.wait_for("t.texts().includes('2 open')")
            self.assertEqual(run.run("return [!!t.named('Stop :5054'), !!t.named('Stop :3000'),"
                                     "!!t.named('Part of your desktop, cannot be stopped')]"),
                             [False, True, True])
            self.assertEqual(run.errors(), [])


class Real(unittest.TestCase):
    def server(self, stubborn=False):
        ignore = "signal.signal(signal.SIGTERM, signal.SIG_IGN)" if stubborn else ""
        code = (f"import signal, socket\n{ignore}\ns = socket.create_server(('127.0.0.1', 0))\n"
                "print(s.getsockname()[1], flush=True)\nsignal.pause()")
        process = subprocess.Popen([sys.executable, "-c", code], stdout=subprocess.PIPE, text=True)
        self.addCleanup(process.wait)
        self.addCleanup(process.kill)
        self.addCleanup(process.stdout.close)
        return process, int(process.stdout.readline())

    def test_stops_real_servers(self):
        servers = sorted((self.server() for _ in range(3)), key=lambda server: server[1])
        (first, one), (second, two), (third, three) = servers
        stubborn, four = self.server(stubborn=True)
        with session("real") as run:
            run.run(OPEN)
            run.wait_for("t.texts().includes('4 open')")

            click(run, f"t.named('Stop :{one}')")
            click(run, pill("Stop"))
            run.wait_for("t.texts().includes('3 open')")
            self.assertIsNotNone(first.wait(1))

            click(run, row(two), "Control_L")
            click(run, row(three), "Control_L")
            click(run, pill("Stop"))
            run.wait_for("t.texts().includes('1 open')")
            self.assertIsNotNone(second.wait(1))
            self.assertIsNotNone(third.wait(1))

            click(run, f"t.named('Stop :{four}')")
            click(run, pill("Stop"))
            run.wait_for("t.texts().includes('Still running')", 8)
            self.assertIsNone(stubborn.poll())
            click(run, pill("Force stop"))
            run.wait_for("t.texts().includes('No ports open')")
            self.assertIsNotNone(stubborn.wait(1))

            run.run("t.Main.extensionManager.disableExtension('harbor@io.harbor.app');"
                    "await t.wait(200)")
            self.assertEqual(run.errors(), [])


if __name__ == "__main__":
    unittest.main()
