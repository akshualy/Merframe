use std::cmp::Ordering;
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Runtime};
use tracing::{debug, warn};

use super::update_slots;
use super::window::Bounds;
use crate::settings::OverlayMonitorOrigin;
use crate::state::{AppState, read};

const DEFAULT_SCREEN: ScaledBounds = ScaledBounds {
    bounds: Bounds {
        width: 1920.0,
        height: 1080.0,
        x: 0.0,
        y: 0.0,
    },
    scale: 1.0,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ScaledBounds {
    pub(super) bounds: Bounds,
    pub(super) scale: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct OverlayMonitor {
    pub origin: OverlayMonitorOrigin,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub primary: bool,
    pub chosen: bool,
}

impl OverlayMonitor {
    fn bounds(self) -> Bounds {
        Bounds {
            width: f64::from(self.width),
            height: f64::from(self.height),
            x: f64::from(self.origin.x),
            y: f64::from(self.origin.y),
        }
    }

    /// What `XWayland` reports when the compositor scales it.
    fn logical_bounds(self) -> Bounds {
        self.bounds().scaled(1.0 / self.scale)
    }

    fn screen(self) -> ScaledBounds {
        ScaledBounds {
            bounds: self.bounds(),
            scale: self.scale,
        }
    }

    /// GDK rounds fractional scales up, so only the logical size is right on Wayland.
    fn logical_screen(self) -> ScaledBounds {
        ScaledBounds {
            bounds: self.logical_bounds(),
            scale: 1.0,
        }
    }
}

fn by_area(one: &Bounds, other: &Bounds) -> Ordering {
    one.area().total_cmp(&other.area())
}

fn contains(bounds: Bounds, x: f64, y: f64) -> bool {
    (bounds.x..bounds.x + bounds.width).contains(&x)
        && (bounds.y..bounds.y + bounds.height).contains(&y)
}

/// `rect` can be physical or logical pixels depending on the compositor, so try both.
fn monitor_under(monitors: &[OverlayMonitor], rect: Bounds) -> Option<&OverlayMonitor> {
    let (x, y) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    monitors
        .iter()
        .find(|monitor| contains(monitor.bounds(), x, y))
        .or_else(|| {
            monitors
                .iter()
                .find(|monitor| contains(monitor.logical_bounds(), x, y))
        })
}

/// With `layer_shell`, `window` only decides which monitor to use. `XWayland` and Wayland
/// coordinates don't match when scaling is on.
fn pick_screen(
    monitors: &[OverlayMonitor],
    window: Option<Bounds>,
    layer_shell: bool,
) -> ScaledBounds {
    let screen = |monitor: &OverlayMonitor| {
        if layer_shell {
            monitor.logical_screen()
        } else {
            monitor.screen()
        }
    };
    let game = window.and_then(|rect| {
        if layer_shell {
            return monitor_under(monitors, rect).map(screen);
        }
        monitors
            .iter()
            .filter_map(|monitor| {
                rect.overlap(monitor.bounds())
                    .map(|part| (part, monitor.scale))
            })
            .max_by(|(one, _), (other, _)| by_area(one, other))
            .map(|(bounds, scale)| ScaledBounds { bounds, scale })
    });
    monitors
        .iter()
        .find(|monitor| monitor.chosen)
        .map(screen)
        .or(game)
        .or_else(|| {
            monitors
                .iter()
                .find(|monitor| monitor.primary)
                // Wayland has no primary monitor.
                .or_else(|| monitors.first())
                .map(screen)
        })
        .unwrap_or(DEFAULT_SCREEN)
}

fn monitors<R: Runtime>(
    app: &AppHandle<R>,
    chosen: Option<OverlayMonitorOrigin>,
) -> Vec<OverlayMonitor> {
    let primary = app
        .primary_monitor()
        .ok()
        .flatten()
        .map(|monitor| *monitor.position());
    match app.available_monitors() {
        Ok(monitors) => monitors
            .iter()
            .map(|monitor| {
                let origin = OverlayMonitorOrigin {
                    x: monitor.position().x,
                    y: monitor.position().y,
                };
                OverlayMonitor {
                    origin,
                    width: monitor.size().width,
                    height: monitor.size().height,
                    scale: monitor.scale_factor(),
                    primary: primary == Some(*monitor.position()),
                    chosen: chosen == Some(origin),
                }
            })
            .collect(),
        Err(error) => {
            warn!(%error, "Monitor list unavailable");
            Vec::new()
        }
    }
}

pub(super) fn current_screen<R: Runtime>(
    app: &AppHandle<R>,
    state: &Arc<AppState>,
) -> ScaledBounds {
    let chosen = read(&state.settings).overlays.overlay_monitor;
    let pid = read(&state.status).pid;
    let window = pid.and_then(game_window);
    let monitors = monitors(app, chosen);
    #[cfg(target_os = "linux")]
    let layer_shell = super::session::uses_layer_shell();
    #[cfg(not(target_os = "linux"))]
    let layer_shell = false;
    let screen = pick_screen(&monitors, window, layer_shell);

    debug!(?screen, ?window, ?chosen, "Overlay screen read");

    update_slots(app, state, |slots| {
        let changed = slots.monitors != monitors;
        slots.monitors = monitors;
        changed
    });

    screen
}

#[cfg(target_os = "linux")]
fn game_window(pid: u32) -> Option<Bounds> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, MapState};

    let (connection, screen) = x11rb::connect(None).ok()?;
    let root = connection.setup().roots.get(screen)?.root;
    let atom = |name: &[u8]| Some(connection.intern_atom(true, name).ok()?.reply().ok()?.atom);
    let client_list = atom(b"_NET_CLIENT_LIST")?;
    let wm_pid = atom(b"_NET_WM_PID")?;
    let clients = connection
        .get_property(false, root, client_list, AtomEnum::WINDOW, 0, u32::MAX)
        .ok()?
        .reply()
        .ok()?;
    let pid_requests: Vec<_> = clients
        .value32()?
        .map(|window| {
            let cookie = connection.get_property(false, window, wm_pid, AtomEnum::CARDINAL, 0, 1);
            (window, cookie)
        })
        .collect();
    let rect = |window: u32| {
        let attributes = connection
            .get_window_attributes(window)
            .ok()?
            .reply()
            .ok()?;
        if attributes.map_state != MapState::VIEWABLE {
            return None;
        }

        let geometry = connection.get_geometry(window).ok()?.reply().ok()?;
        let origin = connection
            .translate_coordinates(window, root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        Some(Bounds {
            width: f64::from(geometry.width),
            height: f64::from(geometry.height),
            x: f64::from(origin.dst_x),
            y: f64::from(origin.dst_y),
        })
    };

    pid_requests
        .into_iter()
        .filter_map(|(window, cookie)| {
            let property = cookie.ok()?.reply().ok()?;
            let owned = property.value32()?.next() == Some(pid);
            owned.then_some(window)
        })
        .filter_map(rect)
        .max_by(by_area)
}

#[cfg(windows)]
fn game_window(pid: u32) -> Option<Bounds> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::EnumWindows;
    use windows_sys::core::BOOL;

    unsafe extern "system" fn collect(window: HWND, windows: LPARAM) -> BOOL {
        // SAFETY: `windows` is the address of the vector EnumWindows was given below.
        unsafe { (*(windows as *mut Vec<HWND>)).push(window) };
        1
    }

    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: `collect` only pushes into `windows`.
    unsafe { EnumWindows(Some(collect), &raw mut windows as LPARAM) };
    windows
        .into_iter()
        .filter_map(|window| client_rect(window, pid))
        .max_by(by_area)
}

#[cfg(windows)]
fn client_rect(window: windows_sys::Win32::Foundation::HWND, pid: u32) -> Option<Bounds> {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    };

    let mut owner = 0;
    // SAFETY: `window` came from EnumWindows and `owner` is a live local.
    unsafe { GetWindowThreadProcessId(window, &raw mut owner) };
    if owner != pid {
        return None;
    }

    let mut client = RECT::default();
    let mut origin = POINT::default();
    // SAFETY: `window` and both pointers are live locals.
    let shown = unsafe {
        IsWindowVisible(window) != 0
            && IsIconic(window) == 0
            && GetClientRect(window, &raw mut client) != 0
            && ClientToScreen(window, &raw mut origin) != 0
    };
    shown.then(|| Bounds {
        width: f64::from(client.right),
        height: f64::from(client.bottom),
        x: f64::from(origin.x),
        y: f64::from(origin.y),
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn game_window(_: u32) -> Option<Bounds> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side_by_side() -> Vec<OverlayMonitor> {
        let monitor = |x, y, width, height, primary| OverlayMonitor {
            origin: OverlayMonitorOrigin { x, y },
            width,
            height,
            scale: 1.0,
            primary,
            chosen: false,
        };
        vec![
            monitor(0, 360, 1920, 1080, true),
            monitor(1920, 0, 2560, 1440, false),
        ]
    }

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Bounds {
        Bounds {
            width,
            height,
            x,
            y,
        }
    }

    #[test]
    fn primary_without_game_window() {
        let monitors = side_by_side();
        assert_eq!(pick_screen(&monitors, None, false), monitors[0].screen());
        assert_eq!(pick_screen(&[], None, false), DEFAULT_SCREEN);
    }

    #[test]
    fn windowed_game_largest_overlap() {
        let straddling = rect(1600.0, 100.0, 1600.0, 900.0);
        assert_eq!(
            pick_screen(&side_by_side(), Some(straddling), false),
            ScaledBounds {
                bounds: rect(1920.0, 100.0, 1280.0, 900.0),
                scale: 1.0,
            }
        );
    }

    #[test]
    fn chosen_monitor_wins() {
        let mut monitors = side_by_side();
        monitors[0].chosen = true;
        let fullscreen = rect(1920.0, 0.0, 2560.0, 1440.0);
        assert_eq!(
            pick_screen(&monitors, Some(fullscreen), false),
            monitors[0].screen()
        );
    }

    #[test]
    fn layer_shell_takes_the_whole_monitor_under_the_game() {
        let mut monitors = side_by_side();
        monitors[1].scale = 2.0;
        let straddling = rect(1600.0, 100.0, 1600.0, 900.0);
        assert_eq!(
            pick_screen(&monitors, Some(straddling), true),
            monitors[1].logical_screen()
        );

        let scaled_4k = OverlayMonitor {
            origin: OverlayMonitorOrigin { x: 0, y: 0 },
            width: 3840,
            height: 2160,
            scale: 2.0,
            primary: true,
            chosen: false,
        };
        let logical_fullscreen = rect(0.0, 0.0, 1920.0, 1080.0);
        assert_eq!(
            pick_screen(&[scaled_4k], Some(logical_fullscreen), true),
            scaled_4k.logical_screen()
        );
    }

    #[test]
    fn layer_shell_fractional_scale_without_primary() {
        // 1920x1080 at 1.5 as GDK reports it on Wayland.
        let monitor = OverlayMonitor {
            origin: OverlayMonitorOrigin { x: 0, y: 0 },
            width: 2560,
            height: 1440,
            scale: 2.0,
            primary: false,
            chosen: false,
        };
        assert_eq!(
            pick_screen(&[monitor], None, true),
            ScaledBounds {
                bounds: rect(0.0, 0.0, 1280.0, 720.0),
                scale: 1.0,
            }
        );
    }
}
