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

fn word(table: &[u8], i: usize) -> usize {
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
    let (mut low, mut high) = (95, CODES.len() / 2);
    while low < high {
        let mid = (low + high) / 2;
        match word(CODES, mid).cmp(&(c as usize)) {
            core::cmp::Ordering::Equal => return mid,
            core::cmp::Ordering::Less => low = mid + 1,
            core::cmp::Ordering::Greater => high = mid,
        }
    }
    b'?' as usize - 32
}

impl Font {
    fn glyph(self, c: char) -> &'static [u8] {
        &self.0[CODES.len() + word(self.0, index(c))..]
    }
    pub fn advance(self, c: char) -> usize {
        match c {
            '\u{feff}' | '\u{ad}' | '\u{200b}' | '\u{301}' => 0,
            _ => self.glyph(c)[0] as usize,
        }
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

    #[inline]
    fn pixel(&mut self, x: usize, y: usize, white: bool) {
        if x >= WIDTH || y >= HEIGHT {
            return;
        }
        let p = &mut self.0[y * (WIDTH / 8) + x / 8];
        let bit = 0x80 >> (x & 7);
        if white {
            *p |= bit;
        } else {
            *p &= !bit;
        }
    }

    pub fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, white: bool) {
        for row in y..(y + h).min(HEIGHT) {
            for col in x..(x + w).min(WIDTH) {
                self.pixel(col, row, white);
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
            let advance = font.advance(c);
            if advance == 0 {
                continue;
            }
            let glyph = font.glyph(c);
            let dx = glyph[1] as i8 as isize;
            let dy = glyph[2] as i8 as isize;
            let (w, h) = (glyph[3] as usize, glyph[4] as usize);
            for row in 0..h {
                let origin = 5 + row * w.div_ceil(8);
                for col in 0..w {
                    if glyph[origin + col / 8] & (0x80 >> (col & 7)) != 0 {
                        self.pixel(
                            (x + col).wrapping_add_signed(dx),
                            (y + row).wrapping_add_signed(dy),
                            white,
                        );
                    }
                }
            }
            x += advance;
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
        let mut raw = [b'0'; 4];
        let mut value = n;
        let mut digits = raw.len();
        while digits > 0 {
            digits -= 1;
            raw[digits] += (value % 10) as u8;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        self.right(
            right,
            y,
            CAPTION,
            core::str::from_utf8(&raw[digits..]).unwrap_or(""),
            white,
        );
    }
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
            }
        }
    }
}
