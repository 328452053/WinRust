use super::*;
use super::deflate::{FLUSH_AT};
use super::huffman::{WIN};
use std::{io::{self, Read, Write}};

// ---------- inflate ----------

struct Bits<R: Read> {
    r: R,
    buf: Box<[u8; 1 << 16]>,
    pos: usize,
    len: usize,
    acc: u64,
    n: u32,
}

fn eof() -> io::Error {
    io::Error::new(io::ErrorKind::UnexpectedEof, "compressed data ends too early")
}

pub(super) fn bad(m: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, m.to_string())
}

impl<R: Read> Bits<R> {
    fn new(r: R) -> Self {
        Bits { r, buf: Box::new([0; 1 << 16]), pos: 0, len: 0, acc: 0, n: 0 }
    }
    fn fill_buf(&mut self) -> io::Result<()> {
        if self.pos == self.len {
            self.len = self.r.read(&mut self.buf[..])?;
            self.pos = 0;
        }
        Ok(())
    }
    fn refill(&mut self) -> io::Result<()> {
        while self.n <= 56 {
            self.fill_buf()?;
            if self.pos == self.len {
                break; // the end: the missing bits read as zeros and `take` complains if they were needed
            }
            self.acc |= (self.buf[self.pos] as u64) << self.n;
            self.pos += 1;
            self.n += 8;
        }
        Ok(())
    }
    fn peek(&mut self, k: u32) -> io::Result<u32> {
        if self.n < k {
            self.refill()?;
        }
        Ok((self.acc & ((1u64 << k) - 1)) as u32)
    }
    fn take(&mut self, k: u32) -> io::Result<()> {
        if self.n < k {
            return Err(eof());
        }
        self.acc >>= k;
        self.n -= k;
        Ok(())
    }
    fn bits(&mut self, k: u32) -> io::Result<u32> {
        let v = self.peek(k)?;
        self.take(k)?;
        Ok(v)
    }
    /// `n` whole bytes after aligning (stored block), appended to `out`.
    fn bytes(&mut self, mut n: usize, out: &mut Vec<u8>) -> io::Result<()> {
        while n > 0 && self.n >= 8 {
            out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
            n -= 1;
        }
        while n > 0 {
            self.fill_buf()?;
            if self.pos == self.len {
                return Err(eof());
            }
            let k = n.min(self.len - self.pos);
            out.extend_from_slice(&self.buf[self.pos..self.pos + k]);
            self.pos += k;
            n -= k;
        }
        Ok(())
    }
}

/// Lookup by the next `max` bits (bit-reversed codes): `len << 9 | symbol`, 0 = no such code.
struct Table {
    max: u32,
    t: Vec<u16>,
}

impl Table {
    fn new(len: &[u8]) -> io::Result<Table> {
        let max = len.iter().copied().max().unwrap_or(0) as u32;
        let mut count = [0u32; 16];
        for &l in len {
            count[l as usize] += 1;
        }
        count[0] = 0;
        let (mut next, mut code) = ([0u32; 16], 0u32);
        for b in 1..16 {
            code = (code + count[b - 1]) << 1;
            next[b] = code;
            if count[b] > 0 && code + count[b] > 1 << b {
                return Err(bad("oversubscribed Huffman code"));
            }
        }
        let mut t = vec![0u16; 1 << max];
        for (s, &l) in len.iter().enumerate() {
            if l == 0 {
                continue;
            }
            let c = rev_bits(next[l as usize], l as u32) as usize;
            next[l as usize] += 1;
            for k in (c..t.len()).step_by(1 << l) {
                t[k] = (l as u16) << 9 | s as u16;
            }
        }
        Ok(Table { max, t })
    }
    fn sym<R: Read>(&self, b: &mut Bits<R>) -> io::Result<usize> {
        let e = *self.t.get(b.peek(self.max)? as usize).ok_or_else(|| bad("bad Huffman code"))?;
        if e == 0 {
            return Err(bad("bad Huffman code"));
        }
        b.take((e >> 9) as u32)?;
        Ok((e & 511) as usize)
    }
}

/// Appends `len` bytes that start `dist` back (1 ..= out.len()). A match that overlaps itself repeats the last `dist` bytes:
/// what is copied so far is a whole number of periods, so each copy can take all of it and the copies double in size.
pub(super) fn copy_match(out: &mut Vec<u8>, dist: usize, len: usize) {
    let from = out.len() - dist;
    let mut left = len;
    while left > 0 {
        let k = left.min(out.len() - from);
        out.extend_from_within(from..from + k);
        left -= k;
    }
}

/// Inflates `r` into `w`; returns the CRC-32 and the size of the output. `progress` gets the bytes written so far in each step:
/// answering false stops with an Interrupted error.
pub fn inflate<R: Read, W: Write>(r: R, w: &mut W, progress: &mut dyn FnMut(u64) -> bool) -> io::Result<(u32, u64)> {
    let mut b = Bits::new(r);
    let mut out: Vec<u8> = Vec::with_capacity(1 << 19);
    let (mut crc, mut total) = (0u32, 0u64);
    let mut flush = |out: &mut Vec<u8>, w: &mut W, all: bool| -> io::Result<()> {
        let keep = if all { 0 } else { WIN };
        if out.len() > keep {
            let n = out.len() - keep;
            crc = crc32(crc, &out[..n]);
            total += n as u64;
            w.write_all(&out[..n])?;
            out.drain(..n);
            if !progress(n as u64) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
            }
        }
        Ok(())
    };
    let fixed = {
        let mut l = [8u8; 288];
        l[144..256].fill(9);
        l[256..280].fill(7);
        (Table::new(&l)?, Table::new(&[5u8; 30])?)
    };
    loop {
        let last = b.bits(1)? == 1;
        match b.bits(2)? {
            0 => {
                b.take(b.n % 8)?;
                let len = b.bits(16)? as usize;
                if b.bits(16)? as usize != !len & 0xFFFF {
                    return Err(bad("stored block length"));
                }
                b.bytes(len, &mut out)?;
                if out.len() >= FLUSH_AT {
                    flush(&mut out, w, false)?;
                }
            }
            t @ (1 | 2) => {
                let dynamic;
                let (lt, dt) = if t == 1 {
                    (&fixed.0, &fixed.1)
                } else {
                    let (hlit, hdist, hclen) = (b.bits(5)? as usize + 257, b.bits(5)? as usize + 1, b.bits(4)? as usize + 4);
                    if hlit > 286 || hdist > 30 {
                        return Err(bad("too many codes"));
                    }
                    let mut cl = [0u8; 19];
                    for &o in &CL_ORDER[..hclen] {
                        cl[o] = b.bits(3)? as u8;
                    }
                    let ct = Table::new(&cl)?;
                    let mut lens = vec![0u8; hlit + hdist];
                    let mut i = 0;
                    while i < lens.len() {
                        let s = ct.sym(&mut b)?;
                        let (v, rep) = match s {
                            0..=15 => (s as u8, 1),
                            16 => (*lens[..i].last().ok_or_else(|| bad("repeat with nothing before"))?, 3 + b.bits(2)? as usize),
                            17 => (0, 3 + b.bits(3)? as usize),
                            _ => (0, 11 + b.bits(7)? as usize),
                        };
                        if i + rep > lens.len() {
                            return Err(bad("code lengths overrun"));
                        }
                        lens[i..i + rep].fill(v);
                        i += rep;
                    }
                    dynamic = (Table::new(&lens[..hlit])?, Table::new(&lens[hlit..])?);
                    (&dynamic.0, &dynamic.1)
                };
                loop {
                    let s = lt.sym(&mut b)?;
                    if s < 256 {
                        out.push(s as u8);
                    } else if s == 256 {
                        break;
                    } else {
                        let c = s - 257;
                        if c >= 29 {
                            return Err(bad("bad length code"));
                        }
                        let len = LBASE[c] as usize + b.bits(LEXT[c] as u32)? as usize;
                        let d = dt.sym(&mut b)?;
                        if d >= 30 {
                            return Err(bad("bad distance code"));
                        }
                        let dist = DBASE[d] as usize + b.bits(DEXT[d] as u32)? as usize;
                        if dist > out.len() {
                            return Err(bad("distance reaches before the start"));
                        }
                        copy_match(&mut out, dist, len);
                    }
                    if out.len() >= FLUSH_AT {
                        flush(&mut out, w, false)?;
                    }
                }
            }
            _ => return Err(bad("bad block type")),
        }
        if last {
            break;
        }
    }
    flush(&mut out, w, true)?;
    Ok((crc, total))
}
