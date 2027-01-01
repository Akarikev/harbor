use std::time::{SystemTime, UNIX_EPOCH};

use iced::widget::{Column, TextInput, column, container, row, text_input};
use iced::{Alignment, Border, Color, Element, Font, Padding};

use super::focus::Target;
use super::fonts::shorten;
use super::icon;
use super::look::SELECTION;
use super::view::{LINE_GAP, PORT, Scene, WIDTH, filled, full_text, icon_button, one_line};
use crate::app::Message;
use crate::format;
use crate::state::key;
use harbor_service::Port;

const COMMAND: f32 = 30.0;
const FACT: f32 = 17.0;
const FACT_GAP: f32 = 3.0;
const FACT_NAME: f32 = PORT + LINE_GAP;
const FACT_WIDTH: f32 = WIDTH - FACT_NAME - 28.0;
const GAP: f32 = 6.0;
const MARGIN: Padding = Padding {
    top: 2.0,
    right: 8.0,
    bottom: 8.0,
    left: 8.0,
};
const SIZE: f32 = 12.0;

pub fn height(port: &Port) -> f32 {
    let facts = facts(port, "", -1.0).count() as f32;
    let command = if port.command.is_empty() {
        0.0
    } else {
        COMMAND + GAP
    };
    MARGIN.top + command + facts * FACT + (facts - 1.0) * FACT_GAP + MARGIN.bottom
}

pub fn details<'a>(scene: Scene<'a>, port: &'a Port) -> Element<'a, Message> {
    let Scene { look, home, .. } = scene;
    let cpu = scene.state.usage(port).cpu;
    let facts = facts(port, home, cpu).map(|(name, value)| {
        let color = if name == "Energy" {
            look.colors.energy(format::energy(cpu))
        } else {
            look.colors.text
        };
        let shown = selectable(&value, look.fonts.text, color);
        let is_cut = shorten(&value, look.fonts.text, SIZE, FACT_WIDTH) != value;
        let shown = if is_cut {
            full_text(shown, value, look)
        } else {
            shown.into()
        };
        row![
            one_line(name, SIZE, look.colors.quiet)
                .font(look.fonts.text)
                .width(FACT_NAME),
            shown,
        ]
        .height(FACT)
        .align_y(Alignment::Center)
        .into()
    });
    let facts = Column::with_children(facts).spacing(FACT_GAP);
    let mut content = column![].spacing(GAP).padding(MARGIN);
    if !port.command.is_empty() {
        content = content.push(command(scene, port));
    }
    content.push(facts).into()
}

fn command<'a>(scene: Scene<'a>, port: &'a Port) -> Element<'a, Message> {
    let Scene { look, home, .. } = scene;
    let shown = format::command(&port.command, home);
    let label = selectable(&shown, look.fonts.command, look.colors.command_text);
    let image = if scene.copied {
        icon::CHECK
    } else {
        icon::COPY
    };
    let copy = icon_button(scene, image, Target::Copy(key(port)));
    container(row![label, copy].spacing(7).align_y(Alignment::Center))
        .height(COMMAND)
        .padding(Padding::from([2, 3]).left(10))
        .style(move |_| filled(look.colors.command, 8.0))
        .into()
}

fn selectable<'a>(value: &str, font: Font, color: Color) -> TextInput<'a, Message> {
    text_input("", value)
        .size(SIZE)
        .font(font)
        .padding(0)
        .style(move |_, _| text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: Border::default(),
            icon: color,
            placeholder: color,
            value: color,
            selection: SELECTION,
        })
}

fn facts(port: &Port, home: &str, cpu: f64) -> impl Iterator<Item = (&'static str, String)> {
    let known = |value: String| if port.pid == 0 { String::new() } else { value };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let owner = if port.own { "" } else { &port.owner };
    [
        ("Address", format::address(&port.addresses, port.port)),
        ("Path", format::path(&port.path, home)),
        ("PID", known(port.pid.to_string())),
        (
            "Running",
            known(format::duration(now.saturating_sub(port.started))),
        ),
        ("Energy", known(format!("{:?}", format::energy(cpu)))),
        ("Owner", owner.to_owned()),
    ]
    .into_iter()
    .filter(|(_, value)| !value.is_empty())
}
