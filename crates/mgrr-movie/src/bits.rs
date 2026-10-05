//! Big-endian bit reader for MPEG-1 elementary streams (reads past the end
//! return zero bits; callers check `exhausted`).

pub struct Bits<'a> {
    data: &'a [u8],
    /// Position in bits.
    pos: usize,
}

impl<'a> Bits<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Bits { data, pos: 0 }
    }

    pub fn at_byte(data: &'a [u8], byte: usize) -> Self {
        Bits { data, pos: byte * 8 }
    }

    #[inline]
    pub fn pos(&self) -> usize {
        self.pos
    }

    #[inline]
    pub fn exhausted(&self) -> bool {
        self.pos >= self.data.len() * 8
    }

    /// The next 32 bits (zero-padded past the end), MSB first.
    #[inline]
    pub fn peek32(&self) -> u32 {
        let byte = self.pos >> 3;
        let bit = (self.pos & 7) as u32;
        let mut w: u64 = 0;
        if byte + 8 <= self.data.len() {
            w = u64::from_be_bytes(self.data[byte..byte + 8].try_into().unwrap());
        } else {
            for i in 0..8 {
                w = (w << 8) | self.data.get(byte + i).copied().unwrap_or(0) as u64;
            }
        }
        ((w << bit) >> 32) as u32
    }

    #[inline]
    pub fn peek(&self, n: u32) -> u32 {
        debug_assert!(n > 0 && n <= 32);
        self.peek32() >> (32 - n)
    }

    #[inline]
    pub fn skip(&mut self, n: u32) {
        self.pos += n as usize;
    }

    #[inline]
    pub fn read(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        let v = self.peek(n);
        self.pos += n as usize;
        v
    }

    #[inline]
    pub fn read_bit(&mut self) -> bool {
        self.read(1) == 1
    }

    pub fn align(&mut self) {
        self.pos = (self.pos + 7) & !7;
    }

    /// Next start code prefix `00 00 01` at or after the current byte:
    /// positions the reader after it and returns the code byte.
    pub fn next_start_code(&mut self) -> Option<u8> {
        self.align();
        let mut i = self.pos >> 3;
        while i + 3 < self.data.len() {
            if self.data[i] == 0 && self.data[i + 1] == 0 && self.data[i + 2] == 1 {
                self.pos = (i + 4) * 8;
                return Some(self.data[i + 3]);
            }
            i += 1;
        }
        self.pos = self.data.len() * 8;
        None
    }

    /// True when the next 23 bits are zero (a start code follows) or the data ended.
    #[inline]
    pub fn start_code_ahead(&self) -> bool {
        self.exhausted() || self.peek(23) == 0
    }
}
