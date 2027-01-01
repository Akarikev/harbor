use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::cpu::Samples;
use crate::interface::{Listing, Port, Usage};
use crate::process::{Process, Stat};
use crate::sock_diag::{SockDiag, Socket};
use crate::{command, desktop, lookup, users};

const RETRY: Duration = Duration::from_secs(2);

#[derive(Clone, Copy)]
enum Found {
    Own { pid: u32, fd: u32 },
    System { pid: u32 },
    Nothing { since: Instant },
}

struct Tracked {
    process: Process,
    stat: Stat,
    started: u64,
    cpu: Samples,
    label: Option<Label>,
}

struct Label {
    name: String,
    command: String,
    protected: bool,
}

impl Tracked {
    fn refresh(&mut self) -> bool {
        let Some(stat) = self.process.stat() else {
            return false;
        };
        if stat.comm != self.stat.comm || stat.arguments_range != self.stat.arguments_range {
            self.label = None;
        }
        self.stat = stat;
        true
    }

    fn label(&mut self) -> &Label {
        self.label.get_or_insert_with(|| {
            let arguments = self.process.arguments();
            Label {
                name: command::name(&arguments, &self.stat.comm),
                command: command::text(&arguments),
                protected: desktop::runs(&self.process, &self.stat.comm, &arguments),
            }
        })
    }
}

pub struct Scanner {
    uid: u32,
    ticks_per_second: u64,
    page_size: u64,
    sockets: HashMap<u32, Found>,
    processes: HashMap<u32, Tracked>,
    diag: SockDiag,
    users: HashMap<u32, String>,
}

impl Default for Scanner {
    fn default() -> Self {
        let (uid, ticks, page) = unsafe {
            (
                libc::getuid(),
                libc::sysconf(libc::_SC_CLK_TCK),
                libc::sysconf(libc::_SC_PAGESIZE),
            )
        };
        Self {
            uid,
            ticks_per_second: ticks as u64,
            page_size: page as u64,
            sockets: HashMap::new(),
            processes: HashMap::new(),
            diag: SockDiag::default(),
            users: HashMap::new(),
        }
    }
}

impl Scanner {
    pub fn scan(&mut self) -> io::Result<Listing> {
        let sockets = self.diag.listening()?;
        let now = Instant::now();
        self.processes.retain(|_, tracked| tracked.refresh());
        self.find_processes(&sockets, now);

        let mut rows: BTreeMap<(u16, u32, u32), Vec<&Socket>> = BTreeMap::new();
        for socket in &sockets {
            let pid = match self.sockets[&socket.inode] {
                Found::Own { pid, .. } | Found::System { pid } => pid,
                Found::Nothing { .. } => 0,
            };
            let row = (socket.port, pid, socket.uid);
            rows.entry(row).or_default().push(socket);
        }
        let listed: HashSet<u32> = rows.keys().map(|(_, pid, _)| *pid).collect();
        self.processes.retain(|pid, _| listed.contains(pid));

        let ports = rows
            .into_iter()
            .map(|((port, pid, uid), sockets)| self.describe(port, pid, uid, &sockets, now));
        Ok(ports.unzip())
    }

    fn describe(
        &mut self,
        port: u16,
        pid: u32,
        uid: u32,
        sockets: &[&Socket],
        now: Instant,
    ) -> (Port, Usage) {
        let addresses: BTreeSet<_> = sockets.iter().map(|socket| socket.address).collect();
        let owner = self.users.entry(uid).or_insert_with(|| users::name(uid));
        let mut row = Port {
            port,
            addresses: addresses.iter().map(ToString::to_string).collect(),
            own: uid == self.uid,
            owner: owner.clone(),
            pid,
            ..Port::default()
        };
        let Some(tracked) = self.processes.get_mut(&pid) else {
            return (row, Usage::default());
        };
        let label = tracked.label();
        row.name.clone_from(&label.name);
        row.command.clone_from(&label.command);
        row.protected = label.protected;
        row.path = tracked.process.working_directory();
        row.start_time = tracked.stat.start;
        row.started = tracked.started;
        let cpu = tracked
            .cpu
            .percent(now, tracked.stat.cpu, self.ticks_per_second);
        let memory = tracked.stat.resident_pages * self.page_size;
        (row, Usage { cpu, memory })
    }

    fn track(&mut self, pid: u32) -> bool {
        if self.processes.contains_key(&pid) {
            return true;
        }
        let Some(process) = Process::open(pid) else {
            return false;
        };
        let Some(stat) = process.stat() else {
            return false;
        };
        let age = age(stat.start, self.ticks_per_second);
        let tracked = Tracked {
            process,
            started: unix_time(SystemTime::now() - age),
            stat,
            cpu: Samples::since(Instant::now() - age),
            label: None,
        };
        self.processes.insert(pid, tracked);
        true
    }

    fn find_processes(&mut self, sockets: &[Socket], now: Instant) {
        let current: HashSet<u32> = sockets.iter().map(|socket| socket.inode).collect();
        let processes = &self.processes;
        self.sockets.retain(|inode, found| {
            current.contains(inode)
                && match *found {
                    Found::Own { pid, fd } => processes
                        .get(&pid)
                        .is_some_and(|tracked| tracked.process.holds(fd, *inode)),
                    Found::System { pid } => processes.contains_key(&pid),
                    Found::Nothing { since } => now.duration_since(since) < RETRY,
                }
        });

        let (own, system): (Vec<&Socket>, Vec<&Socket>) = sockets
            .iter()
            .filter(|socket| !self.sockets.contains_key(&socket.inode))
            .partition(|socket| socket.uid == self.uid);

        if own.is_empty() && system.is_empty() {
            return;
        }
        let cgroups = lookup::cgroups();

        if !own.is_empty() {
            let wanted = own.iter().map(|socket| socket.inode).collect();
            let used: HashSet<u64> = own.iter().map(|socket| socket.cgroup).collect();
            let likely = used
                .iter()
                .filter_map(|cgroup| cgroups.get(cgroup))
                .flat_map(|path| lookup::members(path))
                .collect();
            let holders = lookup::holders(self.uid, wanted, &likely);
            for socket in own {
                let found = holders
                    .get(&socket.inode)
                    .filter(|(pid, _)| self.track(*pid))
                    .map(|&(pid, fd)| Found::Own { pid, fd });
                self.remember(socket, found, now);
            }
        }

        for socket in system {
            let found = cgroups
                .get(&socket.cgroup)
                .and_then(|path| lookup::in_cgroup(path, socket.uid, self.uid))
                .filter(|pid| self.track(*pid))
                .map(|pid| Found::System { pid });
            self.remember(socket, found, now);
        }
    }

    fn remember(&mut self, socket: &Socket, found: Option<Found>, now: Instant) {
        let found = found.unwrap_or(Found::Nothing { since: now });
        self.sockets.insert(socket.inode, found);
    }
}

fn age(start_ticks: u64, ticks_per_second: u64) -> Duration {
    let mut uptime = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut uptime) };
    let uptime = Duration::new(uptime.tv_sec as u64, uptime.tv_nsec as u32);
    uptime.saturating_sub(Duration::from_millis(start_ticks * 1000 / ticks_per_second))
}

fn unix_time(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
