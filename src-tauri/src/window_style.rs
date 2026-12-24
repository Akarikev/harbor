//! The popup's window style (floating or under the panel icon) and the spot a
//! floating popup was last left at, kept per session type.
use gtk::glib;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, sync::Mutex};

/// A layer-shell spot: offsets from the anchored edges of the monitor with this origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LayerSpot {
    pub monitor: (i32, i32),
    pub right: bool,
    pub bottom: bool,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct WindowStyle {
    pub floating: bool,
    /// GNOME: the window frame's stage position, saved by the extension.
    pub gnome: Option<(i32, i32)>,
    /// X11: the window's root position in physical pixels.
    pub x11: Option<(i32, i32)>,
    pub layer: Option<LayerSpot>,
}

impl Default for WindowStyle {
    fn default() -> Self {
        Self {
            floating: true,
            gnome: None,
            x11: None,
            layer: None,
        }
    }
}

impl WindowStyle {
    /// A saved spot, used only while the popup floats.
    pub(crate) fn floating_spot<T>(&self, spot: impl FnOnce(&Self) -> Option<T>) -> Option<T> {
        self.floating.then(|| spot(self)).flatten()
    }
}

static STYLE: Mutex<Option<WindowStyle>> = Mutex::new(None);

fn path() -> PathBuf {
    glib::user_config_dir()
        .join("io.harbor.app")
        .join("window.json")
}

pub(crate) fn get() -> WindowStyle {
    let mut style = STYLE.lock().unwrap_or_else(|err| err.into_inner());
    style
        .get_or_insert_with(|| {
            fs::read(path())
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default()
        })
        .clone()
}

/// Changes the style and writes it to disk when it changed.
pub(crate) fn update(change: impl FnOnce(&mut WindowStyle)) {
    let mut next = get();
    change(&mut next);
    let mut style = STYLE.lock().unwrap_or_else(|err| err.into_inner());
    if style.as_ref() == Some(&next) {
        return;
    }
    let write = || -> std::io::Result<()> {
        let path = path();
        fs::create_dir_all(path.parent().expect("config dir"))?;
        fs::write(path, serde_json::to_vec(&next)?)
    };
    if let Err(err) = write() {
        crate::append_log(&format!(">>> window style save failed: {err}"));
    }
    *style = Some(next);
}

#[tauri::command]
pub(crate) fn window_floating() -> bool {
    get().floating
}

#[tauri::command]
pub(crate) fn set_window_floating(floating: bool) {
    update(|style| style.floating = floating);
    crate::gnome::notify_placement();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_default_to_floating_without_a_spot() {
        let style: WindowStyle = serde_json::from_str("{}").unwrap();
        assert_eq!(style, WindowStyle::default());
        assert!(style.floating);
        let style: WindowStyle =
            serde_json::from_str(r#"{"floating":false,"x11":[10,20]}"#).unwrap();
        assert_eq!((style.floating, style.x11), (false, Some((10, 20))));
    }
}
