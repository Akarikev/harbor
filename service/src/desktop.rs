use crate::process::Process;

const SESSION: &str = "session.slice";
const PROGRAMS: [&str; 17] = [
    "cinnamon",
    "cosmic-comp",
    "cosmic-session",
    "dbus-",
    "gdm-",
    "gnome-keyring",
    "gnome-session",
    "hyprland",
    "kwalletd",
    "niri",
    "startplasma",
    "sway",
    "systemd",
    "xfce4-session",
    "xfwm4",
    "xorg",
    "xwayland",
];

pub fn runs(process: &Process, comm: &str, arguments: &[String]) -> bool {
    let started_as = arguments.first().map_or("", String::as_str);
    is_in_session(&process.cgroup()) || is_part([comm, started_as, &process.executable()])
}

fn is_in_session(cgroup: &str) -> bool {
    cgroup.trim_end().split('/').any(|part| part == SESSION)
}

fn is_part(names: [&str; 3]) -> bool {
    names.into_iter().any(|name| {
        let name = name.rsplit('/').next().unwrap_or(name).to_lowercase();
        PROGRAMS.iter().any(|program| name.starts_with(program))
    })
}

#[cfg(test)]
mod tests {
    use super::{is_in_session, is_part};

    #[test]
    fn knows_the_desktop_by_its_group() {
        let user = "0::/user.slice/user-1000.slice/user@1000.service";
        let is_desktop = |group: &str| is_in_session(&format!("{user}/{group}\n"));
        assert!(is_desktop("session.slice/org.gnome.Shell@ubuntu.service"));
        assert!(is_desktop("session.slice/pipewire.service"));
        assert!(!is_desktop(
            "app.slice/app-org.gnome.Terminal.slice/vte-spawn-1.scope"
        ));
        assert!(!is_desktop("app.slice/my-session.slice-server.service"));
        assert!(!is_in_session(
            "0::/user.slice/user-1000.slice/session-2.scope\n"
        ));
        assert!(!is_in_session(""));
    }

    #[test]
    fn knows_the_rest_by_any_of_its_names() {
        for names in [
            ["gnome-keyring-d", "/usr/bin/gnome-keyring-daemon", ""],
            ["Hyprland", "", "/usr/bin/Hyprland"],
            ["cinnamon", "cinnamon --replace", "/usr/bin/cinnamon"],
            ["Xwayland", "/usr/bin/Xwayland", ""],
        ] {
            assert!(is_part(names), "{names:?}");
        }
    }

    #[test]
    fn leaves_development_servers_stoppable() {
        for names in [
            ["node", "node", "/usr/bin/node"],
            [
                "issue-tracker-a",
                "./issue-tracker-api",
                "/srv/issue-tracker-api",
            ],
            [
                "python3",
                "/usr/bin/python3",
                "/home/me/gnome-session/bin/python3",
            ],
            ["cosmic-term", "cosmic-term", "/usr/bin/cosmic-term"],
            ["next-server (v1", "next-server (v15.1.0)", "/usr/bin/node"],
        ] {
            assert!(!is_part(names), "{names:?}");
        }
    }
}
