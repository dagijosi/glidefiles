use std::collections::HashMap;
use std::sync::Mutex;

const MAX_CACHE_ENTRIES: usize = 900;
const EVICT_BATCH_COUNT: usize = 180;

struct CacheEntry {
    data_url: String,
    last_used: u64,
}

pub struct ThumbnailCache {
    state: Mutex<(u64, HashMap<String, CacheEntry>)>,
}

impl Default for ThumbnailCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ThumbnailCache {
    pub fn new() -> Self {
        Self {
            state: Mutex::new((0, HashMap::with_capacity(MAX_CACHE_ENTRIES))),
        }
    }

    pub fn get_or_load(&self, path: &str, size: i32, is_dir: bool) -> Option<String> {
        let key = cache_key(path, size, is_dir);
        if let Ok(mut guard) = self.state.lock() {
            guard.0 = guard.0.wrapping_add(1);
            let tick = guard.0;
            if let Some(entry) = guard.1.get_mut(&key) {
                entry.last_used = tick;
                return Some(entry.data_url.clone());
            }
        }

        let data_url = load_shell_thumbnail_png_data_url(path, size)?;

        if let Ok(mut guard) = self.state.lock() {
            guard.0 = guard.0.wrapping_add(1);
            let tick = guard.0;
            if guard.1.len() >= MAX_CACHE_ENTRIES {
                // Evict least-recently-used batch instead of clearing the entire cache.
                let mut order: Vec<(String, u64)> = guard
                    .1
                    .iter()
                    .map(|(k, v)| (k.clone(), v.last_used))
                    .collect();
                order.sort_by_key(|(_, used)| *used);
                for (k, _) in order.into_iter().take(EVICT_BATCH_COUNT) {
                    guard.1.remove(&k);
                }
            }
            guard.1.insert(
                key,
                CacheEntry {
                    data_url: data_url.clone(),
                    last_used: tick,
                },
            );
        }
        Some(data_url)
    }
}

/// Per-file cache for media/images/executables/shortcuts so videos show their real
/// frame thumbnail and `.exe` files show their embedded icon; extension-level cache
/// for standard documents so 10,000+ file folders stay instant.
fn cache_key(path: &str, size: i32, is_dir: bool) -> String {
    if is_dir {
        return format!("dir:{size}:{path}");
    }
    let ext = std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let per_file = matches!(
        ext.as_str(),
        "exe" | "lnk" | "ico" | "url" | "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "mp4"
            | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v"
    );
    if per_file {
        format!("file:{size}:{path}")
    } else if !ext.is_empty() {
        format!("ext:{size}:{ext}")
    } else {
        format!("file:{size}:{path}")
    }
}

#[cfg(windows)]
fn load_shell_thumbnail_png_data_url(path: &str, size: i32) -> Option<String> {
    use base64::Engine as _;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
        SIIGBF_RESIZETOFIT,
    };

    let wide: Vec<u16> = OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()?;

        let clamped = size.clamp(24, 160);
        let sz = SIZE {
            cx: clamped,
            cy: clamped,
        };

        // Use pure transparent icon extraction for executables/installers/shortcuts
        // (avoids dark square matte boxes behind icons), and full thumbnail preview for media/photos.
        let ext = std::path::Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let is_exe_like = matches!(ext.as_str(), "exe" | "msi" | "lnk" | "ico" | "url");

        let hbitmap = if is_exe_like {
            factory.GetImage(sz, SIIGBF_ICONONLY).ok()?
        } else {
            factory
                .GetImage(sz, SIIGBF_BIGGERSIZEOK | SIIGBF_RESIZETOFIT)
                .or_else(|_| factory.GetImage(sz, SIIGBF_ICONONLY))
                .ok()?
        };

        let mut bmp = BITMAP::default();
        if GetObjectW(
            hbitmap,
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut _ as *mut _),
        ) == 0
        {
            let _ = DeleteObject(hbitmap);
            return None;
        }

        let w = bmp.bmWidth.max(1) as u32;
        let h = bmp.bmHeight.max(1) as u32;

        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bgra = vec![0u8; (w * h * 4) as usize];
        let hdc = GetDC(None);
        let lines = GetDIBits(
            hdc,
            hbitmap,
            0,
            h,
            Some(bgra.as_mut_ptr() as *mut _),
            &mut bi,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, hdc);
        let _ = DeleteObject(hbitmap);

        if lines == 0 {
            return None;
        }

        // Convert BGRA -> RGBA
        let mut rgba = bgra;
        let mut has_alpha = false;
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
            if px[3] != 0 {
                has_alpha = true;
            }
        }
        // Some legacy shell bitmaps return all-zero alpha; treat them as opaque.
        if !has_alpha {
            for px in rgba.chunks_exact_mut(4) {
                px[3] = 255;
            }
        }

        let img = image::RgbaImage::from_raw(w, h, rgba)?;
        let mut png_bytes = Vec::with_capacity((w * h) as usize);
        let encoder = image::codecs::png::PngEncoder::new_with_quality(
            &mut png_bytes,
            image::codecs::png::CompressionType::Fast,
            image::codecs::png::FilterType::NoFilter,
        );
        image::ImageEncoder::write_image(
            encoder,
            img.as_raw(),
            w,
            h,
            image::ExtendedColorType::Rgba8,
        )
        .ok()?;

        let b64 = base64::engine::general_purpose::STANDARD.encode(png_bytes);
        Some(format!("data:image/png;base64,{b64}"))
    }
}

#[cfg(not(windows))]
fn load_shell_thumbnail_png_data_url(_path: &str, _size: i32) -> Option<String> {
    None
}
