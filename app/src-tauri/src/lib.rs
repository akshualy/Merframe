mod analytics;
mod auctions;
pub mod commands;
pub mod envelope;
pub mod error;
pub mod event_feed;
mod focus;
pub mod gtk_theme;
pub mod images;
pub mod market;
pub mod market_bulk;
mod market_session;
pub mod notice;
pub mod overlay;
pub mod release_notes;
mod reset;
pub mod runtime;
pub mod settings;
pub mod sidebar;
pub mod state;
#[cfg(test)]
pub(crate) mod test_support;
pub mod tray;

use std::path::Path;
use std::sync::Arc;

use tauri::plugin::TauriPlugin;
use tauri::{Manager, Runtime, Url};
use tracing::{error, warn};
use tracing_subscriber::fmt::writer::MakeWriterExt;

use crate::event_feed::EventFeed;
use crate::state::{AppState, AppStateCell};

const MAIN_WINDOW: &str = "main";

pub fn closes_app(label: &str) -> bool {
    label == MAIN_WINDOW
}

pub fn is_own_page(url: &Url) -> bool {
    url.scheme() == "tauri"
        || url.host_str() == Some("tauri.localhost")
        || (cfg!(dev) && url.host_str() == Some("localhost"))
}

fn navigation_guard<R: Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("navigation-guard")
        .on_navigation(|webview, url| {
            if is_own_page(url) {
                return true;
            }
            warn!(window = webview.label(), %url, "Navigation outside the app refused");
            false
        })
        .build()
}

fn prepare_data_dir(data_dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;

        std::fs::set_permissions(data_dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn open_log(data_dir: &Path) -> std::io::Result<std::fs::File> {
    let path = data_dir.join(state::LOG_FILE);
    if std::fs::metadata(&path).is_ok_and(|log| log.len() > 4 * 1024 * 1024) {
        std::fs::rename(&path, path.with_extension("log.1"))?;
    }

    state::owner_only_file().append(true).open(&path)
}

fn init_tracing(data_dir: &Path) -> std::io::Result<()> {
    prepare_data_dir(data_dir)?;
    let file = open_log(data_dir)?;
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new("merframe_lib=debug,wf_=info")
            }),
        )
        .with_ansi(false)
        .with_writer(std::io::stderr.and(std::sync::Mutex::new(file)))
        .init();
    Ok(())
}

async fn publish_state(handle: tauri::AppHandle) {
    let cell = handle.state::<AppStateCell>();
    match AppState::build(&handle).await {
        Ok(state) => {
            let state = Arc::new(state);
            if cell.set(Ok(Arc::clone(&state))).is_err() {
                error!("App state built a second time");
            }
            overlay::apply_from(&handle, &state);
            runtime::start(&handle, &state);
        }
        Err(error) => {
            let message = format!("{error:#}");
            error!(message, "Startup failed");
            if cell.set(Err(message)).is_err() {
                error!("App state built a second time");
            }
        }
    }
}

fn commands<R: Runtime>() -> impl Fn(tauri::ipc::Invoke<R>) -> bool {
    tauri::generate_handler![
        commands::analytics::market_movers,
        commands::analytics::trade_analytics,
        commands::trades::record_trade,
        commands::trades::update_trade,
        commands::trades::delete_trade,
        commands::tabs::inventory_tab,
        commands::tabs::foundry_tab,
        commands::tabs::craft_tree,
        commands::tabs::mastery_tab,
        commands::tabs::resources_tab,
        commands::tabs::relic_planner_tab,
        commands::tabs::relic_plans,
        commands::tabs::rivens_tab,
        commands::tabs::riven_comparables,
        commands::tabs::stats_tab,
        commands::tabs::stats_deltas,
        commands::tabs::stats_openings,
        commands::tabs::stats_trades,
        commands::tabs::stats_item_history,
        commands::tabs::stats_item_choices,
        commands::tabs::toggle_favourite,
        commands::tabs::reset_checklist_tab,
        commands::tabs::set_reset_checklist_checked,
        commands::tabs::syndicates_tab,
        commands::tabs::relics_for,
        commands::app::game_status,
        commands::app::updates_supported,
        commands::app::release_notes,
        commands::app::unseen_release_notes,
        commands::app::gtk_theme_supported,
        #[cfg(target_os = "linux")]
        commands::app::gtk_theme_colours,
        commands::app::overlay_state,
        commands::app::overlay_page_ready,
        commands::app::overlay_notify,
        commands::app::overlay_test,
        commands::app::overlay_content_shrank,
        commands::app::rescan_inventory,
        commands::app::export,
        commands::app::pick_log_file,
        commands::app::settings_get,
        commands::app::settings_set,
        commands::app::sidebar_default,
        commands::app::tray_available,
        commands::app::close_window,
        commands::app::window_close_dialog_opened,
        commands::app::test_notifications,
        commands::market::market_login,
        commands::market::market_logout,
        commands::market::market_my_orders,
        commands::market::market_sale_safety,
        commands::market::market_post_order,
        commands::market::market_update_order,
        commands::market::market_close_order,
        commands::market::market_delete_order,
        commands::market::market_activity,
        commands::market::market_presence,
        commands::market::market_set_presence,
        commands::market::market_remove_all,
        commands::market::market_repair_order,
        commands::market::market_repair_orders,
        commands::market::market_stop_bulk_run,
        commands::market::market_set_visibility,
        commands::market::market_items,
        commands::market::market_item_orders,
        commands::market::market_post_riven,
        commands::market::market_my_auctions,
        commands::market::market_edit_auction,
        commands::market::market_set_auction_visible,
        commands::market::market_close_auction,
        commands::market::market_set_auctions_visibility,
        commands::world::worldstate,
        commands::world::invasion_weapon_parts,
        commands::world::bounty_alert_options,
        commands::world::arbitrations,
        commands::arbitrations::arbitration_runs,
        commands::arbitrations::arbitration_live_run,
        commands::arbitrations::delete_arbitration_run,
        commands::arbitrations::set_arbitration_run_vitus,
        commands::arbitrations::import_arbitration_log,
        commands::arbitrations::refresh_arbitration_runs,
        commands::arbitrations::export_arbitration_run,
        commands::app::app_log_file,
        commands::app::open_data_folder,
        commands::app::open_game_log_folder,
        commands::app::reset_merframe,
        commands::app::item_image,
        commands::app::prefetch_images,
    ]
}

pub fn run() {
    let context = tauri::generate_context!();
    #[cfg(target_os = "linux")]
    let startup = overlay::adopt_xwayland();
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::show_main_window(app);
        }))
        .plugin(reset::plugin())
        .plugin(navigation_guard())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_denylist(&overlay::KINDS.map(overlay::Kind::label))
                .build(),
        )
        .invoke_handler(commands())
        .on_window_event(|window, event| {
            if !closes_app(window.label()) {
                return;
            }

            match event {
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    tray::on_close_requested(window, api);
                }
                tauri::WindowEvent::Destroyed => window.app_handle().exit(0),
                _ => {}
            }
        })
        .on_menu_event(|app, event| tray::on_menu_event(app, &event))
        .on_tray_icon_event(|app, event| tray::on_icon_event(app, &event))
        .setup(move |app| {
            app.manage(EventFeed::default());

            if let Some(failed) = app.try_state::<reset::FailedReset>() {
                app.manage(AppStateCell::new_with(Some(Err(failed.0.clone()))));
                return Ok(());
            }

            app.manage(AppStateCell::new());
            init_tracing(&state::data_dir(app.handle())?)?;
            #[cfg(target_os = "linux")]
            tracing::info!(
                session = ?startup.session,
                x_display = startup.x_display,
                gdk_backend = ?startup.gdk_backend,
                overlays_wanted = startup.overlays_wanted,
                xwayland = startup.adopted,
                "Overlay backend chosen"
            );
            #[cfg(target_os = "linux")]
            gtk_theme::watch(app.handle());
            tauri::async_runtime::spawn(publish_state(app.handle().clone()));
            Ok(())
        });

    if let Err(error) = builder.run(context) {
        error!(%error, "Tauri run failed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::KINDS;

    #[test]
    fn main_window_closes_app() {
        assert!(closes_app("main"));
        for kind in KINDS {
            assert!(!closes_app(kind.label()));
        }
    }

    #[test]
    fn own_pages_only() {
        for own in ["tauri://localhost/index.html", "http://tauri.localhost/"] {
            assert!(is_own_page(&Url::parse(own).unwrap()), "{own}");
        }
        for foreign in [
            "https://warframe.market/im/chats",
            "http://tauri.localhost.example.com/",
            "file:///etc/passwd",
        ] {
            assert!(!is_own_page(&Url::parse(foreign).unwrap()), "{foreign}");
        }
    }

    #[test]
    fn log_rotation() {
        let dir = std::env::temp_dir().join("merframe-log-rotation");
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        prepare_data_dir(&dir).unwrap();
        let path = dir.join("merframe.log");
        std::fs::write(&path, vec![b'x'; 5 * 1024 * 1024]).unwrap();

        drop(open_log(&dir).unwrap());
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
        assert_eq!(
            std::fs::metadata(dir.join("merframe.log.1")).unwrap().len(),
            5 * 1024 * 1024
        );

        drop(open_log(&dir).unwrap());
        assert!(!dir.join("merframe.log.2").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;

            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
            assert_eq!(
                std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
                0o700
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
