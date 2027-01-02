use std::time::{Duration, Instant};

use iced::keyboard::{self, Modifiers, key::Named};
use iced::mouse::{self, ScrollDelta};
use iced::widget::operation::{self, AbsoluteOffset};
use iced::{Element, Subscription, Task, clipboard, event, window};
use zbus::Connection;

use harbor_service::{Listing, Outcomes, Process};

use crate::platform::desktop::{self, Families};
use crate::platform::instance::Instance;
use crate::platform::{blur, tray};
use crate::service::{self, Failure};
use crate::state::{Key, State};
use crate::ui::focus::{self, Target};
use crate::ui::fonts::Fonts;
use crate::ui::look::{self, Look};
use crate::ui::motion::Motion;
use crate::ui::view::{self, Scene};

const REFRESH: Duration = Duration::from_secs(2);
const CONFIRMATION: Duration = Duration::from_millis(1500);

#[derive(Clone, Debug)]
pub enum Message {
    Ready(Families),
    PrefersLight(bool),
    SavesPower(bool),
    Blurred(bool),
    Toggle,
    Show,
    Focused(window::Id, bool),
    Quit,
    Refresh,
    Listed(Result<Listing, Failure>),
    Closed(window::Id),
    Escape,
    Key(Named),
    Modifiers(Modifiers),
    Pressed,
    Drag,
    Dragged(window::Id),
    ShowSystem(bool),
    Activate(Key),
    Frame(Instant),
    Wheel(ScrollDelta),
    Scrolled(f32),
    Copy(String),
    CopyShown(Instant),
    Open(u16),
    Ask(Key),
    Stop(Vec<Process>, bool),
    Stopped(Vec<Process>, Result<Outcomes, Failure>),
}

#[derive(Default)]
pub struct App {
    bus: Option<Connection>,
    look: Look,
    saves_power: bool,
    home: String,
    state: State,
    motion: Motion,
    copied: Option<Instant>,
    focus: Option<Target>,
    asked: Option<Key>,
    modifiers: Modifiers,
    window: Option<window::Id>,
    focused: bool,
    dragging: bool,
    size: iced::Size,
    opening: bool,
    listing: bool,
}

impl App {
    pub fn boot(instance: Instance, hidden: bool) -> (Self, Task<Message>) {
        let Instance { bus, shown } = instance;
        let families = {
            let bus = bus.clone();
            async move { desktop::families(bus.as_ref()).await }
        };
        let app = Self {
            bus,
            home: std::env::home_dir()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            opening: !hidden,
            ..Self::default()
        };
        let tasks = [
            Task::perform(families, Message::Ready),
            Task::run(shown, |()| Message::Show),
        ];
        (app, Task::batch(tasks))
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        let focus = self.focus.take();
        self.focus = focus.and_then(|focus| focus::kept(&self.state, focus));
        task
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Ready(families) => {
                self.look.fonts = Fonts::load(families);
                if self.opening {
                    self.prepare()
                } else {
                    Task::none()
                }
            }
            Message::PrefersLight(light) => {
                self.look.colors = if light { &look::LIGHT } else { &look::DARK };
                Task::none()
            }
            Message::SavesPower(saves) => {
                let changed = self.saves_power != saves;
                self.saves_power = saves;
                match self.window {
                    Some(id) if changed => self.ask_for_blur(id),
                    _ => Task::none(),
                }
            }
            Message::Blurred(blurred) => {
                self.look.blurred = blurred;
                Task::none()
            }
            Message::Toggle => match self.window {
                Some(id) if self.focused => window::close(id),
                _ => self.show(),
            },
            Message::Show => self.show(),
            Message::Focused(id, focused) => {
                if self.window != Some(id) {
                    return Task::none();
                }
                let left = self.focused && !focused && !self.dragging;
                self.focused = focused;
                if left {
                    window::close(id)
                } else {
                    Task::none()
                }
            }
            Message::Quit => {
                blur::release();
                iced::exit()
            }
            Message::Refresh => self.refresh(),
            Message::Listed(listing) => {
                self.listing = false;
                self.state.set_listing(listing);
                self.motion.now = Instant::now();
                self.motion.open(self.state.opened());
                if self.opening {
                    self.open()
                } else {
                    self.fit()
                }
            }
            Message::Closed(id) => {
                if self.window == Some(id) {
                    self.window = None;
                    self.forget();
                }
                Task::none()
            }
            Message::Escape => match self.window {
                Some(id) if !self.state.dismiss() => window::close(id),
                _ => self.fit(),
            },
            Message::Key(Named::Enter | Named::Space) => {
                let focus = self.focus.as_ref();
                match focus.and_then(|focus| focus.message(&self.state)) {
                    Some(message) => self.handle(message),
                    None => Task::none(),
                }
            }
            Message::Key(direction) => {
                let back = self.modifiers.shift();
                self.focus = focus::moved(&self.state, self.focus.as_ref(), direction, back);
                self.motion.now = Instant::now();
                view::reveal_focus(&self.state, &mut self.motion, self.focus.as_ref());
                Task::none()
            }
            Message::Modifiers(modifiers) => {
                self.modifiers = modifiers;
                Task::none()
            }
            Message::Pressed => {
                self.focus = None;
                self.asked = self.state.asking().cloned();
                Task::none()
            }
            Message::Drag => {
                self.dragging = true;
                self.window.map_or_else(Task::none, window::drag)
            }
            Message::Dragged(id) => {
                if self.window == Some(id) {
                    self.dragging = false;
                    let asked = self.asked.take();
                    if asked.as_ref() == self.state.asking() {
                        self.state.leave_question();
                    }
                }
                Task::none()
            }
            Message::ShowSystem(show) => {
                self.state.show_system = show;
                self.motion.now = Instant::now();
                self.motion.show_system(show);
                self.fit()
            }
            Message::Activate(port) => {
                if self.modifiers.shift() {
                    self.state.select_to(&port);
                } else if self.modifiers.control() {
                    self.state.toggle_selected(port);
                } else {
                    self.state.toggle_open(port);
                }
                self.copied = None;
                self.motion.now = Instant::now();
                self.motion.open(self.state.opened());
                view::reveal_opened(&self.state, &mut self.motion);
                self.fit()
            }
            Message::Frame(now) => {
                let longest = view::longest_scroll(&self.state, &self.motion);
                self.motion.advance(now, longest);
                Task::batch([self.fit(), self.scroll()])
            }
            Message::Wheel(delta) => {
                if !self.motion.is_moving() {
                    self.motion.now = Instant::now();
                }
                let longest = view::longest_scroll(&self.state, &self.motion);
                self.motion.scroll.wheel(delta, longest);
                self.scroll()
            }
            Message::Scrolled(offset) => {
                if !self.motion.is_moving() {
                    self.motion.scroll.jump(offset);
                }
                Task::none()
            }
            Message::Copy(command) => {
                let now = Instant::now();
                self.copied = Some(now);
                let shown = async move {
                    tokio::time::sleep(CONFIRMATION).await;
                    now
                };
                Task::batch([
                    clipboard::write(command),
                    Task::perform(shown, Message::CopyShown),
                ])
            }
            Message::CopyShown(at) => {
                self.copied.take_if(|copied| *copied == at);
                Task::none()
            }
            Message::Open(port) => self.with_bus(|bus| {
                Task::future(desktop::open_uri(bus, format!("http://localhost:{port}"))).discard()
            }),
            Message::Ask(port) => {
                self.state.ask(port);
                Task::none()
            }
            Message::Stop(processes, force) => {
                self.state.begin_stop(&processes);
                let stop = self.with_bus(|bus| {
                    let kill = service::kill(bus, processes.clone(), force);
                    Task::perform(kill, move |outcomes| {
                        Message::Stopped(processes.clone(), outcomes)
                    })
                });
                Task::batch([stop, self.fit()])
            }
            Message::Stopped(processes, outcomes) => {
                self.state.finish_stop(&processes, outcomes);
                self.fit()
            }
        }
    }

    fn with_bus(&self, call: impl FnOnce(Connection) -> Task<Message>) -> Task<Message> {
        self.bus.clone().map_or_else(Task::none, call)
    }

    fn refresh(&mut self) -> Task<Message> {
        if self.listing || self.bus.is_none() {
            return Task::none();
        }
        self.listing = true;
        self.with_bus(|bus| Task::perform(service::list(bus), Message::Listed))
    }

    fn prepare(&mut self) -> Task<Message> {
        let colors =
            self.with_bus(|bus| Task::perform(desktop::prefers_light(bus), Message::PrefersLight));
        let power =
            self.with_bus(|bus| Task::perform(desktop::saves_power(bus), Message::SavesPower));
        Task::batch([colors, power, self.refresh()])
    }

    fn show(&mut self) -> Task<Message> {
        self.opening = true;
        let covered = self.window.take().map_or_else(Task::none, |id| {
            self.forget();
            window::close(id)
        });
        Task::batch([covered, self.prepare()])
    }

    fn forget(&mut self) {
        self.state.close();
        self.motion.reset();
        self.copied = None;
        self.focus = None;
        self.asked = None;
        self.modifiers = Modifiers::default();
    }

    fn scroll(&self) -> Task<Message> {
        let y = Some(self.motion.scroll.offset);
        operation::scroll_to(view::LIST, AbsoluteOffset { x: None, y })
    }

    fn open(&mut self) -> Task<Message> {
        self.opening = false;
        self.focused = false;
        self.dragging = false;
        self.size = view::size(&self.state, &self.motion);
        let (id, open) = window::open(window::Settings {
            size: self.size,
            position: window::Position::Centered,
            resizable: false,
            decorations: false,
            transparent: true,
            platform_specific: window::settings::PlatformSpecific {
                application_id: "harbor".into(),
                ..Default::default()
            },
            ..Default::default()
        });
        self.window = Some(id);
        open.discard().chain(self.ask_for_blur(id))
    }

    fn fit(&mut self) -> Task<Message> {
        let size = view::size(&self.state, &self.motion);
        match self.window {
            Some(id) if size != self.size => {
                self.size = size;
                window::resize(id, size).chain(self.ask_for_blur(id))
            }
            _ => Task::none(),
        }
    }

    fn ask_for_blur(&self, id: window::Id) -> Task<Message> {
        let size = (!self.saves_power).then_some(self.size);
        window::run(id, move |window| blur::request(window, size, view::CORNER))
            .map(Message::Blurred)
    }

    pub fn view(&self, _window: window::Id) -> Element<'_, Message> {
        view::window(Scene {
            state: &self.state,
            motion: &self.motion,
            focus: self.focus.as_ref(),
            copied: self.copied.is_some(),
            look: self.look,
            home: &self.home,
        })
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = vec![
            Subscription::run(tray::events),
            window::close_events().map(Message::Closed),
        ];
        if self.window.is_some() && self.motion.is_moving() {
            subscriptions.push(window::frames().map(Message::Frame));
        }
        if self.window.is_some() {
            subscriptions.push(iced::time::every(REFRESH).map(|_| Message::Refresh));
            subscriptions.push(event::listen_with(input));
        }
        Subscription::batch(subscriptions)
    }
}

fn input(event: iced::Event, status: event::Status, id: window::Id) -> Option<Message> {
    match event {
        iced::Event::Window(window::Event::Focused) => Some(Message::Focused(id, true)),
        iced::Event::Window(window::Event::Unfocused) => Some(Message::Focused(id, false)),
        iced::Event::Mouse(
            mouse::Event::CursorEntered | mouse::Event::ButtonReleased(mouse::Button::Left),
        ) => Some(Message::Dragged(id)),
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(Named::Escape),
            ..
        }) => Some(Message::Escape),
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(key),
            ..
        }) if status == event::Status::Ignored => Some(Message::Key(key)),
        iced::Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
            Some(Message::Modifiers(modifiers))
        }
        iced::Event::Mouse(mouse::Event::ButtonPressed(_)) => Some(Message::Pressed),
        _ => None,
    }
}
