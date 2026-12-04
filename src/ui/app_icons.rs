use crate::win32::window::read_process_path;
use egui::{ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::mem::size_of;
use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC,
};
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, DrawIconEx, DI_NORMAL};

#[derive(Default)]
pub struct AppIcons(HashMap<u32, Option<TextureHandle>>);

impl AppIcons {
    pub fn get(&mut self, ctx: &egui::Context, pid: u32) -> Option<&TextureHandle> {
        self.0
            .entry(pid)
            .or_insert_with(|| {
                load_image(pid).map(|image| {
                    ctx.load_texture(format!("app-icon-{pid}"), image, TextureOptions::LINEAR)
                })
            })
            .as_ref()
    }

    pub fn retain(&mut self, pids: &[u32]) {
        self.0.retain(|pid, _| pids.contains(pid));
    }
}

fn load_image(pid: u32) -> Option<ColorImage> {
    let path = read_process_path(pid)?;
    let wide: Vec<u16> = path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        let mut info = SHFILEINFOW::default();
        if SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            Default::default(),
            Some(&mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_SMALLICON,
        ) == 0
        {
            return None;
        }
        let image = render_icon(info.hIcon);
        let _ = DestroyIcon(info.hIcon);
        image
    }
}

unsafe fn render_icon(icon: windows::Win32::UI::WindowsAndMessaging::HICON) -> Option<ColorImage> {
    let dc = CreateCompatibleDC(HDC::default());
    if dc.is_invalid() {
        return None;
    }
    let result = render_to_dc(icon, dc);
    let _ = DeleteDC(dc);
    result
}

unsafe fn render_to_dc(
    icon: windows::Win32::UI::WindowsAndMessaging::HICON,
    dc: HDC,
) -> Option<ColorImage> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: 32,
            biHeight: -32,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
    let old = SelectObject(dc, bitmap);
    std::ptr::write_bytes(bits, 0, 32 * 32 * 4);
    let drawn = DrawIconEx(dc, 0, 0, icon, 32, 32, 0, None, DI_NORMAL).is_ok();
    let image = if drawn {
        let bgra = std::slice::from_raw_parts(bits as *const u8, 32 * 32 * 4);
        let mut rgba = Vec::with_capacity(bgra.len());
        for pixel in bgra.as_chunks::<4>().0 {
            rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
        Some(ColorImage::from_rgba_premultiplied([32, 32], &rgba))
    } else {
        None
    };
    SelectObject(dc, old);
    let _ = DeleteObject(bitmap);
    image
}
