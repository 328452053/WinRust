use winrust_common::t;

pub(super) const FUNCS: [&str; 10] = ["sqrt", "asin", "acos", "atan", "sin", "cos", "tan", "abs", "log", "ln"];
pub(super) const WORDS: [&str; 6] = ["exp", "pi", "xor", "and", "or", "e"];

/// Operators by rising precedence: or, xor, and, shifts, then + -, * /, ^, functions. Trigonometry is in degrees.
/// None = bad expression or no finite result.
pub fn eval(s: &str) -> Option<f64> {
    let s = s.replace(',', ".").replace('×', "*").replace('÷', "/").replace('−', "-");
    let s: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    if s.len() > 1000 {
        return None; // also bounds the recursion below
    }
    let mut p = Parser { s, i: 0, depth: 0 };
    let v = p.or()?;
    (p.i == p.s.len() && v.is_finite()).then_some(v)
}

pub(super) fn int(v: f64) -> Option<i64> {
    (v.fract() == 0.0 && v.abs() < 9e15).then_some(v as i64)
}

struct Parser {
    s: Vec<char>,
    i: usize,
    depth: u32,
}

impl Parser {
    fn eat(&mut self, word: &str) -> bool {
        let n = word.chars().count();
        let hit = self.s.len() >= self.i + n && self.s[self.i..self.i + n].iter().copied().eq(word.chars());
        if hit {
            self.i += n;
        }
        hit
    }
    fn or(&mut self) -> Option<f64> {
        let mut v = self.xor()?;
        while self.eat("or") || self.eat("|") {
            v = (int(v)? | int(self.xor()?)?) as f64;
        }
        Some(v)
    }
    fn xor(&mut self) -> Option<f64> {
        let mut v = self.and()?;
        while self.eat("xor") {
            v = (int(v)? ^ int(self.and()?)?) as f64;
        }
        Some(v)
    }
    fn and(&mut self) -> Option<f64> {
        let mut v = self.shift()?;
        while self.eat("and") || self.eat("&") {
            v = (int(v)? & int(self.shift()?)?) as f64;
        }
        Some(v)
    }
    fn shift(&mut self) -> Option<f64> {
        let mut v = self.sum()?;
        loop {
            let left = self.eat("<<");
            if !left && !self.eat(">>") {
                return Some(v);
            }
            let (a, n) = (int(v)?, int(self.sum()?).filter(|n| (0..63).contains(n))?);
            v = if left { a.checked_mul(1i64 << n)? } else { a >> n } as f64;
        }
    }
    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?;
        loop {
            if self.eat("+") {
                v += self.product()?;
            } else if self.eat("-") {
                v -= self.product()?;
            } else {
                return Some(v);
            }
        }
    }
    fn product(&mut self) -> Option<f64> {
        let mut v = self.unary()?;
        loop {
            if self.eat("*") {
                v *= self.unary()?;
            } else if self.eat("/") {
                v /= self.unary()?;
            } else if self.eat("mod") {
                v %= self.unary()?;
            } else {
                return Some(v);
            }
        }
    }
    fn unary(&mut self) -> Option<f64> {
        self.depth += 1;
        if self.depth > 100 {
            return None; // a pasted wall of brackets must not overflow the stack
        }
        let v = if self.eat("-") {
            -self.unary()?
        } else if self.eat("+") {
            self.unary()?
        } else if self.eat("~") {
            !int(self.unary()?)? as f64
        } else {
            self.power()?
        };
        self.depth -= 1;
        Some(v)
    }
    fn power(&mut self) -> Option<f64> {
        let mut v = self.atom()?;
        loop {
            if self.eat("%") {
                v /= 100.0;
            } else if self.eat("!") {
                let n = int(v).filter(|n| (0..=170).contains(n))?;
                v = (1..=n).map(|i| i as f64).product();
            } else {
                break;
            }
        }
        if self.eat("^") {
            v = v.powf(self.unary()?);
        }
        Some(v)
    }
    /// Brackets end a function's argument: in "sin(30)^2" the power belongs to the sine, not to the angle.
    fn argument(&mut self) -> Option<f64> {
        if self.s.get(self.i) == Some(&'(') { self.atom() } else { self.unary() }
    }
    fn atom(&mut self) -> Option<f64> {
        for f in FUNCS {
            if self.eat(f) {
                let x = self.argument()?;
                return Some(match f {
                    "sqrt" => x.sqrt(),
                    // whole multiples of 180 come out as exactly zero
                    "sin" => round(x.to_radians().sin()),
                    "cos" => round(x.to_radians().cos()),
                    "tan" if round(x.to_radians().cos()) == 0.0 => return None,
                    "tan" => round(x.to_radians().tan()),
                    "asin" => x.asin().to_degrees(),
                    "acos" => x.acos().to_degrees(),
                    "atan" => x.atan().to_degrees(),
                    "abs" => x.abs(),
                    "log" => x.log10(),
                    _ => x.ln(),
                });
            }
        }
        if self.eat("√") {
            return Some(self.argument()?.sqrt());
        }
        if self.eat("exp") {
            return Some(self.argument()?.exp());
        }
        if self.eat("pi") || self.eat("π") {
            return Some(std::f64::consts::PI);
        }
        if self.eat("e") {
            return Some(std::f64::consts::E);
        }
        if self.eat("(") {
            let v = self.or()?;
            return self.eat(")").then_some(v);
        }
        for (prefix, radix) in [("0x", 16), ("0b", 2), ("0o", 8)] {
            if self.eat(prefix) {
                let start = self.i;
                // "0xffand1": the a of "and" is not a hex digit
                while self.s.get(self.i).is_some_and(|c| c.is_digit(radix)) && !self.s[self.i..].starts_with(&['a', 'n', 'd']) {
                    self.i += 1;
                }
                return i64::from_str_radix(&self.s[start..self.i].iter().collect::<String>(), radix).ok().map(|v| v as f64);
            }
        }
        let start = self.i;
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == '.') {
            self.i += 1;
        }
        self.s[start..self.i].iter().collect::<String>().parse().ok()
    }
}

pub(super) fn round(v: f64) -> f64 {
    (v * 1e14).round() / 1e14
}

/// What may stand in the field: digits, operators, the words the buttons write and, for programmers, hex literals.
pub fn clean(s: &str, programmer: bool) -> String {
    let mut out = String::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        let mut rest = run.as_str();
        while !rest.is_empty() {
            let word = FUNCS.iter().chain(&WORDS).chain(&["mod"]).find(|w| rest.starts_with(**w));
            let first = rest.chars().next().unwrap();
            if let Some(w) = word {
                out.push_str(w);
                rest = &rest[w.len()..];
                continue;
            }
            if programmer && "abcdefxoABCDEF".contains(first) {
                out.push(first.to_ascii_lowercase());
            }
            rest = &rest[first.len_utf8()..];
        }
        run.clear();
    };
    for c in s.chars() {
        if c.is_ascii_alphabetic() {
            run.push(c);
            continue;
        }
        flush(&mut run, &mut out);
        if c.is_ascii_digit() || " .,+-*/^%()!&|~<>√×÷−π".contains(c) {
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// Whole numbers that `int` counts as exact keep every digit. Anything else gets 15 significant digits, so 0.1+0.2 reads as 0.3.
/// The output parses back with `eval`.
pub fn show(v: f64) -> String {
    if let Some(n) = int(v) {
        return n.to_string();
    }
    let r: f64 = format!("{v:.14e}").parse().unwrap_or(v);
    if r != 0.0 && !(1e-9..1e15).contains(&r.abs()) {
        let s = format!("{r:e}");
        let (m, e) = s.split_once('e').unwrap();
        format!("({m}*10^{e})")
    } else {
        format!("{}", r + 0.0)
    }
}

/// The result in the four bases; empty for fractions.
pub(super) fn bases(v: f64) -> String {
    int(v).map_or(String::new(), |i| format!("HEX  {i:X}\r\nDEC  {i}\r\nOCT  {i:o}\r\nBIN  {i:b}"))
}

/// (category, units as (name, size in the base unit)). Temperature is handled apart.
pub(super) type Units = &'static [(&'static str, f64)];
pub(super) fn categories() -> [(&'static str, Units); 6] {
    [
        (t!("Длина", "Length", tw: "長度", uk: "Довжина", es: "Longitud"), &[("mm", 0.001), ("cm", 0.01), ("m", 1.0), ("km", 1000.0), ("in", 0.0254), ("ft", 0.3048), ("yd", 0.9144), ("mi", 1609.344)]),
        (t!("Масса", "Mass", tw: "質量", uk: "Маса", es: "Masa"), &[("g", 0.001), ("kg", 1.0), ("t", 1000.0), ("oz", 0.028349523125), ("lb", 0.45359237)]),
        (t!("Данные", "Data", tw: "資料", uk: "Дані", es: "Datos"), &[("bit", 0.125), ("B", 1.0), ("KB", 1024.0), ("MB", 1048576.0), ("GB", 1073741824.0), ("TB", 1099511627776.0)]),
        (t!("Скорость", "Speed", tw: "速度", uk: "Швидкість", es: "Velocidad"), &[("m/s", 1.0), ("km/h", 1.0 / 3.6), ("mph", 0.44704), ("knot", 0.514444)]),
        (t!("Площадь", "Area", tw: "面積", uk: "Площа", es: "Área"), &[("cm²", 0.0001), ("m²", 1.0), ("ha", 10000.0), ("km²", 1e6), ("ft²", 0.09290304), ("acre", 4046.8564224)]),
        (t!("Температура", "Temperature", tw: "溫度", uk: "Температура", es: "Temperatura"), &[("°C", 0.0), ("°F", 1.0), ("K", 2.0)]),
    ]
}

pub fn convert(category: usize, v: f64, from: usize, to: usize) -> f64 {
    let units = categories()[category].1;
    if category == 5 {
        let c = match from {
            0 => v,
            1 => (v - 32.0) / 1.8,
            _ => v - 273.15,
        };
        return match to {
            0 => c,
            1 => c * 1.8 + 32.0,
            _ => c + 273.15,
        };
    }
    v * units[from].1 / units[to].1
}

