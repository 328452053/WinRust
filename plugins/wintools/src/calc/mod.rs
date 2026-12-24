//! Standard, scientific, programmer and unit converter modes, with history and memory.
use crate::gui::*;
mod eval;
mod ui;

use ui::{Mode, proc, set_mode};
use winrust_common::t;

pub fn run() {
    let h = window("wintools-calc", t!("Калькулятор", "Calculator", tw: "小算盤", uk: "Калькулятор", es: "Calculadora"), 560, 500, proc, MAIN, 0);
    set_mode(h, Mode::Standard);
    let ctrl = |k: u8, id| (true, k as u16, id);
    crate::gui::run(h, &[(false, VK_RETURN, 8), (false, VK_ESCAPE, 9), ctrl(b'1', 10), ctrl(b'2', 11), ctrl(b'3', 12), ctrl(b'4', 13)]);
}

#[cfg(test)]
mod tests {
    use super::eval::{clean, convert, eval, show};

    #[test]
    fn whole_numbers_keep_every_digit_up_to_the_exact_limit() {
        for (v, s) in [(1234567890123457.0, "1234567890123457"), (-8999999999999999.0, "-8999999999999999"), (1e15, "1000000000000000")] {
            assert_eq!(show(v), s);
            assert_eq!(eval(s), Some(v));
        }
        // fractions and larger numbers are rounded as before
        assert_eq!(show(1234567890123456.5), "(1.23456789012346*10^15)");
        assert_eq!(show(9e15), "(9*10^15)");
    }

    #[test]
    fn letters_are_dropped() {
        assert_eq!(clean("2+аб3qz*(4,5)", false), "2+3*(4,5)");
        assert_eq!(clean("sqrt(9)z", false), "sqrt(9)");
        assert_eq!(clean("sin(90)+0xFF", true), "sin(90)+0xff");
        assert_eq!(clean("0xff", false), "0");
    }

    #[test]
    fn what_follows_a_bracketed_argument_applies_to_the_result() {
        for (s, v) in [("sin(30)^2", "0.25"), ("log(1000)^2", "9"), ("sqrt(16)!", "24"), ("abs(-3)!", "6"), ("√(9)!", "6"), ("exp(0)%", "0.01"), ("-abs(3)^2", "-9"),
            ("√16", "4"), ("sin -30", "-0.5"), ("√√16", "2")] {
            assert_eq!(eval(s).map(show).as_deref(), Some(v), "{s}");
        }
    }

    #[test]
    fn evaluates_with_precedence() {
        for (s, v) in [("1+2*3", "7"), ("0,1+0,2", "0.3"), ("-2^2", "-4"), ("2^3^2", "512"), ("sqrt(16)/2", "2"), ("50%*200", "100"), ("(1+2)×3", "9"),
            ("sin(180)", "0"), ("cos(60)", "0.5"), ("log(1000)", "3"), ("5!", "120"), ("0xff and 0x0f", "15"), ("1<<4|1", "17"), ("6 xor 3", "5"), ("7 mod 4", "3"), ("~0", "-1")] {
            assert_eq!(eval(s).map(show).as_deref(), Some(v), "{s}");
        }
        for s in ["", "1/0", "1+", "(1", "abc", "tan(90)", "1.5 and 1", "1<<99", "200!", &"(".repeat(10_000), &"√".repeat(999)] {
            assert_eq!(eval(s), None, "{s}");
        }
        let big = eval("2^70").unwrap();
        assert!((eval(&show(big)).unwrap() / big - 1.0).abs() < 1e-9);
        assert_eq!(show(convert(5, 100.0, 0, 1)), "212");
        assert_eq!(show(convert(0, 1.0, 3, 2)), "1000");
    }
}
