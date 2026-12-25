use crate::*;

/// Compact file index. A file's slot is its MFT record number (the low 48 bits of the FRN; the sequence
/// number is dropped), so lookup is a plain Vec index. Names live in one byte arena instead of one
/// String each. ~12 bytes per slot + the name bytes, about a third of a HashMap<u64, (u64, String)>.
#[derive(Clone, Copy, Default)]
#[repr(C, packed(2))] // 10 bytes, not 12: ~3 MB less per 1.6 M slots (the snapshot file keeps its 12-byte slots)
pub(crate) struct Ent {
    pub(crate) parent: u32, // parent's record number
    pub(crate) off: u32,    // name offset in the arena
    pub(crate) len: u16,    // name length in bytes; 0 = slot unused
}

const _: () = assert!(size_of::<Ent>() == 10);

#[derive(Default)]
pub(crate) struct Index {
    pub(crate) ents: Vec<Ent>,
    pub(crate) arena: Vec<u8>,
    live: usize,
    pub(crate) garbage: usize, // arena bytes owned by deleted/renamed entries
    settled: bool,             // after shrink() or a snapshot load: grow in fixed chunks, not by half
}

pub(crate) const MAGIC: &[u8; 8] = b"RSIDX001";
pub(crate) const REC_MASK: u64 = (1 << 48) - 1;
pub(crate) const MAX_REC: usize = 1 << 28; // ignore absurd record numbers rather than allocating for them
pub(crate) const MAX_ARENA: usize = u32::MAX as usize;

fn arena_fits(arena_len: usize, name_len: usize, limit: usize) -> bool {
    arena_len.checked_add(name_len).is_some_and(|end| end <= limit)
}

impl Index {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn len(&self) -> usize {
        self.live
    }

    pub(crate) fn insert(&mut self, frn: u64, parent: u64, name: &str) {
        self.insert_with_limit(frn, parent, name, MAX_ARENA);
    }

    fn insert_with_limit(&mut self, frn: u64, parent: u64, name: &str, arena_limit: usize) {
        let rec = (frn & REC_MASK) as usize;
        if rec >= MAX_REC || name.len() > u16::MAX as usize {
            return;
        }
        let limit = arena_limit.min(MAX_ARENA);
        let old = self.ents.get(rec).map_or(0, |e| e.len as usize);
        if !arena_fits(self.arena.len(), name.len(), limit) {
            if self.garbage == 0 && old == 0 {
                return;
            }
            let live_after = self.arena.len().saturating_sub(self.garbage).saturating_sub(old);
            if !arena_fits(live_after, name.len(), limit) {
                return;
            }
            if old > 0 {
                self.ents[rec].len = 0;
                self.garbage += old;
                self.live -= 1;
            }
            self.compact();
            if !arena_fits(self.arena.len(), name.len(), limit) {
                return;
            }
        }
        let Ok(off) = u32::try_from(self.arena.len()) else {
            return;
        };
        if rec >= self.ents.len() {
            if rec >= self.ents.capacity() {
                self.ents.reserve_exact(rec + 1 - self.ents.len() + self.slack(1 << 16, self.ents.len()));
            }
            self.ents.resize(rec + 1, Ent::default());
        }
        let cur = self.ents[rec].len as usize;
        if cur > 0 {
            self.garbage += cur;
        } else {
            self.live += 1;
        }
        if self.arena.capacity() - self.arena.len() < name.len() {
            self.arena.reserve_exact(self.slack(1 << 20, self.arena.len()));
        }
        self.arena.extend_from_slice(name.as_bytes());
        self.ents[rec] = Ent { parent: (parent & REC_MASK) as u32, off, len: name.len() as u16 };
        // a dead name is kept until it is an eighth of the arena (was a third: ~4 MB held for nothing on a busy disk)
        if self.garbage > (2 << 20) && self.garbage * 8 > self.arena.len() {
            self.compact();
        }
    }

    /// Room to add when a Vec is full. The first scan grows by half, as each growth copies the whole Vec:
    /// fixed 1 MB steps moved ~785 MB for 1.6 M files. Once settled, a doubling Vec would double the whole index.
    fn slack(&self, chunk: usize, len: usize) -> usize {
        if self.settled { chunk } else { chunk.max(len / 2) }
    }

    pub(crate) fn remove(&mut self, frn: u64) {
        if let Some(e) = self.ents.get_mut((frn & REC_MASK) as usize) {
            if e.len > 0 {
                self.garbage += e.len as usize;
                e.len = 0;
                self.live -= 1;
            }
        }
    }

    pub(crate) fn name(&self, e: &Ent) -> &str {
        // SAFETY: the arena only ever receives bytes of a &str, and (off, len) always span one whole name.
        unsafe { std::str::from_utf8_unchecked(&self.arena[e.off as usize..e.off as usize + e.len as usize]) }
    }

    /// (parent record, name) of a live record.
    pub(crate) fn get(&self, rec: u32) -> Option<(u32, &str)> {
        self.ents.get(rec as usize).filter(|e| e.len > 0).map(|e| (e.parent, self.name(e)))
    }

    /// `f(record number, name)` over every live entry, split across all cores; results keep record order.
    pub(crate) fn par_filter_map<T: Send>(&self, f: impl Fn(u32, &str) -> Option<T> + Sync) -> Vec<T> {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
        let chunk = self.ents.len().div_ceil(threads).max(1);
        std::thread::scope(|s| {
            let f = &f;
            let jobs: Vec<_> = self
                .ents
                .chunks(chunk)
                .enumerate()
                .map(|(ci, c)| {
                    s.spawn(move || {
                        let live = c.iter().enumerate().filter(|(_, e)| e.len > 0);
                        live.filter_map(|(i, e)| f((ci * chunk + i) as u32, self.name(e))).collect::<Vec<T>>()
                    })
                })
                .collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        })
    }

    pub(crate) fn compact(&mut self) {
        let mut arena = Vec::with_capacity(self.arena.len().saturating_sub(self.garbage));
        for e in self.ents.iter_mut().filter(|e| e.len > 0) {
            let s = e.off as usize;
            let off = u32::try_from(arena.len()).expect("live arena fits in u32");
            arena.extend_from_slice(&self.arena[s..s + e.len as usize]);
            e.off = off;
        }
        self.arena = arena;
        self.garbage = 0;
    }

    /// Snapshot file: header, then the slots, then the name arena. `jid`/`usn` = the journal position the
    /// snapshot is consistent with, so a later run can replay only what changed since.
    pub(crate) fn write_to(&self, w: &mut impl Write, jid: u64, usn: i64) -> io::Result<()> {
        w.write_all(MAGIC)?;
        for v in [jid, usn as u64, self.ents.len() as u64, self.arena.len() as u64, self.live as u64] {
            w.write_all(&v.to_le_bytes())?;
        }
        for e in &self.ents {
            w.write_all(&e.parent.to_le_bytes())?;
            w.write_all(&e.off.to_le_bytes())?;
            w.write_all(&e.len.to_le_bytes())?;
            w.write_all(&[0, 0])?;
        }
        w.write_all(&self.arena)
    }

    /// Inverse of write_to. None for anything that is not a fully consistent snapshot: the arena is read
    /// back through `from_utf8_unchecked`, so every live name is re-validated here.
    pub(crate) fn read_from(b: &[u8]) -> Option<(Index, u64, i64)> {
        const HEADER: usize = 8 + 5 * 8;
        if b.len() < HEADER || &b[..8] != MAGIC {
            return None;
        }
        let num = |i: usize| u64::from_le_bytes(b[8 + i * 8..16 + i * 8].try_into().unwrap());
        let (jid, usn) = (num(0), num(1) as i64);
        let n_ents = usize::try_from(num(2)).ok()?;
        let arena_len = usize::try_from(num(3)).ok()?;
        let live = usize::try_from(num(4)).ok()?;
        if n_ents > MAX_REC || arena_len > MAX_ARENA {
            return None;
        }
        let table_end = HEADER.checked_add(n_ents.checked_mul(12)?)?;
        if table_end.checked_add(arena_len) != Some(b.len()) {
            return None;
        }
        let arena = b[table_end..].to_vec();
        let (mut ents, mut seen, mut used) = (Vec::with_capacity(n_ents), 0usize, 0usize);
        for c in b[HEADER..table_end].as_chunks::<12>().0 {
            let e = Ent { parent: u32::from_le_bytes(c[0..4].try_into().unwrap()), off: u32::from_le_bytes(c[4..8].try_into().unwrap()), len: u16::from_le_bytes(c[8..10].try_into().unwrap()) };
            if e.len > 0 {
                let end = (e.off as usize).checked_add(e.len as usize)?;
                let name = arena.get(e.off as usize..end)?;
                std::str::from_utf8(name).ok()?;
                seen += 1;
                used = used.checked_add(e.len as usize)?;
            }
            ents.push(e);
        }
        let garbage = arena_len.checked_sub(used)?;
        (seen == live).then_some((Index { ents, arena, live, garbage, settled: true }, jid, usn))
    }

    /// Drop the slack left by growth; call once after the initial scan.
    pub(crate) fn shrink(&mut self) {
        self.compact();
        self.ents.shrink_to_fit();
        self.arena.shrink_to_fit();
        self.settled = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_grows_by_half_then_in_chunks() {
        let (mut idx, mut grows, mut cap) = (Index::new(), 0, (0, 0));
        for rec in 0..1_000_000u64 {
            idx.insert(rec | (7 << 48), 5, &format!("f{rec}.txt"));
            if (idx.ents.capacity(), idx.arena.capacity()) != cap {
                cap = (idx.ents.capacity(), idx.arena.capacity());
                grows += 1;
            }
        }
        // each growth copies the whole Vec: fixed steps took 26 here, growing by half 14
        assert!(grows <= 16, "{grows} growths");
        assert_eq!((idx.len(), idx.get(999_999)), (1_000_000, Some((5, "f999999.txt"))));
        idx.shrink();
        assert_eq!((idx.ents.capacity(), idx.arena.capacity()), (idx.ents.len(), idx.arena.len()));
        idx.insert(1_000_000, 5, "new.txt");
        assert_eq!(idx.ents.capacity(), 1_000_001 + (1 << 16));
        assert_eq!(idx.arena.capacity(), idx.arena.len() - 7 + (1 << 20));
        assert_eq!(idx.get(1_000_000), Some((5, "new.txt")));
    }

    fn raw_snapshot(n_ents: u64, arena_len: u64, live: u64, ents: &[(u32, u32, u16)], arena: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(MAGIC);
        for v in [1u64, 2, n_ents, arena_len, live] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for &(parent, off, len) in ents {
            b.extend_from_slice(&parent.to_le_bytes());
            b.extend_from_slice(&off.to_le_bytes());
            b.extend_from_slice(&len.to_le_bytes());
            b.extend_from_slice(&[0, 0]);
        }
        b.extend_from_slice(arena);
        b
    }

    #[test]
    fn read_from_rejects_overflowing_arena_len() {
        const HEADER: usize = 8 + 5 * 8;
        assert!(Index::read_from(&raw_snapshot(0, u64::MAX, 0, &[], &[])).is_none());
        assert!(Index::read_from(&raw_snapshot(0, (usize::MAX - HEADER + 1) as u64, 0, &[], &[])).is_none());
        // HEADER + 1 * 12 + (usize::MAX - 11) wraps to HEADER == b.len() under unchecked arithmetic
        assert!(Index::read_from(&raw_snapshot(1, (usize::MAX - 11) as u64, 0, &[], &[])).is_none());
        assert!(Index::read_from(&raw_snapshot(0, u32::MAX as u64 + 1, 0, &[], &[])).is_none());
    }

    #[test]
    fn read_from_rejects_entry_offset_overflow_and_overlap() {
        let bad_off = raw_snapshot(1, 16, 1, &[(0, u32::MAX, 10)], b"0123456789abcdef");
        assert!(Index::read_from(&bad_off).is_none());

        let overlap = raw_snapshot(2, 10, 2, &[(0, 0, 10), (0, 0, 10)], b"0123456789");
        assert!(Index::read_from(&overlap).is_none());
    }

    #[test]
    fn arena_fits_checks_bounds_and_overflow() {
        assert!(arena_fits(0, 10, 10));
        assert!(!arena_fits(10, 1, 10));
        assert!(!arena_fits(usize::MAX, 1, usize::MAX));
        assert!(arena_fits(MAX_ARENA, 0, MAX_ARENA));
        assert!(!arena_fits(MAX_ARENA, 1, MAX_ARENA));
    }

    #[test]
    fn insert_respects_arena_limit_and_reclaims_garbage() {
        let mut idx = Index::new();
        idx.insert_with_limit(1, 0, "aaaa", 10);
        idx.insert_with_limit(2, 0, "bbbb", 10);
        assert_eq!((idx.len(), idx.garbage, idx.arena.len()), (2, 0, 8));

        // exceeds limit with no garbage: must not mutate ents, live, or garbage
        idx.insert_with_limit(3, 0, "ccc", 10);
        assert_eq!((idx.len(), idx.garbage, idx.ents.len()), (2, 0, 3));
        assert_eq!((idx.get(1), idx.get(2), idx.get(3)), (Some((0, "aaaa")), Some((0, "bbbb")), None));

        // replacing rec 1 with 7 bytes still exceeds limit (4 + 7 > 10): rec 1 stays intact
        idx.insert_with_limit(1, 0, "ddddddd", 10);
        assert_eq!((idx.len(), idx.garbage, idx.get(1)), (2, 0, Some((0, "aaaa"))));

        // replacing rec 1 with 6 bytes fits once rec 1's old 4 bytes are compacted away
        idx.insert_with_limit(1, 0, "dddddd", 10);
        assert_eq!((idx.len(), idx.garbage, idx.arena.len()), (2, 0, 10));
        assert_eq!((idx.get(1), idx.get(2)), (Some((0, "dddddd")), Some((0, "bbbb"))));

        // remove rec 2 to leave 4 bytes of garbage
        idx.remove(2);
        assert_eq!((idx.len(), idx.garbage, idx.arena.len()), (1, 4, 10));

        // 6 live + 5 new > 10: still refused without corrupting counts
        idx.insert_with_limit(3, 0, "eeeee", 10);
        assert_eq!((idx.len(), idx.garbage, idx.get(3)), (1, 4, None));

        // 6 live + 4 new == 10: compact() reclaims the 4 bytes of garbage and insert succeeds
        idx.insert_with_limit(3, 0, "eeee", 10);
        assert_eq!((idx.len(), idx.garbage, idx.arena.len()), (2, 0, 10));
        assert_eq!((idx.get(1), idx.get(2), idx.get(3)), (Some((0, "dddddd")), None, Some((0, "eeee"))));
    }
}
