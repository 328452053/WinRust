//! GDI+ canvas helpers, icon/shatter drawing, and translucent veils.

use super::cube::{argb, cached_cube, cube, fill, glyph, rounded};
use crate::*;
use windows_sys::Win32::Graphics::GdiPlus::*;

unsafe fn alpha_attrs(alpha: f32) -> *mut GpImageAttributes {
    if alpha >= 0.999 {
        return null_mut();
    }
    let mut attrs: *mut GpImageAttributes = null_mut();
    if unsafe { GdipCreateImageAttributes(&mut attrs) } != Ok || attrs.is_null() {
        return null_mut();
    }
    let mut m: ColorMatrix = unsafe { std::mem::zeroed() };
    m.m[0] = 1.0;
    m.m[6] = 1.0;
    m.m[12] = 1.0;
    m.m[18] = alpha.clamp(0.0, 1.0);
    m.m[24] = 1.0;
    if unsafe { GdipSetImageAttributesColorMatrix(attrs, ColorAdjustTypeBitmap, 1, &m, null(), ColorMatrixFlagsDefault) } != Ok {
        unsafe { GdipDisposeImageAttributes(attrs) };
        return null_mut();
    }
    attrs
}

/// Runs `f` on a shared anti-aliased GDI+ canvas for `dc`, always releasing the graphics handle afterwards.
pub(crate) unsafe fn with_canvas(dc: HDC, f: impl FnOnce(*mut GpGraphics)) {
    unsafe {
        let mut g = null_mut();
        if GdipCreateFromHDC(dc, &mut g) != Ok || g.is_null() {
            return;
        }
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        f(g);
        GdipDeleteGraphics(g);
    }
}

/// Fills a rounded (or sharp when `d <= 0`) rect on an existing GDI+ canvas with opacity `a` (0..1); skips empty rects and zero alpha.
pub(crate) unsafe fn fill_rounded_on(g: *mut GpGraphics, r: RECT, color: u32, a: f32, d: i32) {
    if a <= 0.0 || r.right <= r.left || r.bottom <= r.top {
        return;
    }
    unsafe {
        if d <= 0 {
            let mut br = null_mut();
            if GdipCreateSolidFill(argb(color, a), &mut br) == Ok && !br.is_null() {
                GdipFillRectangle(g, br as *mut GpBrush, r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32);
                GdipDeleteBrush(br as *mut GpBrush);
            }
            return;
        }
        let p = rounded(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32, d as f32);
        fill(g, p, argb(color, a));
        GdipDeletePath(p);
    }
}

/// Draws the icon of page `i` onto an existing GDI+ canvas (cached bitmap for 3D cubes; direct glyph for monochrome square styles).
pub(crate) unsafe fn icon_on(g: *mut GpGraphics, i: usize, cx: f32, cy: f32, s: f32, alpha: f32, press: f32, mono: Option<u32>) {
    if alpha <= 0.0 || s <= 0.0 {
        return;
    }
    unsafe {
        if let Some(ink) = mono {
            let k = s * 0.62 / 24.0;
            let c = argb(ink, alpha);
            glyph(g, i, cx - 12.0 * k, cy - 12.0 * k, k, c, c);
        } else if let Some((bmp, px)) = cached_cube(i, s, press) {
            let attrs = alpha_attrs(alpha);
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBilinear);
            GdipDrawImageRectRect(g, bmp as *mut GpImage, cx - s / 2.0, cy - s / 2.0, s, s, 0.0, 0.0, px as f32, px as f32, UnitPixel, attrs, 0, null_mut());
            if !attrs.is_null() {
                GdipDisposeImageAttributes(attrs);
            }
        } else {
            cube(g, i, cx - s / 2.0, cy - s / 2.0, s, alpha, press);
        }
    }
}

/// The icon of page `i`, `s` px wide around (cx, cy): a small cube; square styles get the bare glyph in `mono`.
pub(crate) unsafe fn icon(dc: HDC, i: usize, cx: f32, cy: f32, s: f32, alpha: f32, press: f32, mono: Option<u32>) {
    if alpha <= 0.0 || s <= 0.0 {
        return;
    }
    unsafe {
        with_canvas(dc, |g| icon_on(g, i, cx, cy, s, alpha, press, mono));
    }
}

/// The cube of page `i` in nine uneven pieces, `apart` 0 (whole) .. 1 (flown off and faded).
pub(crate) unsafe fn shatter(dc: HDC, i: usize, cx: f32, cy: f32, s: f32, apart: f32) {
    let alpha = 1.0 - apart * apart * apart;
    if alpha <= 0.0 || s <= 0.0 {
        return;
    }
    unsafe {
        with_canvas(dc, |g| {
            let (x, y) = (cx - s / 2.0, cy - s / 2.0);
            let cached = cached_cube(i, s, 0.0);
            let attrs = if cached.is_some() { alpha_attrs(alpha) } else { null_mut() };
            if cached.is_some() {
                GdipSetInterpolationMode(g, InterpolationModeHighQualityBilinear);
            }
            // the same crooked 3x3 grid every time, so the pieces glue back exactly
            let corner = |a: usize, b: usize| {
                let wobble = |k: usize| if k == 0 || k == 3 { 0.0 } else { ((a * 37 + b * 61 + i * 13) % 11) as f32 / 11.0 * 0.18 - 0.09 };
                PointF { X: x + s * (a as f32 / 3.0 + wobble(a)), Y: y + s * (b as f32 / 3.0 + wobble(b)) }
            };
            for n in 0..9 {
                let (a, b) = (n % 3, n / 3);
                let q = [corner(a, b), corner(a + 1, b), corner(a + 1, b + 1), corner(a, b + 1)];
                let (mx, my) = (q.iter().map(|p| p.X).sum::<f32>() / 4.0, q.iter().map(|p| p.Y).sum::<f32>() / 4.0);
                let random = ((n * 53 + i * 29) % 17) as f32 / 17.0;
                let (dx, dy) = (a as f32 - 1.0 + (random - 0.5) * 0.8, b as f32 - 1.0 + (0.5 - random) * 0.8);
                let far = s * 2.1 * apart * (0.7 + random * 0.7);
                let (tx, ty) = (mx + dx * far, my + dy * far + s * 1.6 * apart * apart); // and they fall
                GdipResetWorldTransform(g);
                GdipTranslateWorldTransform(g, tx, ty, MatrixOrderPrepend);
                GdipRotateWorldTransform(g, (random - 0.5) * 420.0 * apart, MatrixOrderPrepend);
                let shrink = 1.0 - 0.35 * apart;
                GdipScaleWorldTransform(g, shrink, shrink, MatrixOrderPrepend);
                GdipTranslateWorldTransform(g, -mx, -my, MatrixOrderPrepend);
                let mut clip = null_mut();
                if GdipCreatePath(FillModeAlternate, &mut clip) == Ok && !clip.is_null() {
                    GdipAddPathPolygon(clip, q.as_ptr(), 4);
                    GdipSetClipPath(g, clip, CombineModeReplace);
                    if let Some((bmp, px)) = cached {
                        GdipDrawImageRectRect(g, bmp as *mut GpImage, x, y, s, s, 0.0, 0.0, px as f32, px as f32, UnitPixel, attrs, 0, null_mut());
                    } else {
                        cube(g, i, x, y, s, alpha, 0.0);
                    }
                    GdipDeletePath(clip);
                }
            }
            if !attrs.is_null() {
                GdipDisposeImageAttributes(attrs);
            }
        });
    }
}

/// Lays `color` over `r` with opacity `a`: fading what is under it, GDI text included.
pub(crate) unsafe fn veil(dc: HDC, r: RECT, color: u32, a: f32, d: i32) {
    if a <= 0.0 {
        return;
    }
    unsafe {
        with_canvas(dc, |g| fill_rounded_on(g, r, color, a, d));
    }
}

