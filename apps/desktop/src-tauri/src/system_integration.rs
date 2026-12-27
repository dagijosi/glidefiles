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

/// If Windows passed a folder path as a CLI argument (e.g., when GlideFiles is the default
/// folder explorer), return it so startup opens that folder directly.
pub fn startup_folder_arg() -> Option<PathBuf> {
    for arg in std::env::args_os().skip(1) {
        let p = PathBuf::from(arg);
        if p.is_dir() {
            return Some(p);
        }
    }
    None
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
                esc(&exe_str)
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
                esc(&exe_str)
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
