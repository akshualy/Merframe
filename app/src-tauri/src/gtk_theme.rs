use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct GtkThemeColours {
    pub background: String,
    pub foreground: Option<String>,
    pub card: Option<String>,
    pub border: Option<String>,
    #[serde(rename = "muted-foreground")]
    pub muted_foreground: Option<String>,
    pub primary: Option<String>,
    pub secondary: Option<String>,
    pub accent: Option<String>,
    pub destructive: Option<String>,
    pub warning: Option<String>,
}

#[cfg(target_os = "linux")]
mod linux {
    use anyhow::Context as _;
    use gtk::prelude::{ObjectExt as _, StyleContextExt as _, WidgetExt as _};
    use tauri::{AppHandle, Runtime, WebviewWindow};

    use super::GtkThemeColours;
    use crate::runtime::{self, AppEvent};

    const SELECTION_TINT: f64 = 0.3;
    const WATCHED_SETTINGS: [&str; 2] = ["gtk-theme-name", "gtk-application-prefer-dark-theme"];

    fn mix(tint: gdk::RGBA, base: gdk::RGBA) -> gdk::RGBA {
        let blend = |tint: f64, base: f64| tint * SELECTION_TINT + base * (1.0 - SELECTION_TINT);
        gdk::RGBA::new(
            blend(tint.red(), base.red()),
            blend(tint.green(), base.green()),
            blend(tint.blue(), base.blue()),
            1.0,
        )
    }

    fn colours_of(context: &gtk::StyleContext) -> anyhow::Result<GtkThemeColours> {
        let css = |colour: gdk::RGBA| colour.to_str().to_string();
        let named = |name: &str| context.lookup_color(name);
        let background =
            named("theme_bg_color").context("The GTK theme has no background colour")?;
        let selected = named("theme_selected_bg_color");

        Ok(GtkThemeColours {
            background: css(background),
            foreground: named("theme_fg_color").map(css),
            card: named("theme_base_color").map(css),
            border: named("borders").map(css),
            muted_foreground: named("insensitive_fg_color").map(css),
            primary: selected.map(css),
            secondary: selected.map(|selected| css(mix(selected, background))),
            accent: named("success_color").map(css),
            destructive: named("error_color").map(css),
            warning: named("warning_color").map(css),
        })
    }

    pub async fn read<R: Runtime>(window: WebviewWindow<R>) -> anyhow::Result<GtkThemeColours> {
        let (sender, receiver) = tokio::sync::oneshot::channel();
        window.clone().run_on_main_thread(move || {
            let colours = window
                .gtk_window()
                .map_err(anyhow::Error::from)
                .and_then(|gtk_window| colours_of(&gtk_window.style_context()));
            let _ = sender.send(colours);
        })?;

        receiver
            .await
            .context("The window closed before the GTK theme was read")?
    }

    pub fn watch<R: Runtime>(app: &AppHandle<R>) {
        let Some(settings) = gtk::Settings::default() else {
            return;
        };

        for setting in WATCHED_SETTINGS {
            let app = app.clone();
            settings.connect_notify_local(Some(setting), move |_, _| {
                runtime::emit(&app, AppEvent::GtkThemeChanged);
            });
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux::{read, watch};
