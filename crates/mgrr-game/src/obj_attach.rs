//! cObj attachment / state members around +0x494..+0x524 (`Engine: Object
//! base`). Only the words these functions touch are modelled; calls into
//! unported functions go through [`AttachHooks`].
#![allow(dead_code)]

/// The touched cObj fields, named by byte offset.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ObjAttach {
    pub f494: u32,
    pub f498: u32,
    pub f4a0: u32,
    pub f4b0: u32,
    pub f4b4: u32,
    pub f4b8: u32,
    pub f4bc: u32,
    /// +0x4C0 flags.
    pub f4c0: u32,
    /// +0x4C8 state flags.
    pub f4c8: u32,
    pub f4cc: u32,
    pub f4dc: u32,
    pub f4e4: u32,
    pub f4e8: u32,
    pub f4ec: u32,
    pub f4f0: u32,
    pub f514: u32,
    pub f518: u32,
    pub f51c: u32,
    pub f520: u32,
    pub f524: u32,
    /// +0x324 (i16).
    pub f324: i16,
}

/// Unported callees.
pub trait AttachHooks {
    /// 0x00A12890 with the source object.
    fn a12890(&mut self) {}
    /// 0x00EAA6E0(1.0, 0).
    fn eaa6e0(&mut self, _f: f32, _i: u32) {}
    /// Virtual function at the given vtable offset.
    fn vcall(&mut self, _off: u32, _arg: u32) {}
    fn a805f0(&mut self) {}
    fn warn(&mut self) {}
    /// 0x009FE7D0 (release a bound pair).
    fn fe7d0(&mut self, _a: u32, _b: u32) {}
    /// 0x009FE710 (bind a pair).
    fn fe710(&mut self, _a: u32, _b: u32) {}
    fn a18c30(&mut self) {}
    /// 0x0092F760 on +0x4CC.
    fn f760(&mut self, _p: u32) {}
}

impl ObjAttach {
    /// Original: 0x009FD630 (copy the attachment state from `src`).
    pub fn copy_from(&mut self, src: &ObjAttach, h: &mut impl AttachHooks) {
        if self.f4c0 & 2 == 0 {
            self.f4b4 = src.f4b4;
            self.f4b8 = src.f4b8;
        }
        self.f4bc = src.f4bc;
        self.f51c = src.f51c;
        h.a12890();
        self.f4e4 = src.f4e4;
        self.f4e8 = src.f4e8;
    }

    /// Original: 0x009FD6A0 (drop +0x518 once the attached object is dead or
    /// hidden: its +0x4C8 & 3).
    pub fn drop_dead_target(&mut self, attached_4c8: u32) {
        if self.f518 != 0 && attached_4c8 & 3 != 0 {
            self.f518 = 0;
        }
    }

    /// Original: 0x009FD6C0.
    pub fn release_4dc(&mut self, h: &mut impl AttachHooks) {
        if self.f4dc != 0 {
            h.eaa6e0(1.0, 0);
            h.vcall(0, 1);
            self.f4dc = 0;
        }
    }

    /// Original: 0x009FDDE0 (kill: through 0x00A805F0 when +0x4F0 is set,
    /// else mark +0x4C8 bit 2 once and call vfuncs 0x20 then 0xC).
    pub fn kill(&mut self, h: &mut impl AttachHooks) {
        if self.f4f0 != 0 {
            h.a805f0();
        } else if self.f4c8 & 2 == 0 {
            self.f4c8 |= 2;
            h.vcall(0x20, 0);
            h.vcall(0xC, 0);
        }
    }

    /// Original: 0x009FDE20 (alive and active).
    pub fn is_active(&self) -> bool {
        self.f4c8 & 3 == 0 && self.f4c0 & (2 | 4 | 8 | 0x1_0000) == 0 && self.f324 > 0
    }

    /// Original: 0x00A005F0 (attach). A still-bound pair is released first
    /// with a warning.
    pub fn attach(&mut self, p2: u32, p3: u32, p4: u32, p5: u32, p6: [u32; 2], h: &mut impl AttachHooks) {
        self.f4b0 = p2;
        if self.f514 != 0 {
            h.warn();
            h.fe7d0(self.f4b4, self.f4b8);
        }
        self.f4a0 = p3;
        self.f4b8 = p5;
        self.f4b4 = p4;
        self.f4bc = p4;
        self.f514 = 1;
        self.f494 = p6[0];
        self.f524 = 0;
        self.f498 = p6[1];
        self.f51c = 0xFFFF_FFFF;
        h.fe710(p4, p5);
        self.f520 = 1;
    }

    /// Original: 0x00A006C0 (detach).
    pub fn detach(&mut self, h: &mut impl AttachHooks) {
        if self.f520 != 0 {
            h.fe7d0(self.f4b4, self.f4b8);
        }
        if self.f4ec != 0 {
            h.a18c30();
        }
        h.f760(self.f4cc);
        self.f520 = 0;
        self.f4f0 = 0;
        self.f514 = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Log(Vec<String>);
    impl AttachHooks for Log {
        fn vcall(&mut self, off: u32, _a: u32) {
            self.0.push(format!("v{off:x}"));
        }
        fn warn(&mut self) {
            self.0.push("warn".into());
        }
        fn fe7d0(&mut self, a: u32, b: u32) {
            self.0.push(format!("rel{a},{b}"));
        }
        fn fe710(&mut self, a: u32, b: u32) {
            self.0.push(format!("bind{a},{b}"));
        }
        fn f760(&mut self, _p: u32) {
            self.0.push("760".into());
        }
    }

    #[test]
    fn attach_detach_kill() {
        let mut o = ObjAttach::default();
        let mut h = Log::default();
        o.attach(1, 2, 3, 4, [5, 6], &mut h);
        o.attach(1, 2, 7, 8, [5, 6], &mut h);
        assert_eq!(h.0, ["bind3,4", "warn", "rel3,4", "bind7,8"]);
        assert_eq!((o.f4bc, o.f51c, o.f520, o.f498), (7, 0xFFFF_FFFF, 1, 6));
        h.0.clear();
        o.detach(&mut h);
        assert_eq!(h.0, ["rel7,8", "760"]);
        assert_eq!((o.f520, o.f514), (0, 0));
        h.0.clear();
        o.kill(&mut h);
        o.kill(&mut h);
        assert_eq!(h.0, ["v20", "vc"]);
        o.f4c8 = 0;
        o.f324 = 1;
        assert!(o.is_active());
        o.f4c0 = 0x1_0000;
        assert!(!o.is_active());
        o.f518 = 9;
        o.drop_dead_target(1);
        assert_eq!(o.f518, 0);
        let mut c = ObjAttach { f4c0: 2, ..Default::default() };
        c.copy_from(&ObjAttach { f4b4: 1, f4bc: 2, f4e8: 3, ..Default::default() }, &mut h);
        assert_eq!((c.f4b4, c.f4bc, c.f4e8), (0, 2, 3));
    }
}
