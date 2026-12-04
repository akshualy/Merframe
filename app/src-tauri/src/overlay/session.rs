use std::path::Path;
#[cfg(target_os = "linux")]
use std::path::PathBuf;
use std::sync::OnceLock;

use serde::Serialize;

use crate::settings::OverlayMode;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Session {
    Windows,
    LinuxX11,
    LinuxXWayland,
    LinuxWayland,
    LinuxLayerShell,
    LinuxWaylandRestart,
    #[default]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GdkBackend {
    X11,
    Wayland,
    Other,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Startup {
    pub session: Session,
    pub x_display: Option<u32>,
    pub gdk_backend: Option<GdkBackend>,
    pub overlays_wanted: bool,
    pub layer_shell: bool,
    pub adopted: bool,
}

static STARTUP: OnceLock<Startup> = OnceLock::new();

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct OverlaySupport {
    pub windows_possible: bool,
    pub layer_shell_possible: bool,
    pub detail: String,
}

pub fn session_of(
    os: &str,
    session_type: Option<&str>,
    wayland_display: Option<&str>,
    x11: bool,
) -> Session {
    match os {
        "windows" => Session::Windows,
        "linux" => {
            let wayland = session_type.is_some_and(|value| value.eq_ignore_ascii_case("wayland"))
                || wayland_display.is_some_and(|value| !value.is_empty());
            match (wayland, x11) {
                (true, true) => Session::LinuxXWayland,
                (true, false) => Session::LinuxWayland,
                (false, _) => Session::LinuxX11,
            }
        }
        _ => Session::Other,
    }
}

pub fn gdk_backend_of(value: &str) -> Option<GdkBackend> {
    let first = value.split(',').next()?.trim();
    match first {
        "" => None,
        "x11" => Some(GdkBackend::X11),
        "wayland" => Some(GdkBackend::Wayland),
        _ => Some(GdkBackend::Other),
    }
}

pub fn x_display_number(display: &str) -> Option<u32> {
    let (host, tail) = display.rsplit_once(':')?;
    if !host.is_empty() && host != "unix" {
        return None;
    }
    tail.split_once('.')
        .map_or(tail, |(number, _)| number)
        .parse()
        .ok()
}

#[cfg(target_os = "linux")]
pub fn x_display_listening(number: u32) -> bool {
    std::os::unix::net::UnixStream::connect(format!("/tmp/.X11-unix/X{number}")).is_ok()
}

impl Startup {
    pub fn layer_shell_possible(&self) -> bool {
        self.session == Session::LinuxWayland
            && matches!(self.gdk_backend, None | Some(GdkBackend::Wayland))
    }

    pub fn adopts_x11(&self) -> bool {
        self.session == Session::LinuxWayland
            && !self.layer_shell
            && self.x_display.is_some()
            && self.gdk_backend.is_none()
            && self.overlays_wanted
    }

    pub fn gdk_uses_x11(&self) -> bool {
        match self.gdk_backend {
            Some(GdkBackend::X11) => true,
            Some(GdkBackend::Wayland) => false,
            Some(GdkBackend::Other) | None => self.session == Session::LinuxX11 || self.adopted,
        }
    }
}

fn session_from_env(x11: bool) -> Session {
    let session_type = std::env::var("XDG_SESSION_TYPE").ok();
    let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
    session_of(
        std::env::consts::OS,
        session_type.as_deref(),
        wayland_display.as_deref(),
        x11,
    )
}

pub(super) fn is_nvidia_driver_loaded() -> bool {
    Path::new("/proc/driver/nvidia/version").exists()
}

#[cfg(target_os = "linux")]
pub fn adopt_xwayland() -> Startup {
    let x_display = std::env::var("DISPLAY")
        .ok()
        .and_then(|display| x_display_number(&display))
        .filter(|number| x_display_listening(*number));
    let document = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .map(|base| {
            base.join(crate::state::DATA_DIR)
                .join(crate::settings::STORE_FILE)
        })
        .and_then(|path| std::fs::read(path).ok())
        .unwrap_or_default();
    let mut startup = Startup {
        session: session_from_env(false),
        x_display,
        gdk_backend: std::env::var("GDK_BACKEND")
            .ok()
            .and_then(|value| gdk_backend_of(&value)),
        overlays_wanted: crate::settings::wants_overlay_windows(&document),
        layer_shell: false,
        adopted: false,
    };
    startup.layer_shell = startup.layer_shell_possible()
        && crate::settings::wants_layer_shell(&document)
        && super::layer_shell::usable();
    startup.adopted = startup.adopts_x11();
    if startup.adopted {
        gdk::set_allowed_backends("x11");
    }
    // WebKit's DMA-BUF renderer is broken on NVIDIA under X11, all windows end up blank
    // ("Failed to create GBM buffer").
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()
        && startup.gdk_uses_x11()
        && is_nvidia_driver_loaded()
    {
        // SAFETY: runs at the top of `run()`, before Tauri or any other thread starts.
        unsafe { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1") };
    }
    *STARTUP.get_or_init(|| startup)
}

#[cfg(target_os = "linux")]
pub(super) fn uses_layer_shell() -> bool {
    STARTUP.get().is_some_and(|startup| startup.layer_shell)
}

#[cfg(target_os = "linux")]
pub fn gdk_uses_x11() -> bool {
    STARTUP.get().is_some_and(Startup::gdk_uses_x11)
}

pub fn support_for(session: Session) -> OverlaySupport {
    let (windows_possible, detail) = match session {
        Session::Windows | Session::LinuxX11 => (
            true,
            "The overlays stay above the game and let clicks through.",
        ),
        Session::LinuxXWayland => (
            true,
            "The overlays run on XWayland, stay above a game that also runs there and let clicks through. They may not show above a game running natively on Wayland. If they don't, try layer shell.",
        ),
        Session::LinuxLayerShell => (
            true,
            "The overlays are layer-shell surfaces on this Wayland compositor, stay above the game and let clicks through.",
        ),
        Session::LinuxWaylandRestart => (
            false,
            "The overlays move onto XWayland when Merframe restarts. Until then they render in this tab.",
        ),
        Session::LinuxWayland => (
            false,
            "Merframe runs natively on Wayland, where overlays need layer shell to go over the game. Without it they render in this tab.",
        ),
        Session::Other => (false, "This platform has no overlay windows."),
    };
    OverlaySupport {
        windows_possible,
        layer_shell_possible: false,
        detail: detail.to_owned(),
    }
}

pub fn probe() -> OverlaySupport {
    let startup = STARTUP.get().copied().unwrap_or_default();
    OverlaySupport {
        layer_shell_possible: startup.layer_shell_possible(),
        ..support_for(startup.reported(session_from_env(startup.gdk_uses_x11())))
    }
}

impl Startup {
    fn reported(&self, session: Session) -> Session {
        match session {
            Session::LinuxWayland if self.layer_shell => Session::LinuxLayerShell,
            Session::LinuxWayland if self.x_display.is_some() && self.gdk_backend.is_none() => {
                Session::LinuxWaylandRestart
            }
            session => session,
        }
    }
}

pub fn uses_windows(mode: OverlayMode, support: &OverlaySupport) -> bool {
    match mode {
        OverlayMode::Auto => support.windows_possible,
        OverlayMode::Windows => true,
        OverlayMode::Tab => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::OverlayMode;

    #[test]
    fn session_support_matrix() {
        assert_eq!(session_of("windows", None, None, false), Session::Windows);
        assert_eq!(
            session_of("linux", Some("x11"), None, false),
            Session::LinuxX11
        );
        assert_eq!(session_of("linux", None, None, false), Session::LinuxX11);
        assert_eq!(
            session_of("linux", Some("wayland"), None, false),
            Session::LinuxWayland
        );
        assert_eq!(
            session_of("linux", Some("wayland"), None, true),
            Session::LinuxXWayland
        );
        assert_eq!(
            session_of("linux", Some("Wayland"), None, false),
            Session::LinuxWayland
        );
        assert_eq!(
            session_of("linux", Some("tty"), Some("wayland-0"), false),
            Session::LinuxWayland
        );
        assert_eq!(
            session_of("linux", Some("x11"), Some(""), false),
            Session::LinuxX11
        );
        assert_eq!(session_of("macos", None, None, false), Session::Other);

        for session in [
            Session::Windows,
            Session::LinuxX11,
            Session::LinuxXWayland,
            Session::LinuxLayerShell,
        ] {
            let support = support_for(session);
            assert!(support.windows_possible);
            assert!(support.detail.contains("let clicks through"));
        }
        for session in [
            Session::LinuxWaylandRestart,
            Session::LinuxWayland,
            Session::Other,
        ] {
            assert!(!support_for(session).windows_possible);
        }
        assert!(
            support_for(Session::LinuxWaylandRestart)
                .detail
                .starts_with("The overlays move onto XWayland when Merframe restarts")
        );
        assert!(
            support_for(Session::LinuxWayland)
                .detail
                .contains("need layer shell")
        );
    }

    #[test]
    fn local_x_display_number() {
        assert_eq!(x_display_number(":0"), Some(0));
        assert_eq!(x_display_number(":1.0"), Some(1));
        assert_eq!(x_display_number("unix:0"), Some(0));
        assert_eq!(x_display_number(":0.x"), Some(0));
        assert_eq!(x_display_number(""), None);
        assert_eq!(x_display_number(":"), None);
        assert_eq!(x_display_number(":abc"), None);
        assert_eq!(x_display_number("localhost:10.0"), None);
        assert_eq!(x_display_number("somehost:0"), None);
    }

    #[test]
    fn gdk_backend_decides_x11() {
        assert_eq!(gdk_backend_of("x11,wayland"), Some(GdkBackend::X11));
        assert_eq!(gdk_backend_of("wayland,x11"), Some(GdkBackend::Wayland));
        assert_eq!(gdk_backend_of("*"), Some(GdkBackend::Other));
        assert_eq!(gdk_backend_of(""), None);

        let wayland = Startup {
            session: Session::LinuxWayland,
            ..Startup::default()
        };
        assert!(!wayland.gdk_uses_x11());
        assert!(
            Startup {
                gdk_backend: Some(GdkBackend::X11),
                ..wayland
            }
            .gdk_uses_x11()
        );
        assert!(
            Startup {
                adopted: true,
                ..wayland
            }
            .gdk_uses_x11()
        );
        assert!(
            !Startup {
                session: Session::LinuxX11,
                gdk_backend: Some(GdkBackend::Wayland),
                ..wayland
            }
            .gdk_uses_x11()
        );
        assert!(
            Startup {
                session: Session::LinuxX11,
                gdk_backend: Some(GdkBackend::Other),
                ..wayland
            }
            .gdk_uses_x11()
        );
    }

    #[test]
    fn xwayland_adoption() {
        let wayland = Startup {
            session: Session::LinuxWayland,
            x_display: Some(0),
            gdk_backend: None,
            overlays_wanted: true,
            layer_shell: false,
            adopted: false,
        };
        assert!(wayland.adopts_x11());
        assert!(
            !Startup {
                layer_shell: true,
                ..wayland
            }
            .adopts_x11()
        );
        assert!(
            !Startup {
                overlays_wanted: false,
                ..wayland
            }
            .adopts_x11()
        );
        assert!(
            !Startup {
                x_display: None,
                ..wayland
            }
            .adopts_x11()
        );
        assert!(
            !Startup {
                gdk_backend: Some(GdkBackend::X11),
                ..wayland
            }
            .adopts_x11()
        );
        assert!(
            !Startup {
                session: Session::LinuxX11,
                ..wayland
            }
            .adopts_x11()
        );
        assert!(
            !Startup {
                session: Session::Windows,
                ..wayland
            }
            .adopts_x11()
        );
    }

    #[test]
    fn layer_shell_needs_native_wayland() {
        let wayland = Startup {
            session: Session::LinuxWayland,
            ..Startup::default()
        };
        assert!(wayland.layer_shell_possible());
        assert!(
            Startup {
                gdk_backend: Some(GdkBackend::Wayland),
                ..wayland
            }
            .layer_shell_possible()
        );
        for gdk_backend in [GdkBackend::X11, GdkBackend::Other] {
            assert!(
                !Startup {
                    gdk_backend: Some(gdk_backend),
                    ..wayland
                }
                .layer_shell_possible()
            );
        }
        for session in [Session::LinuxX11, Session::LinuxXWayland, Session::Windows] {
            assert!(!Startup { session, ..wayland }.layer_shell_possible());
        }
    }

    #[test]
    fn reported_session() {
        let wayland = Startup {
            session: Session::LinuxWayland,
            x_display: Some(0),
            overlays_wanted: true,
            ..Startup::default()
        };
        let forced_x11 = Startup {
            gdk_backend: Some(GdkBackend::X11),
            ..wayland
        };
        let x11 = session_of("linux", Some("wayland"), None, forced_x11.gdk_uses_x11());
        assert_eq!(forced_x11.reported(x11), Session::LinuxXWayland);

        let native = session_of("linux", Some("wayland"), None, wayland.gdk_uses_x11());
        assert_eq!(wayland.reported(native), Session::LinuxWaylandRestart);
        let forced_wayland = Startup {
            gdk_backend: Some(GdkBackend::Wayland),
            ..wayland
        };
        assert_eq!(forced_wayland.reported(native), Session::LinuxWayland);
        let layered = Startup {
            layer_shell: true,
            ..wayland
        };
        assert_eq!(layered.reported(native), Session::LinuxLayerShell);
    }

    #[test]
    fn uses_windows_per_mode() {
        let yes = OverlaySupport {
            windows_possible: true,
            ..OverlaySupport::default()
        };
        let no = OverlaySupport::default();
        assert!(uses_windows(OverlayMode::Auto, &yes));
        assert!(!uses_windows(OverlayMode::Auto, &no));
        assert!(uses_windows(OverlayMode::Windows, &no));
        assert!(!uses_windows(OverlayMode::Tab, &yes));
    }
}
