use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*, UI::WindowsAndMessaging::{IMAGE_BITMAP, LR_LOADFROMFILE, LoadImageW}};

/// The part of a bw x bh picture that "fill" shows on a cw x ch screen: centered, cropped to the screen's aspect.
/// (x, y, w, h) in the picture.
pub fn fill_src(bw: i32, bh: i32, cw: i32, ch: i32) -> (i32, i32, i32, i32) {
    let (sw, sh) = if bw as i64 * ch as i64 > bh as i64 * cw as i64 { (bh * cw / ch.max(1), bh) } else { (bw, bw * ch / cw.max(1)) };
    ((bw - sw) / 2, (bh - sh) / 2, sw, sh)
}

/// How the picture is laid over the screens, as Windows' own choice says (#2707). The other fits (center, stretch, fit) are
/// drawn as "fill".
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fit { Fill, Span, Tile }

/// `WallpaperStyle` and `TileWallpaper` of `Control Panel\Desktop`, both texts: 22 = span; tile is style 0 with the tile flag.
pub fn fit_of(style: Option<&str>, tile: Option<&str>) -> Fit {
    match (style.map_or("0", str::trim), tile.map_or("0", str::trim)) {
        ("22", _) => Fit::Span,
        ("0" | "", "1") => Fit::Tile,
        _ => Fit::Fill,
    }
}

pub fn fit() -> Fit {
    const KEY: &str = r"HKCU\Control Panel\Desktop";
    let text = |name| winrust_common::reg::get_text(KEY, name);
    fit_of(text("WallpaperStyle").as_deref(), text("TileWallpaper").as_deref())
}

/// Where the first tile starts along one axis of the virtual screen, which begins at `v` (0 or below): the tiles are
/// counted from the primary monitor's corner, so a monitor to its left or above it gets a cut tile first. `b` = the tile.
pub fn tile_start(v: i32, b: i32) -> i32 {
    match (-v).rem_euclid(b.max(1)) { 0 => 0, r => r - b.max(1) }
}

/// Every monitor's rectangle, relative to the virtual screen's top-left (vx, vy).
pub fn monitors(vx: i32, vy: i32) -> Vec<RECT> {
    unsafe extern "system" fn each(_: HMONITOR, _: HDC, r: *mut RECT, lp: isize) -> i32 {
        unsafe { (*(lp as *mut Vec<RECT>)).push(*r) };
        1
    }
    let mut v: Vec<RECT> = Vec::new();
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(each), &mut v as *mut _ as isize) };
    v.iter().map(|r| RECT { left: r.left - vx, top: r.top - vy, right: r.right - vx, bottom: r.bottom - vy }).collect()
}

/// The BMP for the whole virtual screen (vx, vy, cw x ch): scaled with "fill" onto each monitor on its own, so a second
/// monitor of another size or aspect gets a whole picture too; "span" is one picture over all of them, "tile" repeats it
/// at its own size. A monitor with a picture of its own shows that one, and then every monitor is filled on its own.
/// 0 = no wallpaper file.
pub fn load(vx: i32, vy: i32, cw: i32, ch: i32, fit: Fit) -> isize {
    let Ok(base) = std::env::var("LOCALAPPDATA") else { return 0 };
    let path: Vec<u16> = format!(r"{base}\rs-shell\wallpaper.bmp").encode_utf16().chain([0]).collect();
    let own = own_pictures(vx, vy);
    let plain = own.is_empty();
    unsafe {
        let src = LoadImageW(std::ptr::null_mut(), path.as_ptr(), IMAGE_BITMAP, 0, 0, LR_LOADFROMFILE);
        if src.is_null() && own.iter().all(|m| m.1 == 0) { return 0; }
        let screen = GetDC(std::ptr::null_mut());
        let (sdc, ddc) = (CreateCompatibleDC(screen), CreateCompatibleDC(screen));
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: cw,
            biHeight: -ch,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let dst = if sdc.is_null() || ddc.is_null() {
            std::ptr::null_mut()
        } else {
            CreateDIBSection(ddc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0)
        };
        if dst.is_null() {
            if !sdc.is_null() { DeleteDC(sdc); }
            if !ddc.is_null() { DeleteDC(ddc); }
            ReleaseDC(std::ptr::null_mut(), screen);
            if !src.is_null() { DeleteObject(src); }
            for (_, own) in own { if own != 0 { DeleteObject(own as _); } }
            return 0;
        }
        let o2 = SelectObject(ddc, dst);
        PatBlt(ddc, 0, 0, cw, ch, BLACKNESS); // the gaps between monitors of different heights
        SetStretchBltMode(ddc, HALFTONE);
        let mut mons = if plain { monitors(vx, vy).into_iter().map(|m| (m, 0)).collect() } else { own };
        if mons.is_empty() || (plain && fit == Fit::Span) { mons = vec![(RECT { left: 0, top: 0, right: cw, bottom: ch }, 0)]; }
        if plain && fit == Fit::Tile {
            let mut bm: BITMAP = std::mem::zeroed();
            GetObjectW(src, size_of::<BITMAP>() as i32, &mut bm as *mut _ as _);
            let (bw, bh) = (bm.bmWidth.max(1), bm.bmHeight.max(1));
            let o1 = SelectObject(sdc, src);
            for y in (tile_start(vy, bh)..ch).step_by(bh as usize) {
                for x in (tile_start(vx, bw)..cw).step_by(bw as usize) {
                    BitBlt(ddc, x, y, bw, bh, sdc, 0, 0, SRCCOPY);
                }
            }
            SelectObject(sdc, o1);
            mons.clear();
        }
        for (m, own) in mons {
            let pic = if own != 0 { own as HBITMAP } else { src };
            if pic.is_null() { continue; }
            let mut bm: BITMAP = std::mem::zeroed();
            GetObjectW(pic, size_of::<BITMAP>() as i32, &mut bm as *mut _ as _);
            let (mw, mh) = (m.right - m.left, m.bottom - m.top);
            let (sx, sy, sw, sh) = fill_src(bm.bmWidth, bm.bmHeight, mw, mh);
            let o1 = SelectObject(sdc, pic);
            StretchBlt(ddc, m.left, m.top, mw, mh, sdc, sx, sy, sw, sh, SRCCOPY);
            SelectObject(sdc, o1);
            if own != 0 { DeleteObject(pic); }
        }
        SelectObject(ddc, o2);
        // Flush queued GDI blits before writing DIB bits on the CPU, then pre-fill alpha once.
        GdiFlush();
        if !bits.is_null() && cw > 0 && ch > 0 {
            if let Some(len) = (cw as usize).checked_mul(ch as usize) {
                let px = std::slice::from_raw_parts_mut(bits as *mut u32, len);
                for p in px { *p |= 0xFF00_0000; }
            }
        }
        DeleteDC(sdc); DeleteDC(ddc); ReleaseDC(std::ptr::null_mut(), screen);
        if !src.is_null() { DeleteObject(src); }
        dst as isize
    }
}

/// Each monitor with its own picture's bitmap (0 = it shows the common one); empty when no monitor has one.
fn own_pictures(vx: i32, vy: i32) -> Vec<(RECT, isize)> {
    use winrust_common::{live_wallpaper::displays, wallpaper};
    let own = wallpaper::screens();
    if own.is_empty() { return Vec::new(); }
    displays().into_iter().map(|d| {
        let (l, t, r, b) = d.rect;
        let bmp = own.iter().find(|(k, _)| k.eq_ignore_ascii_case(&d.key)).map_or(0, |(_, p)| wallpaper::bitmap(p));
        (RECT { left: l - vx, top: t - vy, right: r - vx, bottom: b - vy }, bmp)
    }).collect()
}

pub fn paint(dc: HDC, bmp: isize, cw: i32, ch: i32) {
    unsafe {
        let m = CreateCompatibleDC(dc);
        let old = SelectObject(m, bmp as _);
        BitBlt(dc, 0, 0, cw, ch, m, 0, 0, SRCCOPY);
        SelectObject(m, old);
        DeleteDC(m);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn fill_crops_to_the_screen_aspect() {
        assert_eq!(super::fill_src(1920, 1080, 1920, 1080), (0, 0, 1920, 1080));
        assert_eq!(super::fill_src(1920, 1080, 1080, 1080), (420, 0, 1080, 1080)); // square screen: the sides go
        assert_eq!(super::fill_src(1920, 1080, 2560, 1080), (0, 135, 1920, 810)); // ultrawide: top and bottom go
        assert_eq!(super::fill_src(100, 100, 0, 0).2, 100); // no division by zero
    }

    #[test]
    fn windows_choice_of_span_and_tile_is_followed() {
        use super::{Fit, fit_of};
        assert_eq!(fit_of(Some("22"), Some("0")), Fit::Span);
        assert_eq!(fit_of(Some("0"), Some("1")), Fit::Tile);
        assert_eq!(fit_of(None, Some(" 1 ")), Fit::Tile);
        assert_eq!(fit_of(Some("10"), Some("1")), Fit::Fill, "a stale tile flag next to another style");
        for style in [None, Some("0"), Some("2"), Some("6"), Some("10"), Some("x")] {
            assert_eq!(fit_of(style, Some("0")), Fit::Fill, "{style:?}");
            assert_eq!(fit_of(style, None), Fit::Fill, "{style:?}");
        }
    }

    #[test]
    fn tiles_are_counted_from_the_primary_monitor() {
        use super::tile_start;
        assert_eq!(tile_start(0, 100), 0);
        assert_eq!(tile_start(-200, 100), 0); // a whole number of tiles to the left
        assert_eq!(tile_start(-150, 100), -50); // tiles at -50, 50, 150: one starts at the primary's corner
        assert_eq!(tile_start(-30, 100), -70);
        assert_eq!(tile_start(-30, 0), 0); // no division by zero
    }
}
