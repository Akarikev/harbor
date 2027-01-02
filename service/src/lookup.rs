use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::DirEntryExt;
use std::path::{Path, PathBuf};

use crate::process::{self, Stat, number, socket_inode, stat, uid};

const CGROUPS: &str = "/sys/fs/cgroup";

pub fn holders(
    user: u32,
    mut wanted: HashSet<u32>,
    likely: &HashSet<u32>,
) -> HashMap<u32, (u32, u32)> {
    let mut pids: Vec<u32> = process::pids().collect();
    pids.sort_unstable_by_key(|pid| (!likely.contains(pid), Reverse(*pid)));

    let mut found = HashMap::new();
    for pid in pids {
        if wanted.is_empty() {
            break;
        }
        if uid(pid) != Some(user) {
            continue;
        }
        for (fd, inode) in open_sockets(pid) {
            if wanted.remove(&inode) {
                found.insert(inode, topmost_holder(pid, fd, inode));
            }
        }
    }
    found
}

fn topmost_holder(mut pid: u32, mut fd: u32, inode: u32) -> (u32, u32) {
    while let Some(parent) = stat(pid).map(|stat| stat.parent)
        && let Some((parent_fd, _)) = open_sockets(parent).find(|(_, held)| *held == inode)
    {
        (pid, fd) = (parent, parent_fd);
    }
    (pid, fd)
}

fn open_sockets(pid: u32) -> impl Iterator<Item = (u32, u32)> {
    let descriptors = fs::read_dir(format!("/proc/{pid}/fd"));
    descriptors
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|descriptor| {
            let target = fs::read_link(descriptor.path()).ok()?;
            let inode = socket_inode(target.as_os_str().as_bytes())?;
            Some((number(&descriptor)?, inode))
        })
}

pub fn cgroups() -> HashMap<u64, PathBuf> {
    let mut found = HashMap::new();
    let mut pending = vec![PathBuf::from(CGROUPS)];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                found.insert(entry.ino(), entry.path());
                pending.push(entry.path());
            }
        }
    }
    found
}

pub fn members(cgroup: &Path) -> Vec<u32> {
    let text = fs::read_to_string(cgroup.join("cgroup.procs")).unwrap_or_default();
    text.lines().filter_map(|line| line.parse().ok()).collect()
}

pub fn in_cgroup(cgroup: &Path, socket_uid: u32, caller: u32) -> Option<u32> {
    let processes: Vec<(u32, u32)> = members(cgroup)
        .into_iter()
        .filter_map(|pid| Some((pid, uid(pid)?)))
        .collect();
    let owned = |test: &dyn Fn(u32) -> bool| -> Vec<u32> {
        let matching = processes.iter().filter(|(_, uid)| test(*uid));
        matching.map(|(pid, _)| *pid).collect()
    };
    topmost(&owned(&|uid| uid == socket_uid), stat)
        .or_else(|| topmost(&owned(&|uid| uid != caller), stat))
}

fn topmost(pids: &[u32], stat: impl Fn(u32) -> Option<Stat>) -> Option<u32> {
    let below_another = |first: &Stat| {
        let mut parent = first.parent;
        while parent != 0 {
            if pids.contains(&parent) {
                return true;
            }
            parent = stat(parent).map_or(0, |stat| stat.parent);
        }
        false
    };
    pids.iter()
        .filter_map(|&pid| Some((pid, stat(pid)?)))
        .filter(|(_, stat)| !below_another(stat))
        .min_by_key(|(pid, stat)| (stat.start, *pid))
        .map(|(pid, _)| pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topmost_skips_descendants_and_prefers_the_oldest() {
        let stat = |pid| {
            let (parent, start) = match pid {
                10 => (1, 100),
                11 => (10, 200),
                12 => (11, 300),
                20 => (1, 50),
                1 => (0, 0),
                _ => return None,
            };
            let comm = String::new();
            Some(Stat {
                comm,
                parent,
                cpu: 0,
                start,
                resident_pages: 0,
                arguments_range: (0, 0),
            })
        };
        assert_eq!(topmost(&[12, 10], stat), Some(10));
        assert_eq!(topmost(&[12, 11], stat), Some(11));
        assert_eq!(topmost(&[12, 10, 20], stat), Some(20));
        assert_eq!(topmost(&[99], stat), None);
        assert_eq!(topmost(&[], stat), None);
    }
}
