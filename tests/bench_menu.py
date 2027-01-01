#!/usr/bin/env python3
import pathlib
import socket
import statistics
import time

from bus import pss
from session import UUID, isolate, session

isolate()


def settled(run):
    run.run("const {default: System} = await import('system');"
            "for (let i = 0; i < 3; i++) { System.gc(); await t.wait(150); }")
    return pss(run.shell)


def service():
    for entry in pathlib.Path("/proc").glob("[0-9]*/comm"):
        if entry.read_text().strip() == "harbor-service":
            return int(entry.parent.name)
    return None


OPEN = """
const start = t.GLib.get_monotonic_time();
t.indicator.menu.open();
const opened = t.GLib.get_monotonic_time();
while (!t.texts().some(text => text.startsWith(':')))
    await new Promise(done => t.GLib.idle_add(t.GLib.PRIORITY_DEFAULT, () => { done(); return false; }));
return [(opened - start) / 1000, (t.GLib.get_monotonic_time() - start) / 1000];
"""
REFRESH = """
const popup = t.indicator._popup;
const session = t.Gio.DBus.session, call = session.call, list = popup._list, refresh = list.refresh;
const times = [];
let start = 0;
session.call = (...args) => {
    const done = args.pop();
    call.call(session, ...args, (...reply) => { start = t.GLib.get_monotonic_time(); done(...reply); });
};
list.refresh = state => {
    refresh.call(list, state);
    if (start)
        times.push((t.GLib.get_monotonic_time() - start) / 1000);
    start = 0;
};
await t.wait(15000);
delete session.call;
delete list.refresh;
return times;
"""
CLOSE = "t.indicator.menu.close(); await t.wait(300)"

sockets = [socket.create_server(("127.0.0.1", 0)) for _ in range(12)]
with session("real") as run:
    run.run(OPEN)
    run.run(CLOSE)
    toggle = "t.Main.extensionManager.{}Extension('%s'); await t.wait(400)" % UUID
    costs = []
    for _ in range(3):
        run.run(toggle.format("disable"))
        without = settled(run)
        run.run(toggle.format("enable"))
        costs.append(settled(run) - without)
    print(f"extension, closed: {statistics.median(costs):.1f} MB  {[round(c, 1) for c in costs]}")

    closed = settled(run)
    times = []
    for _ in range(20):
        times.append(run.run(OPEN))
        run.run(CLOSE)
    print(f"after 20 opens: {settled(run) - closed:+.1f} MB")
    print(f"open(): {statistics.median(t[0] for t in times):.1f} ms, "
          f"rows: {statistics.median(t[1] for t in times):.1f} ms, worst {max(t[1] for t in times):.1f} ms")

    run.run(OPEN)
    time.sleep(1)
    print(f"extension, open: {settled(run) - closed:+.1f} MB, service {pss(service()):.1f} MB")
    times = run.run(REFRESH)
    print(f"refresh in the Shell: mean {statistics.mean(times):.2f} ms, "
          f"median {statistics.median(times):.2f} ms, worst {max(times):.2f} ms, {len(times)} refreshes")
    print("errors:", run.errors())
