use std::collections::HashMap;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::time::{Duration, Instant};

use crate::desktop;
use crate::interface::{self, Outcome, Outcomes};
use crate::process::{self, Stat};

const STOP_WAIT: Duration = Duration::from_secs(5);
const FORCE_WAIT: Duration = Duration::from_secs(2);

pub fn stop(targets: &[interface::Process], force: bool) -> Outcomes {
    let outcomes = stop_within(targets, force, if force { FORCE_WAIT } else { STOP_WAIT });
    let results = targets.iter().zip(outcomes);
    results
        .map(|(&(pid, start), outcome)| (pid, start, outcome))
        .collect()
}

fn stop_within(targets: &[interface::Process], force: bool, wait: Duration) -> Vec<Outcome> {
    let running = process::all();
    let mut opened: HashMap<u32, Process> = HashMap::new();
    let trees: Vec<Result<Vec<u32>, Outcome>> = targets
        .iter()
        .map(|&(pid, start)| open_tree(pid, start, &running, &mut opened))
        .collect();

    let signal = if force { libc::SIGKILL } else { libc::SIGTERM };
    for pid in trees.iter().flatten().flatten() {
        if let Some(process) = opened.get_mut(pid) {
            process.signal_once(signal);
        }
    }
    let signalled = opened.values_mut().filter(|process| process.sent.is_some());
    wait_for_exit(signalled.collect(), Instant::now() + wait);

    let outcome = |tree: Vec<u32>| {
        let mut left = tree
            .iter()
            .map(|pid| &opened[pid])
            .filter(|process| !process.exited);
        match left.next() {
            None => Outcome::Stopped,
            Some(first) if first.refused() || left.any(Process::refused) => Outcome::Failed,
            Some(_) => Outcome::Running,
        }
    };
    trees
        .into_iter()
        .map(|tree| tree.map_or_else(|error| error, outcome))
        .collect()
}

struct Process {
    pidfd: OwnedFd,
    sent: Option<bool>,
    exited: bool,
}

impl Process {
    fn open(pid: u32, start: u64) -> Result<Self, Outcome> {
        let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
        if fd < 0 {
            let error = io::Error::last_os_error().raw_os_error();
            return Err(if error == Some(libc::ESRCH) {
                Outcome::Gone
            } else {
                Outcome::Failed
            });
        }
        let pidfd = unsafe { OwnedFd::from_raw_fd(fd as i32) };
        if process::stat(pid).is_none_or(|stat| stat.start != start) {
            return Err(Outcome::Gone);
        }
        if !process::runs_as(pid, unsafe { libc::getuid() }) {
            return Err(Outcome::Denied);
        }
        Ok(Self {
            pidfd,
            sent: None,
            exited: false,
        })
    }

    fn signal_once(&mut self, signal: i32) {
        if self.sent.is_none() {
            self.sent = Some(self.signal(signal));
            if signal == libc::SIGTERM {
                self.signal(libc::SIGCONT);
            }
        }
    }

    fn signal(&self, signal: i32) -> bool {
        let result = unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                self.pidfd.as_raw_fd(),
                signal,
                std::ptr::null::<libc::siginfo_t>(),
                0,
            )
        };
        result == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
    }

    fn refused(&self) -> bool {
        self.sent == Some(false)
    }
}

fn open_tree(
    pid: u32,
    start: u64,
    running: &HashMap<u32, Stat>,
    opened: &mut HashMap<u32, Process>,
) -> Result<Vec<u32>, Outcome> {
    let root = Process::open(pid, start)?;
    if is_desktop(pid) {
        return Err(Outcome::Denied);
    }
    let mut tree = descendants(pid, running);
    if tree.contains(&std::process::id()) {
        return Err(Outcome::Denied);
    }
    opened.entry(pid).or_insert(root);
    let mut failed = false;
    tree.retain(|child| {
        if opened.contains_key(child) {
            return true;
        }
        match Process::open(*child, running[child].start) {
            Ok(process) => {
                opened.insert(*child, process);
                true
            }
            Err(error) => {
                failed |= error == Outcome::Failed;
                false
            }
        }
    });
    if failed {
        Err(Outcome::Failed)
    } else {
        Ok(tree)
    }
}

fn is_desktop(pid: u32) -> bool {
    process::Process::open(pid)
        .and_then(|process| Some((process.stat()?, process)))
        .is_none_or(|(stat, process)| desktop::runs(&process, &stat.comm, &process.arguments()))
}

fn descendants(pid: u32, running: &HashMap<u32, Stat>) -> Vec<u32> {
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&child, stat) in running {
        children.entry(stat.parent).or_default().push(child);
    }
    let mut tree = vec![pid];
    let mut next = 0;
    while let Some(parent) = tree.get(next) {
        tree.extend(children.remove(parent).unwrap_or_default());
        next += 1;
    }
    tree
}

fn wait_for_exit(mut waiting: Vec<&mut Process>, deadline: Instant) {
    while !waiting.is_empty() {
        let mut polled: Vec<libc::pollfd> = waiting
            .iter()
            .map(|process| libc::pollfd {
                fd: process.pidfd.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        let left = deadline.saturating_duration_since(Instant::now());
        let timeout = left.as_micros().div_ceil(1000) as i32;
        let ready =
            unsafe { libc::poll(polled.as_mut_ptr(), polled.len() as libc::nfds_t, timeout) };
        if ready < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
            continue;
        }
        if ready <= 0 {
            return;
        }
        let mut states = polled.iter();
        waiting.retain_mut(|process| {
            process.exited = states.next().is_some_and(|state| state.revents != 0);
            !process.exited
        });
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};

    use super::*;

    const LONG: Duration = Duration::from_secs(5);
    const SHORT: Duration = Duration::from_millis(200);

    struct Script {
        child: Child,
        line: String,
    }

    impl Script {
        fn start(script: &str) -> Self {
            let mut command = Command::new("sh");
            command.args(["-c", script]).stdout(Stdio::piped());
            let mut child = command.spawn().unwrap();
            let mut line = String::new();
            BufReader::new(child.stdout.take().unwrap())
                .read_line(&mut line)
                .unwrap();
            Self {
                child,
                line: line.trim().to_owned(),
            }
        }

        fn target(&self) -> (u32, u64) {
            target(self.child.id())
        }

        fn is_running(&mut self) -> bool {
            self.child.try_wait().unwrap().is_none()
        }
    }

    impl Drop for Script {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    fn target(pid: u32) -> (u32, u64) {
        (pid, process::stat(pid).unwrap().start)
    }

    #[test]
    fn stops_the_whole_tree_even_if_targets_overlap() {
        let mut script = Script::start("sleep 60 & echo $!; wait");
        let child = target(script.line.parse().unwrap());
        let mut watched = Process::open(child.0, child.1).unwrap();

        let outcomes = stop_within(&[script.target(), child], false, LONG);
        assert_eq!(outcomes, [Outcome::Stopped, Outcome::Stopped]);
        assert!(!script.is_running());
        wait_for_exit(vec![&mut watched], Instant::now());
        assert!(watched.exited);
    }

    #[test]
    fn never_forces_unless_asked() {
        let mut script = Script::start("trap '' TERM; echo ready; while :; do sleep 0.05; done");
        let target = script.target();
        assert_eq!(stop_within(&[target], false, SHORT), [Outcome::Running]);
        assert!(script.is_running());
        assert_eq!(stop_within(&[target], true, LONG), [Outcome::Stopped]);
        assert!(!script.is_running());
    }

    #[test]
    fn stops_a_paused_process() {
        let mut script = Script::start("echo ready; exec sleep 60");
        let (pid, start) = script.target();
        assert!(Process::open(pid, start).unwrap().signal(libc::SIGSTOP));
        let paused = || {
            let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
            stat.contains(") T ")
        };
        while !paused() {
            std::thread::yield_now();
        }
        assert_eq!(
            stop_within(&[(pid, start)], false, LONG),
            [Outcome::Stopped]
        );
        assert!(!script.is_running());
    }

    #[test]
    fn signals_a_process_only_once() {
        let mut script = Script::start("trap '' TERM; echo ready; while :; do sleep 0.05; done");
        let (pid, start) = script.target();
        let mut process = Process::open(pid, start).unwrap();
        process.signal_once(libc::SIGTERM);
        process.signal_once(libc::SIGKILL);
        wait_for_exit(vec![&mut process], Instant::now() + SHORT);
        assert!(!process.exited && script.is_running());
    }

    #[test]
    fn leaves_a_reused_pid_alone() {
        let mut script = Script::start("echo ready; exec sleep 60");
        let (pid, start) = script.target();
        assert_eq!(
            stop_within(&[(pid, start + 1)], true, SHORT),
            [Outcome::Gone]
        );
        assert!(script.is_running());
        let outcomes = stop_within(&[(i32::MAX as u32, 1), (pid, start)], false, LONG);
        assert_eq!(outcomes, [Outcome::Gone, Outcome::Stopped]);
    }

    #[test]
    fn refuses_other_users_and_itself() {
        assert_eq!(Process::open(1, target(1).1).err(), Some(Outcome::Denied));
        let mut opened = HashMap::new();
        let (pid, start) = target(std::process::id());
        let tree = open_tree(pid, start, &process::all(), &mut opened);
        assert_eq!(tree, Err(Outcome::Denied));
        assert!(opened.is_empty());
    }

    #[test]
    fn refuses_the_desktop_even_by_force() {
        let mut script = Script::start("echo ready; exec bash -c 'exec -a gnome-session sleep 60'");
        let target = script.target();
        while !is_desktop(target.0) {
            std::thread::yield_now();
        }
        assert_eq!(stop_within(&[target], true, SHORT), [Outcome::Denied]);
        assert!(script.is_running());
    }

    #[test]
    fn descendants_are_parents_first_and_survive_loops() {
        let stat = |parent| Stat {
            comm: String::new(),
            parent,
            cpu: 0,
            start: 0,
            resident_pages: 0,
            arguments_range: (0, 0),
        };
        let running = [(10, 1), (11, 10), (12, 11), (20, 1)];
        let running = running.map(|(pid, parent)| (pid, stat(parent))).into();
        assert_eq!(descendants(10, &running), [10, 11, 12]);
        let looped = [(10, 11), (11, 10)]
            .map(|(pid, parent)| (pid, stat(parent)))
            .into();
        assert_eq!(descendants(10, &looped), [10, 11, 10]);
    }
}
