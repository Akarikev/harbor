use gtk::{gdk, gio, glib, pango, prelude::*};
use gtk_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    env,
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, EventLoopMessage, LogicalSize, Manager, PhysicalPosition, PhysicalRect, WebviewWindow, WebviewWindowBuilder};
use tauri_runtime_wry::tao::event::{Event, WindowEvent};
use tauri_runtime_wry::tao::event_loop::{ControlFlow, EventLoopProxy, EventLoopWindowTarget};
use tauri_runtime_wry::{Context, EventLoopIterationContext, Message, Plugin, PluginBuilder, WebContextStore};
use webkit2gtk::WebViewExt;

use crate::append_log;

thread_local! {
    /// The primary-button press the page is handling; a drag can only start from it.
    static PRESS: std::cell::RefCell<Option<(gdk::Event, glib::WeakRef<webkit2gtk::WebView>)>> =
        const { std::cell::RefCell::new(None) };
}
use crate::window_style::LayerSpot;

#[derive(Default)]
pub(super) struct ReleaseWebContext {
    window_destroyed: bool,
}

impl PluginBuilder<EventLoopMessage> for ReleaseWebContext {
    type Plugin = Self;

    fn build(self, _: Context<EventLoopMessage>) -> Self {
        self
    }
}

impl Plugin<EventLoopMessage> for ReleaseWebContext {
    fn on_event(
        &mut self,
        event: &Event<Message<EventLoopMessage>>,
        _: &EventLoopWindowTarget<Message<EventLoopMessage>>,
        _: &EventLoopProxy<Message<EventLoopMessage>>,
        _: &mut ControlFlow,
        context: EventLoopIterationContext<'_, EventLoopMessage>,
        web_context: &WebContextStore,
    ) -> bool {
        if matches!(event, Event::WindowEvent { event: WindowEvent::Destroyed, .. }) {
            self.window_destroyed = true;
        } else if matches!(event, Event::MainEventsCleared) && std::mem::take(&mut self.window_destroyed)
            && context.windows.0.borrow().is_empty()
        {
            // Wry retains Linux contexts by default. Release after it has removed the
            // window, including its WebView, so WebKit can close the network process.
            web_context.lock().unwrap().clear();
        }
        false
    }
}

const POPUP_WIDTH: f64 = 376.0;
const MARGIN: i32 = 12;
// Hidden this long, the WebView and its WebKit processes are freed; reopening sooner is instant.
const WEBVIEW_IDLE: Duration = Duration::from_secs(5 * 60);
// Fallback only: the page normally reports popup_ready after its first list is
// rendered and sized. Never leave the popup invisible if that signal is lost.
const FIRST_FRAME_TIMEOUT: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PlacementMode {
    LayerShell,
    X11,
    Center,
}

struct PopupPlacement {
    mode: PlacementMode,
    lifecycle: Mutex<PopupLifecycle>,
    blur_palette: Mutex<Option<BlurPalette>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct BlurPalette {
    pub current: MenuColors,
    pub alternate: Option<MenuColors>,
    pub scheme: Option<ColorScheme>,
    pub corner_radius: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ColorScheme {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct MenuColors {
    pub panel: [u8; 4],
    pub bar: [u8; 4],
    pub text: Option<[u8; 4]>,
}

#[derive(Default)]
struct PopupLifecycle {
    last_focus_loss: Option<Instant>,
    idle_timer: Option<glib::SourceId>,
    destroying: bool,
    ready: bool,
    pending_show: Option<PopupRequest>,
    requested_height: Option<u32>,
    panel_work_height: Option<u32>,
    /// X11 only: the popup's bottom edge (physical px) when it opens above a bottom panel.
    x11_bottom: Option<i32>,
    /// A move was handed to the compositor, which takes keyboard focus for it:
    /// the next focus loss is the move's, not a click elsewhere.
    moving: bool,
}


struct PopupRequest {
    activation: Option<(i32, i32)>,
    token: Option<String>,
}

impl PlacementMode {
    fn name(self) -> &'static str {
        match self {
            Self::LayerShell => "layer-shell",
            Self::X11 => "x11",
            Self::Center => "center",
        }
    }
}

pub(super) fn choose_placement_mode() -> PlacementMode {
    let wayland_session = env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty());
    if gtk::init().is_ok() {
        if let Some(display) = gdk::Display::default() {
            let backend = display.backend();
            if backend.is_x11() && !wayland_session {
                return PlacementMode::X11;
            }
            if backend.is_wayland() {
                let supported = gtk_layer_shell::is_supported();
                append_log(&format!(">>> layer-shell supported={supported}"));
                if supported {
                    return PlacementMode::LayerShell;
                }
            }
        }
    }

    PlacementMode::Center
}

pub(super) fn setup(app: &AppHandle, mode: PlacementMode) {
    app.manage(PopupPlacement {
        mode,
        lifecycle: Mutex::default(),
        blur_palette: Mutex::default(),
    });
    append_log(&format!(">>> placement mode: {}", mode.name()));
    if let Some(settings) = gtk::Settings::default() {
        let app = app.clone();
        settings.connect_gtk_font_name_notify(move |_| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.eval(font_script());
            }
        });
    }
}

fn blur_script(palette: Option<BlurPalette>) -> String {
    let blurred = palette.is_some();
    let scheme = match palette.and_then(|palette| palette.scheme) {
        Some(ColorScheme::Light) => "light",
        Some(ColorScheme::Dark) => "dark",
        None => "",
    };
    let radius = palette
        .and_then(|palette| palette.corner_radius)
        .map_or_else(String::new, |radius| format!("{radius}px"));
    let rgba = |color: Option<[u8; 4]>| color.map_or_else(
        || (String::new(), String::new()),
        |[r, g, b, a]| {
            let alpha = f64::from(a) / 255.0;
            (format!("rgba({r},{g},{b},{alpha})"), alpha.to_string())
        },
    );
    let (panel, panel_alpha) = rgba(palette.map(|palette| palette.current.panel));
    let (bar, bar_alpha) = rgba(palette.map(|palette| palette.current.bar));
    let alternate = palette.and_then(|palette| palette.alternate);
    let (alt_panel, _) = rgba(alternate.map(|colors| colors.panel));
    let (alt_bar, _) = rgba(alternate.map(|colors| colors.bar));
    // Opaque text in the theme's colour; secondary text is a solid mix of it
    // (not alpha, which lets the background bleed through the glyphs).
    let foreground = |text: Option<[u8; 4]>| text.map_or_else(
        || (String::new(), String::new()),
        |[r, g, b, _]| {
            let text = format!("rgb({r},{g},{b})");
            let muted = format!("color-mix(in srgb, {text} 74%, #7c7c80)");
            (text, muted)
        },
    );
    let (text, muted) = foreground(palette.and_then(|palette| palette.current.text));
    let (alt_text, alt_muted) = foreground(alternate.and_then(|colors| colors.text));
    format!(r#"(() => {{
        const apply = () => {{
            const root = document.documentElement;
            const style = root.style;
            root.toggleAttribute('data-system-blur', {blurred});
            const scheme = '{scheme}';
            if (scheme) root.dataset.paletteScheme = scheme;
            else delete root.dataset.paletteScheme;
            style.setProperty('--sys-panel', '{panel}');
            style.setProperty('--sys-panel-alpha', '{panel_alpha}');
            style.setProperty('--sys-bar', '{bar}');
            style.setProperty('--sys-bar-alpha', '{bar_alpha}');
            style.setProperty('--card-radius', '{radius}');
            style.setProperty('--sys-text', '{text}');
            style.setProperty('--sys-muted', '{muted}');
            style.setProperty('--alt-panel', '{alt_panel}');
            style.setProperty('--alt-bar', '{alt_bar}');
            style.setProperty('--alt-text', '{alt_text}');
            style.setProperty('--alt-muted', '{alt_muted}');
        }};
        if (document.documentElement) apply();
        else document.addEventListener('DOMContentLoaded', apply, {{ once: true }});
    }})()"#)
}

pub(super) fn set_blur_palette(app: &AppHandle, palette: Option<BlurPalette>) {
    let state = app.state::<PopupPlacement>();
    let mut current = state.blur_palette.lock().unwrap();
    if *current != palette {
        *current = palette;
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.eval(blur_script(palette));
        }
    }
}

/// Without a compositor (e.g. Xfce with compositing off) transparent pixels are
/// black, so the card fills the window instead of leaving a black ring.
fn opaque_script() -> &'static str {
    let composited = gdk::Screen::default().is_some_and(|screen| screen.is_composited());
    if composited { "" } else { "document.documentElement.dataset.opaque = '';" }
}

fn font_script() -> String {
    fn css_family(name: Option<glib::GString>, fallback: &str) -> String {
        let family = name
            .and_then(|name| pango::FontDescription::from_string(&name).family())
            .filter(|family| !family.is_empty());
        family.map_or_else(|| fallback.to_owned(), |family| {
            let family = family.replace('\\', "\\\\").replace('"', "\\\"");
            format!("\"{family}\", {fallback}")
        })
    }

    let interface = "org.gnome.desktop.interface";
    let mono = gio::SettingsSchemaSource::default()
        .and_then(|source| source.lookup(interface, true))
        .filter(|schema| schema.has_key("monospace-font-name"))
        .map(|_| gio::Settings::new(interface).string("monospace-font-name"));
    let ui = gtk::Settings::default().and_then(|settings| settings.gtk_font_name());
    let ui = serde_json::to_string(&css_family(ui, "system-ui, sans-serif")).unwrap();
    let mono = serde_json::to_string(&css_family(mono, "monospace")).unwrap();
    format!(r#"(() => {{
        const applyFonts = () => {{
            document.documentElement.style.setProperty('--font-ui', {ui});
            document.documentElement.style.setProperty('--font-mono', {mono});
        }};
        if (document.documentElement) applyFonts();
        else document.addEventListener('DOMContentLoaded', applyFonts, {{ once: true }});
    }})()"#)
}

#[tauri::command]
pub(super) fn resize_popup(window: WebviewWindow, height: u32) -> Result<(), String> {
    let gtk_window = window.gtk_window().map_err(|err| err.to_string())?;
    let state = window.state::<PopupPlacement>();
    let panel_work_height = {
        let mut lifecycle = state.lifecycle();
        lifecycle.requested_height = Some(height);
        lifecycle.panel_work_height
    };
    let work_height = panel_work_height.or_else(|| {
        let display = gtk_window.display();
        gtk_window
            .window()
            .and_then(|native| display.monitor_at_window(&native))
            .or_else(|| display.primary_monitor())
            .map(|monitor| monitor.workarea().height().max(1) as u32)
    });
    let limit = work_height.map_or(560, |height| (height.saturating_mul(7) / 10).clamp(1, 560));
    let height = height.clamp(1, limit);
    if gtk_window.size().1 != height as i32 {
        window
            .set_size(LogicalSize::new(POPUP_WIDTH as u32, height))
            .map_err(|err| err.to_string())?;
        // X11 keeps the top-left corner on resize; keep the bottom edge above a bottom panel.
        if let Some(bottom) = state.lifecycle().x11_bottom {
            let scale = window.scale_factor().map_err(|err| err.to_string())?;
            let x = window.outer_position().map_err(|err| err.to_string())?.x;
            let y = bottom - (f64::from(height) * scale).round() as i32;
            window.set_position(PhysicalPosition::new(x, y)).map_err(|err| err.to_string())?;
        }
    }
    Ok(())
}

pub(super) fn set_panel_work_height(app: &AppHandle, height: Option<u32>) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let state = handle.state::<PopupPlacement>();
        let requested_height = {
            let mut lifecycle = state.lifecycle();
            if lifecycle.panel_work_height == height {
                return;
            }
            lifecycle.panel_work_height = height;
            lifecycle.requested_height
        };
        if let Some((window, requested_height)) = handle.get_webview_window("main").zip(requested_height) {
            let _ = resize_popup(window, requested_height);
        }
    });
}

impl PopupLifecycle {
    fn cancel_idle(&mut self) {
        if let Some(timer) = self.idle_timer.take() {
            timer.remove();
        }
    }
}

impl PopupPlacement {
    fn lifecycle(&self) -> std::sync::MutexGuard<'_, PopupLifecycle> {
        self.lifecycle.lock().unwrap_or_else(|err| err.into_inner())
    }
}

fn log_lifecycle(message: &str) {
    append_log(message);
    eprintln!("{message}");
}

fn create_window(app: &AppHandle, mode: PlacementMode) -> tauri::Result<WebviewWindow> {
    let start = Instant::now();
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|config| config.label == "main")
        .ok_or(tauri::Error::WindowNotFound)?;
    let window = WebviewWindowBuilder::from_config(app, config)?
        .initialization_script(font_script())
        .initialization_script(opaque_script())
        .initialization_script(blur_script(*app.state::<PopupPlacement>().blur_palette.lock().unwrap()))
        .build()?;
    let gtk_window = window.gtk_window()?;
    if mode == PlacementMode::LayerShell && !gtk_window.is_realized() {
        gtk_window.init_layer_shell();
        gtk_window.set_layer(Layer::Top);
        gtk_window.set_keyboard_mode(KeyboardMode::OnDemand);
        gtk_window.set_exclusive_zone(0);
        gtk_window.set_anchor(Edge::Top, true);
        gtk_window.set_layer_shell_margin(Edge::Top, MARGIN);
    }
    if mode != PlacementMode::X11 && !gtk_window.is_layer_window() {
        gtk_window.set_position(gtk::WindowPosition::Center);
    }
    crate::kde_blur::install(app, &gtk_window);

    // Present once GTK has mapped the window.
    gtk_window.connect_map(|window| window.present());
    // Return the freed WebView's memory to the system once GTK has finalized its window.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    gtk_window.add_weak_ref_notify_local(|| {
        log_lifecycle(">>> popup window finalized");
        // SAFETY: malloc_trim synchronizes with the allocator and takes no pointers.
        unsafe { libc::malloc_trim(0) };
    });
    let handle = app.clone();
    gtk_window.connect_unmap(move |_| {
        remember_x11_spot(&handle);
        schedule_idle_destruction(&handle);
    });
    let drag_handle = app.clone();
    window.with_webview(move |platform| {
        let view = platform.inner();
        view.connect_destroy(disconnect_webview_ipc);
        view.set_property("zoom-level", 1.0_f64);
        #[cfg(not(debug_assertions))]
        view.connect_local("context-menu", false, |_| Some(true.to_value()));
        // Consume pinch before the WebView's native gesture handler can scale the page.
        view.connect_event(move |view, event| {
            drag_event(&drag_handle, view, event);
            if event.event_type() == gdk::EventType::TouchpadPinch {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        view.connect_notify_local(Some("zoom-level"), |view, _| {
            if view.property::<f64>("zoom-level") != 1.0 {
                view.set_property("zoom-level", 1.0_f64);
            }
        });
    })?;
    let native = gtk_window.downgrade();
    let handle = app.clone();
    glib::timeout_add_local_once(FIRST_FRAME_TIMEOUT.saturating_sub(start.elapsed()), move || {
        if let Some(window) = native.upgrade() {
            if !handle.state::<PopupPlacement>().lifecycle().ready {
                append_log(">>> popup ready (fallback timeout)");
            }
            first_frame_ready(&handle, &window);
        }
    });
    log_lifecycle(&format!(
        ">>> webview recreated in {} ms",
        start.elapsed().as_millis()
    ));
    Ok(window)
}

fn disconnect_webview_ipc(view: &webkit2gtk::WebView) {
    use glib::{gobject_ffi, subclass::SignalId, translate::IntoGlib};
    use std::ptr::null_mut;

    let Some(manager) = view.user_content_manager() else { return };
    let Some(signal) = SignalId::lookup("script-message-received", manager.type_()) else { return };
    // shortcut: Wry 0.55's IPC closure holds the view that owns this manager.
    // Recheck the cycle and signal on Wry upgrades.
    // SAFETY: GTK emits destroy on the main thread and the manager is borrowed
    // alive throughout this lookup and disconnect.
    unsafe {
        let manager = manager.as_ptr().cast();
        let handler = gobject_ffi::g_signal_handler_find(
            manager, gobject_ffi::G_SIGNAL_MATCH_ID, signal.into_glib(), 0,
            null_mut(), null_mut(), null_mut(),
        );
        if handler != 0 {
            gobject_ffi::g_signal_handler_disconnect(manager, handler);
        }
    }
}

/// The page has rendered its first list at its final height: map the window now.
#[tauri::command]
pub(super) fn popup_ready(window: WebviewWindow) {
    if let Ok(gtk_window) = window.gtk_window() {
        append_log(">>> popup ready (page rendered)");
        first_frame_ready(window.app_handle(), &gtk_window);
    }
}

fn first_frame_ready(app: &AppHandle, window: &gtk::ApplicationWindow) {
    let current = app
        .get_webview_window("main")
        .and_then(|window| window.gtk_window().ok());
    if current.as_ref() != Some(window) {
        return;
    }
    let state = app.state::<PopupPlacement>();
    let request = {
        let mut lifecycle = state.lifecycle();
        if lifecycle.ready || lifecycle.destroying {
            return;
        }
        lifecycle.ready = true;
        lifecycle.pending_show.take()
    };
    if let Some(request) = request {
        if let Err(error) = show(app, request) {
            append_log(&format!(">>> popup request failed: {error}"));
        }
    }
}

fn schedule_idle_destruction(app: &AppHandle) {
    let state = app.state::<PopupPlacement>();
    let mut lifecycle = state.lifecycle();
    if !lifecycle.destroying && lifecycle.idle_timer.is_none() {
        let app = app.clone();
        lifecycle.idle_timer = Some(glib::timeout_add_local_once(WEBVIEW_IDLE, move || {
            let state = app.state::<PopupPlacement>();
            state.lifecycle().idle_timer.take();
            if let Some(window) = app.get_webview_window("main") {
                if !window.is_visible().unwrap_or(true) {
                    state.lifecycle().destroying = true;
                    if let Err(error) = window.destroy() {
                        state.lifecycle().destroying = false;
                        log_lifecycle(&format!(">>> idle webview destroy failed: {error}"));
                    }
                }
            }
        }));
    }
}

pub(super) fn on_destroyed(app: &AppHandle) {
    let state = app.state::<PopupPlacement>();
    let (destroyed_after_idle, pending) = {
        let mut lifecycle = state.lifecycle();
        lifecycle.cancel_idle();
        lifecycle.ready = false;
        lifecycle.requested_height = None;
        (std::mem::take(&mut lifecycle.destroying), lifecycle.pending_show.take())
    };
    if destroyed_after_idle {
        log_lifecycle(">>> webview destroyed after idle");
    }
    if let Some(request) = pending {
        if let Err(error) = show(app, request) {
            append_log(&format!(">>> popup request failed: {error}"));
        }
    }
}

pub(super) fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    if window.label() != "main" {
        return;
    }
    let tauri::WindowEvent::Focused(focused) = event else {
        return;
    };
    append_log(&format!(">>> popup focus={focused}"));
    if *focused || crate::gnome::extension_active() {
        return;
    }
    {
        let state = window.state::<PopupPlacement>();
        let mut lifecycle = state.lifecycle();
        if std::mem::take(&mut lifecycle.moving) {
            return;
        }
    }
    if let Ok(gtk_window) = window.gtk_window() {
        // A focus-out queued by an explicit Hide may arrive after a new Show.
        if gtk_window.is_visible() && !gtk_window.is_active() {
            window.state::<PopupPlacement>().lifecycle().last_focus_loss = Some(Instant::now());
            gtk_window.hide();
        }
    }
}

pub(super) fn request(app: &AppHandle, activation: Option<(i32, i32)>, token: Option<String>) {
    append_log(&format!(">>> activation token present={}", token.is_some()));
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || {
        if let Err(error) = show(&handle, PopupRequest { activation, token }) {
            append_log(&format!(">>> popup request failed: {error}"));
        }
    }) {
        append_log(&format!(">>> popup dispatch failed: {error}"));
    }
}

pub(super) fn request_prepare(app: &AppHandle) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || prepare(&handle)) {
        append_log(&format!(">>> popup prepare dispatch failed: {error}"));
    }
}

/// Start the WebView hidden ahead of a likely Show. The idle teardown frees it
/// again if the popup is not opened.
fn prepare(app: &AppHandle) {
    let placement = app.state::<PopupPlacement>();
    if placement.lifecycle().destroying {
        return;
    }
    match app.get_webview_window("main") {
        Some(window) => {
            // Already loaded and hidden: restart the countdown so it survives until the click.
            if !window.is_visible().unwrap_or(true) {
                placement.lifecycle().cancel_idle();
                schedule_idle_destruction(app);
            }
        }
        None => match create_window(app, placement.mode) {
            Ok(_) => schedule_idle_destruction(app),
            Err(error) => append_log(&format!(">>> popup prepare failed: {error}")),
        },
    }
}

pub(super) fn request_hide(app: &AppHandle) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || hide(&handle)) {
        append_log(&format!(">>> popup hide dispatch failed: {error}"));
    }
}

fn hide(app: &AppHandle) {
    app.state::<PopupPlacement>().lifecycle().pending_show = None;
    if let Some(window) = app
        .get_webview_window("main")
        .and_then(|window| window.gtk_window().ok())
    {
        window.hide();
        // A Show canceled before the first paint never emits unmap.
        schedule_idle_destruction(app);
    }
}

fn show(app: &AppHandle, request: PopupRequest) -> tauri::Result<()> {
    let placement = app.state::<PopupPlacement>();
    {
        let mut lifecycle = placement.lifecycle();
        if lifecycle.destroying {
            lifecycle.pending_show = Some(request);
            return Ok(());
        }
    }

    let window = app.get_webview_window("main");
    let visible = window.as_ref().map(|window| window.is_visible()).transpose()?.unwrap_or(false);
    if request.activation.is_some() {
        if visible || placement.lifecycle().pending_show.is_some() {
            hide(app);
            return Ok(());
        }
        if recently_lost_focus(placement.lifecycle().last_focus_loss, Instant::now()) {
            return Ok(());
        }
    }
    placement.lifecycle().cancel_idle();
    let window = match window {
        Some(window) => window,
        None => create_window(app, placement.mode)?,
    };
    if !placement.lifecycle().ready {
        placement.lifecycle().pending_show = Some(request);
        return Ok(());
    }
    let gtk_window = window.gtk_window()?;

    if !visible {
        let tray_point = request.activation.filter(|&point| point != (0, 0));
        match placement.mode {
            PlacementMode::LayerShell if gtk_window.is_layer_window() => {
                let spot = crate::window_style::get().floating_spot(|style| style.layer);
                if !spot.is_some_and(|spot| position_layer_spot(&gtk_window, spot)) {
                    position_layer_shell(&gtk_window, tray_point);
                }
            }
            PlacementMode::X11 => {
                if let Some(point) = saved_x11_spot(app, &gtk_window) {
                    placement.lifecycle().x11_bottom = None;
                    window.set_position(point)?;
                } else {
                    let height = f64::from(gtk_window.size().1);
                    let placed = position_x11(app, tray_point, height);
                    placement.lifecycle().x11_bottom = placed.and_then(|(_, bottom, _)| bottom);
                    if let Some((point, _, scale)) = placed {
                        window.set_position(point.to_logical::<f64>(scale))?;
                    } else {
                        let _ = window.center();
                    }
                }
            }
            PlacementMode::Center | PlacementMode::LayerShell => (),
        }
    }
    if let Some(token) = request.token.as_deref() {
        gtk_window.set_startup_id(token);
    }
    if visible {
        gtk_window.present();
    } else if placement.mode != PlacementMode::Center {
        // Keep Tao's mapping order, including queued X11 positioning.
        return window.show();
    } else {
        gtk_window.show_all();
    }
    Ok(())
}

fn recently_lost_focus(last: Option<Instant>, now: Instant) -> bool {
    last.is_some_and(|last| now.duration_since(last) < Duration::from_millis(400))
}

/// Restores a floating popup on the monitor it was left on; false if that monitor is gone.
fn position_layer_spot(window: &gtk::ApplicationWindow, spot: LayerSpot) -> bool {
    let display = window.display();
    let Some(monitor) = (0..display.n_monitors())
        .filter_map(|index| display.monitor(index))
        .find(|monitor| (monitor.geometry().x(), monitor.geometry().y()) == spot.monitor)
    else {
        return false;
    };
    window.set_monitor(&monitor);
    for (edge, anchored, margin) in [
        (Edge::Left, !spot.right, spot.x),
        (Edge::Right, spot.right, spot.x),
        (Edge::Top, !spot.bottom, spot.y),
        (Edge::Bottom, spot.bottom, spot.y),
    ] {
        window.set_anchor(edge, anchored);
        window.set_layer_shell_margin(edge, if anchored { margin } else { 0 });
    }
    true
}

/// The saved X11 spot of a floating popup, kept inside its monitor's work area;
/// None when there is none or its monitor is gone.
fn saved_x11_spot(app: &AppHandle, window: &gtk::ApplicationWindow) -> Option<PhysicalPosition<i32>> {
    let (x, y) = crate::window_style::get().floating_spot(|style| style.x11)?;
    let monitor = app.available_monitors().ok()?.into_iter().find(|monitor| {
        let (origin, size) = (monitor.position(), monitor.size());
        (origin.x..origin.x + size.width as i32).contains(&x) && (origin.y..origin.y + size.height as i32).contains(&y)
    })?;
    let area = monitor.work_area();
    let (width, height) = window.size();
    let scale = monitor.scale_factor();
    let right = area.position.x + area.size.width as i32 - (f64::from(width) * scale) as i32;
    let bottom = area.position.y + area.size.height as i32 - (f64::from(height) * scale) as i32;
    Some(PhysicalPosition::new(
        x.clamp(area.position.x, right.max(area.position.x)),
        y.clamp(area.position.y, bottom.max(area.position.y)),
    ))
}

fn remember_x11_spot(app: &AppHandle) {
    let placement = app.state::<PopupPlacement>();
    if placement.mode != PlacementMode::X11 || !crate::window_style::get().floating {
        return;
    }
    if let Some(position) = app.get_webview_window("main").and_then(|window| window.outer_position().ok()) {
        crate::window_style::update(|style| style.x11 = Some((position.x, position.y)));
    }
}

/// The header asks to move the popup: a normal window move, or for a layer-shell
/// popup, harbor follows the pointer itself until the button is released.
#[tauri::command]
pub(super) fn begin_drag(window: WebviewWindow) -> Result<(), String> {
    if !crate::window_style::get().floating {
        return Ok(());
    }
    // The button was already released: a click, not a drag.
    let Some((press, view)) = PRESS.with(|press| press.borrow_mut().take()) else {
        return Ok(());
    };
    let state = window.state::<PopupPlacement>();
    if state.mode == PlacementMode::Center && crate::gnome::extension_active() {
        crate::gnome::request_drag();
        return Ok(());
    }
    let gtk_window = window.gtk_window().map_err(|err| err.to_string())?;
    if !gtk_window.is_layer_window() {
        // The window manager takes the pointer for the move, so the page never gets
        // this press's release; end the press for it now.
        if let Some(view) = view.upgrade() {
            let release = press.clone();
            // SAFETY: a copy of a button press, which has a GdkEventButton layout like a release.
            unsafe { (*release.as_ptr()).type_ = gdk::ffi::GDK_BUTTON_RELEASE };
            view.event(&release);
        }
        // Wayland compositors move toplevels under a grab that takes keyboard focus.
        if gtk_window.display().backend().is_wayland() {
            state.lifecycle().moving = true;
        }
        return window.start_dragging().map_err(|err| err.to_string());
    }
    if crate::layer_drag::begin(gtk_window.upcast_ref()) {
        Ok(())
    } else {
        Err("This desktop does not report pointer motion for dragging".into())
    }
}

fn drag_event(app: &AppHandle, view: &webkit2gtk::WebView, event: &gdk::Event) {
    let state = app.state::<PopupPlacement>();
    if event.button() == Some(1) {
        match event.event_type() {
            gdk::EventType::ButtonPress => {
                PRESS.with(|press| press.replace(Some((event.clone(), view.downgrade()))));
            }
            // The release reached harbor, so the compositor didn't take a move.
            gdk::EventType::ButtonRelease => {
                PRESS.with(|press| press.take());
                state.lifecycle().moving = false;
            }
            _ => (),
        }
    }
    if state.mode == PlacementMode::LayerShell {
        if let Some(window) = view.toplevel().and_then(|widget| widget.downcast::<gtk::Window>().ok()) {
            crate::layer_drag::event(&window, event);
        }
    }
}

fn position_layer_shell(window: &gtk::ApplicationWindow, tray_point: Option<(i32, i32)>) {
    let display = window.display();
    let monitor = tray_point.and_then(|(x, y)| display.monitor_at_point(x, y));
    // A tray in the lower half means a bottom panel (e.g. KDE's default): open above it.
    let bottom = monitor.as_ref().zip(tray_point).is_some_and(|(monitor, (_, y))| {
        let rect = monitor.geometry();
        y > rect.y() + rect.height() / 2
    });
    window.set_anchor(Edge::Top, !bottom);
    window.set_anchor(Edge::Bottom, bottom);
    window.set_layer_shell_margin(Edge::Top, if bottom { 0 } else { MARGIN });
    window.set_layer_shell_margin(Edge::Bottom, if bottom { MARGIN } else { 0 });
    let left = monitor.as_ref().zip(tray_point).map(|(monitor, (x, _))| {
        let rect = monitor.geometry();
        let width = POPUP_WIDTH as i32;
        x.saturating_sub(rect.x())
            .saturating_sub(width / 2)
            .clamp(0, (rect.width() - width).max(0))
    });

    if let Some(monitor) = monitor
        .or_else(|| display.primary_monitor())
        .or_else(|| display.monitor(0))
    {
        window.set_monitor(&monitor);
    }
    window.set_anchor(Edge::Left, left.is_some());
    window.set_anchor(Edge::Right, left.is_none());
    window.set_layer_shell_margin(Edge::Left, left.unwrap_or(0));
    window.set_layer_shell_margin(Edge::Right, if left.is_none() { MARGIN } else { 0 });
}

/// Returns the position, the bottom edge to keep when the popup opens above a
/// bottom panel, and the monitor scale.
fn position_x11(
    app: &AppHandle,
    tray_point: Option<(i32, i32)>,
    height: f64,
) -> Option<(PhysicalPosition<i32>, Option<i32>, f64)> {
    let monitor = tray_point
        .and_then(|(x, y)| {
            // Tao passes this point to GDK's logical monitor lookup on X11.
            let scale = f64::from(gdk::Display::default()?.default_group().scale_factor());
            let point = PhysicalPosition::new(x, y).to_logical::<f64>(scale);
            app.monitor_from_point(point.x, point.y).ok().flatten()
        })
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let scale = monitor.scale_factor();
    let anchor = tray_point.map(|(x, y)| (f64::from(x), f64::from(y)));
    let (point, bottom) = x11_popup_position(anchor, *monitor.work_area(), scale, height * scale);
    Some((point, bottom, scale))
}

fn x11_popup_position(
    anchor: Option<(f64, f64)>,
    work_area: PhysicalRect<i32, u32>,
    scale: f64,
    height: f64,
) -> (PhysicalPosition<i32>, Option<i32>) {
    let width = POPUP_WIDTH * scale;
    let margin = f64::from(MARGIN) * scale;
    let left = f64::from(work_area.position.x);
    let top = f64::from(work_area.position.y);
    let max_x = (left + f64::from(work_area.size.width) - width - margin).max(left + margin);
    let x = anchor.map_or(max_x, |(x, _)| (x - width / 2.0).clamp(left + margin, max_x));
    let work_bottom = top + f64::from(work_area.size.height);
    if anchor.is_some_and(|(_, y)| y > top + f64::from(work_area.size.height) / 2.0) {
        let bottom = work_bottom - margin;
        return (PhysicalPosition::new(x, bottom - height).cast(), Some(bottom.round() as i32));
    }
    (PhysicalPosition::new(x, top + margin).cast(), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_suppresses_activation_for_recent_focus_loss() {
        let blur = Instant::now();
        assert!(!recently_lost_focus(None, blur));
        assert!(recently_lost_focus(Some(blur), blur + Duration::from_millis(399)));
        assert!(!recently_lost_focus(Some(blur), blur + Duration::from_millis(400)));
    }

    #[test]
    fn positions_popup_below_work_area_top_and_clamps_right_edge() {
        let work_area = PhysicalRect {
            position: (0, 32).into(),
            size: (1920, 1048).into(),
        };
        let at = |anchor| x11_popup_position(anchor, work_area, 1.0, 300.0);
        assert_eq!(at(Some((1255.0, 10.0))), ((1067, 44).into(), None));
        assert_eq!(at(Some((1919.0, 10.0))), ((1532, 44).into(), None));
        assert_eq!(at(None), ((1532, 44).into(), None));
    }

    #[test]
    fn uses_offset_monitor_origin_and_hidpi_scale() {
        let work_area = PhysicalRect {
            position: (-2560, 200).into(),
            size: (2560, 1440).into(),
        };
        let at = |x| x11_popup_position(Some((x, 210.0)), work_area, 2.0, 600.0).0;
        assert_eq!(at(-1280.0), (-1656, 224).into());
        assert_eq!(at(-20.0), (-776, 224).into());
    }

    #[test]
    fn opens_above_a_bottom_panel() {
        // Bottom panel: the work area ends at 1040 and the tray sits below it.
        let work_area = PhysicalRect {
            position: (0, 0).into(),
            size: (1920, 1040).into(),
        };
        assert_eq!(
            x11_popup_position(Some((1800.0, 1060.0)), work_area, 1.0, 300.0),
            ((1532, 728).into(), Some(1028))
        );
    }
}
