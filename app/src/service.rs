use std::path::Path;
use std::process::Command;
use std::thread;

use harbor_service::{Listing, NAME, Outcomes, PATH, Process};
use iced::futures::StreamExt;
use iced::futures::channel::oneshot;
use iced::futures::future::{self, Either};
use serde::Serialize;
use zbus::fdo::{self, DBusProxy};
use zbus::zvariant::DynamicType;
use zbus::{Connection, Message};

use crate::platform::bundle;

#[derive(Clone, Debug)]
pub enum Failure {
    Missing,
    Unreadable,
}

impl From<zbus::Error> for Failure {
    fn from(error: zbus::Error) -> Self {
        match error {
            zbus::Error::FDO(error) if matches!(*error, fdo::Error::ServiceUnknown(_)) => {
                Self::Missing
            }
            _ => Self::Unreadable,
        }
    }
}

pub async fn list(bus: Connection) -> Result<Listing, Failure> {
    let reply = call(&bus, "List", &()).await?;
    Ok(reply.body().deserialize()?)
}

pub async fn kill(
    bus: Connection,
    processes: Vec<Process>,
    force: bool,
) -> Result<Outcomes, Failure> {
    let reply = call(&bus, "Kill", &(processes, force)).await?;
    Ok(reply.body().deserialize()?)
}

async fn call<Arguments>(
    bus: &Connection,
    method: &str,
    arguments: &Arguments,
) -> Result<Message, Failure>
where
    Arguments: Serialize + DynamicType,
{
    let send = || bus.call_method(Some(NAME), PATH, Some(NAME), method, arguments);
    match (send().await.map_err(Failure::from), bundle::service()) {
        (Err(Failure::Missing), Some(program)) => {
            start(bus, &program).await?;
            Ok(send().await?)
        }
        (reply, _) => reply,
    }
}

async fn start(bus: &Connection, program: &Path) -> Result<(), Failure> {
    let proxy = DBusProxy::new(bus).await?;
    let mut owners = proxy
        .receive_name_owner_changed_with_args(&[(0, NAME)])
        .await?;
    let mut service = Command::new(program).spawn().map_err(|error| {
        eprintln!("Could not start {}: {error}", program.display());
        Failure::Missing
    })?;
    let (ended, end) = oneshot::channel();
    thread::spawn(move || {
        let _ = ended.send(service.wait());
    });
    match future::select(owners.next(), end).await {
        Either::Left(_) => Ok(()),
        Either::Right(_) => Err(Failure::Missing),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_a_missing_service_from_a_failing_one() {
        let failure = |error: fdo::Error| Failure::from(zbus::Error::from(error));
        let missing = failure(fdo::Error::ServiceUnknown(String::new()));
        assert!(matches!(missing, Failure::Missing));
        let failing = failure(fdo::Error::Failed(String::new()));
        assert!(matches!(failing, Failure::Unreadable));
    }
}
