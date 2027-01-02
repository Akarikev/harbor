use std::cell::RefCell;

use iced::Size;
use iced::window::Window;
use iced::window::raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_compositor::WlCompositor, wl_region::WlRegion, wl_registry::WlRegistry,
    wl_surface::WlSurface,
};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_manager_v1::{
    Capability, Event, ExtBackgroundEffectManagerV1,
};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
use wayland_protocols_plasma::blur::client::org_kde_kwin_blur::OrgKdeKwinBlur;
use wayland_protocols_plasma::blur::client::org_kde_kwin_blur_manager::OrgKdeKwinBlurManager;

thread_local! {
    static DESKTOP: RefCell<Option<Desktop>> = const { RefCell::new(None) };
}

pub fn request(window: &dyn Window, size: Option<Size>, radius: f32) -> bool {
    DESKTOP.with_borrow_mut(|desktop| {
        if desktop.is_none() {
            *desktop = Desktop::connect(window);
        }
        desktop
            .as_mut()
            .and_then(|desktop| desktop.blur(window, size, radius))
            .unwrap_or(false)
    })
}

pub fn release() {
    DESKTOP.take();
}

struct Desktop {
    connection: Connection,
    queue: EventQueue<Offer>,
    offer: Offer,
    compositor: WlCompositor,
    standard: Option<ExtBackgroundEffectManagerV1>,
    globals: GlobalList,
    effect: Option<(WlSurface, ExtBackgroundEffectSurfaceV1)>,
    kde: Option<OrgKdeKwinBlur>,
}

#[derive(Default)]
struct Offer {
    standard_blur: bool,
}

impl Desktop {
    fn connect(window: &dyn Window) -> Option<Self> {
        let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: the display belongs to the event loop, and `release` runs before the loop ends.
        let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
        let connection = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<Offer>(&connection).ok()?;
        let handle = queue.handle();
        let compositor = globals.bind(&handle, 1..=4, ()).ok()?;
        let standard = globals.bind(&handle, 1..=1, ()).ok();
        Some(Self {
            connection,
            queue,
            offer: Offer::default(),
            compositor,
            standard,
            globals,
            effect: None,
            kde: None,
        })
    }

    fn blur(&mut self, window: &dyn Window, size: Option<Size>, radius: f32) -> Option<bool> {
        let RawWindowHandle::Wayland(raw) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: the surface belongs to `window`, which is borrowed for this call.
        let id = unsafe {
            ObjectId::from_ptr(WlSurface::interface(), raw.surface.as_ptr().cast()).ok()?
        };
        let surface = WlSurface::from_id(&self.connection, id).ok()?;
        self.queue.roundtrip(&mut self.offer).ok()?;

        let handle = self.queue.handle();
        let Some(size) = size else {
            self.clear(&surface, &handle);
            return Some(false);
        };
        let region = self.compositor.create_region(&handle, ());
        for [x, y, width, height] in rounded(size, radius) {
            region.add(x, y, width, height);
        }
        let asked = if let (Some(manager), true) = (&self.standard, self.offer.standard_blur) {
            if self
                .effect
                .as_ref()
                .is_none_or(|(known, _)| *known != surface)
            {
                if let Some((_, old)) = self.effect.take() {
                    old.destroy();
                }
                let effect = manager.get_background_effect(&surface, &handle, ());
                self.effect = Some((surface.clone(), effect));
            }
            if let Some((_, effect)) = &self.effect {
                effect.set_blur_region(Some(&region));
            }
            true
        } else if let Ok(manager) =
            self.globals
                .bind::<OrgKdeKwinBlurManager, _, _>(&handle, 1..=1, ())
        {
            let blur = manager.create(&surface, &handle, ());
            blur.set_region(Some(&region));
            blur.commit();
            if let Some(old) = self.kde.replace(blur) {
                old.release();
            }
            true
        } else {
            false
        };
        region.destroy();
        self.connection.flush().ok()?;
        Some(asked)
    }

    fn clear(&mut self, surface: &WlSurface, handle: &QueueHandle<Offer>) {
        if let Some((_, effect)) = self.effect.take() {
            effect.destroy();
        }
        if let Some(blur) = self.kde.take() {
            blur.release();
        }
        if let Ok(manager) = self
            .globals
            .bind::<OrgKdeKwinBlurManager, _, _>(handle, 1..=1, ())
        {
            manager.unset(surface);
        }
        if let Err(error) = self.connection.flush() {
            eprintln!("Could not drop the blur: {error}");
        }
    }
}

fn rounded(size: Size, radius: f32) -> Vec<[i32; 4]> {
    let (width, height) = (size.width.round() as i32, size.height.round() as i32);
    let corner = radius.ceil() as i32;
    let mut rows = vec![[0, corner, width, height - corner * 2]];
    for row in 0..corner {
        let down = radius - row as f32 - 0.5;
        let inset = (radius - (radius * radius - down * down).max(0.0).sqrt()).ceil() as i32;
        rows.push([inset, row, width - inset * 2, 1]);
        rows.push([inset, height - row - 1, width - inset * 2, 1]);
    }
    rows
}

impl Dispatch<WlRegistry, GlobalListContents> for Offer {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtBackgroundEffectManagerV1, ()> for Offer {
    fn event(
        offer: &mut Self,
        _: &ExtBackgroundEffectManagerV1,
        event: Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Event::Capabilities { flags } = event {
            offer.standard_blur =
                matches!(flags, WEnum::Value(flags) if flags.contains(Capability::Blur));
        }
    }
}

delegate_noop!(Offer: ignore WlSurface);
delegate_noop!(Offer: WlCompositor);
delegate_noop!(Offer: WlRegion);
delegate_noop!(Offer: ExtBackgroundEffectSurfaceV1);
delegate_noop!(Offer: OrgKdeKwinBlurManager);
delegate_noop!(Offer: OrgKdeKwinBlur);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_region_follows_round_corners_without_gaps() {
        let rows = rounded(Size::new(346.0, 410.0), 18.0);
        let covered: i32 = rows.iter().map(|[_, _, _, height]| height).sum();
        assert_eq!(covered, 410);
        assert!(rows.contains(&[0, 18, 346, 374]));
        assert!(rows.iter().all(|[x, _, width, _]| x * 2 + width == 346));
        let top = rows.iter().find(|[_, y, _, _]| *y == 0).unwrap();
        assert!(top[0] > 10 && top[0] < 18);
    }
}
