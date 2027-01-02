use std::time::Duration;

use iced::futures::{SinkExt, Stream};
use ksni::menu::StandardItem;
use ksni::{MenuItem, TrayMethods};
use tokio::sync::mpsc;

use super::bundle;
use crate::app::Message;

struct Tray(mpsc::UnboundedSender<Message>);

impl Tray {
    fn send(&self, message: Message) {
        let _ = self.0.send(message);
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "harbor".into()
    }

    fn title(&self) -> String {
        "Harbor".into()
    }

    fn icon_name(&self) -> String {
        "harbor-symbolic".into()
    }

    fn icon_theme_path(&self) -> String {
        bundle::icons().map_or_else(String::new, |path| path.display().to_string())
    }

    fn activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
        self.send(Message::Toggle);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let item = |label: &str, message: Message| {
            StandardItem {
                label: label.into(),
                activate: Box::new(move |tray: &mut Self, _token| tray.send(message.clone())),
                ..Default::default()
            }
            .into()
        };
        vec![
            item("Show Harbor", Message::Show),
            item("Quit", Message::Quit),
        ]
    }
}

pub fn events() -> impl Stream<Item = Message> {
    iced::stream::channel(
        8,
        async |mut output: iced::futures::channel::mpsc::Sender<Message>| {
            let (sender, mut receiver) = mpsc::unbounded_channel();
            let tray = Tray(sender)
                .assume_sni_available(true)
                .xdg_token_timeout(Duration::ZERO);
            let _tray = match tray.spawn().await {
                Ok(tray) => tray,
                Err(error) => {
                    eprintln!("Could not add the tray icon: {error}");
                    let _ = output.send(Message::Toggle).await;
                    return;
                }
            };
            while let Some(message) = receiver.recv().await {
                if output.send(message).await.is_err() {
                    return;
                }
            }
        },
    )
}
