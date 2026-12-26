//! What is shown when: looks at the song, the bar and the mouse, and moves the two windows.
use crate::anim::ms;
use crate::bar::{self, Spot};
use crate::card::Card;
use crate::lyrics;
use crate::player::{SONG, Song};
use crate::settings::Settings;
use crate::strip::{ROLL, Strip};
use std::ptr::null_mut;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{PostQuitMessage, SW_HIDE, ShowWindow};
use winrust_common::frames;

pub const TICK: usize = 1; // timers
pub const FRAME: usize = 2;
pub const TICK_MS: u32 = 100;
const PAUSE: Duration = Duration::from_secs(60); // paused this long, the text leaves
const OPEN: Duration = ms(450); // the mouse stays this long before the card opens

pub struct App {
    strip: Strip,
    card: Card,
    set: Settings,
    bar: HWND,
    spot: Option<Spot>, // None: the text is not there
    seen: Option<Spot>, // at the last look
    paused: Option<Instant>,
    pointed: Option<Instant>,
    ticks: u32,
}

impl App {
    pub fn new(strip: HWND, card: HWND, set: Settings) -> App {
        App { strip: Strip::new(strip), card: Card::new(card), set, bar: null_mut(), spot: None, seen: None, paused: None, pointed: None, ticks: 0 }
    }

    pub fn tick(&mut self) {
        self.ticks += 1;
        if self.ticks.is_multiple_of(4) && let Some(set) = Settings::read() { self.set = set; }
        if self.ticks.is_multiple_of(2) && self.update().is_none() { self.leave(); }
        self.point();
        self.frame();
        if !self.set.show && self.spot.is_none() {
            match Settings::read() {
                Some(set) if set.show => self.set = set, // switched on again while the text was leaving
                _ => unsafe { PostQuitMessage(0) },
            }
        }
    }

    /// None: there is nothing to show.
    fn update(&mut self) -> Option<()> {
        if !self.set.show { return None; }
        let (bar, mut spot) = bar::place(self.set.left)?;
        let still = self.seen.replace(spot) == Some(spot);
        let now = {
            let song = SONG.lock().unwrap();
            let song = song.as_ref().filter(|s| s.here)?;
            if rested(&mut self.paused, song.playing, Instant::now()) { return None; }
            lyrics::pair(&song.state, soon(song))
        };
        match self.spot {
            None if !still => return None, // the bar is still on its way
            None => self.strip.appear(&spot, now),
            Some(old) if old.left != spot.left => return None, // it leaves and comes back at the other end
            Some(old) => {
                if old.slid(&spot) {
                    // View Bar Spotify beside it gets wider or narrower: the text follows when that is over
                    if still { self.strip.glide(old.area.x - spot.area.x); } else { spot = old; }
                } else if old != spot {
                    self.strip.moved(&spot);
                }
                self.strip.set(&spot, now);
                self.strip.stay();
            }
        }
        (self.bar, self.spot) = (bar, Some(spot));
        self.strip.draw(&spot);
        bar::raise(self.strip.hwnd, bar);
        Some(())
    }

    /// The text disappears. When the bar itself is gone or on its way, it goes with the bar.
    fn leave(&mut self) {
        let Some(spot) = self.spot else { return };
        if bar::place(spot.left).is_some_and(|(_, now)| now == spot || spot.slid(&now)) { self.strip.leave(); } else { self.hide(); }
    }

    fn hide(&mut self) {
        self.spot = None;
        unsafe { ShowWindow(self.strip.hwnd, SW_HIDE) };
    }

    /// The mouse on the text: at once a frame, and the card when it stays.
    fn point(&mut self) {
        let spot = self.spot.filter(|s| {
            // the mouse has to come to the text, but then a shorter line does not end it
            let frame = if self.pointed.is_some() { s.frame(s.room()) } else { self.strip.frame(s) };
            !self.strip.leaving() && bar::pointed(self.bar, s, frame)
        });
        self.strip.point(spot.is_some());
        let Some(spot) = spot else {
            self.pointed = None;
            return self.card.hide();
        };
        if self.pointed.get_or_insert_with(Instant::now).elapsed() < OPEN { return; }
        if let Some(song) = SONG.lock().unwrap().as_ref() {
            self.card.show(&spot, &song.track, lyrics::all(&song.state, soon(song)));
        }
    }

    /// One picture, and the next one for as long as something moves.
    pub fn frame(&mut self) {
        if let Some(spot) = self.spot {
            self.strip.draw(&spot);
            if self.strip.is_gone() { self.hide(); }
        }
        self.card.draw();
        if self.spot.is_some() && self.strip.busy() || self.card.busy() {
            unsafe { frames::next(self.strip.hwnd, FRAME) };
        }
    }
}

/// Where the song is in a moment: a new line is halfway in when it is sung.
fn soon(song: &Song) -> i64 {
    song.pos() + ROLL.as_millis() as i64 / 2
}

/// True once Spotify has been paused for a while.
fn rested(paused: &mut Option<Instant>, playing: bool, now: Instant) -> bool {
    if playing {
        *paused = None;
        return false;
    }
    now - *paused.get_or_insert(now) >= PAUSE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_leaves_after_a_minute_of_pause() {
        let (start, s) = (Instant::now(), Duration::from_secs);
        let mut paused = None;
        assert!(!rested(&mut paused, false, start));
        assert!(!rested(&mut paused, false, start + s(59)));
        assert!(rested(&mut paused, false, start + s(60)));
        assert!(!rested(&mut paused, true, start + s(61)));
        assert!(!rested(&mut paused, false, start + s(62))); // counts from the new pause
        assert!(rested(&mut paused, false, start + s(122)));
    }
}
