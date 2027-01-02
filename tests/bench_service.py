#!/usr/bin/env python3
import pathlib
import socket
import statistics
import sys
import tempfile
import time

from gi.repository import GLib

from bus import BUILD, NAME, PATH, connect, private_bus, pss

REFRESHES = 40
binary = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else BUILD / "harbor-service").resolve()


def call(bus, name, path, method, args=None):
    started = time.perf_counter()
    reply = bus.call_sync(name, path, name, method, args, None, 0, 10_000, None)
    return reply, (time.perf_counter() - started) * 1000


def cpu_ms(pid):
    tasks = pathlib.Path(f"/proc/{pid}/task").glob("*/schedstat")
    return sum(int(task.read_text().split()[0]) for task in tasks) / 1e6


def list_ports(bus):
    reply, elapsed = call(bus, NAME, PATH, "List")
    return len(reply.unpack()[0]), elapsed


with tempfile.TemporaryDirectory() as directory:
    cold = []
    for _ in range(4):
        with private_bus(directory, binary) as address:
            bus = connect(address)
            cold.append(list_ports(bus)[1])
    with private_bus(directory, binary) as address:
        bus = connect(address)
        ports, elapsed = list_ports(bus)
        cold.append(elapsed)
        owner = GLib.Variant("(s)", (NAME,))
        reply, _ = call(bus, "org.freedesktop.DBus", "/org/freedesktop/DBus",
                        "GetConnectionUnixProcessID", owner)
        pid = reply.unpack()[0]
        before, warm = cpu_ms(pid), []
        for _ in range(REFRESHES):
            time.sleep(0.5)
            warm.append(list_ports(bus)[1])
        refresh = (cpu_ms(pid) - before) / REFRESHES
        new = []
        for _ in range(5):
            time.sleep(0.5)
            with socket.create_server(("127.0.0.1", 0)):
                new.append(list_ports(bus)[1])
        idle = cpu_ms(pid)
        time.sleep(3)
        print(f"ports listed         {ports}")
        print(f"cold List            median {statistics.median(cold):.1f} ms, "
              f"worst {max(cold):.1f} ms (rows within 50)")
        print(f"warm List            median {statistics.median(warm):.1f} ms, "
              f"worst {max(warm):.1f} ms (rows within 5)")
        print(f"List with a new port median {statistics.median(new):.1f} ms, "
              f"worst {max(new):.1f} ms")
        print(f"CPU per refresh      {refresh:.2f} ms (under 1)")
        print(f"CPU over 3 s idle    {cpu_ms(pid) - idle:.2f} ms (0)")
        print(f"service memory, PSS  {pss(pid):.1f} MB (under 20 with the popup)")
        print(f"binary               {binary.stat().st_size / 1e6:.2f} MB (under 2)")
