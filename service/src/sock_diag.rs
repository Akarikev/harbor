use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

const SOCK_DIAG_BY_FAMILY: u16 = 20;
const TCP_LISTEN: u32 = 10;
const EXT_TCLASS: u8 = 1 << 5;
const INET_DIAG_CGROUP_ID: u16 = 21;

const HEADER: usize = 16;
const REQUEST: usize = HEADER + 56;
const DIAG_MSG: usize = 72;
const BUFFER: usize = 32 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct Socket {
    pub port: u16,
    pub address: IpAddr,
    pub uid: u32,
    pub inode: u32,
    pub cgroup: u64,
}

#[derive(Default)]
pub struct SockDiag {
    connection: Option<OwnedFd>,
    buffer: Vec<u8>,
}

impl SockDiag {
    pub fn listening(&mut self) -> io::Result<Vec<Socket>> {
        let connection = match self.connection.take() {
            Some(connection) => connection,
            None => connect()?,
        };
        self.buffer.resize(BUFFER, 0);
        let mut sockets = Vec::new();
        for family in [libc::AF_INET, libc::AF_INET6] {
            request(&connection, family as u8)?;
            while !parse(receive(&connection, &mut self.buffer)?, &mut sockets)? {}
        }
        self.connection = Some(connection);
        Ok(sockets)
    }
}

fn connect() -> io::Result<OwnedFd> {
    let kind = libc::SOCK_RAW | libc::SOCK_CLOEXEC;
    let fd = unsafe { libc::socket(libc::AF_NETLINK, kind, libc::NETLINK_SOCK_DIAG) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn request(connection: &OwnedFd, family: u8) -> io::Result<()> {
    let mut request = [0u8; REQUEST];
    request[0..4].copy_from_slice(&(REQUEST as u32).to_ne_bytes());
    request[4..6].copy_from_slice(&SOCK_DIAG_BY_FAMILY.to_ne_bytes());
    let flags = (libc::NLM_F_REQUEST | libc::NLM_F_DUMP) as u16;
    request[6..8].copy_from_slice(&flags.to_ne_bytes());
    request[HEADER] = family;
    request[HEADER + 1] = libc::IPPROTO_TCP as u8;
    request[HEADER + 2] = EXT_TCLASS;
    request[HEADER + 4..HEADER + 8].copy_from_slice(&(1u32 << TCP_LISTEN).to_ne_bytes());
    let fd = connection.as_raw_fd();
    let sent = unsafe { libc::send(fd, request.as_ptr().cast(), REQUEST, 0) };
    if sent < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn receive<'a>(connection: &OwnedFd, buffer: &'a mut [u8]) -> io::Result<&'a [u8]> {
    let fd = connection.as_raw_fd();
    let start = buffer.as_mut_ptr().cast();
    let length = loop {
        let length = unsafe { libc::recv(fd, start, buffer.len(), libc::MSG_TRUNC) };
        if length >= 0 {
            break length as usize;
        }
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
    };
    let reply = buffer.get(..length);
    reply.ok_or_else(|| invalid("sock_diag reply was cut off"))
}

fn parse(mut reply: &[u8], sockets: &mut Vec<Socket>) -> io::Result<bool> {
    if reply.is_empty() {
        return Err(invalid("empty sock_diag reply"));
    }
    while !reply.is_empty() {
        let length = u32::from_ne_bytes(field(reply, 0)?) as usize;
        if length < HEADER {
            return Err(invalid("bad sock_diag message length"));
        }
        let message = reply
            .get(..length)
            .ok_or_else(|| invalid("short sock_diag message"))?;
        let body = &message[HEADER..];
        match u16::from_ne_bytes(field(message, 4)?) {
            SOCK_DIAG_BY_FAMILY => sockets.push(socket(body)?),
            kind if kind == libc::NLMSG_DONE as u16 || kind == libc::NLMSG_ERROR as u16 => {
                let code = i32::from_ne_bytes(field(body, 0)?);
                if code < 0 {
                    return Err(io::Error::from_raw_os_error(-code));
                }
                return Ok(true);
            }
            _ => {}
        }
        reply = reply.get(align(length)..).unwrap_or_default();
    }
    Ok(false)
}

fn socket(body: &[u8]) -> io::Result<Socket> {
    let fixed: [u8; DIAG_MSG] = field(body, 0)?;
    let address = if fixed[0] == libc::AF_INET as u8 {
        IpAddr::V4(Ipv4Addr::from(field::<4>(&fixed, 8)?))
    } else {
        IpAddr::V6(Ipv6Addr::from(field::<16>(&fixed, 8)?)).to_canonical()
    };

    let mut cgroup = 0;
    let mut attributes = &body[DIAG_MSG..];
    while attributes.len() >= 4 {
        let length = u16::from_ne_bytes(field(attributes, 0)?) as usize;
        if length < 4 {
            return Err(invalid("bad attribute length"));
        }
        let value = attributes
            .get(4..length)
            .ok_or_else(|| invalid("short attribute"))?;
        if u16::from_ne_bytes(field(attributes, 2)?) == INET_DIAG_CGROUP_ID {
            cgroup = u64::from_ne_bytes(value.try_into().map_err(|_| invalid("bad cgroup ID"))?);
        }
        attributes = attributes.get(align(length)..).unwrap_or_default();
    }

    Ok(Socket {
        port: u16::from_be_bytes(field(&fixed, 4)?),
        address,
        uid: u32::from_ne_bytes(field(&fixed, 64)?),
        inode: u32::from_ne_bytes(field(&fixed, 68)?),
        cgroup,
    })
}

fn align(length: usize) -> usize {
    (length + 3) & !3
}

fn field<const SIZE: usize>(bytes: &[u8], at: usize) -> io::Result<[u8; SIZE]> {
    let field = bytes.get(at..).and_then(|rest| rest.first_chunk());
    field.copied().ok_or_else(|| invalid("short netlink field"))
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(kind: u16, body: &[u8]) -> Vec<u8> {
        let mut bytes = ((HEADER + body.len()) as u32).to_ne_bytes().to_vec();
        bytes.extend(kind.to_ne_bytes());
        bytes.extend([0; 10]);
        bytes.extend(body);
        bytes
    }

    fn body() -> Vec<u8> {
        let mut body = vec![0u8; DIAG_MSG];
        body[0] = libc::AF_INET as u8;
        body[4..6].copy_from_slice(&3000u16.to_be_bytes());
        body[8..12].copy_from_slice(&[127, 0, 0, 1]);
        body[64..68].copy_from_slice(&1000u32.to_ne_bytes());
        body[68..72].copy_from_slice(&42u32.to_ne_bytes());
        body.extend([5, 0, 6, 0, 9, 0, 0, 0]);
        body.extend(12u16.to_ne_bytes());
        body.extend(INET_DIAG_CGROUP_ID.to_ne_bytes());
        body.extend(777u64.to_ne_bytes());
        body
    }

    #[test]
    fn reads_a_socket_and_the_end() {
        let mut reply = message(SOCK_DIAG_BY_FAMILY, &body());
        let mut sockets = Vec::new();
        assert!(!parse(&reply, &mut sockets).unwrap());
        assert_eq!(
            sockets,
            [Socket {
                port: 3000,
                address: "127.0.0.1".parse().unwrap(),
                uid: 1000,
                inode: 42,
                cgroup: 777,
            }]
        );
        reply.extend(message(libc::NLMSG_DONE as u16, &[0; 4]));
        assert!(parse(&reply, &mut sockets).unwrap());
    }

    #[test]
    fn reports_kernel_errors() {
        let reply = message(libc::NLMSG_ERROR as u16, &(-libc::ENOENT).to_ne_bytes());
        let error = parse(&reply, &mut Vec::new()).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(libc::ENOENT));
    }

    #[test]
    fn rejects_every_cut_off_reply() {
        let reply = message(SOCK_DIAG_BY_FAMILY, &body());
        for length in 0..reply.len() {
            assert!(
                parse(&reply[..length], &mut Vec::new()).is_err(),
                "{length}"
            );
        }
    }
}
