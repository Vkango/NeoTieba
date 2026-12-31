use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager, Runtime, WebviewWindow, WindowEvent};
#[cfg(not(target_os = "windows"))]
use tauri::{PhysicalPosition, PhysicalSize};

const STATE_FILE_NAME: &str = "window-state.json";
const MIN_LOGICAL_WIDTH: f64 = 640.0;
const MIN_LOGICAL_HEIGHT: f64 = 420.0;
const SAVE_DEBOUNCE_MS: u64 = 400;
/// Minimum visible overlap (in physical pixels) required to consider a saved
/// window still belonging to a connected monitor.
const MIN_VISIBLE_OVERLAP_X: i64 = 120;
const MIN_VISIBLE_OVERLAP_Y: i64 = 80;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowState {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Default)]
pub struct WindowStateManager {
    state: Mutex<Option<WindowState>>,
    pending_maximize: AtomicBool,
    revealed: AtomicBool,
    save_seq: AtomicU64,
}

impl WindowStateManager {
    fn current_state(&self) -> Option<WindowState> {
        *self.state.lock().unwrap()
    }

    fn set_state(&self, next: WindowState) {
        *self.state.lock().unwrap() = Some(next);
    }

    fn update_state(&self, next: WindowState) -> bool {
        let mut guard = self.state.lock().unwrap();
        if *guard != Some(next) {
            *guard = Some(next);
            return true;
        }
        false
    }

    #[cfg(not(target_os = "windows"))]
    fn update_maximized(&self, maximized: bool) -> bool {
        let mut guard = self.state.lock().unwrap();
        if let Some(state) = guard.as_mut() {
            if state.maximized != maximized {
                state.maximized = maximized;
                return true;
            }
        }
        false
    }

    #[cfg(not(target_os = "windows"))]
    fn update_normal_geometry(&self, x: i32, y: i32, width: u32, height: u32) -> bool {
        self.update_state(WindowState {
            x,
            y,
            width,
            height,
            maximized: false,
        })
    }
}

#[cfg(target_os = "windows")]
mod win32 {
    use super::{ResolvedRect, WindowState};
    use tauri::{Runtime, WebviewWindow};
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromRect, MonitorFromWindow, MONITORINFO,
        MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowPlacement, SetWindowPlacement, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED, SW_SHOWNORMAL,
        WINDOWPLACEMENT,
    };

    fn hwnd_of<R: Runtime>(window: &WebviewWindow<R>) -> Option<HWND> {
        window.hwnd().ok().map(|raw| raw.0 as HWND)
    }

    fn work_area_offset(monitor: windows_sys::Win32::Graphics::Gdi::HMONITOR) -> (i32, i32) {
        if monitor.is_null() {
            return (0, 0);
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..unsafe { std::mem::zeroed() }
        };
        let ok = unsafe { GetMonitorInfoW(monitor, &mut info) };
        if ok == 0 {
            return (0, 0);
        }
        (
            info.rcWork.left - info.rcMonitor.left,
            info.rcWork.top - info.rcMonitor.top,
        )
    }

    /// Reads the OS-managed WINDOWPLACEMENT so `rcNormalPosition` always holds
    /// the true pre-maximize bounds in virtual-screen coordinates, even during
    /// maximize/restore transitions or Snap Layouts.
    pub fn read_window_state<R: Runtime>(window: &WebviewWindow<R>) -> Option<WindowState> {
        let hwnd = hwnd_of(window)?;
        let mut wp = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..unsafe { std::mem::zeroed() }
        };
        if unsafe { GetWindowPlacement(hwnd, &mut wp) } == 0 {
            return None;
        }
        if wp.showCmd == SW_SHOWMINIMIZED as u32 {
            return None;
        }

        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        let (offset_x, offset_y) = work_area_offset(monitor);

        let x = wp.rcNormalPosition.left + offset_x;
        let y = wp.rcNormalPosition.top + offset_y;
        let width = (wp.rcNormalPosition.right - wp.rcNormalPosition.left).max(0) as u32;
        let height = (wp.rcNormalPosition.bottom - wp.rcNormalPosition.top).max(0) as u32;

        if width < 200 || height < 200 || x <= -30_000 || y <= -30_000 {
            return None;
        }

        Some(WindowState {
            x,
            y,
            width,
            height,
            maximized: wp.showCmd == SW_SHOWMAXIMIZED as u32,
        })
    }

    /// Applies `rcNormalPosition` (and optionally shows/maximizes) in a single
    /// `SetWindowPlacement` call so restoring from a maximized startup returns
    /// to the saved pre-maximize rectangle instead of the maximized size.
    pub fn apply_window_placement<R: Runtime>(
        window: &WebviewWindow<R>,
        rect: ResolvedRect,
        show_cmd: i32,
    ) -> Result<(), String> {
        let hwnd = hwnd_of(window).ok_or_else(|| "missing window handle".to_string())?;
        let mut wp = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..unsafe { std::mem::zeroed() }
        };
        if unsafe { GetWindowPlacement(hwnd, &mut wp) } == 0 {
            return Err("GetWindowPlacement failed".to_string());
        }

        let screen_rect = RECT {
            left: rect.x,
            top: rect.y,
            right: rect.x.saturating_add(rect.width as i32),
            bottom: rect.y.saturating_add(rect.height as i32),
        };
        let monitor = unsafe { MonitorFromRect(&screen_rect, MONITOR_DEFAULTTONEAREST) };
        let (offset_x, offset_y) = work_area_offset(monitor);

        wp.flags = 0;
        wp.rcNormalPosition = RECT {
            left: rect.x - offset_x,
            top: rect.y - offset_y,
            right: rect.x - offset_x + rect.width as i32,
            bottom: rect.y - offset_y + rect.height as i32,
        };
        wp.showCmd = show_cmd as u32;

        if unsafe { SetWindowPlacement(hwnd, &wp) } == 0 {
            return Err("SetWindowPlacement failed".to_string());
        }
        Ok(())
    }

    pub const CMD_NORMAL: i32 = SW_SHOWNORMAL;
    pub const CMD_MAXIMIZED: i32 = SW_SHOWMAXIMIZED;
}

fn state_file_path<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|dir| dir.join(STATE_FILE_NAME))
}

fn load_saved_state<R: Runtime>(app: &AppHandle<R>) -> Option<WindowState> {
    let path = state_file_path(app)?;
    let contents = fs::read_to_string(path).ok()?;
    let state: WindowState = serde_json::from_str(&contents).ok()?;
    if state.width == 0 || state.height == 0 {
        return None;
    }
    Some(state)
}

fn write_state_to_disk<R: Runtime>(app: &AppHandle<R>, state: WindowState) {
    let Some(path) = state_file_path(app) else {
        return;
    };
    if let Some(parent) = path.parent() {
        if let Err(error) = fs::create_dir_all(parent) {
            eprintln!("[window_state] failed to create dir {}: {error}", parent.display());
            return;
        }
    }
    let Ok(json) = serde_json::to_string_pretty(&state) else {
        return;
    };

    // Atomic write via temp file to avoid corrupt JSON on abrupt termination.
    let tmp_path = path.with_extension("json.tmp");
    if fs::write(&tmp_path, &json).is_ok() {
        if fs::rename(&tmp_path, &path).is_ok() {
            return;
        }
        let _ = fs::remove_file(&tmp_path);
    }
    if let Err(error) = fs::write(&path, &json) {
        eprintln!("[window_state] failed to write {}: {error}", path.display());
    }
}

fn overlap_dimensions(saved: WindowState, monitor: MonitorRect) -> (i64, i64) {
    let ax1 = i64::from(saved.x);
    let ay1 = i64::from(saved.y);
    let ax2 = ax1 + i64::from(saved.width);
    let ay2 = ay1 + i64::from(saved.height);

    let bx1 = i64::from(monitor.x);
    let by1 = i64::from(monitor.y);
    let bx2 = bx1 + i64::from(monitor.width);
    let by2 = by1 + i64::from(monitor.height);

    let ox = (ax2.min(bx2) - ax1.max(bx1)).max(0);
    let oy = (ay2.min(by2) - ay1.max(by1)).max(0);
    (ox, oy)
}

/// Validates a saved window rectangle against currently connected monitors.
///
/// - If the saved window meaningfully overlaps an active monitor, it is kept on
///   the monitor with the largest overlap and clamped inside that monitor's work
///   area so the titlebar and controls remain reachable.
/// - If the previous monitor is gone (no meaningful overlap with any active
///   monitor), the window falls back to the primary monitor (or first monitor)
///   and is centered inside its work area so it never opens off-screen.
pub fn resolve_window_rect(saved: WindowState, monitors: &[MonitorRect]) -> Option<ResolvedRect> {
    if monitors.is_empty() || saved.width == 0 || saved.height == 0 {
        return None;
    }

    let mut best_match: Option<(MonitorRect, i64)> = None;
    let min_ox = i64::from(saved.width).min(MIN_VISIBLE_OVERLAP_X);
    let min_oy = i64::from(saved.height).min(MIN_VISIBLE_OVERLAP_Y);

    for &monitor in monitors {
        if monitor.width == 0 || monitor.height == 0 {
            continue;
        }
        let (ox, oy) = overlap_dimensions(saved, monitor);
        if ox >= min_ox && oy >= min_oy {
            let area = ox.saturating_mul(oy);
            if best_match.is_none_or(|(_, best_area)| area > best_area) {
                best_match = Some((monitor, area));
            }
        }
    }

    let (target, matched_existing) = match best_match {
        Some((monitor, _)) => (monitor, true),
        None => {
            let primary = monitors
                .iter()
                .copied()
                .find(|m| m.is_primary && m.width > 0 && m.height > 0)
                .or_else(|| monitors.iter().copied().find(|m| m.width > 0 && m.height > 0))?;
            (primary, false)
        }
    };

    let scale = if target.scale_factor > 0.0 {
        target.scale_factor
    } else {
        1.0
    };
    let min_w = ((MIN_LOGICAL_WIDTH * scale).round() as u32).min(target.width);
    let min_h = ((MIN_LOGICAL_HEIGHT * scale).round() as u32).min(target.height);

    let width = saved.width.clamp(min_w, target.width);
    let height = saved.height.clamp(min_h, target.height);

    let (x, y) = if matched_existing {
        let max_x = i64::from(target.x) + i64::from(target.width) - i64::from(width);
        let max_y = i64::from(target.y) + i64::from(target.height) - i64::from(height);
        let clamped_x = i64::from(saved.x).clamp(i64::from(target.x), max_x) as i32;
        let clamped_y = i64::from(saved.y).clamp(i64::from(target.y), max_y) as i32;
        (clamped_x, clamped_y)
    } else {
        let centered_x =
            i64::from(target.x) + (i64::from(target.width) - i64::from(width)) / 2;
        let centered_y =
            i64::from(target.y) + (i64::from(target.height) - i64::from(height)) / 2;
        (centered_x as i32, centered_y as i32)
    };

    Some(ResolvedRect {
        x,
        y,
        width,
        height,
    })
}

fn collect_monitors<R: Runtime>(window: &WebviewWindow<R>) -> Vec<MonitorRect> {
    let primary = window.primary_monitor().ok().flatten();
    let Ok(monitors) = window.available_monitors() else {
        return Vec::new();
    };

    monitors
        .into_iter()
        .map(|monitor| {
            let work = monitor.work_area();
            let is_primary = primary.as_ref().is_some_and(|p| {
                p.position() == monitor.position() && p.size() == monitor.size()
            });
            MonitorRect {
                x: work.position.x,
                y: work.position.y,
                width: work.size.width,
                height: work.size.height,
                scale_factor: monitor.scale_factor(),
                is_primary,
            }
        })
        .collect()
}

fn capture_window_state<R: Runtime>(window: &WebviewWindow<R>, manager: &WindowStateManager) -> bool {
    if !window.is_visible().unwrap_or(false) || window.is_minimized().unwrap_or(false) {
        return false;
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(next) = win32::read_window_state(window) {
            return manager.update_state(next);
        }
        return false;
    }

    #[cfg(not(target_os = "windows"))]
    {
        if window.is_maximized().unwrap_or(false) {
            // Preserve the normal (unmaximized) position and size so restoring
            // from maximized returns to the user's actual window bounds.
            if manager.current_state().is_some() {
                return manager.update_maximized(true);
            }
            // Fallback if the window was never captured in normal state yet.
            if let (Ok(pos), Ok(size)) = (window.outer_position(), window.inner_size()) {
                if size.width > 0 && size.height > 0 {
                    manager.set_state(WindowState {
                        x: pos.x,
                        y: pos.y,
                        width: size.width,
                        height: size.height,
                        maximized: true,
                    });
                    return true;
                }
            }
            return false;
        }

        let (Ok(pos), Ok(size)) = (window.outer_position(), window.inner_size()) else {
            return false;
        };

        // Guard against Windows minimized sentinel coordinates (-32000, -32000) or
        // degenerate sizes emitted during window transitions.
        if size.width < 200 || size.height < 200 || pos.x <= -30_000 || pos.y <= -30_000 {
            return false;
        }

        manager.update_normal_geometry(pos.x, pos.y, size.width, size.height)
    }
}

fn schedule_debounced_save<R: Runtime>(app: &AppHandle<R>, manager: &WindowStateManager) {
    let seq = manager.save_seq.fetch_add(1, Ordering::SeqCst) + 1;
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(SAVE_DEBOUNCE_MS)).await;
        let mgr = app_handle.state::<WindowStateManager>();
        if mgr.save_seq.load(Ordering::SeqCst) != seq {
            return;
        }
        if let Some(state) = mgr.current_state() {
            write_state_to_disk(&app_handle, state);
        }
    });
}

fn flush_save<R: Runtime>(app: &AppHandle<R>, window: &WebviewWindow<R>) {
    let manager = app.state::<WindowStateManager>();
    if manager.revealed.load(Ordering::SeqCst) {
        let _ = capture_window_state(window, &manager);
    }
    if let Some(state) = manager.current_state() {
        write_state_to_disk(app, state);
    }
}

/// Restores saved position/size while the window is still hidden and registers
/// lifecycle listeners to keep the persisted state up to date.
pub fn restore_and_track<R: Runtime>(app: &AppHandle<R>, window: &WebviewWindow<R>) {
    let manager = app.state::<WindowStateManager>();

    if let Some(saved) = load_saved_state(app) {
        let monitors = collect_monitors(window);
        if let Some(resolved) = resolve_window_rect(saved, &monitors) {
            #[cfg(not(target_os = "windows"))]
            {
                let pos = PhysicalPosition::new(resolved.x, resolved.y);
                let size = PhysicalSize::new(resolved.width, resolved.height);
                // Position -> size -> position avoids mixed-DPI scaling drift when
                // moving onto a secondary monitor with a different scale factor.
                let _ = window.set_position(pos);
                let _ = window.set_size(size);
                let _ = window.set_position(pos);
            }

            manager.set_state(WindowState {
                x: resolved.x,
                y: resolved.y,
                width: resolved.width,
                height: resolved.height,
                maximized: saved.maximized,
            });
            manager
                .pending_maximize
                .store(saved.maximized, Ordering::SeqCst);
        }
    }

    let app_handle = app.clone();
    let tracked_window = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            let mgr = app_handle.state::<WindowStateManager>();
            if !mgr.revealed.load(Ordering::SeqCst) {
                return;
            }
            if capture_window_state(&tracked_window, &mgr) {
                schedule_debounced_save(&app_handle, &mgr);
            }
        }
        WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed => {
            flush_save(&app_handle, &tracked_window);
        }
        _ => {}
    });
}

/// Reveals the hidden main window on first paint, applying any deferred
/// maximize state without flashing a normal window beforehand.
pub fn reveal_main_window<R: Runtime>(window: &WebviewWindow<R>) -> Result<(), String> {
    let manager = window.state::<WindowStateManager>();
    if manager.revealed.load(Ordering::SeqCst) {
        return Ok(());
    }
    let should_maximize = manager.pending_maximize.swap(false, Ordering::SeqCst);

    #[cfg(target_os = "windows")]
    {
        if let Some(saved) = manager.current_state() {
            let rect = ResolvedRect {
                x: saved.x,
                y: saved.y,
                width: saved.width,
                height: saved.height,
            };
            let show_cmd = if should_maximize {
                win32::CMD_MAXIMIZED
            } else {
                win32::CMD_NORMAL
            };
            if win32::apply_window_placement(window, rect, show_cmd).is_ok() {
                // Always notify Tauri/Tao so its internal WindowFlags stay in sync
                // with Win32; otherwise a later toggleMaximize calls apply_diff and
                // strips WS_VISIBLE because tao still thinks the window is hidden.
                let _ = window.show();
                if should_maximize {
                    let _ = window.maximize();
                } else {
                    let _ = window.unmaximize();
                }
                let _ = window.set_focus();
                manager.revealed.store(true, Ordering::SeqCst);
                return Ok(());
            }
        }
    }

    if should_maximize {
        window.maximize().map_err(|error| error.to_string())?;
        if !window.is_visible().unwrap_or(false) {
            window.show().map_err(|error| error.to_string())?;
        }
        let _ = window.set_focus();
    } else if !window.is_visible().unwrap_or(false) {
        window.show().map_err(|error| error.to_string())?;
        let _ = window.set_focus();
    }

    manager.revealed.store(true, Ordering::SeqCst);

    // Seed initial state if this is a fresh launch with no saved file yet.
    if manager.current_state().is_none() {
        let _ = capture_window_state(window, &manager);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn primary_1080p() -> MonitorRect {
        MonitorRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040, // 1080p minus 40px taskbar
            scale_factor: 1.0,
            is_primary: true,
        }
    }

    fn secondary_right_1440p() -> MonitorRect {
        MonitorRect {
            x: 1920,
            y: 0,
            width: 2560,
            height: 1400,
            scale_factor: 1.25,
            is_primary: false,
        }
    }

    #[test]
    fn preserves_exact_bounds_when_inside_connected_monitor() {
        let saved = WindowState {
            x: 2100,
            y: 120,
            width: 1400,
            height: 900,
            maximized: false,
        };
        let resolved =
            resolve_window_rect(saved, &[primary_1080p(), secondary_right_1440p()]).unwrap();
        assert_eq!(
            resolved,
            ResolvedRect {
                x: 2100,
                y: 120,
                width: 1400,
                height: 900,
            }
        );
    }

    #[test]
    fn falls_back_to_centered_primary_when_previous_monitor_is_disconnected() {
        // Previously on the right-hand 1440p monitor, now only primary 1080p remains.
        let saved = WindowState {
            x: 2200,
            y: 150,
            width: 1366,
            height: 800,
            maximized: false,
        };
        let resolved = resolve_window_rect(saved, &[primary_1080p()]).unwrap();
        assert_eq!(
            resolved,
            ResolvedRect {
                x: (1920 - 1366) / 2,
                y: (1040 - 800) / 2,
                width: 1366,
                height: 800,
            }
        );
    }

    #[test]
    fn falls_back_when_previous_monitor_was_to_the_left_and_disconnected() {
        let saved = WindowState {
            x: -1600,
            y: 100,
            width: 1200,
            height: 750,
            maximized: true,
        };
        let resolved = resolve_window_rect(saved, &[primary_1080p()]).unwrap();
        assert_eq!(
            resolved,
            ResolvedRect {
                x: (1920 - 1200) / 2,
                y: (1040 - 750) / 2,
                width: 1200,
                height: 750,
            }
        );
    }

    #[test]
    fn clamps_oversized_window_from_4k_monitor_onto_1080p_primary() {
        let saved = WindowState {
            x: 2400,
            y: 100,
            width: 2400,
            height: 1300,
            maximized: false,
        };
        let resolved = resolve_window_rect(saved, &[primary_1080p()]).unwrap();
        assert_eq!(
            resolved,
            ResolvedRect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1040,
            }
        );
    }

    #[test]
    fn nudges_partially_offscreen_window_back_into_work_area() {
        let saved = WindowState {
            x: 1500,
            y: -40,
            width: 1000,
            height: 700,
            maximized: false,
        };
        let resolved = resolve_window_rect(saved, &[primary_1080p()]).unwrap();
        assert_eq!(
            resolved,
            ResolvedRect {
                x: 920,
                y: 0,
                width: 1000,
                height: 700,
            }
        );
    }

    #[test]
    fn returns_none_when_no_monitors_available() {
        let saved = WindowState {
            x: 100,
            y: 100,
            width: 1200,
            height: 800,
            maximized: false,
        };
        assert_eq!(resolve_window_rect(saved, &[]), None);
    }
}
