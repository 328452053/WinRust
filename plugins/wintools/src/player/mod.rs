//! Audio and video through Media Foundation (MFPlay), so whatever codecs Windows has. The playlist is the file's folder,
//! or what was dropped / loaded from .m3u. Subtitles come from .srt files and show in a strip under the picture.
//! The window is hand-painted in the WinRust palette (draw.rs, theme.rs): it takes the style picked in the bar live.
mod gdip;
mod icons;
mod layout;
mod media;
mod paint;
mod playlist;
mod state;
mod wndproc;


use gdip as g;
use media::{mfplay_create, no_mfplay, open_all};
use wndproc::proc;
use crate::gui::*;
use std::path::PathBuf;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use winrust_common::t;

pub fn run(path: Option<PathBuf>) {
    if mfplay_create().is_none() {
        msg_box(std::ptr::null_mut(), no_mfplay(), windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONERROR);
        return;
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    g::start();
    let h = window("wintools-player", t!("Плеер", "Player", tw: "媒體播放器", uk: "Плеєр"), 900, 580, proc, MAIN, 0);
    if let Some(p) = path {
        open_all(h, vec![p]);
    }
    crate::gui::run(h, &[(false, VK_SPACE, 5), (true, b'O' as u16, 3), (false, VK_PRIOR, 4), (false, VK_NEXT, 6), (false, VK_F11, 21), (false, b'F' as u16, 21), (false, VK_ESCAPE, 25), (false, b'L' as u16, 22)]);
}


#[cfg(test)]
mod tests {
    use super::playlist::{clock, m3u, neighbour, srt};
    use super::state::TICKS;
    use std::path::PathBuf;

    #[test]
    fn reads_subrip() {
        let cues = srt("1\r\n00:00:01,500 --> 00:00:02,000\r\n<i>Привет</i>\r\n{\\an8}мир\r\n\r\nbroken\r\n\r\n2\r\n01:00:00.000 --> 01:00:01.000 X1:10\r\nb");
        assert_eq!(cues, [(15 * TICKS / 10, 2 * TICKS, "Привет\r\nмир".to_string()), (3600 * TICKS, 3601 * TICKS, "b".to_string())]);
        assert!(srt("9999999999999999999:00:00,000 --> 1,0").is_empty());
    }

    #[test]
    fn current_row_tracks_file_and_list_changes() {
        use super::state::{CURRENT, set_current, set_list};

        set_list(vec!["a".into(), "b".into(), "b".into()]);
        set_current("b".into());
        assert_eq!(CURRENT.get(), Some(1));
        set_list(vec!["a".into()]);
        assert_eq!(CURRENT.get(), None);
        set_list(vec!["b".into(), "a".into()]);
        assert_eq!(CURRENT.get(), Some(0));
        set_current("a".into());
        assert_eq!(CURRENT.get(), Some(1));
    }

    #[test]
    fn playlist_wraps_and_skips_other_files() {
        let f = |n: &str| PathBuf::from(n);
        let all = vec![f("b.MP3"), f("a.mp4"), f("c.txt")];
        assert_eq!(neighbour(&all, 0, 1), Some(f("a.mp4")));
        assert_eq!(neighbour(&all, 1, -1), Some(f("b.MP3")));
        assert_eq!(neighbour(&all, 0, -1), Some(f("c.txt")));
        assert_eq!(neighbour(&[], 0, 1), None);
        assert_eq!(m3u("#EXTM3U\r\na.mp3\r\nhttp://x/y\r\n", &f("d")), [f("d").join("a.mp3")]);
        assert_eq!(clock(3723 * TICKS), "1:02:03");
    }
}
