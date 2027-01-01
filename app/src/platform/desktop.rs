use std::collections::HashMap;
use std::io;
use std::process::{Child, Command, Stdio};

use serde::Serialize;
use zbus::zvariant::DynamicType;
use zbus::{Connection, Message, OwnedVariant, Variant};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const PREFERS_LIGHT: u32 = 2;
const STYLES: [&str; 8] = [
    "Regular",
    "Medium",
    "Bold",
    "Light",
    "Italic",
    "Semi-Bold",
    "Semibold",
    "Book",
];

#[derive(Clone, Debug, Default)]
pub struct Families {
    pub text: String,
    pub mono: String,
}

pub async fn families(bus: Option<&Connection>) -> Families {
    let text = Lookup::start(setting(bus, "font-name").await, "sans-serif");
    let mono = Lookup::start(setting(bus, "monospace-font-name").await, "monospace");
    Families {
        text: text.finish(),
        mono: mono.finish(),
    }
}

pub async fn open_uri(bus: Connection, uri: String) {
    let options = HashMap::<&str, Variant>::new();
    let arguments = ("", uri.as_str(), options);
    let opened = portal(
        &bus,
        "org.freedesktop.portal.OpenURI",
        "OpenURI",
        &arguments,
    );
    if let Err(error) = opened.await {
        eprintln!("Could not open {uri}: {error}");
    }
}

pub async fn prefers_light(bus: Connection) -> bool {
    let scheme = read(&bus, "org.freedesktop.appearance", "color-scheme").await;
    scheme.and_then(|value| u32::try_from(value).ok()) == Some(PREFERS_LIGHT)
}

pub async fn saves_power(bus: Connection) -> bool {
    let property = (
        "org.freedesktop.portal.PowerProfileMonitor",
        "power-saver-enabled",
    );
    let reply = portal(&bus, "org.freedesktop.DBus.Properties", "Get", &property).await;
    value(reply).and_then(|value| bool::try_from(value).ok()) == Some(true)
}

async fn setting(bus: Option<&Connection>, name: &str) -> String {
    let Some(bus) = bus else {
        return String::new();
    };
    read(bus, "org.gnome.desktop.interface", name)
        .await
        .and_then(|value| String::try_from(value).ok())
        .map(|description| family(&description))
        .unwrap_or_default()
}

async fn read(bus: &Connection, namespace: &str, name: &str) -> Option<OwnedVariant> {
    let setting = (namespace, name);
    value(portal(bus, "org.freedesktop.portal.Settings", "ReadOne", &setting).await)
}

async fn portal<Arguments>(
    bus: &Connection,
    interface: &str,
    method: &str,
    arguments: &Arguments,
) -> zbus::Result<Message>
where
    Arguments: Serialize + DynamicType,
{
    bus.call_method(
        Some(PORTAL),
        PORTAL_PATH,
        Some(interface),
        method,
        arguments,
    )
    .await
}

fn value(reply: zbus::Result<Message>) -> Option<OwnedVariant> {
    reply.ok()?.body().deserialize().ok()
}

struct Lookup {
    family: String,
    program: io::Result<Child>,
}

impl Lookup {
    fn start(family: String, generic: &str) -> Self {
        let escaped: String = family
            .chars()
            .flat_map(|letter| {
                [
                    matches!(letter, ':' | '-' | ',').then_some('\\'),
                    Some(letter),
                ]
            })
            .flatten()
            .collect();
        let pattern = if family.is_empty() {
            generic.into()
        } else {
            format!("{escaped},{generic}")
        };
        let program = Command::new("fc-match")
            .args(["-f", "%{family[0]}", &pattern])
            .stdout(Stdio::piped())
            .spawn();
        Self { family, program }
    }

    fn finish(self) -> String {
        match self.program.and_then(Child::wait_with_output) {
            Ok(output) => String::from_utf8_lossy(&output.stdout).into_owned(),
            Err(_) => self.family,
        }
    }
}

fn family(description: &str) -> String {
    let mut words: Vec<_> = description
        .split_whitespace()
        .filter(|word| !word.starts_with('@'))
        .collect();
    while words
        .last()
        .is_some_and(|word| word.parse::<f32>().is_ok() || STYLES.contains(word))
    {
        words.pop();
    }
    words.join(" ").trim_end_matches(',').into()
}

#[cfg(test)]
mod tests {
    use super::family;

    #[test]
    fn reads_the_family_from_a_font_setting() {
        assert_eq!(family("SF Pro 10 @opsz=17"), "SF Pro");
        assert_eq!(family("JetBrains Mono Medium 11"), "JetBrains Mono");
        assert_eq!(family("Cantarell, 11"), "Cantarell");
    }
}
