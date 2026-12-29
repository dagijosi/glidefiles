use serde::Serialize;
use std::path::PathBuf;

const VERB_KEY: &str = "open_glidefiles";

#[derive(Serialize)]
pub struct SystemIntegrationStatus {
    pub is_default_explorer: bool,
    pub exe_path: String,
    pub is_installed: bool,
    pub has_desktop_shortcut: bool,
    pub has_start_menu_shortcut: bool,
    pub supported: bool,
}

#[derive(Serialize)]
pub struct ShortcutResult {
    pub desktop_created: bool,
    pub start_menu_created: bool,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupTarget {
    pub dir: PathBuf,
    pub select_path: Option<PathBuf>,
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn clean_raw_arg(raw: &str) -> String {
    let mut s = raw.trim().trim_matches('"').trim().to_string();

    // Handle file:// URIs emitted by browsers or cross-platform apps.
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("file:///") {
        let rest = &s[8..];
        let decoded = percent_decode(rest);
        #[cfg(windows)]
        {
            s = decoded.replace('/', "\\");
        }
        #[cfg(not(windows))]
        {
            s = format!("/{decoded}");
        }
    } else if lower.starts_with("file://") {
        let rest = &s[7..];
        s = percent_decode(rest);
        #[cfg(windows)]
        {
            s = s.replace('/', "\\");
        }
    }

    // Handle Windows bare drive letters like "C:".
    #[cfg(windows)]
    {
        let b = s.as_bytes();
        if b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
            s.push('\\');
        }
    }

    s
}

fn resolve_startup_path(candidate: &str, prefer_select: bool) -> Option<StartupTarget> {
    let cleaned = clean_raw_arg(candidate);
    if cleaned.is_empty() {
        return None;
    }
    let path = PathBuf::from(&cleaned);
    if path.is_dir() {
        return Some(StartupTarget {
            dir: path,
            select_path: None,
        });
    }
    if path.is_file() || (prefer_select && path.parent().is_some_and(|p| p.is_dir())) {
        let parent = path.parent()?.to_path_buf();
        return Some(StartupTarget {
            dir: parent,
            select_path: Some(path),
        });
    }
    None
}

/// Parse CLI arguments passed when another app or Windows Explorer opens a folder or file
/// in GlideFiles (including `/select,<path>`, `/e,<path>`, `/root,<path>`, `file://` URIs,
/// and direct folder/file paths).
pub fn startup_target_arg() -> Option<StartupTarget> {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let mut i = 0;
    while i < args.len() {
        let raw = args[i].trim();
        if raw.is_empty() {
            i += 1;
            continue;
        }
        let lower = raw.to_ascii_lowercase();

        // /select,<path> or /select, <path>
        if let Some(rest) = lower.strip_prefix("/select,") {
            let value = &raw[raw.len() - rest.len()..];
            if value.trim().is_empty() {
                if let Some(next) = args.get(i + 1) {
                    if let Some(target) = resolve_startup_path(next, true) {
                        return Some(target);
                    }
                }
                i += 2;
                continue;
            }
            if let Some(target) = resolve_startup_path(value, true) {
                return Some(target);
            }
            i += 1;
            continue;
        }
        if lower == "/select" {
            if let Some(next) = args.get(i + 1) {
                let next_val = next.trim_start_matches(',');
                if let Some(target) = resolve_startup_path(next_val, true) {
                    return Some(target);
                }
            }
            i += 2;
            continue;
        }

        // /root,<path> or /e,<path>
        for prefix in ["/root,", "/e,"] {
            if lower.starts_with(prefix) {
                let value = &raw[prefix.len()..];
                if let Some(target) = resolve_startup_path(value, false) {
                    return Some(target);
                }
            }
        }

        // Ignore unknown flags like --inspect or /n
        if raw.starts_with('-') || (raw.starts_with('/') && raw.len() <= 3) {
            i += 1;
            continue;
        }

        if let Some(target) = resolve_startup_path(raw, false) {
            return Some(target);
        }
        i += 1;
    }
    None
}

/// If Windows passed a folder path as a CLI argument (e.g., when GlideFiles is the default
/// folder explorer), return it so startup opens that folder directly.
#[allow(dead_code)]
pub fn startup_folder_arg() -> Option<PathBuf> {
    startup_target_arg().map(|t| t.dir)
}

pub fn get_status() -> SystemIntegrationStatus {
    let exe = std::env::current_exe().unwrap_or_default();
    let exe_path = exe.to_string_lossy().to_string();
    let lower = exe_path.to_ascii_lowercase();
    let is_installed = lower.contains("\\appdata\\local\\glidefiles")
        || lower.contains("\\appdata\\local\\programs\\glidefiles")
        || lower.contains("\\program files\\glidefiles");

    let has_desktop_shortcut = desktop_shortcut_path().map(|p| p.exists()).unwrap_or(false);
    let has_start_menu_shortcut = start_menu_shortcut_path()
        .map(|p| p.exists())
        .unwrap_or(false);

    SystemIntegrationStatus {
        is_default_explorer: is_default_explorer_impl(),
        exe_path,
        is_installed,
        has_desktop_shortcut,
        has_start_menu_shortcut,
        supported: cfg!(windows),
    }
}

pub fn set_default_explorer(enabled: bool) -> Result<bool, String> {
    set_default_explorer_impl(enabled)
}

pub fn create_shortcuts(desktop: bool, start_menu: bool) -> Result<ShortcutResult, String> {
    if !desktop && !start_menu {
        return Err("Select at least one shortcut location.".to_string());
    }
    create_shortcuts_impl(desktop, start_menu)
}

fn desktop_shortcut_path() -> Option<PathBuf> {
    dirs::desktop_dir().map(|d| d.join("GlideFiles.lnk"))
}

fn start_menu_shortcut_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        dirs::data_dir().map(|d| {
            d.join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join("GlideFiles.lnk")
        })
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(windows)]
fn read_reg_default(subkey: &str) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_SZ,
    };

    let sub_w = to_wide(subkey);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if status.is_err() {
        return None;
    }

    let mut buf = vec![0u16; 512];
    let mut buf_bytes = (buf.len() * 2) as u32;
    let mut kind = REG_SZ;
    let qstatus = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR::null(),
            None,
            Some(&mut kind),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut buf_bytes),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if qstatus.is_err() {
        return None;
    }
    let len = (buf_bytes as usize) / 2;
    let slice = &buf[..len.min(buf.len())];
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    Some(String::from_utf16_lossy(&slice[..end]))
}

#[cfg(windows)]
fn set_reg_sz(subkey: &str, value_name: Option<&str>, value: &str) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
        REG_OPTION_NON_VOLATILE, REG_SZ,
    };

    let sub_w = to_wide(subkey);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
    };
    if status.is_err() {
        return Err(format!("Failed to open registry key {subkey}: {status:?}"));
    }

    let name_w = value_name.map(to_wide);
    let name_ptr = match &name_w {
        Some(w) => PCWSTR(w.as_ptr()),
        None => PCWSTR::null(),
    };
    let val_w = to_wide(value);
    let bytes = unsafe {
        std::slice::from_raw_parts(val_w.as_ptr() as *const u8, val_w.len() * 2)
    };
    let set_status = unsafe { RegSetValueExW(hkey, name_ptr, 0, REG_SZ, Some(bytes)) };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if set_status.is_err() {
        return Err(format!(
            "Failed to write registry value in {subkey}: {set_status:?}"
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn delete_reg_value(subkey: &str, value_name: Option<&str>) {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
    };

    let sub_w = to_wide(subkey);
    let mut hkey = HKEY::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            0,
            KEY_WRITE,
            &mut hkey,
        )
    };
    if status.is_ok() {
        let name_w = value_name.map(to_wide);
        let name_ptr = match &name_w {
            Some(w) => PCWSTR(w.as_ptr()),
            None => PCWSTR::null(),
        };
        unsafe {
            let _ = RegDeleteValueW(hkey, name_ptr);
            let _ = RegCloseKey(hkey);
        }
    }
}

#[cfg(windows)]
fn delete_reg_tree(subkey: &str) {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegDeleteTreeW, HKEY_CURRENT_USER};

    let sub_w = to_wide(subkey);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(sub_w.as_ptr()));
    }
}

#[cfg(windows)]
fn is_default_explorer_impl() -> bool {
    read_reg_default(r"Software\Classes\Directory\shell")
        .map(|v| v.eq_ignore_ascii_case(VERB_KEY))
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn is_default_explorer_impl() -> bool {
    false
}

#[cfg(windows)]
fn set_default_explorer_impl(enabled: bool) -> Result<bool, String> {
    let dir_shell = r"Software\Classes\Directory\shell";
    let dir_verb = format!(r"{dir_shell}\{VERB_KEY}");
    let dir_cmd = format!(r"{dir_verb}\command");

    let bg_shell = r"Software\Classes\Directory\Background\shell";
    let bg_verb = format!(r"{bg_shell}\{VERB_KEY}");
    let bg_cmd = format!(r"{bg_verb}\command");

    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_str = exe.to_string_lossy().to_string();

        set_reg_sz(&dir_verb, None, "Open in GlideFiles")?;
        set_reg_sz(&dir_verb, Some("Icon"), &exe_str)?;
        set_reg_sz(&dir_cmd, None, &format!("\"{exe_str}\" \"%1\""))?;
        set_reg_sz(dir_shell, None, VERB_KEY)?;

        set_reg_sz(&bg_verb, None, "Open in GlideFiles")?;
        set_reg_sz(&bg_verb, Some("Icon"), &exe_str)?;
        set_reg_sz(&bg_cmd, None, &format!("\"{exe_str}\" \"%V\""))?;

        Ok(true)
    } else {
        if is_default_explorer_impl() {
            delete_reg_value(dir_shell, None);
        }
        delete_reg_tree(&dir_verb);
        delete_reg_tree(&bg_verb);
        Ok(false)
    }
}

#[cfg(not(windows))]
fn set_default_explorer_impl(_enabled: bool) -> Result<bool, String> {
    Err("Setting default folder explorer is only supported on Windows.".to_string())
}

#[cfg(windows)]
fn create_shortcuts_impl(desktop: bool, start_menu: bool) -> Result<ShortcutResult, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_str = exe.to_string_lossy().to_string();
    let work_dir = exe
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let esc = |s: &str| s.replace('\'', "''");

    let icon_loc = custom_icon_path()
        .filter(|p| p.exists())
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| exe_str.clone());

    let mut script = String::from("$ws = New-Object -ComObject WScript.Shell; ");
    let mut desktop_created = false;
    let mut start_menu_created = false;

    if desktop {
        if let Some(lnk) = desktop_shortcut_path() {
            let lnk_str = lnk.to_string_lossy().to_string();
            script.push_str(&format!(
                "$s = $ws.CreateShortcut('{}'); $s.TargetPath = '{}'; $s.WorkingDirectory = '{}'; $s.IconLocation = '{},0'; $s.Description = 'GlideFiles File Explorer'; $s.Save(); ",
                esc(&lnk_str),
                esc(&exe_str),
                esc(&work_dir),
                esc(&icon_loc)
            ));
            desktop_created = true;
        }
    }

    if start_menu {
        if let Some(lnk) = start_menu_shortcut_path() {
            if let Some(parent) = lnk.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let lnk_str = lnk.to_string_lossy().to_string();
            script.push_str(&format!(
                "$s = $ws.CreateShortcut('{}'); $s.TargetPath = '{}'; $s.WorkingDirectory = '{}'; $s.IconLocation = '{},0'; $s.Description = 'GlideFiles File Explorer'; $s.Save(); ",
                esc(&lnk_str),
                esc(&exe_str),
                esc(&work_dir),
                esc(&icon_loc)
            ));
            start_menu_created = true;
        }
    }

    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to create shortcut: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Shortcut creation failed: {}", stderr.trim()));
    }

    let msg = match (desktop_created, start_menu_created) {
        (true, true) => "Created Desktop and Start Menu shortcuts.".to_string(),
        (true, false) => "Created Desktop shortcut.".to_string(),
        (false, true) => "Created Start Menu shortcut.".to_string(),
        (false, false) => "No shortcuts were created.".to_string(),
    };

    Ok(ShortcutResult {
        desktop_created,
        start_menu_created,
        message: msg,
    })
}

#[cfg(not(windows))]
fn create_shortcuts_impl(_desktop: bool, _start_menu: bool) -> Result<ShortcutResult, String> {
    Err("Windows shortcuts can only be created on Windows.".to_string())
}

fn custom_icon_path() -> Option<PathBuf> {
    dirs::data_local_dir()
        .or_else(dirs::cache_dir)
        .map(|b| b.join("GlideFiles").join("icons").join("app-icon.ico"))
}

/// Builds a multi-resolution PNG-compressed Windows `.ico` byte buffer from an RGBA image.
fn build_multi_size_ico(img: &image::DynamicImage) -> Result<Vec<u8>, String> {
    use std::io::Cursor;
    let sizes: &[u32] = &[16, 24, 32, 48, 64, 128, 256];
    let mut frames: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sizes.len());

    for &sz in sizes {
        let resized = img.resize_exact(sz, sz, image::imageops::FilterType::Lanczos3);
        let mut buf = Cursor::new(Vec::new());
        resized
            .write_to(&mut buf, image::ImageFormat::Png)
            .map_err(|e| format!("Failed to encode {sz}px icon PNG: {e}"))?;
        frames.push((sz, buf.into_inner()));
    }

    let mut out = Vec::new();
    // ICONDIR header (6 bytes)
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type: 1 = icon
    out.extend_from_slice(&(frames.len() as u16).to_le_bytes());

    let mut offset = 6u32 + (frames.len() as u32) * 16u32;
    for (sz, bytes) in &frames {
        let dim = if *sz >= 256 { 0u8 } else { *sz as u8 };
        let len = bytes.len() as u32;
        out.push(dim); // width
        out.push(dim); // height
        out.push(0);   // color count
        out.push(0);   // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += len;
    }

    for (_, bytes) in frames {
        out.extend_from_slice(&bytes);
    }

    Ok(out)
}

/// Applies a dynamic transparent folder icon rendered by the frontend:
/// 1) Updates the live window/taskbar icon immediately.
/// 2) Saves a multi-size Windows `.ico` and updates any existing shortcuts & explorer registry icon.
pub fn apply_dynamic_app_icon(
    win: &tauri::WebviewWindow,
    png_base64: &str,
    update_shortcuts: bool,
) -> Result<(), String> {
    use base64::Engine as _;

    let stripped = png_base64
        .strip_prefix("data:image/png;base64,")
        .unwrap_or(png_base64);
    let png_bytes = base64::engine::general_purpose::STANDARD
        .decode(stripped)
        .map_err(|e| format!("Invalid icon base64: {e}"))?;

    let img = image::load_from_memory_with_format(&png_bytes, image::ImageFormat::Png)
        .map_err(|e| format!("Invalid icon PNG: {e}"))?;

    // 1) Update live window/taskbar icon immediately
    let rgba_img = img.to_rgba8();
    let (w, h) = rgba_img.dimensions();
    let tauri_icon = tauri::image::Image::new_owned(rgba_img.into_raw(), w, h);
    let _ = win.set_icon(tauri_icon);

    // 2) Persist multi-size .ico on disk and refresh shortcuts / registry icon
    if let Some(ico_path) = custom_icon_path() {
        if let Some(parent) = ico_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let ico_bytes = build_multi_size_ico(&img)?;
        std::fs::write(&ico_path, ico_bytes)
            .map_err(|e| format!("Failed to save custom app icon: {e}"))?;

        if update_shortcuts {
            refresh_shortcut_icons(&ico_path);
        }
    }

    Ok(())
}

#[cfg(windows)]
fn refresh_shortcut_icons(ico_path: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let ico_str = ico_path.to_string_lossy().to_string();

    // Update default folder explorer registry icon if enabled
    if is_default_explorer_impl() {
        let _ = set_reg_sz(
            &format!(r"Software\Classes\Directory\shell\{VERB_KEY}"),
            Some("Icon"),
            &ico_str,
        );
        let _ = set_reg_sz(
            &format!(r"Software\Classes\Directory\Background\shell\{VERB_KEY}"),
            Some("Icon"),
            &ico_str,
        );
    }

    // Update existing Desktop & Start Menu shortcuts only (never creates new ones unprompted)
    let esc = |s: &str| s.replace('\'', "''");
    let mut script = String::new();
    for maybe_lnk in [desktop_shortcut_path(), start_menu_shortcut_path()] {
        if let Some(lnk) = maybe_lnk {
            if lnk.exists() {
                let lnk_str = lnk.to_string_lossy().to_string();
                script.push_str(&format!(
                    "$s = $ws.CreateShortcut('{}'); $s.IconLocation = '{},0'; $s.Save(); ",
                    esc(&lnk_str),
                    esc(&ico_str)
                ));
            }
        }
    }

    if !script.is_empty() {
        let full = format!("$ws = New-Object -ComObject WScript.Shell; {script}");
        let _ = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &full,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }

    // Notify Windows Shell to refresh cached shortcut & Explorer icons immediately.
    unsafe {
        use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

#[cfg(not(windows))]
fn refresh_shortcut_icons(_ico_path: &std::path::Path) {}
