//! Single portrait framebuffer shared with the board. Only glyphs live in flash.
pub const WIDTH: usize = 480;
pub const HEIGHT: usize = 800;
pub const FRAME_SIZE: usize = WIDTH * HEIGHT / 8;
pub type Frame = [u8; FRAME_SIZE];

#[derive(Clone, Copy)]
pub struct Font(&'static [u8]);

pub const CAPTION: Font = Font(include_bytes!("../fonts/caption.bin"));
pub const UI: Font = Font(include_bytes!("../fonts/ui.bin"));
pub const TITLE: Font = Font(include_bytes!("../fonts/title.bin"));
pub const BODY: [Font; 3] = [
    Font(include_bytes!("../fonts/small.bin")),
    Font(include_bytes!("../fonts/medium.bin")),
    Font(include_bytes!("../fonts/large.bin")),
];
const CODES: &[u8] = include_bytes!("../fonts/codes.bin");

const fn word(table: &[u8], i: usize) -> usize {
    u16::from_le_bytes([table[2 * i], table[2 * i + 1]]) as usize
}

fn index(c: char) -> usize {
    let c = match c {
        '\t' | '\u{a0}' | '\u{2000}'..='\u{200a}' | '\u{202f}' => ' ',
        '\u{2011}' | '\u{2212}' => '-',
        _ => c,
    };
    if (' '..='~').contains(&c) {
        return c as usize - 32;
    }
    if ('А'..='я').contains(&c) {
        // This range, like printable ASCII, is contiguous in the generated
        // table. Resolve its first entry at compile time (no RAM index).
        const FIRST: usize = lookup('А' as usize);
        return FIRST + (c as usize - 'А' as usize);
    }
    lookup(c as usize)
}

const fn lookup(code: usize) -> usize {
    let (mut low, mut high) = (95, CODES.len() / 2);
    while low < high {
        let mid = (low + high) / 2;
        let value = word(CODES, mid);
        if value == code {
            return mid;
        } else if value < code {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    b'?' as usize - 32
}

impl Font {
    fn glyph(self, c: char) -> &'static [u8] {
        &self.0[CODES.len() + word(self.0, index(c))..]
    }
    fn visible_glyph(self, c: char) -> Option<&'static [u8]> {
        match c {
            '\u{feff}' | '\u{ad}' | '\u{200b}' | '\u{301}' => None,
            _ => Some(self.glyph(c)),
        }
    }
    pub fn advance(self, c: char) -> usize {
        self.visible_glyph(c).map_or(0, |g| g[0] as usize)
    }
    pub fn width(self, text: &str) -> usize {
        text.chars().map(|c| self.advance(c)).sum()
    }
    pub fn fit(self, text: &str, width: usize) -> usize {
        let mut used = 0;
        for (i, c) in text.char_indices() {
            used += self.advance(c);
            if used > width {
                return i;
            }
        }
        text.len()
    }
}

pub struct Canvas<'f>(pub &'f mut Frame);

impl Canvas<'_> {
    pub fn clear(&mut self) {
        self.0.fill(0xff);
    }

    #[inline(always)]
    fn paint(p: &mut u8, bit: u8, white: bool) {
        if white {
            *p |= bit;
        } else {
            *p &= !bit;
        }
    }

    pub fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, white: bool) {
        let right = x.saturating_add(w).min(WIDTH);
        if x >= right {
            return;
        }
        let first = x / 8;
        let last = (right - 1) / 8;
        let start_mask = 0xff >> (x & 7);
        let end_mask = 0xff << ((8 - (right & 7)) & 7);
        for row in y..y.saturating_add(h).min(HEIGHT) {
            let offset = row * (WIDTH / 8);
            if first == last {
                Self::paint(&mut self.0[offset + first], start_mask & end_mask, white);
            } else {
                Self::paint(&mut self.0[offset + first], start_mask, white);
                self.0[offset + first + 1..offset + last].fill(if white { 0xff } else { 0 });
                Self::paint(&mut self.0[offset + last], end_mask, white);
            }
        }
    }

    /// A two-pixel outline and a six-pixel left rail keep the focused
    /// text black on white. The corner insets approximate an 8 px radius.
    pub fn focus(&mut self, y: usize, h: usize) {
        const ROUND: [usize; 8] = [6, 4, 3, 2, 1, 1, 0, 0];
        for row in 0..h {
            let dy = row.min(h - 1 - row);
            let inset = ROUND.get(dy).copied().unwrap_or(0);
            let left = 12 + inset;
            let right = 468 - inset;
            if dy < 2 {
                self.rect(left, y + row, right - left, 1, false);
            } else {
                let inner = ROUND.get(dy - 1).copied().unwrap_or(0);
                self.rect(left, y + row, 6 + inner - inset, 1, false);
                self.rect(466 - inner, y + row, 2 + inner - inset, 1, false);
            }
        }
    }

    pub fn rule(&mut self, y: usize) {
        self.rect(20, y, 440, 1, false);
    }

    pub fn text(&mut self, mut x: usize, y: usize, font: Font, text: &str, white: bool) {
        for c in text.chars() {
            if x >= WIDTH {
                break;
            }
            let Some(glyph) = font.visible_glyph(c) else {
                continue;
            };
            let left = x as isize + glyph[1] as i8 as isize;
            let top = y.wrapping_add_signed(glyph[2] as i8 as isize);
            let stride = (glyph[3] as usize).div_ceil(8);
            let height = glyph[4] as usize;
            x += glyph[0] as usize;
            if stride == 0 || height == 0 {
                continue;
            }
            // One mask byte covers up to eight pixels. The final byte of
            // each row is padded with zeros, so the carry is transparent.
            let col = left >> 3;
            let shift = (left & 7) as u32;
            let rows = &glyph[5..5 + stride * height];
            for (row, src) in rows.chunks_exact(stride).enumerate() {
                let line = top.wrapping_add(row);
                if line >= HEIGHT {
                    continue;
                }
                let offset = line * (WIDTH / 8);
                let dst = &mut self.0[offset..offset + WIDTH / 8];
                let mut carry = 0;
                for (i, &byte) in src.iter().enumerate() {
                    if let Some(p) = dst.get_mut((col + i as isize) as usize) {
                        Self::paint(p, carry | (byte >> shift), white);
                    }
                    carry = ((byte as u16) << (8 - shift)) as u8;
                }
                if let Some(p) = dst.get_mut((col + stride as isize) as usize) {
                    Self::paint(p, carry, white);
                }
            }
        }
    }

    pub fn clipped(&mut self, x: usize, y: usize, font: Font, text: &str, w: usize, white: bool) {
        if font.fit(text, w) == text.len() {
            self.text(x, y, font, text, white);
        } else {
            let n = font.fit(text, w.saturating_sub(font.advance('…')));
            let prefix = text[..n].trim_end();
            self.text(x, y, font, prefix, white);
            self.text(x + font.width(prefix), y, font, "…", white);
        }
    }

    pub fn right(&mut self, x: usize, y: usize, font: Font, text: &str, white: bool) {
        self.text(x.saturating_sub(font.width(text)), y, font, text, white);
    }

    pub fn center(&mut self, y: usize, font: Font, text: &str) {
        self.text(
            WIDTH.saturating_sub(font.width(text)) / 2,
            y,
            font,
            text,
            false,
        );
    }

    pub fn bookmark(&mut self, x: usize, y: usize) {
        self.rect(x, y, 20, 19, false);
        for i in 0..9 {
            self.rect(x, y + 19 + i, 10 - i, 1, false);
            self.rect(x + 10 + i, y + 19 + i, 10 - i, 1, false);
        }
    }

    pub fn brand(&mut self, language: &str) {
        // Open book with a folded top edge.
        for i in 0..19 {
            let top = i / 4;
            for x in [20 + i, 58 - i] {
                self.rect(x, 23 + top, 1, 26, false);
                if (3..16).contains(&i) {
                    self.rect(x, 26 + top, 1, 20, true);
                }
            }
        }
        self.text(72, 48, TITLE, "FolioInk", false);
        self.right(458, 45, UI, language, false);
        self.rule(68);
    }

    pub fn number(&mut self, right: usize, y: usize, n: usize, white: bool) {
        // Also used for counts from the SD scan (up to 4096 entries).
        self.right(right, y, CAPTION, digits(n, &mut [0; 4]), white);
    }
}

pub(super) fn digits(mut value: usize, raw: &mut [u8; 4]) -> &str {
    let mut pos = raw.len();
    while pos > 0 {
        pos -= 1;
        raw[pos] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    core::str::from_utf8(&raw[pos..]).unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_faces_cover_kazakh_russian_and_english() {
        let alphabet = "ӘәҒғҚқҢңӨөҰұҮүҺһІіЁё›…";
        for c in alphabet.chars().chain('А'..='я').chain(' '..='~') {
            assert_eq!(word(CODES, index(c)), c as usize);
            for font in [CAPTION, UI, TITLE, BODY[0], BODY[1], BODY[2]] {
                let g = font.glyph(c);
                assert!(g[0] > 0 && g.len() >= 5 + (g[3] as usize).div_ceil(8) * g[4] as usize);
                if c != ' ' {
                    assert!(g[3] > 0 && g[4] > 0, "blank glyph {c}");
                }
            }
        }
    }

    #[test]
    fn packed_glyph_rows_match_clipped_pixels_at_every_bit_offset() {
        for font in [CAPTION, UI, TITLE, BODY[0], BODY[1], BODY[2]] {
            for shift in 0..8 {
                for white in [false, true] {
                    // Contrast against a striped pattern to check that padding
                    // and transparent pixels never disturb adjacent letters.
                    let mut actual = [0xaa; FRAME_SIZE];
                    let mut expected = actual;
                    for i in 0..CODES.len() / 2 {
                        let c = char::from_u32(word(CODES, i) as u32).unwrap();
                        // A grid spanning all four edges exercises negative
                        // bearings and glyphs extending past the last row.
                        let x = i % 13 * 39 + shift;
                        let y = i / 13 * 35;
                        Canvas(&mut actual).text(x, y, font, c.encode_utf8(&mut [0; 4]), white);
                        let g = font.glyph(c);
                        let w = g[3] as usize;
                        for row in 0..g[4] as usize {
                            for col in 0..w {
                                let bits = g[5 + row * w.div_ceil(8) + col / 8];
                                let px = (x + col).wrapping_add_signed(g[1] as i8 as isize);
                                let py = (y + row).wrapping_add_signed(g[2] as i8 as isize);
                                if px < WIDTH && py < HEIGHT && bits & (128 >> (col % 8)) != 0 {
                                    Canvas::paint(
                                        &mut expected[(py * WIDTH + px) / 8],
                                        128 >> (px % 8),
                                        white,
                                    );
                                }
                            }
                        }
                    }
                    assert!(actual == expected, "shift {shift}, white {white}");
                }
            }
        }
    }

    #[test]
    fn rectangles_clip_both_masks_without_bleeding_into_adjacent_rows() {
        for white in [false, true] {
            for x in 0..8 {
                for w in [0, 1, 7, 8, 9, 17, usize::MAX] {
                    let mut actual = [if white { 0 } else { 255 }; FRAME_SIZE];
                    Canvas(&mut actual).rect(x, HEIGHT - 2, w, 4, white);
                    for px in 0..WIDTH {
                        for py in HEIGHT - 3..HEIGHT {
                            let byte = actual[(py * WIDTH + px) / 8];
                            let inside = py >= HEIGHT - 2 && px >= x && px - x < w;
                            assert_eq!(byte & (128 >> (px % 8)) != 0, inside == white);
                        }
                    }
                }
            }
        }
    }
}
