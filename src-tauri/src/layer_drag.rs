//! Dragging a floating layer-shell popup (KDE, Sway, Hyprland, niri, COSMIC).
//! Compositors don't move layer surfaces, so harbor moves it by its margins. The
//! distance comes from relative-pointer motion: surface-local pointer coordinates
//! shift as the surface itself moves, relative motion does not.
use gtk::{gdk, prelude::*};
use gtk_layer_shell::{Edge, LayerShell};
use std::cell::{OnceCell, RefCell};
use wayland_client::{
    backend::{Backend, ObjectId},
    delegate_noop,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_pointer::WlPointer, wl_registry},
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
};
use wayland_protocols::wp::relative_pointer::zv1::client::{
    zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1,
    zwp_relative_pointer_v1::{self, ZwpRelativePointerV1},
};

use crate::window_style::{self, LayerSpot};

/// Pointer motion received since the last event GTK delivered.
#[derive(Default)]
struct Motion {
    dx: f64,
    dy: f64,
}

struct Wayland {
    connection: Connection,
    queue: RefCell<EventQueue<Motion>>,
    manager: ZwpRelativePointerManagerV1,
}

struct Drag {
    relative: ZwpRelativePointerV1,
    right: bool,
    bottom: bool,
    x: f64,
    y: f64,
}

thread_local! {
    static WAYLAND: OnceCell<Option<Wayland>> = const { OnceCell::new() };
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
}

impl Wayland {
    fn new(display: &gdk::Display) -> Option<Self> {
        // SAFETY: GTK's thread, Wayland display; the foreign backend leaves the
        // display owned by GDK, which outlives the app.
        let connection = unsafe {
            let native =
                gdk_wayland_sys::gdk_wayland_display_get_wl_display(display.as_ptr().cast());
            if native.is_null() {
                return None;
            }
            Connection::from_backend(Backend::from_foreign_display(native.cast()))
        };
        let (globals, queue) = registry_queue_init::<Motion>(&connection).ok()?;
        let manager = globals.bind(&queue.handle(), 1..=1, ()).ok()?;
        Some(Self {
            connection,
            queue: RefCell::new(queue),
            manager,
        })
    }

    fn pointer(&self, display: &gdk::Display) -> Option<WlPointer> {
        let device = display.default_seat()?.pointer()?;
        // SAFETY: the device is GDK's Wayland pointer, alive while the display is.
        unsafe {
            let native = gdk_wayland_sys::gdk_wayland_device_get_wl_pointer(device.as_ptr().cast());
            if native.is_null() {
                return None;
            }
            let id = ObjectId::from_ptr(WlPointer::interface(), native.cast()).ok()?;
            WlPointer::from_id(&self.connection, id).ok()
        }
    }
}

fn with_wayland<R>(display: &gdk::Display, f: impl FnOnce(&Wayland) -> Option<R>) -> Option<R> {
    WAYLAND.with(|cell| f(cell.get_or_init(|| Wayland::new(display)).as_ref()?))
}

/// Starts following the pointer; false when the compositor lacks relative-pointer.
pub(crate) fn begin(window: &gtk::Window) -> bool {
    let relative = with_wayland(&window.display(), |wayland| {
        let pointer = wayland.pointer(&window.display())?;
        let queue = wayland.queue.borrow();
        Some(
            wayland
                .manager
                .get_relative_pointer(&pointer, &queue.handle(), ()),
        )
    });
    let Some(relative) = relative else {
        return false;
    };
    let right = window.is_anchor(Edge::Right);
    let bottom = window.is_anchor(Edge::Bottom);
    let margin = |edge| f64::from(window.layer_shell_margin(edge));
    let x = margin(if right { Edge::Right } else { Edge::Left });
    let y = margin(if bottom { Edge::Bottom } else { Edge::Top });
    DRAG.with(|drag| {
        drag.replace(Some(Drag {
            relative,
            right,
            bottom,
            x,
            y,
        }))
    });
    true
}

/// Moves the popup with the pointer while a drag runs, and saves the spot on release.
pub(crate) fn event(window: &gtk::Window, event: &gdk::Event) {
    let release = match event.event_type() {
        gdk::EventType::MotionNotify => false,
        gdk::EventType::ButtonRelease => true,
        _ => return,
    };
    DRAG.with(|cell| {
        let mut cell = cell.borrow_mut();
        let Some(drag) = cell.as_mut() else { return };
        let mut motion = Motion::default();
        with_wayland(&window.display(), |wayland| {
            wayland
                .queue
                .borrow_mut()
                .dispatch_pending(&mut motion)
                .ok()
        });
        let (width, height) = window.size();
        let monitor = window
            .window()
            .and_then(|native| window.display().monitor_at_window(&native));
        let area = monitor.as_ref().map(|monitor| monitor.geometry());
        let max_x = area.map_or(f64::MAX, |area| f64::from((area.width() - width).max(0)));
        let max_y = area.map_or(f64::MAX, |area| f64::from((area.height() - height).max(0)));
        drag.x = (drag.x + if drag.right { -motion.dx } else { motion.dx }).clamp(0.0, max_x);
        drag.y = (drag.y + if drag.bottom { -motion.dy } else { motion.dy }).clamp(0.0, max_y);
        let (x, y) = (drag.x.round() as i32, drag.y.round() as i32);
        window.set_layer_shell_margin(if drag.right { Edge::Right } else { Edge::Left }, x);
        window.set_layer_shell_margin(if drag.bottom { Edge::Bottom } else { Edge::Top }, y);
        if !release {
            return;
        }
        let drag = cell.take().expect("drag in progress");
        drag.relative.destroy();
        if let Some(area) = area {
            let spot = LayerSpot {
                monitor: (area.x(), area.y()),
                right: drag.right,
                bottom: drag.bottom,
                x,
                y,
            };
            window_style::update(|style| style.layer = Some(spot));
        }
    });
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Motion {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpRelativePointerV1, ()> for Motion {
    fn event(
        state: &mut Self,
        _: &ZwpRelativePointerV1,
        event: zwp_relative_pointer_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwp_relative_pointer_v1::Event::RelativeMotion { dx, dy, .. } = event {
            state.dx += dx;
            state.dy += dy;
        }
    }
}

delegate_noop!(Motion: ignore ZwpRelativePointerManagerV1);
