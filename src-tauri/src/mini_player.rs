//! Mini player window, system tray and the "what happens when the main window closes / loses
//! focus" rules. Everything is driven by settings read fresh from the DB, so changes apply at once.

use crate::audio::{AudioCmd, AudioHandle, Status};
use crate::db::Db;
#[cfg(target_os = "linux")]
use crate::{linux, tray_linux};
use std::collections::HashMap;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Window, WindowEvent, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Wry};

const MAIN: &str = "main";
const MINI: &str = "mini";
const WIDTH: f64 = 380.0;
const HEIGHT: f64 = 132.0;

/// What closing the main window does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CloseBehavior {
    /// Keep running in the background only while a song is playing; otherwise quit.
    WhilePlaying,
    /// Always keep running in the background (tray icon).
    Always,
    /// Quit fully.
    Quit,
}

struct Prefs {
    close: CloseBehavior,
    enabled: bool,
    on_close: bool,
    on_blur: bool,
    on_minimize: bool,
    only_when_playing: bool,
    auto_hide: bool,
    always_on_top: bool,
}

impl Prefs {
    fn load(app: &AppHandle) -> Self {
        let raw: HashMap<String, String> = app
            .try_state::<Arc<Db>>()
            .and_then(|db| db.get_settings().ok())
            .unwrap_or_default();
        let flag = |key: &str, default: bool| raw.get(key).map_or(default, |v| v == "true");
        Self {
            close: match raw.get("closeBehavior").map(String::as_str) {
                Some("always") => CloseBehavior::Always,
                Some("quit") => CloseBehavior::Quit,
                _ => CloseBehavior::WhilePlaying,
            },
            enabled: flag("miniEnabled", true),
            on_close: flag("miniOnClose", true),
            on_blur: flag("miniOnBlur", false),
            on_minimize: flag("miniOnMinimize", true),
            only_when_playing: flag("miniOnlyWhenPlaying", true),
            auto_hide: flag("miniAutoHide", true),
            always_on_top: flag("miniAlwaysOnTop", true),
        }
    }
}

fn is_playing(app: &AppHandle) -> bool {
    app.try_state::<AudioHandle>().is_some_and(|a| a.state().status == Status::Playing)
}

/// Whether an automatic trigger may open the mini player right now.
fn auto_allowed(app: &AppHandle, prefs: &Prefs) -> bool {
    prefs.enabled && (is_playing(app) || !prefs.only_when_playing)
}

fn build_mini(app: &AppHandle, prefs: &Prefs) -> tauri::Result<WebviewWindow> {
    let mut builder = WebviewWindowBuilder::new(app, MINI, WebviewUrl::default())
        .title("CallaTune Mini Player")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .always_on_top(prefs.always_on_top)
        .skip_taskbar(true)
        .visible(false);
    // Bottom-right corner of the primary screen, clear of the taskbar.
    if let Ok(Some(m)) = app.primary_monitor() {
        let s = m.scale_factor();
        let x = (m.position().x as f64 + m.size().width as f64) / s - WIDTH - 20.0;
        let y = (m.position().y as f64 + m.size().height as f64) / s - HEIGHT - 64.0;
        builder = builder.position(x.max(0.0), y.max(0.0));
    }
    let window = builder.build()?;
    #[cfg(target_os = "linux")]
    setup_layer_shell(&window, prefs.always_on_top);
    Ok(window)
}

/// Marks a mini window that is a layer surface.
#[cfg(target_os = "linux")]
struct LayerMini;

/// On Wayland, makes the (still hidden) mini window a layer surface, the only kind that can stay
/// on top in a corner. Returns once it is done, so a following `show` finds it ready.
#[cfg(target_os = "linux")]
fn setup_layer_shell(window: &WebviewWindow, on_top: bool) {
    use gtk::glib::translate::ToGlibPtr;
    use gtk::prelude::*;

    let (done, wait) = std::sync::mpsc::channel();
    let target = window.clone();
    let queued = window.run_on_main_thread(move || {
        let wayland = gtk::gdk::Display::default().is_some_and(|d| d.type_().name() == "GdkWaylandDisplay");
        if wayland && linux::layer_shell_usable() {
            if let Ok(gtk_window) = target.gtk_window() {
                if gtk_window.is_realized() {
                    gtk_window.unrealize();
                }
                // A layer surface takes its size from the widget.
                gtk_window.set_size_request(WIDTH as i32, HEIGHT as i32);
                let raw: *mut gtk::ffi::GtkWindow = gtk_window.upcast_ref::<gtk::Window>().to_glib_none().0;
                // SAFETY: the window is alive, unrealized, and this is the GTK thread.
                unsafe {
                    linux::make_layer_window(raw.cast(), c"callatune-mini");
                    linux::set_on_top(raw.cast(), on_top);
                }
                target.app_handle().manage(LayerMini);
            }
        }
        let _ = done.send(());
    });
    if queued.is_ok() {
        let _ = wait.recv();
    }
}

/// Applies the "always on top" setting to a layer-surface mini window.
#[cfg(target_os = "linux")]
fn update_layer(window: &WebviewWindow, on_top: bool) {
    use gtk::glib::translate::ToGlibPtr;
    use gtk::prelude::*;

    if window.app_handle().try_state::<LayerMini>().is_none() {
        return;
    }
    let target = window.clone();
    let _ = window.run_on_main_thread(move || {
        if let Ok(gtk_window) = target.gtk_window() {
            let raw: *mut gtk::ffi::GtkWindow = gtk_window.upcast_ref::<gtk::Window>().to_glib_none().0;
            // SAFETY: this window was set up as a layer surface, and this is the GTK thread.
            unsafe { linux::set_on_top(raw.cast(), on_top) };
        }
    });
}

/// Shows the mini player (creating it on first use). Runs off the event thread: creating a
/// window from inside a window event can deadlock on Windows.
pub fn show_mini(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let prefs = Prefs::load(&app);
        if !prefs.enabled {
            return;
        }
        let win = match app.get_webview_window(MINI) {
            Some(w) => Ok(w),
            None => build_mini(&app, &prefs),
        };
        match win {
            Ok(w) => {
                let _ = w.set_always_on_top(prefs.always_on_top);
                let _ = w.show();
            }
            Err(e) => eprintln!("mini player: {e}"),
        }
    });
}

pub fn hide_mini(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MINI) {
        let _ = w.hide();
    }
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        // On Linux the window isn't visible the moment `show` returns, and a focus request for a
        // hidden or minimized window is dropped. Ask again once it has appeared.
        #[cfg(target_os = "linux")]
        std::thread::spawn(move || {
            for _ in 0..20 {
                std::thread::sleep(std::time::Duration::from_millis(25));
                if w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(true) {
                    break;
                }
            }
            let _ = w.set_focus();
        });
    }
}

/// Manual "switch to mini player": the main window goes to the background.
pub fn switch_to_mini(app: &AppHandle) -> Result<(), String> {
    if !Prefs::load(app).enabled {
        return Err("The mini player is turned off in Settings.".into());
    }
    show_mini(app);
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.hide();
    }
    Ok(())
}

/// The reverse: bring the full app back and put the mini player away.
pub fn switch_to_main(app: &AppHandle) {
    show_main(app);
    hide_mini(app);
}

/// Applies changed settings to what already exists (window pinning, tray item, creation/removal).
pub fn apply_settings(app: &AppHandle) {
    let prefs = Prefs::load(app);
    if let Some(items) = app.try_state::<TrayItems>() {
        let _ = items.mini.set_enabled(prefs.enabled);
    }
    #[cfg(target_os = "linux")]
    if let Some(tray) = app.try_state::<ksni::blocking::Handle<tray_linux::LinuxTray>>() {
        tray_linux::set_mini_enabled(&tray, prefs.enabled);
    }
    match app.get_webview_window(MINI) {
        Some(w) => {
            let _ = w.set_always_on_top(prefs.always_on_top);
            #[cfg(target_os = "linux")]
            update_layer(&w, prefs.always_on_top);
            if !prefs.enabled {
                let _ = w.hide();
            }
        }
        None if prefs.enabled => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = build_mini(&app, &prefs) {
                    eprintln!("mini player: {e}");
                }
            });
        }
        None => {}
    }
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let app = window.app_handle();
    match (window.label(), event) {
        (MAIN, WindowEvent::CloseRequested { api, .. }) => {
            let prefs = Prefs::load(app);
            let playing = is_playing(app);
            let background = match prefs.close {
                CloseBehavior::Quit => false,
                CloseBehavior::WhilePlaying => playing,
                CloseBehavior::Always => true,
            };
            // The hidden mini window would keep the process alive, so quitting is explicit.
            api.prevent_close();
            if background {
                let _ = window.hide();
                if prefs.on_close && auto_allowed(app, &prefs) {
                    show_mini(app);
                }
            } else {
                app.exit(0);
            }
        }
        (MAIN, WindowEvent::Focused(false)) => {
            if !window.is_visible().unwrap_or(false) {
                return;
            }
            let prefs = Prefs::load(app);
            let minimized = window.is_minimized().unwrap_or(false);
            if ((minimized && prefs.on_minimize) || prefs.on_blur) && auto_allowed(app, &prefs) {
                show_mini(app);
            }
        }
        (MAIN, WindowEvent::Focused(true)) => {
            if Prefs::load(app).auto_hide {
                hide_mini(app);
            }
        }
        (MINI, WindowEvent::CloseRequested { api, .. }) => {
            api.prevent_close();
            let _ = window.hide();
        }
        _ => {}
    }
}

/// A choice from the tray, by menu item id.
fn on_tray_action(app: &AppHandle, id: &str) {
    let send = |cmd: AudioCmd| {
        if let Some(a) = app.try_state::<AudioHandle>() {
            a.send(cmd);
        }
    };
    match id {
        "open" => switch_to_main(app),
        "mini" => {
            let _ = switch_to_mini(app);
        }
        "play" => {
            let playing = app.try_state::<AudioHandle>().is_some_and(|a| a.state().status == Status::Playing);
            send(if playing { AudioCmd::Pause } else { AudioCmd::Resume });
        }
        "prev" => send(AudioCmd::Prev),
        "next" => send(AudioCmd::Next),
        "quit" => app.exit(0),
        _ => {}
    }
}

/// Tray menu items that need updating after setup.
pub struct TrayItems {
    mini: MenuItem<Wry>,
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let prefs = Prefs::load(app);
    setup_tray(app, prefs.enabled)?;

    // Create the (hidden) mini window now so it appears instantly later.
    if prefs.enabled {
        build_mini(app, &prefs)?;
    }
    Ok(())
}

fn setup_tray(app: &AppHandle, mini_enabled: bool) -> tauri::Result<()> {
    // Linux uses its own tray so that left click works; the one below is the fallback.
    #[cfg(target_os = "linux")]
    {
        let icon = app.default_window_icon().map(|i| (i.rgba(), i.width(), i.height()));
        let handle = app.clone();
        if let Some(tray) = tray_linux::spawn(icon, mini_enabled, move |id| on_tray_action(&handle, id)) {
            app.manage(tray);
            return Ok(());
        }
    }
    let open = MenuItem::with_id(app, "open", "Open CallaTune", true, None::<&str>)?;
    let mini = MenuItem::with_id(app, "mini", "Mini Player", mini_enabled, None::<&str>)?;
    let play = MenuItem::with_id(app, "play", "Play / Pause", true, None::<&str>)?;
    let prev = MenuItem::with_id(app, "prev", "Previous", true, None::<&str>)?;
    let next = MenuItem::with_id(app, "next", "Next", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit CallaTune", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &mini, &sep1, &play, &prev, &next, &sep2, &quit])?;

    let mut tray = TrayIconBuilder::with_id("callatune")
        .tooltip("CallaTune")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| on_tray_action(app, event.id.as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                switch_to_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    app.manage(TrayItems { mini });
    Ok(())
}
