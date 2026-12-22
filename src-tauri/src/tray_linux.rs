//! The Linux tray icon. Tauri's tray sends no click events on Linux, so this talks to the desktop's
//! StatusNotifierItem tray directly, which does report a left click.

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::StandardItem;
use ksni::{Icon, MenuItem, Tray};

/// Ids shared with the other platforms' tray menu.
type OnAction = Box<dyn Fn(&'static str) + Send>;

pub struct LinuxTray {
    icon: Vec<Icon>,
    mini_enabled: bool,
    on_action: OnAction,
}

impl Tray for LinuxTray {
    fn id(&self) -> String {
        "callatune".into()
    }

    fn title(&self) -> String {
        "CallaTune".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        self.icon.clone()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip { title: "CallaTune".into(), ..Default::default() }
    }

    /// Left click.
    fn activate(&mut self, _x: i32, _y: i32) {
        (self.on_action)("open");
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let item = |id: &'static str, label: &str, enabled: bool| -> MenuItem<Self> {
            StandardItem {
                label: label.into(),
                enabled,
                activate: Box::new(move |tray: &mut Self| (tray.on_action)(id)),
                ..Default::default()
            }
            .into()
        };
        vec![
            item("open", "Open CallaTune", true),
            item("mini", "Mini Player", self.mini_enabled),
            MenuItem::Separator,
            item("play", "Play / Pause", true),
            item("prev", "Previous", true),
            item("next", "Next", true),
            MenuItem::Separator,
            item("quit", "Quit CallaTune", true),
        ]
    }
}

/// Shows the tray icon. `icon` is RGBA pixels with their width and height. Returns `None` if the
/// desktop has no tray of this kind. Must not be called from inside an async runtime.
pub fn spawn(
    icon: Option<(&[u8], u32, u32)>,
    mini_enabled: bool,
    on_action: impl Fn(&'static str) + Send + 'static,
) -> Option<Handle<LinuxTray>> {
    let icon = icon
        .map(|(rgba, width, height)| Icon {
            width: width as i32,
            height: height as i32,
            // The tray wants ARGB.
            data: rgba.chunks_exact(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect(),
        })
        .into_iter()
        .collect();
    LinuxTray { icon, mini_enabled, on_action: Box::new(on_action) }
        .spawn()
        .map_err(|e| eprintln!("tray: {e}"))
        .ok()
}

/// Greys out or restores the "Mini Player" item. Safe to call from anywhere: the update runs on
/// its own thread because it blocks, which an async command must not do.
pub fn set_mini_enabled(handle: &Handle<LinuxTray>, enabled: bool) {
    let handle = handle.clone();
    std::thread::spawn(move || {
        handle.update(|tray| tray.mini_enabled = enabled);
    });
}
