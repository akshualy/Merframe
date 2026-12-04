//! Overlay windows as `wlr-layer-shell` surfaces, for native Wayland sessions.
//!
//! Normal Wayland windows can't stay on top of a fullscreen game, so we use gtk-layer-shell.
//! It's optional, so it gets loaded at runtime.

use std::ffi::{CStr, c_char, c_int};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::OnceLock;

use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::{Cast, GtkWindowExt, MonitorExt, WidgetExt};
use libloading::Library;
use tauri::{Runtime, WebviewWindow};
use tracing::{debug, info, warn};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, QueueHandle};

use super::Kind;
use super::window::Bounds;

const LIBRARY: &str = "libgtk-layer-shell.so.0";
const PROTOCOL: &str = "zwlr_layer_shell_v1";
const NAMESPACE: &CStr = c"merframe-overlay";

const LAYER_OVERLAY: c_int = 3;
const EDGE_LEFT: c_int = 0;
const EDGE_TOP: c_int = 2;
const KEYBOARD_NONE: c_int = 0;

type Window = *mut gtk::ffi::GtkWindow;

struct Api {
    is_supported: unsafe extern "C" fn() -> c_int,
    init_for_window: unsafe extern "C" fn(Window),
    set_namespace: unsafe extern "C" fn(Window, *const c_char),
    set_layer: unsafe extern "C" fn(Window, c_int),
    set_monitor: unsafe extern "C" fn(Window, *mut gtk::gdk::ffi::GdkMonitor),
    set_anchor: unsafe extern "C" fn(Window, c_int, c_int),
    set_margin: unsafe extern "C" fn(Window, c_int, c_int),
    set_exclusive_zone: unsafe extern "C" fn(Window, c_int),
    set_keyboard_mode: unsafe extern "C" fn(Window, c_int),
    _library: Library,
}

impl Api {
    fn load() -> Result<Self, libloading::Error> {
        // SAFETY: signatures are copied from gtk-layer-shell.h.
        unsafe {
            let library = Library::new(LIBRARY)?;
            Ok(Self {
                is_supported: *library.get(b"gtk_layer_is_supported\0")?,
                init_for_window: *library.get(b"gtk_layer_init_for_window\0")?,
                set_namespace: *library.get(b"gtk_layer_set_namespace\0")?,
                set_layer: *library.get(b"gtk_layer_set_layer\0")?,
                set_monitor: *library.get(b"gtk_layer_set_monitor\0")?,
                set_anchor: *library.get(b"gtk_layer_set_anchor\0")?,
                set_margin: *library.get(b"gtk_layer_set_margin\0")?,
                set_exclusive_zone: *library.get(b"gtk_layer_set_exclusive_zone\0")?,
                set_keyboard_mode: *library.get(b"gtk_layer_set_keyboard_mode\0")?,
                _library: library,
            })
        }
    }
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| {
        Api::load()
            .inspect_err(|error| debug!(%error, "gtk-layer-shell unavailable"))
            .ok()
    })
    .as_ref()
}

struct Registry;

impl Dispatch<WlRegistry, GlobalListContents> for Registry {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

/// Don't use `WAYLAND_SOCKET` here, GTK needs that fd and we'd close it.
fn display_socket() -> Option<PathBuf> {
    let name = std::env::var_os("WAYLAND_DISPLAY").filter(|name| !name.is_empty())?;
    let name = PathBuf::from(name);
    if name.is_absolute() {
        return Some(name);
    }
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join(name))
}

fn compositor_offers_layer_shell() -> bool {
    let Some(socket) = display_socket() else {
        debug!("No WAYLAND_DISPLAY socket to probe for {PROTOCOL}");
        return false;
    };
    let Some(connection) = UnixStream::connect(&socket)
        .ok()
        .and_then(|stream| Connection::from_socket(stream).ok())
    else {
        return false;
    };
    let Ok((globals, _)) = registry_queue_init::<Registry>(&connection) else {
        return false;
    };
    globals
        .contents()
        .with_list(|list| list.iter().any(|global| global.interface == PROTOCOL))
}

/// Runs before GTK starts, so no GTK calls here.
pub(super) fn usable() -> bool {
    let compositor = compositor_offers_layer_shell();
    let library = compositor && api().is_some();
    match (compositor, library) {
        (true, true) => info!("Overlays use the compositor's layer shell"),
        (true, false) => {
            info!("The compositor offers {PROTOCOL}, but {LIBRARY} is not installed");
        }
        (false, _) => debug!("The compositor does not offer {PROTOCOL}"),
    }
    library
}

fn discard<R: Runtime>(window: &WebviewWindow<R>, kind: Kind, reason: &str) {
    warn!(
        label = kind.label(),
        reason, "Overlay is not a layer surface, it only renders in the app"
    );
    if let Err(error) = window.close() {
        warn!(label = kind.label(), %error, "Overlay window close failed");
    }
}

fn raw(window: &gtk::ApplicationWindow) -> Window {
    window.upcast_ref::<gtk::Window>().to_glib_none().0
}

/// Call this before the window is realized.
pub(super) fn attach<R: Runtime>(window: &WebviewWindow<R>, kind: Kind) {
    let owned = window.clone();
    let queued = window.run_on_main_thread(move || {
        let (Some(api), Ok(gtk_window)) = (api(), owned.gtk_window()) else {
            discard(&owned, kind, "no GTK window for the layer shell");
            return;
        };
        // SAFETY: we're on the main thread and GTK is running.
        if unsafe { (api.is_supported)() } == 0 {
            discard(&owned, kind, "layer shell unsupported after GTK start");
            return;
        }
        if gtk_window.is_realized() {
            discard(
                &owned,
                kind,
                "window realized before the layer shell took it",
            );
            return;
        }

        let pointer = raw(&gtk_window);
        // SAFETY: `gtk_window` outlives this block.
        unsafe {
            (api.init_for_window)(pointer);
            (api.set_namespace)(pointer, NAMESPACE.as_ptr());
            (api.set_layer)(pointer, LAYER_OVERLAY);
            (api.set_keyboard_mode)(pointer, KEYBOARD_NONE);
            (api.set_exclusive_zone)(pointer, -1);
            (api.set_anchor)(pointer, EDGE_LEFT, 1);
            (api.set_anchor)(pointer, EDGE_TOP, 1);
        }
        gtk_window.realize();
        let label = kind.label();
        gtk_window.connect_map(move |window| {
            debug!(
                label,
                width = window.allocated_width(),
                height = window.allocated_height(),
                "Layer surface mapped"
            );
        });
        gtk_window.connect_unmap(move |_| debug!(label, "Layer surface unmapped"));
        info!(label, "Overlay window is a layer surface");

        if let Err(error) = owned.set_ignore_cursor_events(true) {
            warn!(label = kind.label(), %error, "Overlay click through failed");
        }
    });
    if let Err(error) = queued {
        warn!(label = kind.label(), %error, "Layer shell queue failed");
    }
}

/// With only a `resize`, GTK never draws the first frame of a layer surface.
fn resize(window: &gtk::ApplicationWindow, width: i32, height: i32) {
    window.set_size_request(width, height);
    window.resize(1, 1);
}

/// Changes the height by 1px to force a redraw.
pub(super) fn nudge<R: Runtime>(window: &WebviewWindow<R>) {
    let owned = window.clone();
    let queued = window.run_on_main_thread(move || {
        if let Ok(gtk_window) = owned.gtk_window() {
            let (width, height) = gtk_window.size_request();
            resize(&gtk_window, width, height ^ 1);
        }
    });
    if let Err(error) = queued {
        warn!(label = window.label(), %error, "Layer shell queue failed");
    }
}

/// Layer surfaces can't be moved to x/y directly, so pick the closest monitor and use margins.
/// `bounds` is in logical pixels.
pub(super) fn place<R: Runtime>(window: &WebviewWindow<R>, bounds: Bounds) {
    let owned = window.clone();
    let queued = window.run_on_main_thread(move || {
        let (Some(api), Ok(gtk_window)) = (api(), owned.gtk_window()) else {
            return;
        };
        let display = gtk_window.display();
        let outputs: Vec<_> = (0..display.n_monitors())
            .filter_map(|index| display.monitor(index))
            .map(|monitor| {
                let area = monitor.geometry();
                let left = f64::from(area.x());
                let top = f64::from(area.y());
                let right = left + f64::from(area.width());
                let bottom = top + f64::from(area.height());
                let dx = (left - bounds.x).max(bounds.x - right).max(0.0);
                let dy = (top - bounds.y).max(bounds.y - bottom).max(0.0);
                (monitor, dx.hypot(dy))
            })
            .collect();
        let Some(monitor) = outputs
            .into_iter()
            .min_by(|(_, one), (_, other)| one.total_cmp(other))
            .map(|(monitor, _)| monitor)
        else {
            warn!(
                label = owned.label(),
                "No monitor to put the layer surface on"
            );
            return;
        };

        let pointer = raw(&gtk_window);
        let area = monitor.geometry();
        let max_left = f64::from(area.width()) - bounds.width;
        let max_top = f64::from(area.height()) - bounds.height;
        let left = (bounds.x - f64::from(area.x())).min(max_left).max(0.0);
        let top = (bounds.y - f64::from(area.y())).min(max_top).max(0.0);
        #[allow(
            clippy::cast_possible_truncation,
            reason = "sizes and margins are small whole pixels"
        )]
        let [left, top, width, height] =
            [left, top, bounds.width, bounds.height].map(|value| value.round() as c_int);
        resize(&gtk_window, width, height);
        // SAFETY: `gtk_window` and `monitor` outlive this block.
        unsafe {
            (api.set_monitor)(pointer, monitor.to_glib_none().0);
            (api.set_margin)(pointer, EDGE_LEFT, left);
            (api.set_margin)(pointer, EDGE_TOP, top);
        }
        debug!(
            label = owned.label(),
            left, top, width, height, "Layer surface placed"
        );
    });
    if let Err(error) = queued {
        warn!(label = window.label(), %error, "Layer shell queue failed");
    }
}
