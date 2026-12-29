use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct OsClipboardFiles {
    pub paths: Vec<String>,
    pub is_cut: bool,
}

pub fn set_clipboard_files(paths: &[String], is_cut: bool) -> Result<(), String> {
    if paths.is_empty() {
        return Err("No files specified for clipboard".to_string());
    }
    set_clipboard_files_impl(paths, is_cut)
}

pub fn get_clipboard_files() -> Result<Option<OsClipboardFiles>, String> {
    get_clipboard_files_impl()
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn set_clipboard_files_impl(paths: &[String], is_cut: bool) -> Result<(), String> {
    use std::mem::size_of;
    use std::ptr::copy_nonoverlapping;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT,
    };
    use windows::Win32::System::Ole::{CF_HDROP, DROPEFFECT_COPY, DROPEFFECT_MOVE};
    use windows::Win32::UI::Shell::DROPFILES;

    // Build UTF-16 double-null-terminated file list for CF_HDROP.
    let mut wide_list: Vec<u16> = Vec::new();
    for p in paths {
        let trimmed = p.trim();
        if trimmed.is_empty() {
            continue;
        }
        wide_list.extend(to_wide_null(trimmed));
    }
    if wide_list.is_empty() {
        return Err("No valid file paths to copy".to_string());
    }
    wide_list.push(0); // final terminating null

    let dropfiles_size = size_of::<DROPFILES>();
    let bytes_len = dropfiles_size + wide_list.len() * size_of::<u16>();

    unsafe {
        OpenClipboard(HWND::default()).map_err(|e| format!("Could not open clipboard: {e}"))?;
        let res = (|| -> Result<(), String> {
            EmptyClipboard().map_err(|e| format!("Could not clear clipboard: {e}"))?;

            // Allocate and populate DROPFILES + UTF-16 paths
            let h_drop = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes_len)
                .map_err(|e| format!("GlobalAlloc failed for CF_HDROP: {e}"))?;
            let ptr = GlobalLock(h_drop) as *mut u8;
            if ptr.is_null() {
                let _ = GlobalFree(h_drop);
                return Err("GlobalLock failed for CF_HDROP".to_string());
            }

            let df = DROPFILES {
                pFiles: dropfiles_size as u32,
                fWide: true.into(),
                ..Default::default()
            };
            copy_nonoverlapping(&df as *const DROPFILES as *const u8, ptr, dropfiles_size);
            copy_nonoverlapping(
                wide_list.as_ptr() as *const u8,
                ptr.add(dropfiles_size),
                wide_list.len() * size_of::<u16>(),
            );
            let _ = GlobalUnlock(h_drop);

            if SetClipboardData(CF_HDROP.0 as u32, HANDLE(h_drop.0)).is_err() {
                let _ = GlobalFree(h_drop);
                return Err("SetClipboardData(CF_HDROP) failed".to_string());
            }

            // Set "Preferred DropEffect" so Windows Explorer distinguishes Copy vs Cut.
            let fmt_name = to_wide_null("Preferred DropEffect");
            let fmt = RegisterClipboardFormatW(PCWSTR(fmt_name.as_ptr()));
            if fmt != 0 {
                let h_eff = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, size_of::<u32>())
                    .map_err(|e| format!("GlobalAlloc failed for DropEffect: {e}"))?;
                let eff_ptr = GlobalLock(h_eff) as *mut u32;
                if !eff_ptr.is_null() {
                    *eff_ptr = if is_cut {
                        DROPEFFECT_MOVE.0
                    } else {
                        DROPEFFECT_COPY.0
                    };
                    let _ = GlobalUnlock(h_eff);
                    if SetClipboardData(fmt, HANDLE(h_eff.0)).is_err() {
                        let _ = GlobalFree(h_eff);
                    }
                } else {
                    let _ = GlobalFree(h_eff);
                }
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        res
    }
}

#[cfg(windows)]
fn get_clipboard_files_impl() -> Result<Option<OsClipboardFiles>, String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HGLOBAL, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    use windows::Win32::System::Ole::{CF_HDROP, DROPEFFECT_MOVE};
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return Ok(None);
        }

        let res = (|| -> Option<OsClipboardFiles> {
            let h_data = GetClipboardData(CF_HDROP.0 as u32).ok()?;
            let hdrop = HDROP(h_data.0);
            let count = DragQueryFileW(hdrop, u32::MAX, None);
            if count == 0 {
                return None;
            }

            let mut paths = Vec::with_capacity(count as usize);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None);
                if len == 0 {
                    continue;
                }
                let mut buf = vec![0u16; (len + 1) as usize];
                let written = DragQueryFileW(hdrop, i, Some(&mut buf));
                if written > 0 {
                    paths.push(String::from_utf16_lossy(&buf[..written as usize]));
                }
            }
            if paths.is_empty() {
                return None;
            }

            let mut is_cut = false;
            let fmt_name = to_wide_null("Preferred DropEffect");
            let fmt = RegisterClipboardFormatW(PCWSTR(fmt_name.as_ptr()));
            if fmt != 0 {
                if let Ok(h_eff) = GetClipboardData(fmt) {
                    let hglob = HGLOBAL(h_eff.0);
                    let ptr = GlobalLock(hglob) as *const u32;
                    if !ptr.is_null() {
                        let effect = *ptr;
                        is_cut = (effect & DROPEFFECT_MOVE.0) != 0;
                        let _ = GlobalUnlock(hglob);
                    }
                }
            }

            Some(OsClipboardFiles { paths, is_cut })
        })();

        let _ = CloseClipboard();
        Ok(res)
    }
}

#[cfg(not(windows))]
fn set_clipboard_files_impl(_paths: &[String], _is_cut: bool) -> Result<(), String> {
    Err("Native OS file clipboard is currently Windows-only.".to_string())
}

#[cfg(not(windows))]
fn get_clipboard_files_impl() -> Result<Option<OsClipboardFiles>, String> {
    Ok(None)
}
