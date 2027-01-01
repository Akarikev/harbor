use std::collections::HashMap;

use iced::futures::channel::mpsc;
use zbus::fdo::RequestNameFlags;
use zbus::{Connection, Variant, connection, interface};

use super::gnome;

pub const NAME: &str = "io.harbor.app";
const PATH: &str = "/io/harbor/app";
const APPLICATION: &str = "org.freedesktop.Application";

pub struct Instance {
    pub bus: Option<Connection>,
    pub shown: mpsc::UnboundedReceiver<()>,
}

struct Application(mpsc::UnboundedSender<()>);

#[interface(name = "org.freedesktop.Application")]
impl Application {
    fn activate(&self, _platform_data: HashMap<String, Variant<'_>>) {
        let _ = self.0.unbounded_send(());
    }
}

pub async fn claim(hidden: bool) -> Option<Instance> {
    let (sender, shown) = mpsc::unbounded();
    let bus = match connect(Application(sender)).await {
        Ok(bus) => bus,
        Err(error) => {
            eprintln!("Could not reach the session bus: {error}");
            return Some(Instance { bus: None, shown });
        }
    };
    if gnome::is_running(&bus).await {
        if !hidden {
            gnome::open(&bus).await;
        }
        return None;
    }
    let flags = RequestNameFlags::DO_NOT_QUEUE;
    match bus.request_name_with_flags(NAME, flags).await {
        Err(zbus::Error::NameTaken) => {
            if !hidden && let Err(error) = activate(&bus).await {
                eprintln!("Could not show the running Harbor: {error}");
            }
            return None;
        }
        Err(error) => eprintln!("Could not claim {NAME}: {error}"),
        Ok(_) => {}
    }
    let bus = Some(bus);
    Some(Instance { bus, shown })
}

async fn connect(application: Application) -> zbus::Result<Connection> {
    connection::Builder::session()
        .serve_at(PATH, application)
        .build()
        .await
}

pub async fn activate(bus: &Connection) -> zbus::Result<()> {
    let platform_data = HashMap::<&str, Variant>::new();
    bus.call_method(
        Some(NAME),
        PATH,
        Some(APPLICATION),
        "Activate",
        &platform_data,
    )
    .await?;
    Ok(())
}
