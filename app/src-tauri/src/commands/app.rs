use std::sync::Arc;

use anyhow::Context;
use chrono::Utc;
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder};
use tauri_plugin_opener::OpenerExt;

use super::{Shared, ask_path, game_log_path, pick_log, ready};
use crate::error::{CommandError, CommandResult};
use crate::event_feed::{self, EventFeed};
use crate::overlay;
use crate::release_notes::{self, MerframeReleaseNotes};
use crate::reset;
use crate::runtime::{self, AppEvent};
use crate::settings::{self, Settings};
use crate::sidebar::{SidebarEntry, SidebarSettings};
use crate::state::{GameStatus, LOG_FILE, lock, read};
use crate::tray;

#[tauri::command]
pub async fn game_status(state: Shared<'_>) -> CommandResult<GameStatus> {
    let state = ready(&state).await?;
    Ok(state.status_snapshot())
}

#[tauri::command]
pub fn gtk_theme_supported() -> bool {
    cfg!(target_os = "linux")
}

#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn gtk_theme_colours<R: Runtime>(
    window: tauri::WebviewWindow<R>,
) -> CommandResult<crate::gtk_theme::GtkThemeColours> {
    Ok(crate::gtk_theme::read(window).await?)
}

#[tauri::command]
pub fn updates_supported() -> bool {
    tauri::utils::platform::bundle_type().is_some()
}

#[tauri::command]
pub async fn release_notes(
    state: Shared<'_>,
    version: String,
) -> CommandResult<Option<MerframeReleaseNotes>> {
    let state = ready(&state).await?;
    Ok(release_notes::fetch(&state.http, &version).await?)
}

#[tauri::command]
pub async fn unseen_release_notes<R: Runtime>(
    app: AppHandle<R>,
    state: Shared<'_>,
) -> CommandResult<Option<MerframeReleaseNotes>> {
    let state = ready(&state).await?;
    let version = env!("CARGO_PKG_VERSION");

    if settings::seen_release(&app)?.as_deref() == Some(version) {
        return Ok(None);
    }

    if !read(&state.settings).updates.show_release_notes {
        settings::remember_seen_release(&app, version)?;
        return Ok(None);
    }

    let notes = release_notes::fetch(&state.http, version).await?;
    if notes.is_some() {
        settings::remember_seen_release(&app, version)?;
    }

    Ok(notes.filter(|notes| !notes.changes.is_empty()))
}

#[tauri::command]
pub async fn overlay_state(state: Shared<'_>) -> CommandResult<overlay::OverlayState> {
    Ok(ready(&state).await?.overlays.snapshot())
}

#[tauri::command]
pub async fn overlay_page_ready<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    state: Shared<'_>,
) -> CommandResult<()> {
    overlay::on_page_ready(window.app_handle(), &ready(&state).await?, window.label());
    Ok(())
}

#[tauri::command]
pub async fn overlay_notify<R: Runtime>(
    app: AppHandle<R>,
    state: Shared<'_>,
    title: String,
    body: String,
) -> CommandResult<()> {
    overlay::notify(&app, &ready(&state).await?, title, body);
    Ok(())
}

#[tauri::command]
pub async fn overlay_test<R: Runtime>(
    app: AppHandle<R>,
    state: Shared<'_>,
    kind: overlay::Kind,
) -> CommandResult<()> {
    overlay::toggle_preview(&app, &ready(&state).await?, kind)?;
    Ok(())
}

#[tauri::command]
pub async fn overlay_content_shrank<R: Runtime>(window: tauri::WebviewWindow<R>) {
    overlay::on_content_shrank(&window);
}

#[tauri::command]
pub async fn rescan_inventory<R: Runtime>(
    app: AppHandle<R>,
    state: Shared<'_>,
) -> CommandResult<GameStatus> {
    let state = ready(&state).await?;
    if runtime::acquire(&app, &state).await {
        Ok(state.status_snapshot())
    } else {
        let status = state.status_snapshot();
        Err(CommandError::from(
            status
                .last_scan_error
                .unwrap_or_else(|| "The inventory scan failed".to_owned()),
        ))
    }
}

#[tauri::command]
pub async fn export<R: Runtime>(
    app: AppHandle<R>,
    state: Shared<'_>,
) -> CommandResult<Option<String>> {
    let state = ready(&state).await?;
    let dialog = app.dialog().file().set_title("Export inventory JSON");
    let Some(dir) = ask_path(dialog, FileDialogBuilder::blocking_pick_folder).await? else {
        return Ok(None);
    };

    let target = dir.clone();
    let sale_safety = read(&state.settings).sale_safety;
    tauri::async_runtime::spawn_blocking(move || {
        lock(&state.core).export(&target, sale_safety.into(), Utc::now())
    })
    .await??;
    Ok(Some(dir.display().to_string()))
}

#[tauri::command]
pub async fn pick_log_file<R: Runtime>(app: AppHandle<R>) -> CommandResult<Option<String>> {
    let picked = pick_log(&app, "Choose EE.log").await?;
    Ok(picked.map(|path| path.display().to_string()))
}

#[tauri::command]
pub fn sidebar_default() -> Vec<SidebarEntry> {
    SidebarSettings::default().sidebar
}

#[tauri::command]
pub async fn settings_get(state: Shared<'_>) -> CommandResult<Settings> {
    let state = ready(&state).await?;
    Ok(read(&state.settings).clone())
}

#[tauri::command]
pub async fn settings_set<R: Runtime>(
    app: AppHandle<R>,
    state: Shared<'_>,
    settings: Settings,
) -> CommandResult<Settings> {
    let state = ready(&state).await?;
    settings.event_feed.check()?;
    let previous = settings::apply(&app, &state, &settings)?;
    if previous.alerts != settings.alerts {
        runtime::emit(&app, AppEvent::WorldStateUpdated);
    }
    if previous.tray_icon_style != settings.tray_icon_style {
        tray::set_icon_style(&app, settings.tray_icon_style);
    }
    overlay::apply_from(&app, &state);
    runtime::start(&app, &state);
    app.state::<EventFeed>().configure(settings.event_feed);
    if previous.event_feed != settings.event_feed {
        event_feed::publish_reset_checklist(&app, &state);
    }

    Ok(settings)
}

#[tauri::command]
pub async fn tray_available() -> bool {
    tray::available()
}

#[tauri::command]
pub async fn close_window<R: Runtime>(window: tauri::Window<R>) -> CommandResult<()> {
    window.close()?;
    Ok(())
}

#[tauri::command]
pub fn window_close_dialog_opened() {
    tray::acknowledge_ask();
}

#[tauri::command]
pub async fn test_notifications<R: Runtime>(
    app: AppHandle<R>,
    state: Shared<'_>,
    settings: Settings,
) -> CommandResult<()> {
    let state = ready(&state).await?;
    runtime::test_notifications(&app, &state, &settings).await?;
    Ok(())
}

#[tauri::command]
pub async fn app_log_file(state: Shared<'_>) -> CommandResult<String> {
    let state = ready(&state).await?;
    Ok(state.data_dir.join(LOG_FILE).display().to_string())
}

#[tauri::command]
pub async fn open_data_folder<R: Runtime>(
    app: AppHandle<R>,
    state: Shared<'_>,
) -> CommandResult<()> {
    let state = ready(&state).await?;
    Ok(app
        .opener()
        .reveal_item_in_dir(state.data_dir.join(LOG_FILE))
        .context("Opening the data folder")?)
}

#[tauri::command]
pub async fn open_game_log_folder<R: Runtime>(
    app: AppHandle<R>,
    state: Shared<'_>,
) -> CommandResult<()> {
    let state = ready(&state).await?;
    Ok(app
        .opener()
        .reveal_item_in_dir(game_log_path(&state)?)
        .context("Opening the EE.log folder")?)
}

#[tauri::command]
pub async fn reset_merframe<R: Runtime>(app: AppHandle<R>) -> CommandResult<()> {
    Ok(reset::request(&app)?)
}

#[tauri::command]
pub async fn item_image(state: Shared<'_>, image_name: String) -> CommandResult<String> {
    let state = ready(&state).await?;
    state.images.get(&image_name).await
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct ImagePath {
    pub name: String,
    pub path: String,
}

#[tauri::command]
pub async fn prefetch_images(
    state: Shared<'_>,
    names: Vec<String>,
) -> CommandResult<Vec<ImagePath>> {
    let state = ready(&state).await?;
    let mut wanted = names;
    wanted.sort_unstable();
    wanted.dedup();
    let requests = wanted
        .into_iter()
        .map(|name| {
            let shared = Arc::clone(&state);
            async move {
                let path = shared.images.get(&name).await.ok()?;
                Some(ImagePath { name, path })
            }
        })
        .collect::<Vec<_>>();
    let held = futures_util::future::join_all(requests)
        .await
        .into_iter()
        .flatten()
        .collect();
    Ok(held)
}
