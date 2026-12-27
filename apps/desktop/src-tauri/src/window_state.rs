use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Monitor, PhysicalPosition, PhysicalSize, WebviewWindow};

const DEFAULT_WIDTH: f64 = 900.0;
const DEFAULT_HEIGHT: f64 = 750.0;
const MIN_WIDTH: u32 = 760;
const MIN_HEIGHT: u32 = 480;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowState {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

pub struct WindowStateManager {
    state: Mutex<Option<WindowState>>,
    dirty: Mutex<bool>,
}

impl Default for WindowStateManager {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowStateManager {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(load_window_state()),
            dirty: Mutex::new(false),
        }
    }

    pub fn restore(&self, win: &WebviewWindow) {
        let saved = self.state.lock().ok().and_then(|s| s.clone());

        if let Some(ws) = saved {
            let monitors = win.available_monitors().unwrap_or_default();
            let valid_size = ws.width >= MIN_WIDTH && ws.height >= MIN_HEIGHT;

            if valid_size {
                if let Some(mon) = find_monitor_for_point(&monitors, ws.x, ws.y) {
                    let (clamped_x, clamped_y, clamped_w, clamped_h) =
                        clamp_to_monitor(ws.x, ws.y, ws.width, ws.height, mon);
                    let _ = win.set_size(PhysicalSize::new(clamped_w, clamped_h));
                    let _ = win.set_position(PhysicalPosition::new(clamped_x, clamped_y));
                    if ws.maximized {
                        let _ = win.maximize();
                    }
                    return;
                }
            }
        }

        // First launch or previously off-screen: open compact and centered like Windows Explorer.
        let _ = win.set_size(tauri::LogicalSize::new(DEFAULT_WIDTH, DEFAULT_HEIGHT));
        let _ = win.center();
    }

    pub fn capture(&self, win: &WebviewWindow) {
        let is_minimized = win.is_minimized().unwrap_or(false);
        if is_minimized {
            return;
        }
        let maximized = win.is_maximized().unwrap_or(false);

        if let Ok(mut guard) = self.state.lock() {
            if maximized {
                if let Some(existing) = guard.as_mut() {
                    if !existing.maximized {
                        existing.maximized = true;
                        if let Ok(mut d) = self.dirty.lock() {
                            *d = true;
                        }
                    }
                } else {
                    *guard = Some(WindowState {
                        x: 100,
                        y: 80,
                        width: DEFAULT_WIDTH as u32,
                        height: DEFAULT_HEIGHT as u32,
                        maximized: true,
                    });
                    if let Ok(mut d) = self.dirty.lock() {
                        *d = true;
                    }
                }
                return;
            }

            if let (Ok(pos), Ok(size)) = (win.outer_position(), win.outer_size()) {
                if size.width >= MIN_WIDTH && size.height >= MIN_HEIGHT {
                    *guard = Some(WindowState {
                        x: pos.x,
                        y: pos.y,
                        width: size.width,
                        height: size.height,
                        maximized: false,
                    });
                    if let Ok(mut d) = self.dirty.lock() {
                        *d = true;
                    }
                }
            }
        }
    }

    pub fn flush(&self) {
        let is_dirty = self.dirty.lock().map(|d| *d).unwrap_or(false);
        if !is_dirty {
            return;
        }
        let snapshot = self.state.lock().ok().and_then(|s| s.clone());
        if let Some(ws) = snapshot {
            save_window_state(&ws);
            if let Ok(mut d) = self.dirty.lock() {
                *d = false;
            }
        }
    }
}

fn state_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("glidefiles").join("window_state.json"))
}

fn load_window_state() -> Option<WindowState> {
    let path = state_path()?;
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn save_window_state(state: &WindowState) {
    let Some(path) = state_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(state) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, &json).is_ok() {
            if std::fs::rename(&tmp, &path).is_err() {
                let _ = std::fs::write(&path, &json);
                let _ = std::fs::remove_file(&tmp);
            }
        }
    }
}

fn find_monitor_for_point(monitors: &[Monitor], x: i32, y: i32) -> Option<&Monitor> {
    monitors.iter().find(|m| {
        let mp = m.position();
        let ms = m.size();
        // Require the title bar origin to be roughly inside a connected monitor.
        x >= mp.x - 100
            && x < mp.x + ms.width as i32 - 80
            && y >= mp.y - 40
            && y < mp.y + ms.height as i32 - 80
    })
}

fn clamp_to_monitor(
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    mon: &Monitor,
) -> (i32, i32, u32, u32) {
    let mp = mon.position();
    let ms = mon.size();
    let w = width.min(ms.width).max(MIN_WIDTH);
    let h = height.min(ms.height).max(MIN_HEIGHT);
    let max_x = mp.x + ms.width as i32 - w as i32;
    let max_y = mp.y + ms.height as i32 - h as i32;
    let cx = x.clamp(mp.x, max_x.max(mp.x));
    let cy = y.clamp(mp.y, max_y.max(mp.y));
    (cx, cy, w, h)
}
