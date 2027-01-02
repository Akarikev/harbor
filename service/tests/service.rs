use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use zbus::connection::Builder;
use zbus::zvariant::DynamicType;
use zbus::{Connection, DBusError, block_on};

const NAME: &str = "io.harbor.Service";

type Row = (
    u16,
    Vec<String>,
    bool,
    String,
    u32,
    u64,
    String,
    String,
    String,
    u64,
    bool,
);

struct Throwaway(Child);

impl Drop for Throwaway {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn first_line(command: &mut Command) -> (Throwaway, String) {
    let mut child = command.stdout(Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    (Throwaway(child), line.trim().to_owned())
}

struct Bus {
    client: Connection,
    service: JoinHandle<zbus::Result<()>>,
    daemon: Throwaway,
}

impl Bus {
    fn start(idle: Duration) -> Self {
        let arguments = ["--session", "--nofork", "--print-address"];
        let (daemon, address) = first_line(Command::new("dbus-daemon").args(arguments));
        let client = block_on(Builder::address(&*address).build()).unwrap();
        let service = std::thread::spawn(move || {
            block_on(harbor_service::serve(Builder::address(&*address), idle))
        });
        let bus = Self {
            client,
            service,
            daemon,
        };
        let started = Instant::now();
        while !bus.has_name() {
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "the service did not start"
            );
            std::thread::yield_now();
        }
        bus
    }

    fn has_name(&self) -> bool {
        let bus = "org.freedesktop.DBus";
        let path = "/org/freedesktop/DBus";
        let call = self
            .client
            .call_method(Some(bus), path, Some(bus), "NameHasOwner", &NAME);
        block_on(call).unwrap().body().deserialize().unwrap()
    }

    fn call(
        &self,
        method: &str,
        body: &(impl serde::Serialize + DynamicType),
    ) -> Result<zbus::Message, String> {
        let path = "/io/harbor/Service";
        let call = self
            .client
            .call_method(Some(NAME), path, Some(NAME), method, body);
        block_on(call).map_err(|error| match error {
            zbus::Error::MethodError(name, ..) => name.to_string(),
            zbus::Error::FDO(error) => error.name().to_string(),
            other => panic!("{other}"),
        })
    }

    fn list(&self) -> Vec<Row> {
        let reply = self.call("List", &()).unwrap();
        let (rows, usage): (Vec<Row>, Vec<(f64, u64)>) = reply.body().deserialize().unwrap();
        assert_eq!(rows.len(), usage.len());
        rows
    }

    fn kill(&self, processes: &[(u32, u64)], force: bool) -> Result<Vec<String>, String> {
        let reply = self.call("Kill", &(processes, force))?;
        let outcomes: Vec<(u32, u64, String)> = reply.body().deserialize().unwrap();
        assert!(
            outcomes
                .iter()
                .map(|(pid, start, _)| (*pid, *start))
                .eq(processes.to_vec())
        );
        Ok(outcomes.into_iter().map(|(.., outcome)| outcome).collect())
    }
}

fn server(stubborn: bool) -> (Throwaway, u16) {
    let ignore = if stubborn {
        "signal.signal(signal.SIGTERM, signal.SIG_IGN)"
    } else {
        ""
    };
    let script = format!(
        "import signal, socket\n{ignore}\ns = socket.create_server(('127.0.0.1', 0))\n\
         print(s.getsockname()[1], flush=True)\nsignal.pause()"
    );
    let (child, port) = first_line(Command::new("python3").args(["-c", &script]));
    (child, port.parse().unwrap())
}

#[test]
fn lists_and_stops_a_server() {
    let bus = Bus::start(Duration::from_secs(60));
    let (child, port) = server(false);
    let rows = bus.list();
    let row = rows.iter().find(|row| row.0 == port).unwrap();
    assert_eq!(
        (&row.1[..], row.2, row.4),
        (&["127.0.0.1".to_owned()][..], true, child.0.id())
    );

    assert_eq!(bus.kill(&[(row.4, row.5)], false).unwrap(), ["stopped"]);
    assert!(bus.list().iter().all(|row| row.0 != port));
}

#[test]
fn list_answers_while_kill_waits() {
    let bus = Bus::start(Duration::from_secs(60));
    let (_child, port) = server(true);
    let target = |rows: Vec<Row>| {
        rows.iter()
            .find(|row| row.0 == port)
            .map(|row| (row.4, row.5))
    };
    let process = target(bus.list()).unwrap();

    std::thread::scope(|scope| {
        let started = Instant::now();
        let kill = scope.spawn(|| bus.kill(&[process], false));
        while started.elapsed() < Duration::from_secs(1) {
            let asked = Instant::now();
            assert_eq!(target(bus.list()), Some(process));
            assert!(asked.elapsed() < Duration::from_millis(500));
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(kill.join().unwrap().unwrap(), ["running"]);
        assert!(started.elapsed() >= Duration::from_secs(5));
    });
    assert_eq!(bus.kill(&[process], true).unwrap(), ["stopped"]);
}

#[test]
fn rejects_bad_arguments() {
    let bus = Bus::start(Duration::from_secs(60));
    let invalid = "org.freedesktop.DBus.Error.InvalidArgs";
    for bad in [
        vec![],
        vec![(0, 1)],
        vec![(1, 1)],
        vec![(u32::MAX, 1)],
        vec![(9, 1), (9, 1)],
    ] {
        assert_eq!(bus.kill(&bad, false).unwrap_err(), invalid, "{bad:?}");
    }
    assert_eq!(bus.call("Kill", &("text", 5u32)).unwrap_err(), invalid);
}

#[test]
fn quits_when_idle() {
    let bus = Bus::start(Duration::from_millis(300));
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(600) {
        bus.list();
        std::thread::sleep(Duration::from_millis(50));
    }
    let last = Instant::now();
    while bus.has_name() {
        assert!(
            last.elapsed() < Duration::from_secs(3),
            "the service did not quit"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(last.elapsed() > Duration::from_millis(200));
    bus.service.join().unwrap().unwrap();
}

#[test]
fn finishes_a_kill_before_quitting() {
    let bus = Bus::start(Duration::from_millis(300));
    let (_child, port) = server(true);
    let rows = bus.list();
    let row = rows.iter().find(|row| row.0 == port).unwrap();
    assert_eq!(bus.kill(&[(row.4, row.5)], false).unwrap(), ["running"]);
    bus.service.join().unwrap().unwrap();
}

#[test]
fn quits_when_the_bus_is_gone() {
    let bus = Bus::start(Duration::from_secs(60));
    drop(bus.daemon);
    let gone = Instant::now();
    while !bus.service.is_finished() {
        assert!(
            gone.elapsed() < Duration::from_secs(3),
            "the service is still running"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}
