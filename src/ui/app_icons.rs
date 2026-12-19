use egui::{Color32, Pos2, Rect, Rounding, Sense, Stroke, TextureHandle, TextureOptions, Ui};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc;

pub fn normalize_exe_key(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    trimmed
        .strip_prefix(r"\\?\")
        .unwrap_or(trimmed)
        .replace('/', "\\")
        .to_lowercase()
}

pub struct ProcessIconCache {
    textures: HashMap<String, Option<TextureHandle>>,
    pending: HashSet<String>,
    req_tx: mpsc::Sender<(String, String)>,
    res_rx: mpsc::Receiver<(String, Option<(u32, u32, Vec<u8>)>)>,
    loaded_ok: usize,
}

impl ProcessIconCache {
    pub fn new(ctx: egui::Context) -> Self {
        let (req_tx, req_rx) = mpsc::channel::<(String, String)>();
        let (res_tx, res_rx) = mpsc::channel::<(String, Option<(u32, u32, Vec<u8>)>)>();

        std::thread::Builder::new()
            .name("babbs-icon-loader".to_string())
            .spawn(move || {
                #[cfg(windows)]
                unsafe {
                    use windows_sys::Win32::System::Com::{
                        CoInitializeEx, COINIT_APARTMENTTHREADED,
                    };
                    let _ = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
                }

                while let Ok((key, raw_path)) = req_rx.recv() {
                    let extracted = extract_exe_icon_rgba(&raw_path);
                    let _ = res_tx.send((key, extracted));
                    ctx.request_repaint();
                }

                #[cfg(windows)]
                unsafe {
                    use windows_sys::Win32::System::Com::CoUninitialize;
                    CoUninitialize();
                }
            })
            .ok();

        Self {
            textures: HashMap::new(),
            pending: HashSet::new(),
            req_tx,
            res_rx,
            loaded_ok: 0,
        }
    }

    pub fn poll_ready(&mut self, ctx: &egui::Context) {
        let mut loaded_this_frame = 0usize;
        while loaded_this_frame < 16 {
            let Ok((key, icon_opt)) = self.res_rx.try_recv() else {
                break;
            };
            self.pending.remove(&key);
            let tex_opt = icon_opt.and_then(|(w, h, rgba)| {
                let expected = (w as usize) * (h as usize) * 4;
                if w == 0 || h == 0 || rgba.len() != expected {
                    return None;
                }
                let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                let handle = ctx.load_texture(
                    format!("proc_ico_{}", key),
                    img,
                    TextureOptions::LINEAR,
                );
                self.loaded_ok = self.loaded_ok.saturating_add(1);
                Some(handle)
            });
            self.textures.insert(key, tex_opt);
            loaded_this_frame += 1;
        }
    }

    pub fn get_or_request(&mut self, exe_path: &str) -> Option<&TextureHandle> {
        let key = normalize_exe_key(exe_path);
        if key.is_empty() {
            return None;
        }
        if self.textures.contains_key(&key) {
            return self.textures.get(&key).and_then(|opt| opt.as_ref());
        }
        if !self.pending.contains(&key) {
            self.pending.insert(key.clone());
            let clean_path = exe_path
                .trim()
                .strip_prefix(r"\\?\")
                .unwrap_or(exe_path.trim())
                .replace('/', "\\");
            let _ = self.req_tx.send((key, clean_path));
        }
        None
    }

    pub fn loaded_count(&self) -> usize {
        self.loaded_ok
    }
}

/// Minimalist rounded app-window fallback icon for kernel/system entries without an executable path.
pub fn paint_fallback_app_icon(ui: &mut Ui, size: f32, tint: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    let painter = ui.painter();
    let box_rect = rect.shrink(1.0);
    let fill = Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), 26);
    let stroke_col = Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), 110);
    painter.rect_filled(box_rect, Rounding::same(3.0), fill);
    painter.rect_stroke(box_rect, Rounding::same(3.0), Stroke::new(1.0_f32, stroke_col));
    let bar_rect = Rect::from_min_max(
        Pos2::new(box_rect.left() + 1.5, box_rect.top() + 1.5),
        Pos2::new(box_rect.right() - 1.5, box_rect.top() + 4.5),
    );
    painter.rect_filled(
        bar_rect,
        Rounding::same(1.5),
        Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), 130),
    );
}

#[cfg(not(windows))]
fn extract_exe_icon_rgba(_exe_path: &str) -> Option<(u32, u32, Vec<u8>)> {
    None
}

#[cfg(windows)]
fn extract_exe_icon_rgba(exe_path: &str) -> Option<(u32, u32, Vec<u8>)> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows_sys::Win32::UI::Shell::{
        ExtractIconExW, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::HICON;

    let clean = exe_path
        .trim()
        .strip_prefix(r"\\?\")
        .unwrap_or(exe_path.trim())
        .replace('/', "\\");
    if clean.is_empty() || !Path::new(&clean).exists() {
        return None;
    }

    let wide: Vec<u16> = OsStr::new(&clean)
        .encode_wide()
        .chain(Some(0))
        .collect();

    // 1. Primary: ExtractIconExW for crisp native large icon
    let mut hicon_large: HICON = std::ptr::null_mut();
    let count = unsafe { ExtractIconExW(wide.as_ptr(), 0, &mut hicon_large, std::ptr::null_mut(), 1) };
    if count > 0 && !hicon_large.is_null() {
        if let Some(res) = hicon_to_rgba(hicon_large) {
            return Some(res);
        }
    }

    // 2. UWP / WindowsApps manifest logo fallback (many Store apps have no PE icon in their exe)
    if clean.to_lowercase().contains(r"\windowsapps\") {
        if let Some(res) = extract_uwp_manifest_icon_rgba(Path::new(&clean)) {
            return Some(res);
        }
    }

    // 3. Fallback: SHGetFileInfoW shell icon
    unsafe {
        let mut shfi: SHFILEINFOW = std::mem::zeroed();
        let ok = SHGetFileInfoW(
            wide.as_ptr(),
            0,
            &mut shfi,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if ok != 0 && !shfi.hIcon.is_null() {
            return hicon_to_rgba(shfi.hIcon);
        }
    }

    None
}

#[cfg(windows)]
fn extract_uwp_manifest_icon_rgba(exe_path: &std::path::Path) -> Option<(u32, u32, Vec<u8>)> {
    let mut dir = exe_path.parent()?;
    let mut manifest_path = None;
    for _ in 0..3 {
        let cand = dir.join("AppxManifest.xml");
        if cand.exists() {
            manifest_path = Some((dir.to_path_buf(), cand));
            break;
        }
        dir = dir.parent()?;
    }
    let (pkg_root, manifest) = manifest_path?;
    let xml = std::fs::read_to_string(manifest).ok()?;

    let mut logo_rel: Option<String> = None;
    for needle in ["Square44x44Logo=\"", "Square150x150Logo=\"", "<Logo>"] {
        if let Some(idx) = xml.find(needle) {
            let rest = &xml[idx + needle.len()..];
            let end = if needle.ends_with('"') {
                rest.find('"')
            } else {
                rest.find('<')
            };
            if let Some(e) = end {
                let val = rest[..e].trim();
                if !val.is_empty() {
                    logo_rel = Some(val.replace('/', "\\"));
                    break;
                }
            }
        }
    }
    let rel = logo_rel?;
    let exact = pkg_root.join(&rel);
    let chosen = if exact.exists() {
        Some(exact)
    } else {
        let parent = exact.parent()?;
        let stem = exact.file_stem()?.to_string_lossy().to_lowercase();
        let ext = exact
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_else(|| "png".to_string());
        let mut best: Option<std::path::PathBuf> = None;
        if let Ok(entries) = std::fs::read_dir(parent) {
            for ent in entries.flatten() {
                let p = ent.path();
                let fname = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_lowercase();
                if fname.starts_with(&stem) && fname.ends_with(&format!(".{}", ext)) {
                    if fname.contains("targetsize-32") || fname.contains("scale-100") {
                        best = Some(p);
                        break;
                    }
                    if best.is_none() {
                        best = Some(p);
                    }
                }
            }
        }
        best
    }?;

    let img = image::open(chosen)
        .ok()?
        .resize_exact(32, 32, image::imageops::FilterType::Triangle)
        .into_rgba8();
    let (w, h) = img.dimensions();
    Some((w, h, img.into_raw()))
}

#[cfg(windows)]
fn hicon_to_rgba(hicon: windows_sys::Win32::UI::WindowsAndMessaging::HICON) -> Option<(u32, u32, Vec<u8>)> {
    use std::ffi::c_void;
    use windows_sys::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    struct IconGuard(windows_sys::Win32::UI::WindowsAndMessaging::HICON);
    impl Drop for IconGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = DestroyIcon(self.0);
                }
            }
        }
    }
    let _icon_guard = IconGuard(hicon);

    unsafe {
        let mut ii: ICONINFO = std::mem::zeroed();
        if GetIconInfo(hicon, &mut ii) == 0 {
            return None;
        }
        struct BitmapGuard(windows_sys::Win32::Graphics::Gdi::HBITMAP);
        impl Drop for BitmapGuard {
            fn drop(&mut self) {
                if !self.0.is_null() {
                    unsafe {
                        let _ = DeleteObject(self.0);
                    }
                }
            }
        }
        let _color_guard = BitmapGuard(ii.hbmColor);
        let _mask_guard = BitmapGuard(ii.hbmMask);

        if ii.hbmColor.is_null() {
            return None;
        }

        let mut bmp: BITMAP = std::mem::zeroed();
        if GetObjectW(
            ii.hbmColor,
            std::mem::size_of::<BITMAP>() as i32,
            &mut bmp as *mut BITMAP as *mut c_void,
        ) == 0
        {
            return None;
        }
        let w = bmp.bmWidth;
        let h = bmp.bmHeight.abs();
        if !(1..=256).contains(&w) || !(1..=256).contains(&h) {
            return None;
        }

        let hdc = GetDC(std::ptr::null_mut());
        if hdc.is_null() {
            return None;
        }

        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };

        let mut bgra = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(
            hdc,
            ii.hbmColor,
            0,
            h as u32,
            bgra.as_mut_ptr() as *mut c_void,
            &mut bmi,
            DIB_RGB_COLORS,
        );
        if lines == 0 {
            let _ = ReleaseDC(std::ptr::null_mut(), hdc);
            return None;
        }

        let has_alpha = bgra.chunks_exact(4).any(|p| p[3] != 0);
        if !has_alpha && !ii.hbmMask.is_null() {
            let mut mask_buf = vec![0u8; (w * h * 4) as usize];
            let mlines = GetDIBits(
                hdc,
                ii.hbmMask,
                0,
                h as u32,
                mask_buf.as_mut_ptr() as *mut c_void,
                &mut bmi,
                DIB_RGB_COLORS,
            );
            if mlines > 0 {
                for (px, mk) in bgra.chunks_exact_mut(4).zip(mask_buf.chunks_exact(4)) {
                    px[3] = if mk[0] == 0 { 255 } else { 0 };
                }
            } else {
                for px in bgra.chunks_exact_mut(4) {
                    px[3] = 255;
                }
            }
        }
        let _ = ReleaseDC(std::ptr::null_mut(), hdc);

        // Convert BGRA -> RGBA
        for px in bgra.chunks_exact_mut(4) {
            px.swap(0, 2);
        }

        let mut out_w = w as u32;
        let mut out_h = h as u32;
        if out_w > 32 || out_h > 32 {
            if let Some(img) = image::RgbaImage::from_raw(out_w, out_h, bgra) {
                let resized =
                    image::imageops::resize(&img, 32, 32, image::imageops::FilterType::Triangle);
                out_w = 32;
                out_h = 32;
                bgra = resized.into_raw();
            } else {
                return None;
            }
        }

        Some((out_w, out_h, bgra))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_exe_keys_consistently() {
        assert_eq!(
            normalize_exe_key(r"  \\?\C:/Windows/System32/Notepad.EXE  "),
            r"c:\windows\system32\notepad.exe"
        );
        assert_eq!(normalize_exe_key(""), "");
    }

    #[cfg(windows)]
    #[test]
    fn extracts_windows_system_exe_icon_with_alpha() {
        let candidates = [
            r"C:\Windows\System32\notepad.exe",
            r"C:\Windows\explorer.exe",
        ];
        let mut found = false;
        for path in candidates {
            if std::path::Path::new(path).exists() {
                if let Some((w, h, rgba)) = extract_exe_icon_rgba(path) {
                    assert!(w > 0 && h > 0 && w <= 32 && h <= 32);
                    assert_eq!(rgba.len(), (w * h * 4) as usize);
                    assert!(
                        rgba.chunks_exact(4).any(|p| p[3] > 0),
                        "expected non-zero alpha pixels for {}",
                        path
                    );
                    found = true;
                    break;
                }
            }
        }
        assert!(found, "failed to extract icon from notepad.exe or explorer.exe");
    }
}
