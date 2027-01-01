mod app;
mod format;
mod platform;
mod runtime;
mod service;
mod state;
mod ui;

use std::sync::Mutex;

use iced::{Color, theme};

use app::App;
use platform::instance;

fn main() -> iced::Result {
    let hidden = std::env::args().any(|argument| argument == "--hidden");
    let Some(instance) = zbus::block_on(instance::claim(hidden)) else {
        return Ok(());
    };
    let instance = Mutex::new(Some(instance));
    let boot = move || {
        let instance = instance.lock().expect("boots once").take();
        App::boot(instance.expect("boots once"), hidden)
    };
    iced::daemon(boot, App::update, App::view)
        .title(|_: &App, _| "Harbor".to_owned())
        .executor::<runtime::Runtime>()
        .subscription(App::subscription)
        .theme(|_: &App, _| iced::Theme::Dark)
        .style(|_, _| theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: Color::WHITE,
        })
        .run()
}
