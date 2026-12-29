/// Starts a native OS OLE drag-and-drop operation (`DoDragDrop`) so files/folders can be
/// dragged straight out of GlideFiles into Windows Explorer, Desktop, VS Code, browsers, etc.
pub fn start_external_drag(paths: Vec<String>) -> Result<String, String> {
    if paths.is_empty() {
        return Err("No files provided for drag".to_string());
    }
    start_external_drag_impl(paths)
}

#[cfg(windows)]
fn start_external_drag_impl(paths: Vec<String>) -> Result<String, String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{implement, PCWSTR, Result as WinResult};
    use windows::Win32::Foundation::{BOOL, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, S_OK};
    use windows::Win32::System::Com::{CoTaskMemFree, IDataObject};
    use windows::Win32::System::Ole::{
        DoDragDrop, IDropSource, IDropSource_Impl, OleInitialize, OleUninitialize, DROPEFFECT,
        DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE,
    };
    use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::{
        BHID_DataObject, SHCreateShellItemArrayFromIDLists, SHParseDisplayName,
    };

    #[implement(IDropSource)]
    struct GlideDropSource;

    impl IDropSource_Impl for GlideDropSource_Impl {
        fn QueryContinueDrag(
            &self,
            fescapepressed: BOOL,
            grfkeystate: MODIFIERKEYS_FLAGS,
        ) -> windows::core::HRESULT {
            if fescapepressed.as_bool() {
                return DRAGDROP_S_CANCEL;
            }
            if (grfkeystate.0 & MK_LBUTTON.0) == 0 {
                return DRAGDROP_S_DROP;
            }
            S_OK
        }

        fn GiveFeedback(&self, _dweffect: DROPEFFECT) -> windows::core::HRESULT {
            windows::Win32::Foundation::DRAGDROP_S_USEDEFAULTCURSORS
        }
    }

    // Run OLE drag on a dedicated STA thread so we never conflict with Tauri's event loop.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("glide-ole-drag".to_string())
        .spawn(move || {
            let outcome: Result<String, String> = unsafe {
                let ole_res = OleInitialize(None);
                let result = (|| -> Result<String, String> {
                    let mut pidls: Vec<*const ITEMIDLIST> = Vec::with_capacity(paths.len());
                    let mut owned_pidls: Vec<*mut ITEMIDLIST> = Vec::with_capacity(paths.len());

                    for path in &paths {
                        let wide: Vec<u16> = OsStr::new(path)
                            .encode_wide()
                            .chain(std::iter::once(0))
                            .collect();
                        let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
                        if SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &mut pidl, 0, None)
                            .is_ok()
                            && !pidl.is_null()
                        {
                            owned_pidls.push(pidl);
                            pidls.push(pidl as *const ITEMIDLIST);
                        }
                    }

                    if pidls.is_empty() {
                        return Err("No valid items to drag".to_string());
                    }

                    let shell_array = SHCreateShellItemArrayFromIDLists(&pidls)
                        .map_err(|e| format!("Failed to create shell item array: {e}"))?;

                    let data_object: WinResult<IDataObject> =
                        shell_array.BindToHandler(None, &BHID_DataObject);
                    let data_object = data_object
                        .map_err(|e| format!("Failed to bind shell data object: {e}"))?;

                    let drop_source: IDropSource = GlideDropSource.into();
                    let allowed = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0);
                    let mut out_effect = DROPEFFECT::default();

                    let hr = DoDragDrop(&data_object, &drop_source, allowed, &mut out_effect);

                    for p in owned_pidls {
                        CoTaskMemFree(Some(p as *const _));
                    }

                    if hr == DRAGDROP_S_DROP {
                        if (out_effect.0 & DROPEFFECT_MOVE.0) != 0 {
                            Ok("moved".to_string())
                        } else if (out_effect.0 & DROPEFFECT_COPY.0) != 0 {
                            Ok("copied".to_string())
                        } else {
                            Ok("dropped".to_string())
                        }
                    } else if hr == DRAGDROP_S_CANCEL {
                        Ok("cancelled".to_string())
                    } else {
                        Ok("none".to_string())
                    }
                })();

                if ole_res.is_ok() {
                    OleUninitialize();
                }
                result
            };
            let _ = tx.send(outcome);
        })
        .map_err(|e| format!("Could not spawn drag thread: {e}"))?;

    rx.recv().map_err(|_| "Drag operation interrupted".to_string())?
}

#[cfg(not(windows))]
fn start_external_drag_impl(_paths: Vec<String>) -> Result<String, String> {
    Err("Native external drag-out is currently Windows-only.".to_string())
}
