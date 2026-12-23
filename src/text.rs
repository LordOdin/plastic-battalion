const FONT: [[u8; 5]; 59] = [
    [0x00, 0x00, 0x00, 0x00, 0x00], [0x00, 0x00, 0x5F, 0x00, 0x00], [0x00, 0x07, 0x00, 0x07, 0x00],
    [0x14, 0x7F, 0x14, 0x7F, 0x14], [0x24, 0x2A, 0x7F, 0x2A, 0x12], [0x23, 0x13, 0x08, 0x64, 0x62],
    [0x36, 0x49, 0x55, 0x22, 0x50], [0x00, 0x05, 0x03, 0x00, 0x00], [0x00, 0x1C, 0x22, 0x41, 0x00],
    [0x00, 0x41, 0x22, 0x1C, 0x00], [0x08, 0x2A, 0x1C, 0x2A, 0x08], [0x08, 0x08, 0x3E, 0x08, 0x08],
    [0x00, 0x50, 0x30, 0x00, 0x00], [0x08, 0x08, 0x08, 0x08, 0x08], [0x00, 0x60, 0x60, 0x00, 0x00],
    [0x20, 0x10, 0x08, 0x04, 0x02], [0x3E, 0x51, 0x49, 0x45, 0x3E], [0x00, 0x42, 0x7F, 0x40, 0x00],
    [0x42, 0x61, 0x51, 0x49, 0x46], [0x21, 0x41, 0x45, 0x4B, 0x31], [0x18, 0x14, 0x12, 0x7F, 0x10],
    [0x27, 0x45, 0x45, 0x45, 0x39], [0x3C, 0x4A, 0x49, 0x49, 0x30], [0x01, 0x71, 0x09, 0x05, 0x03],
    [0x36, 0x49, 0x49, 0x49, 0x36], [0x06, 0x49, 0x49, 0x29, 0x1E], [0x00, 0x36, 0x36, 0x00, 0x00],
    [0x00, 0x56, 0x36, 0x00, 0x00], [0x08, 0x14, 0x22, 0x41, 0x00], [0x14, 0x14, 0x14, 0x14, 0x14],
    [0x00, 0x41, 0x22, 0x14, 0x08], [0x02, 0x01, 0x51, 0x09, 0x06], [0x32, 0x49, 0x79, 0x41, 0x3E],
    [0x7E, 0x11, 0x11, 0x11, 0x7E], [0x7F, 0x49, 0x49, 0x49, 0x36], [0x3E, 0x41, 0x41, 0x41, 0x22],
    [0x7F, 0x41, 0x41, 0x22, 0x1C], [0x7F, 0x49, 0x49, 0x49, 0x41], [0x7F, 0x09, 0x09, 0x09, 0x01],
    [0x3E, 0x41, 0x49, 0x49, 0x7A], [0x7F, 0x08, 0x08, 0x08, 0x7F], [0x00, 0x41, 0x7F, 0x41, 0x00],
    [0x20, 0x40, 0x41, 0x3F, 0x01], [0x7F, 0x08, 0x14, 0x22, 0x41], [0x7F, 0x40, 0x40, 0x40, 0x40],
    [0x7F, 0x02, 0x0C, 0x02, 0x7F], [0x7F, 0x04, 0x08, 0x10, 0x7F], [0x3E, 0x41, 0x41, 0x41, 0x3E],
    [0x7F, 0x09, 0x09, 0x09, 0x06], [0x3E, 0x41, 0x51, 0x21, 0x5E], [0x7F, 0x09, 0x19, 0x29, 0x46],
    [0x46, 0x49, 0x49, 0x49, 0x31], [0x01, 0x01, 0x7F, 0x01, 0x01], [0x3F, 0x40, 0x40, 0x40, 0x3F],
    [0x1F, 0x20, 0x40, 0x20, 0x1F], [0x3F, 0x40, 0x38, 0x40, 0x3F], [0x63, 0x14, 0x08, 0x14, 0x63],
    [0x07, 0x08, 0x70, 0x08, 0x07], [0x61, 0x51, 0x49, 0x45, 0x43],
];

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Glyph {
    position: [f32; 2],
    bits: [u32; 2],
}

pub const MAX_GLYPHS: usize = 16384;

// Seven rows of five pixels, shared by the world badges and profile cards.
pub const PERK_ICONS: [[u8; 7]; 9] = [
    [4,14,17,21,17,14,4],    // scope
    [4,6,14,23,27,17,14],   // fire
    [4,21,14,31,14,21,4],   // blast
    [5,10,20,10,5,10,20],   // burst
    [17,4,17,10,4,4,4],     // spread
    [0,27,27,9,9,9,0],      // twin pistols
    [2,6,12,31,6,12,8],     // bolt
    [31,17,21,21,17,10,4],  // shield
    [0,4,4,31,4,4,0],       // cross
];
pub const PERK_COLORS: [u32; 9] = [5,4,3,0,3,1,3,5,0];

pub const GREEN: u32 = 0;
pub const WHITE: u32 = 1;
pub const BLACK: u32 = 2;
pub const RED: u32 = 4;
pub const PLASTIC: u32 = 5;

pub struct Text {
    pub glyphs: Vec<Glyph>,
    pub scale: f32,
    line: String,
    row: f32,
}

impl Text {
    pub fn new() -> Text {
        Text { glyphs: Vec::with_capacity(MAX_GLYPHS), scale: 2.0, line: String::with_capacity(128), row: 0.0 }
    }

    pub fn clear(&mut self, scale: f32) {
        self.glyphs.clear();
        self.scale = scale;
        self.row = 0.0;
    }

    pub fn line(&mut self, args: std::fmt::Arguments) {
        self.put([8.0 * self.scale, (8.0 + self.row * 9.0) * self.scale], args);
        self.row += 1.0;
    }

    pub fn skip(&mut self, rows: f32) { self.row += rows; }

    pub fn fill(&mut self, at: [f32; 2], size: [f32; 2], color: u32, strength: u32) {
        self.block(at.map(f32::round), size.map(|v| v.round().max(1.0)), color << 8 | strength);
    }

    fn block(&mut self, at: [f32; 2], size: [f32; 2], strength: u32) {
        if self.glyphs.len() < MAX_GLYPHS && size[0] >= 1.0 && size[1] >= 1.0 {
            self.glyphs.push(Glyph { position: at, bits: [size[0] as u32 | (size[1] as u32) << 16, 1 << 31 | strength] });
        }
    }

    pub fn badge_number(&mut self, at: [f32; 2], digit: usize, small: bool) {
        if self.glyphs.len() >= MAX_GLYPHS { return; }
        let bits = FONT[16+digit].iter().rev().fold(0u64, |bits, col| bits << 7 | *col as u64);
        self.glyphs.push(Glyph { position: at.map(f32::round), bits: [bits as u32,
            (bits>>32) as u32 | (1<<27) | ((small as u32)<<28) | (3<<8)] });
    }

    pub fn badge(&mut self, at: [f32;2], rows: [u8;7], color: u32, small: bool) {
        if self.glyphs.len() >= MAX_GLYPHS { return; }
        let mut bits = 0u64;
        for (y,row) in rows.into_iter().enumerate() {
            for x in 0..5 { bits |= (((row >> (4-x)) & 1) as u64) << (x*7+y); }
        }
        self.glyphs.push(Glyph { position: at.map(f32::round), bits: [bits as u32,
            (bits>>32) as u32 | (1<<27) | ((small as u32)<<28) | (color<<8)] });
    }

    pub fn frame(&mut self, low: [f32; 2], high: [f32; 2]) {
        let line = self.scale;
        let (low, high) = (low.map(f32::round), high.map(f32::round));
        let size = [high[0] - low[0], high[1] - low[1]];
        self.block(low, size, 28);
        self.block(low, [size[0], line], 230);
        self.block([low[0], high[1] - line], [size[0], line], 230);
        self.block(low, [line, size[1]], 230);
        self.block([high[0] - line, low[1]], [line, size[1]], 230);
    }

    fn put(&mut self, at: [f32; 2], args: std::fmt::Arguments) {
        use std::fmt::Write;
        self.line.clear();
        let _ = self.line.write_fmt(args);
        for (i, c) in self.line.bytes().enumerate() {
            if self.glyphs.len() == MAX_GLYPHS {
                return;
            }
            let c = c.to_ascii_uppercase().saturating_sub(32) as usize;
            let bits = FONT.get(c).unwrap_or(&FONT[0]).iter().rev().fold(0u64, |all, col| all << 7 | *col as u64);
            self.glyphs.push(Glyph {
                position: [at[0] + i as f32 * 6.0 * self.scale, at[1]],
                bits: [bits as u32, (bits >> 32) as u32],
            });
        }
    }
}
