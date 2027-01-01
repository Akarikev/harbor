use std::collections::HashSet;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::Mutex;
use std::task::Poll;
use std::time::Duration;

use zbus::connection::Builder;
use zbus::{Connection, fdo};
use zruntime::SharedRuntime;

use crate::interface::{Listing, NAME, Outcomes, PATH, Process};
use crate::scanner::Scanner;
use crate::stopper;

const MAX_TARGETS: usize = 256;

pub async fn serve(connection: Builder<'_>, idle: Duration) -> zbus::Result<()> {
    let ports = Ports {
        scanner: Mutex::default(),
    };
    let connection = connection.serve_at(PATH, ports).name(NAME).build().await?;

    if !quiet(&connection, idle).await {
        return Ok(());
    }

    connection.release_name(NAME).await?;
    let me = connection.unique_name().cloned();
    connection
        .call_method(me, "/", Some("org.freedesktop.DBus.Peer"), "Ping", &())
        .await?;
    connection.graceful_shutdown().await;
    Ok(())
}

async fn quiet(connection: &Connection, idle: Duration) -> bool {
    let runtime = SharedRuntime::running().expect("runs inside block_on");
    let mut quiet = pin!(async {
        while runtime
            .timeout(idle, connection.monitor_activity())
            .await
            .is_ok()
        {}
    });
    let mut closed = pin!(connection.closed());
    poll_fn(|context| match closed.as_mut().poll(context) {
        Poll::Ready(()) => Poll::Ready(false),
        Poll::Pending => quiet.as_mut().poll(context).map(|()| true),
    })
    .await
}

struct Ports {
    scanner: Mutex<Scanner>,
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "io.harbor.Service.Error")]
enum Error {
    #[zbus(error)]
    ZBus(zbus::Error),
    ScanFailed(String),
}

#[zbus::interface(name = "io.harbor.Service")]
impl Ports {
    #[zbus(out_args("ports", "usage"))]
    fn list(&self) -> Result<Listing, Error> {
        let mut scanner = self.scanner.lock().expect("a panic ends the process");
        scanner
            .scan()
            .map_err(|error| Error::ScanFailed(error.to_string()))
    }

    #[zbus(out_args("outcomes"))]
    async fn kill(&self, processes: Vec<Process>, force: bool) -> fdo::Result<Outcomes> {
        check(&processes).map_err(|message| fdo::Error::InvalidArgs(message.to_owned()))?;
        Ok(zruntime::unblock(move || stopper::stop(&processes, force)).await)
    }
}

fn check(processes: &[Process]) -> Result<(), &'static str> {
    if processes.is_empty() || processes.len() > MAX_TARGETS {
        return Err("expected 1 to 256 processes");
    }
    let mut seen = HashSet::new();
    for (pid, _) in processes {
        if *pid < 2 || i32::try_from(*pid).is_err() {
            return Err("a PID is out of range");
        }
        if !seen.insert(pid) {
            return Err("a PID is repeated");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_every_target() {
        let many = |count: u32| (2..2 + count).map(|pid| (pid, 1)).collect::<Vec<_>>();
        assert!(check(&many(256)).is_ok());
        assert!(check(&[(i32::MAX as u32, 0)]).is_ok());
        for bad in [
            many(0),
            many(257),
            vec![(0, 1)],
            vec![(1, 1)],
            vec![(5, 1), (5, 2)],
        ] {
            assert!(check(&bad).is_err(), "{bad:?}");
        }
        assert!(check(&[(i32::MAX as u32 + 1, 1)]).is_err());
    }
}
