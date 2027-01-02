use std::time::Duration;

use iced::border::Radius;
use iced::widget::{
    Column, Space, button, column, container, mouse_area, responsive, row, scrollable, text,
    tooltip,
};
use iced::{Alignment, Background, Color, Element, Fill, Padding, Size, border, padding};

use super::focus::Target;
use super::fonts::shorten;
use super::look::{ACCENT, DANGER, DANGER_HOVER, Look, SELECTED};
use super::motion::Motion;
use super::{details, icon, switch};
use crate::app::Message;
use crate::format;
use crate::service::Failure;
use crate::state::{State, Status, key};
use harbor_service::Port;

pub const LIST: &str = "ports";
pub const WIDTH: f32 = 346.0;
pub const CORNER: f32 = 18.0;
pub const PORT: f32 = 57.0;
pub const LINE_GAP: f32 = 8.0;
const ROW: f32 = 52.0;
const HEADER: f32 = 34.0;
const FOOTER: f32 = 28.0;
const BAR: f32 = 40.0;
const MESSAGE: f32 = 52.0;
const EDGE: f32 = 6.0;
const NAME: f32 = 13.33;
const PATH: f32 = 12.0;
const PATH_LINE: f32 = 16.6;
const ROW_CORNER: f32 = 10.0;
const DIMMED: f32 = 0.6;
const TAG: f32 = 34.0;
const ROWS: usize = 7;
const HEIGHT: f32 = ROWS as f32 * ROW;
const TOOLTIP_DELAY: Duration = Duration::from_millis(300);

#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub state: &'a State,
    pub motion: &'a Motion,
    pub focus: Option<&'a Target>,
    pub copied: bool,
    pub look: Look,
    pub home: &'a str,
}

impl Scene<'_> {
    pub fn is_focused(&self, target: &Target) -> bool {
        self.focus == Some(target)
    }
}

pub fn size(state: &State, motion: &Motion) -> Size {
    let rows = state.visible().count();
    let body = if rows == 0 || state.problem.is_some() {
        MESSAGE
    } else {
        length(state, motion).min(HEIGHT)
    };
    let footer = if state.selected_count() > 0 {
        BAR
    } else {
        FOOTER
    };
    Size::new(WIDTH, (HEADER + body + footer + EDGE * 2.0).ceil())
}

fn length(state: &State, motion: &Motion) -> f32 {
    state
        .visible()
        .map(|port| ROW + details::height(port) * motion.expansion(&key(port)))
        .sum()
}

pub fn longest_scroll(state: &State, motion: &Motion) -> f32 {
    (length(state, motion) - HEIGHT).max(0.0)
}

pub fn reveal_opened(state: &State, motion: &mut Motion) {
    let opened = state
        .visible()
        .enumerate()
        .find(|(_, port)| state.opened() == Some(&key(port)));
    if let Some((index, port)) = opened {
        let top = index as f32 * ROW;
        motion
            .scroll
            .reveal(top, top + ROW + details::height(port), HEIGHT);
    }
}

pub fn reveal_focus(state: &State, motion: &mut Motion, focus: Option<&Target>) {
    let Some(row) = focus.and_then(Target::row) else {
        return;
    };
    let mut top = 0.0;
    for port in state.visible() {
        let details = details::height(port) * motion.expansion(&key(port));
        if key(port) == *row {
            let below = if matches!(focus, Some(Target::Copy(_))) {
                details
            } else {
                0.0
            };
            motion.scroll.reveal(top, top + ROW + below, HEIGHT);
            return;
        }
        top += ROW + details;
    }
}

pub fn window(scene: Scene<'_>) -> Element<'_, Message> {
    let Scene { state, look, .. } = scene;
    let message = match state.problem {
        Some(Failure::Missing) => Some("Harbor's service isn't installed"),
        Some(Failure::Unreadable) => Some("Couldn't read ports"),
        None if state.visible().next().is_none() => Some("No ports open"),
        None => None,
    };
    let body: Element<_> = match message {
        Some(message) => container(
            text(message)
                .size(13)
                .font(look.fonts.text)
                .color(look.colors.quiet),
        )
        .center_x(Fill)
        .center_y(MESSAGE)
        .into(),
        None => list(scene),
    };
    let footer = match state.selected_count() {
        0 => footer(scene),
        count => selection_bar(scene, count),
    };
    container(column![header(scene), body, footer])
        .padding(EDGE)
        .width(Fill)
        .height(Fill)
        .style(move |_| container::Style {
            background: Some(look.surface().into()),
            text_color: Some(look.colors.text),
            border: border::rounded(CORNER).width(1).color(look.colors.outline),
            ..Default::default()
        })
        .into()
}

fn header(scene: Scene<'_>) -> Element<'_, Message> {
    let Scene { state, look, .. } = scene;
    let focused = scene.is_focused(&Target::System);
    let system = container(
        row![
            text("System")
                .size(12)
                .font(look.fonts.text)
                .color(look.colors.soft),
            switch::switch(scene.motion.system(), look.colors, ACCENT),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .style(move |_| {
        if focused {
            filled(look.colors.icon_hover, 8.0)
        } else {
            container::Style::default()
        }
    });
    let system = mouse_area(system).on_press(Message::ShowSystem(!state.show_system));
    let line = row![
        text("Harbor").size(14).font(look.fonts.heading),
        text(format!("{} open", state.visible().count()))
            .size(12)
            .font(look.fonts.text)
            .color(look.colors.quiet),
        Space::new().width(Fill),
        system,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .height(HEADER)
    .padding(padding::horizontal(8));
    mouse_area(line).on_press(Message::Drag).into()
}

fn footer(scene: Scene<'_>) -> Element<'_, Message> {
    let Scene { look, .. } = scene;
    let focused = scene.is_focused(&Target::Quit);
    let quit = button(
        container(text("Quit").size(12).font(look.fonts.text))
            .padding(padding::horizontal(10))
            .center_y(24),
    )
    .padding(0)
    .on_press(Message::Quit)
    .style(move |_, status| {
        let active = focused || is_hovered(status);
        button::Style {
            background: active.then_some(Background::Color(look.colors.icon_hover)),
            text_color: if active {
                look.colors.text
            } else {
                look.colors.soft
            },
            border: border::rounded(8),
            ..Default::default()
        }
    });
    container(quit)
        .align_right(Fill)
        .align_bottom(FOOTER)
        .padding(padding::right(2))
        .into()
}

fn selection_bar(scene: Scene<'_>, count: usize) -> Element<'_, Message> {
    let Scene { look, .. } = scene;
    let line = container(Space::new().width(Fill).height(1))
        .style(move |_| filled(look.colors.divider, 0.0));
    let pills = row![
        text(format!("{count} selected"))
            .size(12)
            .font(look.fonts.text)
            .color(look.colors.quiet)
            .width(Fill),
        stop_pill(scene, Target::StopSelected),
        force_pill(scene, Target::ForceStopSelected),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .padding(Padding::ZERO.top(7).right(6).left(10));
    container(column![line, pills])
        .padding(padding::top(8))
        .height(BAR)
        .into()
}

fn list(scene: Scene<'_>) -> Element<'_, Message> {
    let Scene {
        state,
        motion,
        look,
        ..
    } = scene;
    let shown: Vec<&Port> = state.visible().collect();
    let chosen: Vec<bool> = shown.iter().map(|port| state.is_selected(port)).collect();
    let rows = shown.into_iter().enumerate().map(|(index, port)| {
        let expansion = motion.expansion(&key(port));
        let line = line(scene, port, expansion, selection(&chosen, index));
        if expansion == 0.0 {
            return line;
        }
        let details = container(details::details(scene, port))
            .height(details::height(port) * expansion)
            .clip(true);
        container(column![line, details])
            .style(move |_| filled(look.colors.raised.scale_alpha(expansion), 12.0))
            .into()
    });
    scrollable(mouse_area(Column::with_children(rows)).on_scroll(Message::Wheel))
        .id(LIST)
        .on_scroll(|view| Message::Scrolled(view.absolute_offset().y))
        .height(Fill)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(3)
                .scroller_width(3)
                .margin(1),
        ))
        .style(move |theme, status| {
            let mut style = scrollable::default(theme, status);
            style.vertical_rail.background = None;
            style.vertical_rail.border = border::rounded(2);
            style.vertical_rail.scroller.background = look.colors.scroller.into();
            style.vertical_rail.scroller.border = border::rounded(2);
            style
        })
        .into()
}

fn selection(chosen: &[bool], index: usize) -> Option<Radius> {
    let at = |index: usize| chosen.get(index).copied().unwrap_or(false);
    let above = index > 0 && at(index - 1);
    let radius = |joined: bool| if joined { 0.0 } else { ROW_CORNER };
    at(index).then(|| {
        Radius::default()
            .top(radius(above))
            .bottom(radius(at(index + 1)))
    })
}

fn line<'a>(
    scene: Scene<'a>,
    port: &'a Port,
    expansion: f32,
    selection: Option<Radius>,
) -> Element<'a, Message> {
    let Scene {
        state, look, home, ..
    } = scene;
    let status = state.status(port);
    let tint = match status {
        _ if selection.is_some() => SELECTED,
        Status::Asking => look.colors.asking,
        Status::Running => look.colors.running,
        _ => Color::TRANSPARENT,
    };
    let strength = if status == Status::Stopping {
        DIMMED
    } else {
        1.0
    };
    let path = format::path(&port.path, home);
    let energy = format::energy(state.usage(port).cpu);
    let line = row![
        text(format!(":{}", port.port))
            .size(13)
            .width(PORT)
            .color(look.colors.energy(energy).scale_alpha(strength))
            .font(look.fonts.port),
        responsive(move |space| { names(port, [expansion, strength], look, &path, space.width) }),
        actions(scene, port, status),
    ]
    .spacing(LINE_GAP)
    .align_y(Alignment::Center)
    .height(ROW)
    .padding(padding::horizontal(8));
    let opened = expansion > 0.0;
    let focused = scene.is_focused(&Target::Row(key(port)));
    let corners = selection.unwrap_or_else(|| ROW_CORNER.into());
    button(line)
        .padding(0)
        .on_press(Message::Activate(key(port)))
        .style(move |_, status| {
            let raised = focused || (is_hovered(status) && !opened);
            let tint = if raised && tint == Color::TRANSPARENT {
                look.colors.raised
            } else {
                tint
            };
            button::Style {
                background: Some(tint.into()),
                text_color: look.colors.text,
                border: border::rounded(corners),
                ..Default::default()
            }
        })
        .into()
}

fn names<'a>(
    port: &Port,
    [expansion, strength]: [f32; 2],
    look: Look,
    path: &str,
    width: f32,
) -> Element<'a, Message> {
    let name = if port.name.is_empty() {
        "Unknown"
    } else {
        &port.name
    };
    let tag = if port.own { 0.0 } else { TAG };
    let short_name = shorten(name, look.fonts.name, NAME, width - tag);
    let mut cut = Vec::new();
    if short_name != name {
        cut.push(name.to_owned());
    }
    let mut title = row![
        one_line(short_name, NAME, look.colors.text.scale_alpha(strength)).font(look.fonts.name)
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    if !port.own {
        title = title.push(
            container(
                text("sys")
                    .size(10)
                    .font(look.fonts.text)
                    .color(look.colors.soft),
            )
            .padding(padding::horizontal(5))
            .style(move |_| filled(look.colors.tag, 5.0)),
        );
    }
    let mut names = column![title];
    if !path.is_empty() && expansion < 1.0 {
        let shown = 1.0 - expansion;
        let short_path = shorten(path, look.fonts.text, PATH, width);
        if short_path != path {
            cut.push(path.to_owned());
        }
        names = names.push(
            container(
                one_line(
                    short_path,
                    PATH,
                    look.colors.strong.scale_alpha(shown * strength),
                )
                .font(look.fonts.text),
            )
            .padding(padding::top(1))
            .height(PATH_LINE * shown)
            .clip(true),
        );
    }
    let names = container(names).width(Fill).center_y(Fill);
    if cut.is_empty() {
        names.into()
    } else {
        full_text(names, cut.join("\n"), look)
    }
}

pub fn full_text<'a>(
    content: impl Into<Element<'a, Message>>,
    full: String,
    look: Look,
) -> Element<'a, Message> {
    let full = text(full)
        .size(12)
        .font(look.fonts.text)
        .color(look.colors.text)
        .wrapping(text::Wrapping::WordOrGlyph);
    let label = container(full)
        .padding([5, 9])
        .max_width(WIDTH - EDGE * 4.0)
        .style(move |_| container::Style {
            border: border::rounded(8).width(1).color(look.colors.outline),
            ..filled(look.colors.tooltip, 8.0)
        });
    tooltip(content, label, tooltip::Position::Bottom)
        .delay(TOOLTIP_DELAY)
        .into()
}

fn actions<'a>(scene: Scene<'a>, port: &'a Port, status: Status) -> Element<'a, Message> {
    let Scene { state, look, .. } = scene;
    let key = || key(port);
    let ask = || icon_button(scene, icon::STOP, Target::Ask(key()));
    let force = || force_pill(scene, Target::ForceStop(key()));
    let note = |label, color| text(label).size(12).font(look.fonts.text).color(color);
    let line = match status {
        Status::Asking => row![stop_pill(scene, Target::Stop(key())), force()],
        Status::Stopping => row![note("Stopping", look.colors.soft.scale_alpha(DIMMED))],
        Status::Running => row![note("Still running", look.colors.warning), force()],
        Status::Failed => row![note("Couldn't stop", look.colors.soft), ask()],
        Status::Idle => row![
            usage(state, port, look),
            icon_button(scene, icon::OPEN, Target::Open(key())),
            if port.stoppable() { ask() } else { lock(look) },
        ],
    };
    line.spacing(4).align_y(Alignment::Center).into()
}

fn usage<'a>(state: &State, port: &Port, look: Look) -> Element<'a, Message> {
    let usage = state.usage(port);
    let memory = if port.pid == 0 {
        String::new()
    } else {
        format::memory(usage.memory)
    };
    let value = |value| {
        text(value)
            .size(12)
            .font(look.fonts.text)
            .color(look.colors.strong)
            .width(Fill)
            .align_x(Alignment::End)
            .wrapping(text::Wrapping::None)
    };
    container(column![value(format::cpu(usage.cpu)), value(memory)].spacing(1))
        .width(57)
        .padding(Padding::ZERO.right(8))
        .into()
}

pub fn icon_button<'a>(scene: Scene<'a>, svg: &str, target: Target) -> Element<'a, Message> {
    let Scene { state, look, .. } = scene;
    let focused = scene.is_focused(&target);
    button(container(icon::icon(svg, look.colors.soft)).center(26))
        .padding(0)
        .on_press_maybe(target.message(state))
        .style(move |_, status| button::Style {
            background: (focused || is_hovered(status))
                .then_some(Background::Color(look.colors.icon_hover)),
            border: border::rounded(8),
            ..Default::default()
        })
        .into()
}

fn lock<'a>(look: Look) -> Element<'a, Message> {
    container(icon::icon(icon::LOCK, look.colors.locked))
        .center(26)
        .into()
}

fn stop_pill(scene: Scene<'_>, target: Target) -> Element<'_, Message> {
    let colors = scene.look.colors;
    let fill = [colors.button, colors.button_hover];
    pill(scene, "Stop", colors.text, fill, target)
}

fn force_pill(scene: Scene<'_>, target: Target) -> Element<'_, Message> {
    let fill = [DANGER, DANGER_HOVER];
    pill(scene, "Force stop", Color::WHITE, fill, target)
}

fn pill<'a>(
    scene: Scene<'a>,
    label: &'a str,
    text_color: Color,
    [resting, active]: [Color; 2],
    target: Target,
) -> Element<'a, Message> {
    let focused = scene.is_focused(&target);
    button(
        text(label)
            .size(12)
            .font(scene.look.fonts.text)
            .height(24)
            .align_y(Alignment::Center),
    )
    .padding(padding::horizontal(10))
    .height(24)
    .on_press_maybe(target.message(scene.state))
    .style(move |_, status| {
        let color = if focused || is_hovered(status) {
            active
        } else {
            resting
        };
        button::Style {
            background: Some(color.into()),
            text_color,
            border: border::rounded(12),
            ..Default::default()
        }
    })
    .into()
}

fn is_hovered(status: button::Status) -> bool {
    matches!(status, button::Status::Hovered | button::Status::Pressed)
}

pub fn one_line<'a>(value: impl text::IntoFragment<'a>, size: f32, color: Color) -> text::Text<'a> {
    text(value)
        .size(size)
        .color(color)
        .wrapping(text::Wrapping::None)
}

pub fn filled(color: Color, radius: f32) -> container::Style {
    container::Style {
        background: Some(color.into()),
        border: border::rounded(radius),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use harbor_service::Usage;

    #[test]
    fn the_list_always_fits_while_a_row_opens() {
        let port = Port {
            port: 3000,
            own: true,
            ..Port::default()
        };
        let mut state = State::default();
        state.set_listing(Ok((vec![port.clone()], vec![Usage::default()])));
        let mut motion = Motion::default();
        let start = motion.now;
        motion.open(Some(&key(&port)));
        for passed in 0..=190 {
            motion.advance(start + Duration::from_millis(passed), 0.0);
            let room = size(&state, &motion).height - HEADER - FOOTER - EDGE * 2.0;
            assert!(room >= length(&state, &motion), "after {passed} ms");
        }
    }
}
