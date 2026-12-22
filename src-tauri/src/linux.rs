//! Linux setup: which display backend and graphics workarounds to use on this computer, and the
//! "layer shell" mini player for Wayland desktops.
//!
//! Native Wayland draws much faster than XWayland on some computers, but doesn't let an ordinary
//! window stay on top or choose where it goes, which the mini player needs. Desktops with the layer
//! shell protocol (KDE, Sway, Hyprland and others, not GNOME) offer a kind of window that can, so
//! those run natively. Everything else runs under XWayland.
//!
//! All of it can be overridden: a variable the user has set is left alone, `GDK_BACKEND=x11` or
//! `=wayland` picks the backend, and setting a workaround to `0` switches it off.

use libloading::Library;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::path::Path;
use std::sync::OnceLock;

const MESA_EGL: &str = "/usr/share/glvnd/egl_vendor.d/50_mesa.json";
const WORKAROUNDS: [&str; 3] =
    ["WEBKIT_DISABLE_DMABUF_RENDERER", "__NV_DISABLE_EXPLICIT_SYNC", "WEBKIT_SKIA_ENABLE_CPU_RENDERING"];

/// What was found out about the graphics hardware.
#[derive(Clone, Copy)]
struct Gpu {
    /// A connected screen hangs off a card using NVIDIA's own driver.
    nvidia_screen: bool,
    /// There is also an Intel or AMD chip, with Mesa installed to drive it.
    mesa_available: bool,
}

fn detect_gpu(drm: &Path, nvidia_driver: bool, mesa_installed: bool) -> Gpu {
    let read = |p: std::path::PathBuf| std::fs::read_to_string(p).unwrap_or_default();
    let mut gpu = Gpu { nvidia_screen: false, mesa_available: false };
    for entry in std::fs::read_dir(drm).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Screen outputs are named like "card2-DP-3"; the card itself is "card2".
        if let Some((card, _)) = name.split_once('-') {
            if nvidia_driver
                && read(entry.path().join("status")).trim() == "connected"
                && read(drm.join(card).join("device/vendor")).trim() == "0x10de"
            {
                gpu.nvidia_screen = true;
            }
        } else if name.starts_with("renderD")
            && matches!(read(entry.path().join("device/vendor")).trim(), "0x8086" | "0x1002")
        {
            gpu.mesa_available = mesa_installed;
        }
    }
    gpu
}

/// The variables that suit this hardware. `native` means running on Wayland itself.
fn graphics_env(gpu: Gpu, native: bool) -> Vec<(&'static str, &'static str)> {
    if !gpu.nvidia_screen {
        Vec::new()
    } else if !native {
        // NVIDIA under X can't create the buffers WebKit's GPU path needs.
        vec![("WEBKIT_DISABLE_DMABUF_RENDERER", "1"), ("__NV_DISABLE_EXPLICIT_SYNC", "1")]
    } else if gpu.mesa_available {
        // Let the other chip draw the app. Much the fastest where there is one.
        vec![("__EGL_VENDOR_LIBRARY_FILENAMES", MESA_EGL), ("__GLX_VENDOR_LIBRARY_NAME", "mesa")]
    } else {
        vec![("__NV_DISABLE_EXPLICIT_SYNC", "1"), ("WEBKIT_SKIA_ENABLE_CPU_RENDERING", "1")]
    }
}

fn has_layer_shell(desktops: &str) -> bool {
    const WITH: [&str; 8] = ["kde", "hyprland", "sway", "wlroots", "river", "niri", "wayfire", "labwc"];
    desktops.split(':').any(|d| WITH.contains(&d.to_ascii_lowercase().as_str()))
}

/// Sets the backend and workarounds. Must run first thing in `run`, while there is only one thread.
pub fn prepare_environment() {
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    // SAFETY (all below): no other threads exist yet.
    let set = |k: &str, v: &str| unsafe { std::env::set_var(k, v) };

    let wayland_session = var("XDG_SESSION_TYPE") == "wayland";
    let mut backend = var("GDK_BACKEND");
    // Unset, or a list of fallbacks (which desktops set by default), isn't a choice by the user.
    if backend.is_empty() || backend.contains(',') {
        let native = wayland_session && has_layer_shell(&var("XDG_CURRENT_DESKTOP")) && layer_shell().is_some();
        backend = if native { "wayland,x11" } else { "x11,wayland" }.into();
        set("GDK_BACKEND", &backend);
    }
    let native = backend.starts_with("wayland") || (wayland_session && var("DISPLAY").is_empty());

    let gpu = detect_gpu(
        Path::new("/sys/class/drm"),
        Path::new("/proc/driver/nvidia/version").exists(),
        Path::new(MESA_EGL).exists(),
    );
    for (key, value) in graphics_env(gpu, native) {
        if std::env::var_os(key).is_none() {
            set(key, value);
        }
    }
    for key in WORKAROUNDS {
        if var(key) == "0" {
            // SAFETY: as above.
            unsafe { std::env::remove_var(key) };
        }
    }
}

/// The parts of libgtk-layer-shell we use. Loaded at run time, so it stays optional: without it
/// the app runs under XWayland.
struct LayerShell {
    is_supported: unsafe extern "C" fn() -> c_int,
    init_for_window: unsafe extern "C" fn(*mut c_void),
    set_namespace: unsafe extern "C" fn(*mut c_void, *const c_char),
    set_layer: unsafe extern "C" fn(*mut c_void, c_int),
    set_anchor: unsafe extern "C" fn(*mut c_void, c_int, c_int),
    set_margin: unsafe extern "C" fn(*mut c_void, c_int, c_int),
    /// Keeps the function pointers above valid.
    _library: Library,
}

fn layer_shell() -> Option<&'static LayerShell> {
    static LOADED: OnceLock<Option<LayerShell>> = OnceLock::new();
    LOADED
        .get_or_init(|| {
            // SAFETY: the signatures match gtk-layer-shell.h, and the library has no load-time
            // side effects.
            unsafe {
                let library = Library::new("libgtk-layer-shell.so.0").ok()?;
                Some(LayerShell {
                    is_supported: *library.get(b"gtk_layer_is_supported\0").ok()?,
                    init_for_window: *library.get(b"gtk_layer_init_for_window\0").ok()?,
                    set_namespace: *library.get(b"gtk_layer_set_namespace\0").ok()?,
                    set_layer: *library.get(b"gtk_layer_set_layer\0").ok()?,
                    set_anchor: *library.get(b"gtk_layer_set_anchor\0").ok()?,
                    set_margin: *library.get(b"gtk_layer_set_margin\0").ok()?,
                    _library: library,
                })
            }
        })
        .as_ref()
}

// Values from gtk-layer-shell.h.
const LAYER_BOTTOM: c_int = 1;
const LAYER_TOP: c_int = 2;
const EDGE_RIGHT: c_int = 1;
const EDGE_BOTTOM: c_int = 3;
const MARGIN: c_int = 20;

/// Whether windows can be made into layer surfaces here. Needs GTK to be running.
pub fn layer_shell_usable() -> bool {
    // SAFETY: called on the GTK thread.
    layer_shell().is_some_and(|shell| unsafe { (shell.is_supported)() } != 0)
}

/// Turns a window into a panel-like surface in the bottom-right corner of the screen.
///
/// # Safety
/// `window` must be a live `GtkWindow` that hasn't been realized, on the GTK thread.
pub unsafe fn make_layer_window(window: *mut c_void, namespace: &CStr) {
    let Some(shell) = layer_shell() else { return };
    // SAFETY: the caller's guarantee.
    unsafe {
        (shell.init_for_window)(window);
        (shell.set_namespace)(window, namespace.as_ptr());
        for edge in [EDGE_RIGHT, EDGE_BOTTOM] {
            (shell.set_anchor)(window, edge, 1);
            (shell.set_margin)(window, edge, MARGIN);
        }
    }
}

/// Puts a layer surface above other windows, or below them.
///
/// # Safety
/// `window` must be a `GtkWindow` given to [`make_layer_window`], on the GTK thread.
pub unsafe fn set_on_top(window: *mut c_void, on_top: bool) {
    if let Some(shell) = layer_shell() {
        // SAFETY: the caller's guarantee.
        unsafe { (shell.set_layer)(window, if on_top { LAYER_TOP } else { LAYER_BOTTOM }) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(env: Vec<(&'static str, &str)>) -> Vec<&'static str> {
        env.into_iter().map(|(k, _)| k).collect()
    }

    #[test]
    fn picks_graphics_settings_for_the_hardware() {
        let other = Gpu { nvidia_screen: false, mesa_available: true };
        let nvidia = Gpu { nvidia_screen: true, mesa_available: false };
        let hybrid = Gpu { nvidia_screen: true, mesa_available: true };
        assert!(graphics_env(other, true).is_empty());
        assert!(graphics_env(other, false).is_empty());
        assert_eq!(names(graphics_env(hybrid, true))[0], "__EGL_VENDOR_LIBRARY_FILENAMES");
        assert!(names(graphics_env(hybrid, false)).contains(&"WEBKIT_DISABLE_DMABUF_RENDERER"));
        assert!(!names(graphics_env(nvidia, true)).contains(&"WEBKIT_DISABLE_DMABUF_RENDERER"));
        assert!(has_layer_shell("KDE"));
        assert!(!has_layer_shell("ubuntu:GNOME"));
    }

    #[test]
    fn detects_the_card_driving_the_screen() {
        let drm = std::env::temp_dir().join(format!("callatune-drm-{}", std::process::id()));
        let write = |path: &str, text: &str| {
            let path = drm.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("card1/device/vendor", "0x8086\n");
        write("card1-HDMI-A-1/status", "disconnected\n");
        write("card2/device/vendor", "0x10de\n");
        write("card2-DP-3/status", "connected\n");
        write("renderD128/device/vendor", "0x8086\n");
        let gpu = detect_gpu(&drm, true, true);
        assert!(gpu.nvidia_screen && gpu.mesa_available);
        // The open-source NVIDIA driver needs none of the workarounds.
        assert!(!detect_gpu(&drm, false, true).nvidia_screen);
        std::fs::remove_dir_all(drm).unwrap();
    }
}
