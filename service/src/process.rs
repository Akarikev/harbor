use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::fs;
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::{FileExt, MetadataExt};

const MAX_COMMAND: usize = 16 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct Stat {
    pub comm: String,
    pub parent: u32,
    pub cpu: u64,
    pub start: u64,
    pub resident_pages: u64,
    pub arguments_range: (u64, u64),
}

pub struct Process {
    directory: OwnedFd,
    stat: fs::File,
}

impl Process {
    pub fn open(pid: u32) -> Option<Self> {
        let directory = fs::File::open(format!("/proc/{pid}")).ok()?.into();
        let stat = open_at(&directory, c"stat")?;
        Some(Self { directory, stat })
    }

    pub fn stat(&self) -> Option<Stat> {
        let mut bytes = [0; 2048];
        let length = self.stat.read_at(&mut bytes, 0).ok()?;
        parse_stat(&String::from_utf8_lossy(&bytes[..length]))
    }

    pub fn arguments(&self) -> Vec<String> {
        let mut bytes = [0; MAX_COMMAND];
        let length = open_at(&self.directory, c"cmdline")
            .and_then(|mut file| file.read(&mut bytes).ok())
            .unwrap_or(0);
        let text = String::from_utf8_lossy(&bytes[..length]);
        let text = text.trim_end_matches('\0');
        if text.is_empty() {
            return Vec::new();
        }
        text.split('\0').map(str::to_owned).collect()
    }

    pub fn working_directory(&self) -> String {
        self.path(c"cwd")
    }

    pub fn executable(&self) -> String {
        self.path(c"exe")
    }

    pub fn cgroup(&self) -> String {
        let mut text = String::new();
        if let Some(mut file) = open_at(&self.directory, c"cgroup") {
            let _ = file.read_to_string(&mut text);
        }
        text
    }

    fn path(&self, link: &CStr) -> String {
        let mut target = [0; libc::PATH_MAX as usize];
        let target = link_at(&self.directory, link, &mut target);
        String::from_utf8_lossy(target.unwrap_or_default()).into_owned()
    }

    pub fn holds(&self, fd: u32, inode: u32) -> bool {
        let link = CString::new(format!("fd/{fd}")).expect("no NUL");
        let mut target = [0; 64];
        link_at(&self.directory, &link, &mut target).and_then(socket_inode) == Some(inode)
    }
}

fn open_at(directory: &OwnedFd, file: &CStr) -> Option<fs::File> {
    let flags = libc::O_RDONLY | libc::O_CLOEXEC;
    let fd = unsafe { libc::openat(directory.as_raw_fd(), file.as_ptr(), flags) };
    (fd >= 0).then(|| unsafe { fs::File::from_raw_fd(fd) })
}

fn link_at<'a>(directory: &OwnedFd, link: &CStr, target: &'a mut [u8]) -> Option<&'a [u8]> {
    let length = unsafe {
        libc::readlinkat(
            directory.as_raw_fd(),
            link.as_ptr(),
            target.as_mut_ptr().cast(),
            target.len(),
        )
    };
    target.get(..usize::try_from(length).ok()?)
}

pub fn socket_inode(target: &[u8]) -> Option<u32> {
    let inode = str::from_utf8(target).ok()?.strip_prefix("socket:[")?;
    inode.strip_suffix(']')?.parse().ok()
}

fn read(pid: u32, file: &str) -> Option<String> {
    let mut bytes = [0; 4096];
    let mut file = fs::File::open(format!("/proc/{pid}/{file}")).ok()?;
    let length = file.read(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes[..length]).into_owned())
}

pub fn stat(pid: u32) -> Option<Stat> {
    parse_stat(&read(pid, "stat")?)
}

pub fn all() -> HashMap<u32, Stat> {
    pids().filter_map(|pid| Some((pid, stat(pid)?))).collect()
}

pub fn pids() -> impl Iterator<Item = u32> {
    let entries = fs::read_dir("/proc").into_iter().flatten().flatten();
    entries.filter_map(|entry| number(&entry))
}

pub fn runs_as(pid: u32, user: u32) -> bool {
    let status = read(pid, "status").unwrap_or_default();
    let uids = status.lines().find_map(|line| line.strip_prefix("Uid:"));
    uids.is_some_and(|uids| {
        let mut uids = uids.split_ascii_whitespace().peekable();
        uids.peek().is_some() && uids.all(|uid| uid.parse() == Ok(user))
    })
}

fn parse_stat(text: &str) -> Option<Stat> {
    let (before, after) = text.rsplit_once(')')?;
    let comm = before.split_once('(')?.1.to_owned();
    let fields: Vec<&str> = after.split_ascii_whitespace().collect();
    let number = |field: usize| fields.get(field - 3)?.parse::<u64>().ok();
    Some(Stat {
        comm,
        parent: number(4)? as u32,
        cpu: number(14)? + number(15)?,
        start: number(22)?,
        resident_pages: number(24)?,
        arguments_range: (number(48)?, number(49)?),
    })
}

pub fn uid(pid: u32) -> Option<u32> {
    Some(fs::metadata(format!("/proc/{pid}")).ok()?.uid())
}

pub fn number(entry: &fs::DirEntry) -> Option<u32> {
    entry.file_name().to_str()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_stat_line_with_brackets_in_the_name() {
        let line = "77 (a) b (c)) S 5 77 77 0 -1 0 0 0 0 0 30 12 0 0 20 0 1 0 9000 1000 250 0 1 1 0 0 0 0 0 0 0 0 0 0 17 0 0 0 0 0 0 0 0 0 700 750 0 0 0";
        let expected = Stat {
            comm: "a) b (c)".into(),
            parent: 5,
            cpu: 42,
            start: 9000,
            resident_pages: 250,
            arguments_range: (700, 750),
        };
        assert_eq!(parse_stat(line), Some(expected));
        assert_eq!(parse_stat("77 (cut) S 5"), None);
    }
}
