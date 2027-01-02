use std::io::Write;
use std::net::TcpListener;
use std::os::fd::OwnedFd;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use harbor_service::{Port, Scanner, Usage};

fn rows(scanner: &mut Scanner, port: u16) -> Vec<Port> {
    scan(scanner, port)
        .into_iter()
        .map(|(row, _)| row)
        .collect()
}

fn scan(scanner: &mut Scanner, port: u16) -> Vec<(Port, Usage)> {
    let (ports, usage) = scanner.scan().unwrap();
    assert!(ports.is_sorted_by_key(|row| (row.port, row.pid)));
    assert_eq!(ports.len(), usage.len());
    let rows = ports.into_iter().zip(usage);
    rows.filter(|(row, _)| row.port == port).collect()
}

struct Throwaway(Child);

impl Drop for Throwaway {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn describes_a_port_of_this_process() {
    let v4 = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = v4.local_addr().unwrap().port();
    let _v6 = TcpListener::bind(("::1", port)).unwrap();

    let mut scanner = Scanner::default();
    let found = scan(&mut scanner, port);
    let [(row, usage)] = &found[..] else {
        panic!("expected one row: {found:?}")
    };
    assert_eq!(row.addresses, ["127.0.0.1", "::1"]);
    assert!(row.own);
    assert_eq!(row.pid, std::process::id());
    assert_eq!(row.path, std::env::current_dir().unwrap().to_str().unwrap());
    assert!(row.name.starts_with("scan-"), "{}", row.name);
    assert!(row.start_time > 0 && usage.memory > 0);
    let started = SystemTime::UNIX_EPOCH + Duration::from_secs(row.started);
    assert!(started.elapsed().unwrap() < Duration::from_secs(60));
    assert!(usage.cpu >= -1.0);

    std::thread::sleep(Duration::from_millis(1100));
    let later = scan(&mut scanner, port);
    assert_eq!(later[0].0, *row);
    assert!(later[0].1.cpu >= 0.0);

    drop((v4, _v6));
    assert_eq!(rows(&mut scanner, port), []);
}

#[test]
fn follows_a_socket_to_the_process_that_keeps_it() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let inherited = OwnedFd::from(listener.try_clone().unwrap());
    let child = Throwaway(
        Command::new("sleep")
            .arg("60")
            .stdin(inherited)
            .spawn()
            .unwrap(),
    );

    let mut scanner = Scanner::default();
    let found = rows(&mut scanner, port);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].pid, std::process::id());

    drop(listener);
    let found = rows(&mut scanner, port);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].pid, child.0.id());
    assert_eq!(found[0].command, "sleep 60");
}

#[test]
fn notices_when_a_program_replaces_itself() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let inherited = OwnedFd::from(listener.try_clone().unwrap());
    let mut command = Command::new("sh");
    command.args(["-c", "read go; exec sh -c 'read stop'"]);
    let mut child = Throwaway(
        command
            .stdin(Stdio::piped())
            .stdout(inherited)
            .spawn()
            .unwrap(),
    );
    drop((command, listener));

    let mut scanner = Scanner::default();
    let before = rows(&mut scanner, port).remove(0);
    assert!(before.command.starts_with("sh -c 'read go"));

    let input = child.0.stdin.as_mut().unwrap();
    input.write_all(b"go\n").unwrap();
    let started = Instant::now();
    loop {
        let after = rows(&mut scanner, port).remove(0);
        assert_eq!(after.pid, before.pid);
        if after.command == "sh -c 'read stop'" {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(5), "{after:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}
