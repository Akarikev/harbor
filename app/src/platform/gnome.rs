use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use iced::futures::StreamExt;
use zbus::fdo::DBusProxy;
use zbus::{Connection, Variant};

use super::instance;

const EXTENSION: &str = "harbor@io.harbor.app";
const SHELL: &str = "org.gnome.Shell";
const SETTINGS: [&str; 2] = ["org.gnome.shell", "enabled-extensions"];
const LOADING: Duration = Duration::from_secs(5);

pub async fn is_running(bus: &Connection) -> bool {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    desktop.split(':').any(|name| name == "GNOME") && has_owner(bus, SHELL).await
}

pub async fn open(bus: &Connection) {
    if instance::activate(bus).await.is_ok() {
        return;
    }
    let result = if !is_installed() {
        notify(bus, "Install the Harbor package to use it on GNOME").await
    } else if enable(bus).await {
        open_when_loaded(bus).await
    } else if enable_at_login() {
        notify(bus, "Log out and back in, and Harbor is in the top bar").await
    } else {
        notify(bus, "Turn on Harbor in the Extensions app").await
    };
    if let Err(error) = result {
        eprintln!("Could not open Harbor: {error}");
    }
}

async fn has_owner(bus: &Connection, name: &'static str) -> bool {
    let Ok(proxy) = DBusProxy::new(bus).await else {
        return false;
    };
    let name = name.try_into().expect("a valid name");
    proxy.name_has_owner(name).await.unwrap_or(false)
}

fn is_installed() -> bool {
    let set = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    let shared = set("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let own = set("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".local/share")));
    own.into_iter()
        .chain(std::env::split_paths(&shared))
        .any(|directory| {
            directory
                .join("gnome-shell/extensions")
                .join(EXTENSION)
                .is_dir()
        })
}

async fn enable(bus: &Connection) -> bool {
    let reply = bus
        .call_method(
            Some(SHELL),
            "/org/gnome/Shell",
            Some("org.gnome.Shell.Extensions"),
            "EnableExtension",
            &EXTENSION,
        )
        .await;
    reply.is_ok_and(|reply| reply.body().deserialize().unwrap_or(false))
}

async fn open_when_loaded(bus: &Connection) -> zbus::Result<()> {
    let proxy = DBusProxy::new(bus).await?;
    let mut owners = proxy
        .receive_name_owner_changed_with_args(&[(0, instance::NAME)])
        .await?;
    if !has_owner(bus, instance::NAME).await {
        let runtime = zruntime::SharedRuntime::running().expect("runs inside block_on");
        let _ = runtime.timeout(LOADING, owners.next()).await;
    }
    instance::activate(bus).await
}

fn enable_at_login() -> bool {
    let settings = |arguments: &[&str]| {
        let output = Command::new("gsettings").args(arguments).output().ok()?;
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        output.status.success().then_some(text)
    };
    let Some(enabled) = settings(&["get", SETTINGS[0], SETTINGS[1]]) else {
        return false;
    };
    with_extension(&enabled)
        .is_none_or(|list| settings(&["set", SETTINGS[0], SETTINGS[1], &list]).is_some())
}

fn with_extension(enabled: &str) -> Option<String> {
    let extension = format!("'{EXTENSION}'");
    if enabled.contains(&extension) {
        return None;
    }
    let others = enabled.trim_start_matches("@as ").trim_matches(['[', ']']);
    let separator = if others.is_empty() { "" } else { ", " };
    Some(format!("[{others}{separator}{extension}]"))
}

async fn notify(bus: &Connection, message: &str) -> zbus::Result<()> {
    let name = "org.freedesktop.Notifications";
    let actions: [&str; 0] = [];
    let hints = HashMap::<&str, Variant>::new();
    let arguments = (
        "Harbor",
        0u32,
        "harbor",
        "Harbor",
        message,
        actions.as_slice(),
        hints,
        -1i32,
    );
    bus.call_method(
        Some(name),
        "/org/freedesktop/Notifications",
        Some(name),
        "Notify",
        &arguments,
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::with_extension;

    #[test]
    fn adds_the_extension_once() {
        let harbor = "'harbor@io.harbor.app'";
        assert_eq!(with_extension("@as []"), Some(format!("[{harbor}]")));
        assert_eq!(
            with_extension("['a@b']"),
            Some(format!("['a@b', {harbor}]"))
        );
        assert_eq!(with_extension(&format!("['a@b', {harbor}]")), None);
    }
}
