pub fn cpu(percent: f64) -> String {
    if percent < 0.0 {
        return String::new();
    }
    format!("{}%", percent.round())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Energy {
    Measuring,
    Low,
    Medium,
    High,
}

pub fn energy(percent: f64) -> Energy {
    match percent {
        ..0.0 => Energy::Measuring,
        ..5.0 => Energy::Low,
        ..20.0 => Energy::Medium,
        _ => Energy::High,
    }
}

pub fn memory(bytes: u64) -> String {
    let megabytes = (bytes as f64 / 1e6).round();
    if megabytes < 1000.0 {
        format!("{megabytes} MB")
    } else {
        format!("{:.1} GB", bytes as f64 / 1e9)
    }
}

pub fn path(directory: &str, home: &str) -> String {
    match directory.strip_prefix(home) {
        Some("") => "~".into(),
        Some(rest) if rest.starts_with('/') => format!("~{rest}"),
        _ => directory.into(),
    }
}

pub fn duration(seconds: u64) -> String {
    let minutes = seconds / 60;
    let hours = minutes / 60;
    match (hours, minutes) {
        (_, 0) => format!("{seconds}s"),
        (0, _) => format!("{minutes}m"),
        (24.., _) => format!("{}d", hours / 24),
        _ if minutes % 60 == 0 => format!("{hours}h"),
        _ => format!("{hours}h {}m", minutes % 60),
    }
}

pub fn address(addresses: &[String], port: u16) -> String {
    let mut shown: Vec<String> = Vec::new();
    for host in addresses {
        let address = match host.as_str() {
            host if host == "::1" || host.starts_with("127.") => format!("localhost:{port}"),
            host if host.contains(':') => format!("[{host}]:{port}"),
            host => format!("{host}:{port}"),
        };
        if !shown.contains(&address) {
            shown.push(address);
        }
    }
    shown.join(", ")
}

pub fn command(text: &str, home: &str) -> String {
    text.split(' ')
        .map(|word| path(word, home))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_usage() {
        assert_eq!(cpu(-1.0), "");
        assert_eq!(cpu(3.4), "3%");
        assert_eq!(memory(184_000_000), "184 MB");
        assert_eq!(memory(1_250_000_000), "1.2 GB");
    }

    #[test]
    fn grades_energy() {
        for (percent, level) in [
            (-1.0, Energy::Measuring),
            (0.0, Energy::Low),
            (4.0, Energy::Low),
            (5.0, Energy::Medium),
            (19.0, Energy::Medium),
            (20.0, Energy::High),
        ] {
            assert_eq!(energy(percent), level);
        }
    }

    #[test]
    fn formats_details() {
        for (seconds, shown) in [
            (45, "45s"),
            (35 * 60, "35m"),
            (7200, "2h"),
            (8040, "2h 14m"),
            (3 * 86400 + 5, "3d"),
        ] {
            assert_eq!(duration(seconds), shown);
        }
        let hosts = |hosts: &[&str]| {
            hosts
                .iter()
                .map(|host| host.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(address(&hosts(&["127.0.0.1", "::1"]), 80), "localhost:80");
        assert_eq!(
            address(&hosts(&["0.0.0.0", "::"]), 80),
            "0.0.0.0:80, [::]:80"
        );
        assert_eq!(command("node /home/me/a", "/home/me"), "node ~/a");
    }

    #[test]
    fn shortens_only_the_home_folder() {
        assert_eq!(path("/home/a", "/home/a"), "~");
        assert_eq!(path("/home/a/code", "/home/a"), "~/code");
        assert_eq!(path("/home/ab", "/home/a"), "/home/ab");
        assert_eq!(path("", "/home/a"), "");
    }
}
