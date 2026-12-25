//! Where the tiled windows go: pure geometry, no Windows calls. A rectangle is [left, top, right, bottom].

pub(crate) type Rect = [i32; 4];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Mode {
    /// Each window takes half of what is left, cut across the longer side.
    #[default]
    Dwindle,
    /// One big window, the rest stacked beside it (below it on a portrait screen).
    Master,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Dir { Left, Right, Up, Down }

/// The two parts of `r` with `gap` between them, the first taking `part` of `of` shares of the room. `side_by_side` cuts along x.
fn cut(r: Rect, side_by_side: bool, (part, of): (i32, i32), gap: i32) -> (Rect, Rect) {
    let [l, t, rr, b] = r;
    let (from, to) = if side_by_side { (l, rr) } else { (t, b) };
    let end = from + ((to - from - gap) * part / of).max(1);
    let next = (end + gap).min(to - 1);
    if side_by_side { ([l, t, end, b], [next, t, rr, b]) } else { ([l, t, rr, end], [l, next, rr, b]) }
}

fn inset(r: Rect, gap: i32) -> Rect {
    [r[0] + gap, r[1] + gap, r[2] - gap, r[3] - gap]
}

fn wide(r: Rect) -> bool {
    r[2] - r[0] >= r[3] - r[1]
}

/// `n` rectangles inside `area`, `gap` pixels from its edges and from each other. `ratio` is the first window's share in
/// percent.
pub(crate) fn tile(mode: Mode, area: Rect, n: usize, gap: i32, ratio: i32) -> Vec<Rect> {
    let mut rest = inset(area, gap);
    let mut out = Vec::with_capacity(n);
    match mode {
        Mode::Dwindle => {
            for i in 1..n {
                let share = if i == 1 { (ratio, 100) } else { (1, 2) };
                let (a, b) = cut(rest, wide(rest), share, gap);
                out.push(a);
                rest = b;
            }
        }
        Mode::Master if n > 1 => {
            let beside = wide(rest);
            let (master, mut stack) = cut(rest, beside, (ratio, 100), gap);
            out.push(master);
            for left in (2..n).rev() {
                let (a, b) = cut(stack, !beside, (1, left as i32), gap);
                out.push(a);
                stack = b;
            }
            rest = stack;
        }
        Mode::Master => {}
    }
    if n > 0 {
        out.push(rest);
    }
    out
}

/// The ratio after a tile was resized from `was` to `now` by hand; None when its edge along the main split did not move.
pub(crate) fn ratio_after(area: Rect, gap: i32, ratio: i32, was: Rect, now: Rect) -> Option<i32> {
    let inner = inset(area, gap);
    let i = if wide(inner) { 0 } else { 1 };
    let (lo, room) = (inner[i], inner[i + 2] - inner[i] - gap);
    let split = lo + room * ratio / 100;
    let end = if was[i] == lo && was[i + 2] == split && now[i + 2] != was[i + 2] {
        now[i + 2]
    } else if was[i] == split + gap && now[i] != was[i] {
        now[i] - gap
    } else {
        return None;
    };
    // rounded, so that asking for the same place again gives the same number
    (room > 0).then(|| (((end - lo) * 100 + room / 2) / room).clamp(20, 80))
}

/// The window to go to from `rects[from]`: the nearest one lying that way, those in the same row or column first.
pub(crate) fn neighbor(rects: &[Rect], from: usize, dir: Dir) -> Option<usize> {
    let centre = |r: &Rect| ((r[0] + r[2]) / 2, (r[1] + r[3]) / 2);
    let a = rects.get(from)?;
    let (x, y) = centre(a);
    rects.iter().enumerate().filter_map(|(i, r)| {
        let (cx, cy) = centre(r);
        let (ahead, aside) = match dir {
            Dir::Left => (x - cx, (y - cy).abs()),
            Dir::Right => (cx - x, (y - cy).abs()),
            Dir::Up => (y - cy, (x - cx).abs()),
            Dir::Down => (cy - y, (x - cx).abs()),
        };
        let overlaps = match dir {
            Dir::Left | Dir::Right => r[1] < a[3] && r[3] > a[1],
            Dir::Up | Dir::Down => r[0] < a[2] && r[2] > a[0],
        };
        (i != from && ahead > 0).then_some(((!overlaps, ahead + aside), i))
    }).min().map(|(_, i)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = [0, 0, 1920, 1080];

    fn overlap(a: Rect, b: Rect) -> bool {
        a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
    }

    #[test]
    fn every_window_gets_a_place_inside_the_screen_and_none_overlap() {
        for mode in [Mode::Dwindle, Mode::Master] {
            for area in [SCREEN, [-1080, 0, 0, 1920]] {
                for n in 0..8 {
                    let v = tile(mode, area, n, 8, 50);
                    assert_eq!(v.len(), n);
                    for (i, &a) in v.iter().enumerate() {
                        assert!(a[0] >= area[0] + 8 && a[1] >= area[1] + 8 && a[2] <= area[2] - 8 && a[3] <= area[3] - 8, "{mode:?} {n} {a:?}");
                        assert!(a[2] > a[0] && a[3] > a[1]);
                        assert!(v[i + 1..].iter().all(|&b| !overlap(a, b)), "{mode:?} {n} {v:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_gap_is_the_same_at_the_edges_and_between() {
        assert_eq!(tile(Mode::Dwindle, SCREEN, 1, 10, 50), [[10, 10, 1910, 1070]]);
        let v = tile(Mode::Dwindle, SCREEN, 2, 10, 50);
        assert_eq!(v[1][0] - v[0][2], 10);
    }

    #[test]
    fn dwindle_turns_and_master_stacks() {
        let d = tile(Mode::Dwindle, SCREEN, 3, 0, 50);
        assert_eq!(d, [[0, 0, 960, 1080], [960, 0, 1920, 540], [960, 540, 1920, 1080]]);
        let m = tile(Mode::Master, SCREEN, 4, 0, 55);
        assert_eq!(m[0], [0, 0, 1056, 1080]);
        assert!(m[1..].iter().all(|r| r[0] == 1056 && r[3] - r[1] == 360));
    }

    #[test]
    fn dragging_the_split_edge_changes_the_ratio_from_either_side() {
        let v = tile(Mode::Master, SCREEN, 3, 8, 50);
        let mut wider = v[0];
        wider[2] += 190;
        let ratio = ratio_after(SCREEN, 8, 50, v[0], wider).unwrap();
        assert_eq!(ratio, 60);
        let after = tile(Mode::Master, SCREEN, 3, 8, ratio);
        let mut narrower = after[2];
        narrower[0] -= 190;
        assert_eq!(ratio_after(SCREEN, 8, ratio, after[2], narrower), Some(50));
        // the edge between the two stacked windows is not the split
        let mut taller = v[1];
        taller[3] += 100;
        assert_eq!(ratio_after(SCREEN, 8, 50, v[1], taller), None);
    }

    #[test]
    fn focus_goes_to_the_window_that_way() {
        let v = tile(Mode::Dwindle, SCREEN, 3, 8, 50);
        assert_eq!(neighbor(&v, 0, Dir::Right), Some(1));
        assert_eq!(neighbor(&v, 1, Dir::Down), Some(2));
        assert_eq!(neighbor(&v, 2, Dir::Left), Some(0));
        assert_eq!(neighbor(&v, 0, Dir::Left), None);
        assert_eq!(neighbor(&v, 1, Dir::Up), None);
    }
}
