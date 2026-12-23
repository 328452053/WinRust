use crate::*;
use super::{cur_dir, put, this_pc};
#[cfg(test)]
use super::w;

pub(crate) fn toggle_view(h: HWND) {
    if this_pc(&cur_dir()) && !ui::searching() { return; }
    let on = ST.with_borrow_mut(|st| { st.thumbs = !st.thumbs; st.thumbs });
    THUMBS.store(on, Relaxed);
    let f = thumbs_marker();
    if on {
        if let Some(d) = f.parent() { let _ = fs::create_dir_all(d); }
        let _ = fs::write(&f, "");
    } else {
        let _ = fs::remove_file(&f);
    }
    if on { cancel_dir_sizes(); }
    reload(h); // picks the view's list (details, plain icons or the date-grouped icon list) and lays it out
}

/// Thumbnails (true) or details, whichever is not showing yet.
pub(crate) fn set_thumbs(h: HWND, on: bool) { if ST.with_borrow(|st| st.thumbs) != on { toggle_view(h); } }

/// Replaces a ListView's `LVSIL_NORMAL` image list with a fresh `w x h` handle.
/// Calling `ImageList_SetIconSize` in place and passing the same `HIMAGELIST` back to
/// `LVM_SETIMAGELIST` can leave `SysListView32`'s cached icon size stale, clipping zoomed icons (#1111).
pub(crate) unsafe fn replace_normal_imagelist(list: HWND, old: isize, w: i32, h: i32) -> isize {
    unsafe {
        let new = ImageList_Create(w, h, ILC_COLOR32, 64, 64) as isize;
        if new == 0 {
            if old != 0 {
                ImageList_SetIconSize(old as _, w, h);
                if !list.is_null() { put(list, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, old); }
            }
            return old;
        }
        if !list.is_null() { put(list, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, new); }
        if old != 0 { ImageList_Destroy(old as _); }
        new
    }
}

/// The thumbnail view at `size` logical pixels (one of THUMB_SIZES), remembered for the next windows.
pub(crate) fn set_thumb_size(h: HWND, size: i32) {
    let f = thumb_size_file();
    if let Some(d) = f.parent() { let _ = fs::create_dir_all(d); }
    let _ = fs::write(&f, size.to_string());
    let (px, on, himl, ghiml, main_list, glist) = ST.with_borrow(|st| (ui::sc(size), st.thumbs, st.himl, st.ghiml, st.main_list, st.glist));
    if px != thumb() {
        THUMB_PX.store(px, Relaxed);
        unsafe {
            // Fresh handles force SysListView32 to drop its cached icon size (#1111), and resizing empties both lists.
            let new_himl = replace_normal_imagelist(main_list, himl, px, px);
            let new_ghiml = if ghiml != 0 { replace_normal_imagelist(glist, ghiml, px, px + ui::sc(GROUP_HEAD_PAD)) } else { 0 };
            ST.with_borrow_mut(|st| { st.himl = new_himl; st.ghiml = new_ghiml; });
        }
        viewmode::size_set(size);
        THUMB_ICONS.with_borrow_mut(|m| m.clear()); // the waiting icons went with the pictures, and were the old size
        if on { reload(h); } // the pictures again, at the new size, spaced anew
    }
    if !on { toggle_view(h); }
}

/// Wheel `delta` on top of the `rest` of earlier ones -> (whole notches of 120, new rest). Fine wheels and touchpads send
/// parts of a notch; turning the other way starts again from zero.
pub(crate) fn wheel_steps(rest: i32, delta: i32) -> (i32, i32) {
    let sum = if rest.signum() == delta.signum() { rest + delta } else { delta };
    (sum / 120, sum % 120)
}

/// Ctrl+wheel over the icons, as in Explorer: away from you is bigger. The desktop steps through its sizes; a folder goes
/// from details to the small icons and then through the picture sizes, and back.
pub(crate) fn zoom(h: HWND, delta: i32) {
    static REST: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
    let (steps, rest) = wheel_steps(REST.load(Relaxed), delta);
    REST.store(rest, Relaxed);
    if steps == 0 { return; }
    if !desk() {
        if this_pc(&cur_dir()) && !ui::searching() { return; } // This PC has no thumbnail view, as with Ctrl+M
        let on = ST.with_borrow(|st| st.thumbs);
        let last = THUMB_SIZES.len() as i32 - 1;
        // -1 = details; otherwise the nearest size step to what is shown now
        let level = if on { THUMB_SIZES.iter().position(|&s| ui::sc(s) >= thumb()).map_or(last, |i| i as i32) } else { -1 };
        let next = (level + steps).clamp(-1, last);
        if next == level { return; }
        if next < 0 { return set_thumbs(h, false); }
        return set_thumb_size(h, THUMB_SIZES[next as usize]);
    }
    let size = (0..steps.unsigned_abs()).fold(desktop_scale(), |s, _| desktop_size_step(s, steps > 0));
    if size != desktop_scale() { set_desktop_scale(size); reload(h); }
}


#[cfg(test)]
mod imagelist_resize_tests {
    use super::*;

    #[test]
    fn replace_normal_imagelist_installs_a_new_handle_with_the_new_size() {
        unsafe {
            let lv = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), LVS_ICON | LVS_SHAREIMAGELISTS, 0, 0, 100, 100, ptr::null_mut(), ptr::null_mut(), GetModuleHandleW(ptr::null()), ptr::null());
            assert!(!lv.is_null());
            let old = ImageList_Create(64, 64, ILC_COLOR32, 4, 4) as isize;
            assert_ne!(old, 0);
            put(lv, LVM_SETIMAGELIST, LVSIL_NORMAL as usize, old);

            let new = replace_normal_imagelist(lv, old, 128, 128);
            assert_ne!(new, 0);
            assert_ne!(new, old);
            assert_eq!(put(lv, LVM_GETIMAGELIST, LVSIL_NORMAL as usize, 0), new);
            let (mut cx, mut cy) = (0, 0);
            assert_ne!(ImageList_GetIconSize(new as _, &mut cx, &mut cy), 0);
            assert_eq!((cx, cy), (128, 128));

            DestroyWindow(lv);
            ImageList_Destroy(new as _);
        }
    }
}

