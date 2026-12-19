use std::sync::atomic::{AtomicBool, Ordering};

use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, CloseRequestApi, Manager, Runtime, Window};
use tracing::warn;

use crate::MAIN_WINDOW;
#[cfg(target_os = "linux")]
use crate::overlay::gdk_uses_x11;
use crate::runtime::{self, APP_TITLE, AppEvent};
use crate::settings::{FirstStartDisclosure, TrayIconStyle, WindowCloseBehavior};
use crate::state::{AppStateCell, read};

const TRAY_ID: &str = "main";
const SHOW_ITEM: &str = "show";
const QUIT_ITEM: &str = "quit";

static UNACKNOWLEDGED_ASK: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MainWindowCloseAction {
    Close,
    Ask,
    HideToTray,
}

fn close_action(
    behavior: Option<WindowCloseBehavior>,
    unacknowledged_ask: bool,
    tray_available: impl FnOnce() -> bool,
) -> MainWindowCloseAction {
    let with_tray = match behavior {
        None | Some(WindowCloseBehavior::Quit) => return MainWindowCloseAction::Close,
        Some(WindowCloseBehavior::Ask) if unacknowledged_ask => {
            return MainWindowCloseAction::Close;
        }
        Some(WindowCloseBehavior::Ask) => MainWindowCloseAction::Ask,
        Some(WindowCloseBehavior::MinimizeToTray) => MainWindowCloseAction::HideToTray,
    };

    if tray_available() {
        with_tray
    } else {
        MainWindowCloseAction::Close
    }
}

fn chosen_close_behavior<R: Runtime>(app: &AppHandle<R>) -> Option<WindowCloseBehavior> {
    let cell = app.state::<AppStateCell>();
    let Some(Ok(state)) = cell.get() else {
        return None;
    };

    let settings = read(&state.settings);
    (settings.first_start_disclosure != FirstStartDisclosure::Pending)
        .then_some(settings.window_close_behavior)
}

pub fn on_close_requested<R: Runtime>(window: &Window<R>, api: &CloseRequestApi) {
    let app = window.app_handle();

    match close_action(
        chosen_close_behavior(app),
        UNACKNOWLEDGED_ASK.load(Ordering::Acquire),
        available,
    ) {
        MainWindowCloseAction::Close => {}
        MainWindowCloseAction::Ask => {
            api.prevent_close();
            UNACKNOWLEDGED_ASK.store(true, Ordering::Release);
            runtime::emit(app, AppEvent::WindowCloseRequested);
        }
        MainWindowCloseAction::HideToTray => {
            if !set_icon_visible(app, true) {
                return;
            }

            api.prevent_close();
            if let Err(error) = window.hide() {
                warn!(%error, "Hiding the main window failed");
                set_icon_visible(app, false);
            }
        }
    }
}

pub fn acknowledge_ask() {
    UNACKNOWLEDGED_ASK.store(false, Ordering::Release);
}

fn set_icon_visible<R: Runtime>(app: &AppHandle<R>, visible: bool) -> bool {
    let set = match app.tray_by_id(TRAY_ID) {
        Some(icon) => icon.set_visible(visible),
        None if visible => build_icon(app).map(drop),
        None => Ok(()),
    };

    if let Err(error) = &set {
        warn!(%error, "Updating the tray icon failed");
    }

    set.is_ok()
}

fn build_icon<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<TrayIcon<R>> {
    let show = MenuItem::with_id(app, SHOW_ITEM, "Show Merframe", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT_ITEM, "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip(APP_TITLE)
        .menu(&menu)
        .show_menu_on_left_click(false);
    if let Some(icon) = icon_image(app, chosen_icon_style(app)) {
        builder = builder.icon(icon);
    }

    builder.build(app)
}

fn chosen_icon_style<R: Runtime>(app: &AppHandle<R>) -> TrayIconStyle {
    let cell = app.state::<AppStateCell>();
    match cell.get() {
        Some(Ok(state)) => read(&state.settings).tray_icon_style,
        _ => TrayIconStyle::default(),
    }
}

fn icon_image<R: Runtime>(app: &AppHandle<R>, style: TrayIconStyle) -> Option<Image<'_>> {
    match style {
        TrayIconStyle::Color => app.default_window_icon().cloned(),
        TrayIconStyle::White => Some(tauri::include_image!("icons/tray-white.png")),
        TrayIconStyle::Black => Some(tauri::include_image!("icons/tray-black.png")),
    }
}

pub fn set_icon_style<R: Runtime>(app: &AppHandle<R>, style: TrayIconStyle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };

    if let Err(error) = tray.set_icon(icon_image(app, style)) {
        warn!(%error, "Updating the tray icon style failed");
    }
}

pub fn on_menu_event<R: Runtime>(app: &AppHandle<R>, event: &MenuEvent) {
    match event.id().as_ref() {
        SHOW_ITEM => show_main_window(app),
        QUIT_ITEM => app.exit(0),
        _ => {}
    }
}

pub fn on_icon_event<R: Runtime>(app: &AppHandle<R>, event: &TrayIconEvent) {
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        ..
    } = event
    {
        show_main_window(app);
    }
}

pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };

    let shown = window
        .show()
        .and_then(|()| window.unminimize())
        .and_then(|()| window.set_focus());
    if let Err(error) = shown {
        warn!(%error, "Showing the main window failed");
        return;
    }

    let handle = app.clone();
    let queued = app.run_on_main_thread(move || {
        set_icon_visible(&handle, false);
    });
    if let Err(error) = queued {
        warn!(%error, "Scheduling the tray icon update failed");
    }
}

#[cfg(not(target_os = "linux"))]
pub fn available() -> bool {
    true
}

#[cfg(target_os = "linux")]
pub fn available() -> bool {
    status_notifier_host_registered() || xembed_tray_usable()
}

#[cfg(target_os = "linux")]
fn status_notifier_host_registered() -> bool {
    use gtk::gio::{self, DBusCallFlags};
    use gtk::glib::{Variant, prelude::ToVariant as _};

    const WATCHER: &str = "org.kde.StatusNotifierWatcher";

    gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .and_then(|bus| {
            bus.call_sync(
                Some(WATCHER),
                "/StatusNotifierWatcher",
                "org.freedesktop.DBus.Properties",
                "Get",
                Some(&(WATCHER, "IsStatusNotifierHostRegistered").to_variant()),
                None,
                DBusCallFlags::NO_AUTO_START,
                500,
                gio::Cancellable::NONE,
            )
        })
        .ok()
        .and_then(|reply| reply.get::<(Variant,)>())
        .and_then(|(registered,)| registered.get::<bool>())
        == Some(true)
}

#[cfg(target_os = "linux")]
fn xembed_tray_usable() -> bool {
    use x11rb::protocol::xproto::{ConnectionExt as _, Window};

    fn tray_owner() -> Option<Window> {
        let (connection, screen) = x11rb::connect(None).ok()?;
        let selection = format!("_NET_SYSTEM_TRAY_S{screen}");
        let atom = connection
            .intern_atom(true, selection.as_bytes())
            .ok()?
            .reply()
            .ok()?
            .atom;
        let owner = connection.get_selection_owner(atom).ok()?.reply().ok()?;
        Some(owner.owner)
    }

    gdk_uses_x11() && tray_owner().is_some_and(|owner| owner != x11rb::NONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_window_close() {
        let cases = [
            (
                Some(WindowCloseBehavior::Ask),
                false,
                true,
                MainWindowCloseAction::Ask,
            ),
            (
                Some(WindowCloseBehavior::Ask),
                true,
                true,
                MainWindowCloseAction::Close,
            ),
            (
                Some(WindowCloseBehavior::Ask),
                false,
                false,
                MainWindowCloseAction::Close,
            ),
            (
                Some(WindowCloseBehavior::MinimizeToTray),
                false,
                true,
                MainWindowCloseAction::HideToTray,
            ),
            (
                Some(WindowCloseBehavior::MinimizeToTray),
                true,
                true,
                MainWindowCloseAction::HideToTray,
            ),
            (
                Some(WindowCloseBehavior::MinimizeToTray),
                false,
                false,
                MainWindowCloseAction::Close,
            ),
            (
                Some(WindowCloseBehavior::Quit),
                false,
                true,
                MainWindowCloseAction::Close,
            ),
            (None, false, true, MainWindowCloseAction::Close),
        ];
        for (behavior, unacknowledged_ask, tray_available, action) in cases {
            assert_eq!(
                close_action(behavior, unacknowledged_ask, || tray_available),
                action,
                "{behavior:?} {unacknowledged_ask} {tray_available}"
            );
        }
    }
}
