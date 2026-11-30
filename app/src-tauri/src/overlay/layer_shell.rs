//! Overlay windows as `wlr-layer-shell` surfaces, for native Wayland sessions.
//!
//! Normal Wayland windows can't stay on top of a fullscreen game, so we use gtk-layer-shell.
//! It's optional, so it gets loaded at runtime.

use std::ffi::{CStr, c_char, c_int};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::{Cast, GtkWindowExt, MonitorExt, WidgetExt};
use libloading::Library;
use tauri::{Runtime, WebviewWindow};
use tracing::{debug, info, warn};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, QueueHandle};

use super::Kind;
use super::game_screen::ScaledBounds;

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

static FAILED: AtomicBool = AtomicBool::new(false);

/// If one window fails, all overlays go back to plain windows.
pub(super) fn failed() -> bool {
    FAILED.load(Ordering::Relaxed)
}

fn fall_back<R: Runtime>(window: &WebviewWindow<R>, kind: Kind, reason: &str) {
    warn!(
        label = kind.label(),
        reason, "Overlay is not a layer surface; using a plain window"
    );
    FAILED.store(true, Ordering::Relaxed);
    if let Err(error) = window.set_ignore_cursor_events(true) {
        warn!(label = kind.label(), %error, "Overlay click through failed");
    }
    if let Err(error) = window.set_always_on_top(true) {
        warn!(label = kind.label(), %error, "Overlay always on top failed");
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
            fall_back(&owned, kind, "no GTK window for the layer shell");
            return;
        };
        // SAFETY: we're on the main thread and GTK is running.
        if unsafe { (api.is_supported)() } == 0 {
            fall_back(&owned, kind, "layer shell unsupported after GTK start");
            return;
        }
        if gtk_window.is_realized() {
            fall_back(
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
            repaint_after_map(window, label);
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

/// `WebKit` sometimes draws nothing after a map and the overlay stays invisible.
/// Resizing by 1px and back forces a redraw.
fn repaint_after_map(window: &gtk::ApplicationWindow, label: &'static str) {
    const SETTLE: std::time::Duration = std::time::Duration::from_millis(60);

    let window = window.clone();
    gtk::glib::timeout_add_local_once(SETTLE, move || {
        if !window.is_mapped() {
            return;
        }
        let (width, height) = window.size();
        window.resize(width, height + 1);
        gtk::glib::timeout_add_local_once(SETTLE, move || {
            // Something else resized it, leave it alone.
            let now = window.size();
            if !window.is_mapped() || (now != (width, height + 1) && now != (width, height)) {
                return;
            }
            window.resize(width, height);
            window.queue_draw();
            debug!(label, width, height, "Layer surface repainted after map");
        });
    });
}

/// Layer surfaces can't be moved to x/y directly, so pick the closest monitor and use margins.
/// `target` is in physical pixels.
pub(super) fn place<R: Runtime>(window: &WebviewWindow<R>, target: ScaledBounds) {
    let owned = window.clone();
    let queued = window.run_on_main_thread(move || {
        if failed() {
            return;
        }
        let (Some(api), Ok(gtk_window)) = (api(), owned.gtk_window()) else {
            return;
        };
        let display = gtk_window.display();
        let bounds = target.bounds;
        let outputs: Vec<_> = (0..display.n_monitors())
            .filter_map(|index| display.monitor(index))
            .map(|monitor| {
                let scale = f64::from(monitor.scale_factor());
                let area = monitor.geometry();
                let left = f64::from(area.x()) * scale;
                let top = f64::from(area.y()) * scale;
                let right = left + f64::from(area.width()) * scale;
                let bottom = top + f64::from(area.height()) * scale;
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
        let scale = f64::from(monitor.scale_factor());
        let area = monitor.geometry();
        let max_left = f64::from(area.width()) - bounds.width / scale;
        let max_top = f64::from(area.height()) - bounds.height / scale;
        let left = (bounds.x / scale - f64::from(area.x()))
            .min(max_left)
            .max(0.0);
        let top = (bounds.y / scale - f64::from(area.y()))
            .min(max_top)
            .max(0.0);
        #[allow(
            clippy::cast_possible_truncation,
            reason = "margins are small whole pixels"
        )]
        let (left, top) = (left.round() as c_int, top.round() as c_int);
        // SAFETY: `gtk_window` and `monitor` outlive this block.
        unsafe {
            (api.set_monitor)(pointer, monitor.to_glib_none().0);
            (api.set_margin)(pointer, EDGE_LEFT, left);
            (api.set_margin)(pointer, EDGE_TOP, top);
        }
        debug!(label = owned.label(), left, top, "Layer surface placed");
    });
    if let Err(error) = queued {
        warn!(label = window.label(), %error, "Layer shell queue failed");
    }
}
