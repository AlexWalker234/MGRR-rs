//! Em0010 damage-request intake (`0x00B3FC40`).

use super::eff::*;

/// Fields and engine answers the intake reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReqIn {
    pub w_b84: u32,
    pub w_b88: u32,
    pub w_b8c: [u32; 3],
    pub w_afc: i32,
    pub w_b08: i32,
    pub w_4ac: i32,
    pub flags_4a8: u32,
    pub w_7d8: bool,
    pub w_810_set: bool,
    pub w_b24: i32,
    pub hurt_s4: i16,
    /// `0x00C19E40(...)` answer
    pub c19e40: bool,
    pub w_1d9: bool,
}

/// Original: 0x00B3FC40 (partial: hit-point copy, state-0 request and the first flag effects;
/// the 0x10000 kill-flag tail with the bone-array loop is not ported)
pub fn request_b3fc40(i: &ReqIn) -> Vec<Eff> {
    let mut v = vec![Eff::Call(0x0040_AC60)];
    v.push(Eff::Set(0x1710, i.w_b84));
    if i.w_b84 != 0 {
        v.push(Eff::Set(0x1700, i.w_b8c[0]));
        v.push(Eff::Set(0x1704, i.w_b8c[1]));
        v.push(Eff::Set(0x1708, i.w_b8c[2]));
        v.push(Eff::Set(0x170C, 0x3F80_0000));
        v.push(Eff::Set(0x1714, i.w_b88));
    }
    if i.w_afc == 5 {
        v.push(Eff::Set(0x1700, i.w_b8c[0]));
        v.push(Eff::Set(0x1704, i.w_b8c[1]));
        v.push(Eff::Set(0x1708, i.w_b8c[2]));
        v.push(Eff::Set(0x170C, 0x3F80_0000));
    }
    v.push(Eff::Call(0x00AA_0BA0));
    if (i.w_4ac == 10 || ((i.flags_4a8 & 4) == 0 && i.w_b84 != 4)) && i.w_b08 != -1 {
        v.push(Eff::Request(0));
        v.push(Eff::Or(0xDD4, 0x80));
    }
    v.push(Eff::Call(0x00AA_0920));
    if i.w_7d8 && i.w_810_set {
        v.push(Eff::CallI(0x00A8_D580, 0x40000));
    }
    if i.w_b24 != -1 {
        v.push(Eff::Request(0x0010_0005));
    }
    if i.w_4ac == 1 {
        // The exe truncates the float result to an int before the store.
        v.push(Eff::Set(0x16B0, (i.hurt_s4 as f32 * 45.0 + 300.0) as i32 as _));
        if i.c19e40 {
            v.push(Eff::Call(0x00A7_C8A0));
            if i.w_1d9 {
                v.push(Eff::Call(0x008E_26E0));
            }
        }
    }
    v.push(Eff::Call(0x00B2_EC00));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn intake() {
        let i = ReqIn { w_b08: 3, w_4ac: 10, w_b24: 2, ..Default::default() };
        let v = request_b3fc40(&i);
        assert!(v.contains(&Eff::Request(0)));
        assert!(v.contains(&Eff::Request(0x0010_0005)));
        let i = ReqIn { w_4ac: 1, hurt_s4: 2, w_b08: -1, w_b24: -1, ..Default::default() };
        assert!(request_b3fc40(&i).contains(&Eff::Set(0x16B0, 390)));
    }
}
