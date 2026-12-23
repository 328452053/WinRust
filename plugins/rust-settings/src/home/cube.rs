//! GDI+ vector glyphs, 3D cube tile icons, and quantized bitmap caching.

use crate::glyphs::{GLYPHS, Seg};
use crate::*;
use std::collections::HashMap;
use windows_sys::Win32::Graphics::GdiPlus::*;

pub(super) fn argb(color: u32, a: f32) -> u32 {
    ((a.clamp(0.0, 1.0) * 255.0) as u32) << 24 | (color & 255) << 16 | (color & 0xFF00) | (color >> 16 & 255)
}

pub(super) unsafe fn rounded(x: f32, y: f32, w: f32, h: f32, d: f32) -> *mut GpPath {
    unsafe {
        let mut path = null_mut();
        GdipCreatePath(FillModeAlternate, &mut path);
        let d = d.min(w).min(h).max(0.1);
        GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
        GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
        GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
        GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(path);
        path
    }
}

pub(super) unsafe fn fill(g: *mut GpGraphics, path: *mut GpPath, color: u32) {
    unsafe {
        let mut br = null_mut();
        GdipCreateSolidFill(color, &mut br);
        GdipFillPath(g, br as *mut GpBrush, path);
        GdipDeleteBrush(br as *mut GpBrush);
    }
}

/// A top-to-bottom gradient over `y0..y1`.
unsafe fn shade(g: *mut GpGraphics, path: *mut GpPath, y0: f32, y1: f32, top: u32, bottom: u32) {
    unsafe {
        let mut br = null_mut();
        let (a, b) = (PointF { X: 0.0, Y: y0 }, PointF { X: 0.0, Y: y1 });
        if GdipCreateLineBrush(&a, &b, top, bottom, WrapModeTileFlipXY, &mut br) == Ok {
            GdipFillPath(g, br as *mut GpBrush, path);
            GdipDeleteBrush(br as *mut GpBrush);
        }
    }
}

unsafe fn glyph_path(segs: &[Seg], x: f32, y: f32, k: f32) -> *mut GpPath {
    unsafe {
        let mut path = null_mut();
        GdipCreatePath(FillModeAlternate, &mut path);
        let at = |px: f32, py: f32| (x + px * k, y + py * k);
        let mut pen = (0.0, 0.0);
        for s in segs {
            match *s {
                Seg::M(px, py) => {
                    GdipStartPathFigure(path);
                    pen = at(px, py);
                }
                Seg::L(px, py) => {
                    let to = at(px, py);
                    GdipAddPathLine(path, pen.0, pen.1, to.0, to.1);
                    pen = to;
                }
                Seg::C(ax, ay, bx, by, px, py) => {
                    let (a, b, to) = (at(ax, ay), at(bx, by), at(px, py));
                    GdipAddPathBezier(path, pen.0, pen.1, a.0, a.1, b.0, b.1, to.0, to.1);
                    pen = to;
                }
                Seg::Z => {
                    GdipClosePathFigure(path);
                }
            }
        }
        path
    }
}

/// The glyph of page `i` in one colour, `k` px per grid unit; strokes in `lines`.
pub(super) unsafe fn glyph(g: *mut GpGraphics, i: usize, x: f32, y: f32, k: f32, ink: u32, lines: u32) {
    unsafe {
        let Some(gl) = GLYPHS.get(i) else { return };
        let width = if gl.body.is_empty() { 2.3 } else { 1.8 } * k;
        for (segs, color, filled) in [(gl.body, ink, true), (gl.detail, lines, false)] {
            if segs.is_empty() {
                continue;
            }
            let path = glyph_path(segs, x, y, k);
            if filled {
                fill(g, path, color);
            }
            let mut pen = null_mut();
            GdipCreatePen1(color, width, UnitPixel, &mut pen);
            GdipSetPenLineCap197819(pen, LineCapRound, LineCapRound, DashCapRound);
            GdipSetPenLineJoin(pen, LineJoinRound);
            GdipDrawPath(g, pen, path);
            GdipDeletePen(pen);
            GdipDeletePath(path);
        }
    }
}

/// A raised cube face: two darker slabs under it give the thickness; `press` pushes the face down into them.
pub(super) unsafe fn cube(g: *mut GpGraphics, i: usize, x: f32, y: f32, s: f32, alpha: f32, press: f32) {
    unsafe {
        let tile = ICONS.get(i).map_or(0x808080, |t| t.1);
        let u = s / 48.0;
        let slab = |x0: f32, y0: f32, color: u32| {
            let p = rounded(x + x0 * u, y + y0 * u, 40.0 * u, 38.0 * u, 20.0 * u);
            fill(g, p, argb(color, alpha));
            p
        };
        GdipDeletePath(slab(5.0, 9.0, mix(tile, 0, 0.45)));
        GdipDeletePath(slab(3.0 + press, 5.0 + 2.0 * press, mix(tile, 0, 0.25)));
        let (fx, fy) = (2.0 + 2.5 * press, 1.0 + 5.0 * press);
        let face = slab(fx, fy, tile);
        shade(g, face, y, y + s, argb(0xFFFFFF, 0.14 * alpha), argb(0, 0.08 * alpha));
        let mut pen = null_mut();
        GdipCreatePen1(argb(mix(tile, 0xFF_FFFF, 0.45), alpha), u.max(1.0), UnitPixel, &mut pen);
        GdipDrawPath(g, pen, face);
        GdipDeletePen(pen);
        GdipDeletePath(face);
        let k = u * 1.1;
        let white = argb(0xFF_FFFF, alpha);
        let cut = GLYPHS.get(i).is_some_and(|gl| gl.cut);
        glyph(g, i, x + (fx + 20.0) * u - 12.0 * k, y + (fy + 19.0) * u - 12.0 * k, k, white, if cut { argb(tile, alpha) } else { white });
    }
}

const PX_PARGB: i32 = 0x000E_200B;
const CUBE_CACHE_MAX: usize = 64;

type CubeKey = (usize, i32, u8);

struct CachedCube {
    gp: *mut GpBitmap,
    _buf: Box<[u32]>,
    px: i32,
}

impl Drop for CachedCube {
    fn drop(&mut self) {
        if !self.gp.is_null() {
            unsafe { GdipDisposeImage(self.gp as *mut GpImage) };
        }
    }
}

thread_local! {
    static CUBE_CACHE: RefCell<HashMap<CubeKey, CachedCube>> = RefCell::new(HashMap::new());
}

/// Releases cached GDI+ cube bitmaps before shutdown.
pub(crate) fn clear_cache() {
    CUBE_CACHE.with_borrow_mut(HashMap::clear);
}

/// Quantized square bitmap size for caching a cube rendered at `s` px so hover and shatter scale without rebuilding every frame.
pub(super) fn cube_cache_px(s: f32) -> i32 {
    if s <= 64.0 { 64 } else if s <= 128.0 { 128 } else { 256 }
}

/// Quantized press depth (0..=8) for cube cache keys.
pub(super) fn press_bucket(press: f32) -> u8 {
    (press.clamp(0.0, 1.0) * 8.0).round() as u8
}

pub(super) unsafe fn cached_cube(i: usize, s: f32, press: f32) -> Option<(*mut GpBitmap, i32)> {
    let px = cube_cache_px(s);
    let press_q = press_bucket(press);
    let key = (i, px, press_q);
    CUBE_CACHE.with_borrow_mut(|m| {
        if let Some(c) = m.get(&key) {
            return Some((c.gp, c.px));
        }
        if m.len() >= CUBE_CACHE_MAX {
            m.clear();
        }
        let mut buf = vec![0u32; (px * px) as usize].into_boxed_slice();
        let mut bmp: *mut GpBitmap = null_mut();
        if unsafe { GdipCreateBitmapFromScan0(px, px, px * 4, PX_PARGB, buf.as_mut_ptr() as *mut u8, &mut bmp) } != Ok || bmp.is_null() {
            return None;
        }
        let mut g: *mut GpGraphics = null_mut();
        if unsafe { GdipGetImageGraphicsContext(bmp as *mut GpImage, &mut g) } != Ok || g.is_null() {
            unsafe { GdipDisposeImage(bmp as *mut GpImage) };
            return None;
        }
        unsafe {
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
            cube(g, i, 0.0, 0.0, px as f32, 1.0, press_q as f32 / 8.0);
            GdipDeleteGraphics(g);
        }
        m.insert(key, CachedCube { gp: bmp, _buf: buf, px });
        Some((bmp, px))
    })
}

