//! Motion expression evaluator: the 8-byte token streams that motion
//! parameters use (tag byte, short operand, f32 literal).
//!
//! Pure port of 0x00E30C80 / 0x00E30D90 / 0x00E30DE0; the operator table
//! (0x00E24B50), the end test (0x00E24CB0) and the variable / function terms
//! (0x00E24CD0, 0x00E24E20) are supplied by the caller through [`ExprHooks`]
//! (their bodies: [`crate::motion_basics::apply_op`], `token_is_value`,
//! `bone_value`, `call_function`).
#![allow(dead_code)]

use crate::motion_play::Warn;

/// One 8-byte token: tag at +0, short at +2, f32 at +4.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Token {
    pub tag: u8,
    pub short: i16,
    pub value: f32,
}

/// Token tags the evaluator understands.
pub const TAG_END: u8 = 0;
pub const TAG_OPEN: u8 = 1;
pub const TAG_CLOSE: u8 = 2;
pub const TAG_VAR: u8 = 3;
pub const TAG_CONST: u8 = 4;
pub const TAG_OP: u8 = 5;
pub const TAG_FUNC: u8 = 6;
pub const TAG_SEP: u8 = 7;
pub const TAG_CURVE: u8 = 8;

/// The engine pieces the evaluator calls out to.
pub trait ExprHooks {
    /// 0x00E24B50: apply binary operator `op` (-1 = missing operator).
    fn apply(&mut self, op: i32, a: f32, b: f32) -> f32;
    /// 0x00E24CB0: non-zero ends the operator loop at the cursor.
    fn at_end(&mut self, toks: &[Token], pos: usize) -> bool;
    /// 0x00E24CD0: variable term; advances `pos` itself.
    fn var(&mut self, toks: &[Token], pos: &mut usize) -> f32;
    /// 0x00E24E20: function term; advances `pos` itself.
    fn func(&mut self, toks: &[Token], pos: &mut usize) -> f32;
    /// 0x00E2C450: sample curve `idx` at `x`.
    fn curve(&mut self, idx: i32, x: f32) -> f32;
}

/// The evaluator: token stream, cursor and the warnings it logged.
pub struct Expr<'a, H: ExprHooks> {
    pub toks: &'a [Token],
    pub pos: usize,
    pub hooks: H,
    pub warnings: Vec<Warn>,
}

impl<'a, H: ExprHooks> Expr<'a, H> {
    pub fn new(toks: &'a [Token], hooks: H) -> Self {
        Self { toks, pos: 0, hooks, warnings: Vec::new() }
    }

    // DEVIATION: the exe reads tokens without a bound; past the end of the
    // stream the tag reads as 0 (end) here instead of reading memory.
    fn tok(&self) -> Token {
        self.toks.get(self.pos).copied().unwrap_or(Token { tag: TAG_END, short: 0, value: 0.0 })
    }

    /// The term dispatch shared by the first operand (0x00E2C540) and the
    /// operand loop of 0x00E30C80.
    fn term(&mut self) -> f32 {
        let t = self.tok();
        match t.tag {
            TAG_OPEN => self.group(),
            TAG_VAR => {
                let mut p = self.pos;
                let v = self.hooks.var(self.toks, &mut p);
                self.pos = p;
                v
            }
            TAG_CONST => {
                self.pos += 1;
                t.value
            }
            TAG_FUNC => {
                let mut p = self.pos;
                let v = self.hooks.func(self.toks, &mut p);
                self.pos = p;
                v
            }
            TAG_CURVE => self.curve(),
            _ => {
                self.warnings.push(Warn(0x016C_D2A4));
                0.0
            }
        }
    }

    /// Original: 0x00E30C80 (evaluate an expression up to a close / end).
    pub fn eval(&mut self) -> f32 {
        let mut v = self.term();
        loop {
            let t = self.tok();
            if t.tag == TAG_END || t.tag == TAG_CLOSE {
                break;
            }
            let op = if t.tag == TAG_OP {
                self.pos += 1;
                t.short as i32
            } else {
                self.warnings.push(Warn(0x016C_CB80));
                -1
            };
            let b = self.term();
            v = self.hooks.apply(op, v, b);
            if self.hooks.at_end(self.toks, self.pos) {
                break;
            }
        }
        v
    }

    fn expect(&mut self, tag: u8, warn: u32) {
        if self.tok().tag != tag {
            self.warnings.push(Warn(warn));
        }
        self.pos += 1;
    }

    /// Original: 0x00E30D90 (parenthesised group).
    pub fn group(&mut self) -> f32 {
        self.expect(TAG_OPEN, 0x016C_D7A0);
        let v = self.eval();
        self.expect(TAG_CLOSE, 0x016C_D76C);
        v
    }

    /// Original: 0x00E30DE0 (curve call: `curve#idx ( expr ) ;`).
    pub fn curve(&mut self) -> f32 {
        let idx = self.tok().short as i32;
        self.pos += 1;
        self.expect(TAG_OPEN, 0x016C_D7A0);
        let x = self.eval();
        self.expect(TAG_CLOSE, 0x016C_D76C);
        self.expect(TAG_SEP, 0x016C_D7D0);
        self.hooks.curve(idx, x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct H;
    impl ExprHooks for H {
        fn apply(&mut self, op: i32, a: f32, b: f32) -> f32 {
            match op {
                0 => a + b,
                2 => a * b,
                _ => a,
            }
        }
        fn at_end(&mut self, _: &[Token], _: usize) -> bool {
            false
        }
        fn var(&mut self, _: &[Token], p: &mut usize) -> f32 {
            *p += 1;
            10.0
        }
        fn func(&mut self, _: &[Token], p: &mut usize) -> f32 {
            *p += 1;
            -1.0
        }
        fn curve(&mut self, idx: i32, x: f32) -> f32 {
            idx as f32 * 100.0 + x
        }
    }

    fn t(tag: u8, short: i16, value: f32) -> Token {
        Token { tag, short, value }
    }

    #[test]
    fn evaluates() {
        // 2 * (var + 3)
        let toks = [
            t(TAG_CONST, 0, 2.0),
            t(TAG_OP, 2, 0.0),
            t(TAG_OPEN, 0, 0.0),
            t(TAG_VAR, 0, 0.0),
            t(TAG_OP, 0, 0.0),
            t(TAG_CONST, 0, 3.0),
            t(TAG_CLOSE, 0, 0.0),
        ];
        let mut e = Expr::new(&toks, H);
        assert_eq!(e.eval(), 26.0);
        assert!(e.warnings.is_empty());
        // curve#2(1) ;
        let toks = [t(TAG_CURVE, 2, 0.0), t(TAG_OPEN, 0, 0.0), t(TAG_CONST, 0, 1.0), t(TAG_CLOSE, 0, 0.0), t(TAG_SEP, 0, 0.0)];
        let mut e = Expr::new(&toks, H);
        assert_eq!(e.eval(), 201.0);
        // missing operator and missing close
        let toks = [t(TAG_CONST, 0, 1.0), t(TAG_CONST, 0, 2.0)];
        let mut e = Expr::new(&toks, H);
        assert_eq!(e.eval(), 1.0);
        assert_eq!(e.warnings, vec![Warn(0x016C_CB80)]);
        let toks = [t(TAG_OPEN, 0, 0.0), t(TAG_CONST, 0, 4.0)];
        let mut e = Expr::new(&toks, H);
        assert_eq!(e.eval(), 4.0);
        assert_eq!(e.warnings, vec![Warn(0x016C_D76C)]);
    }
}
