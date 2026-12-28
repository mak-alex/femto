//! Index plain text in source-byte ranges. Only a single window is decoded
//! at a time, including when a book is just one exceptionally long line.
use std::{
    borrow::Cow,
    fs::File,
    io::{Read, Seek, SeekFrom},
    ops::Range,
};

use encoding_rs::{Encoding, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1251};
use unicode_segmentation::UnicodeSegmentation;

use super::{Block, Error, Result, text_blocks};

// Even the shortest nonempty paragraphs ("x\n\n") fit the chapter block limit.
const WINDOW: usize = 32 * 1024;
const MAX_PARTS: usize = 4096;

pub(super) struct Plain {
    file: File,
    encoding: &'static Encoding,
    parts: Vec<Range<u64>>,
    language: &'static str,
}

#[derive(Default)]
struct Sample {
    letters: usize,
    russian: usize,
}

impl Sample {
    fn add(&mut self, text: &str) {
        for c in text
            .chars()
            .filter(|c| c.is_alphabetic())
            .take(4096 - self.letters)
        {
            self.letters += 1;
            self.russian += usize::from(matches!(c, 'А'..='я' | 'Ё' | 'ё'));
        }
    }

    fn language(&self) -> &'static str {
        if self.russian * 2 > self.letters {
            "ru"
        } else {
            "und"
        }
    }
}

pub(super) fn detect_language(text: &str) -> &'static str {
    let mut sample = Sample::default();
    sample.add(text);
    sample.language()
}

impl Plain {
    pub(super) fn open(mut file: File) -> Result<Self> {
        let len = file.metadata()?.len();
        if len > (WINDOW * MAX_PARTS) as u64 {
            return Err(Error::Limit("TXT size"));
        }
        file.rewind()?;
        let mut bom = [0; 3];
        let prefix = &mut bom[..len.min(3) as usize];
        file.read_exact(prefix)?;
        let (mut encoding, skip) = Encoding::for_bom(prefix).unwrap_or((UTF_8, 0));
        let mut parts = Vec::new();
        let mut sample = Sample::default();
        let mut buf = vec![0; WINDOW.min(len as usize)];
        let mut offset = skip as u64;
        let mut retained = 0;
        file.seek(SeekFrom::Start(offset))?;
        while offset < len {
            let count = WINDOW.min((len - offset) as usize);
            let last = offset + count as u64 == len;
            file.read_exact(&mut buf[retained..count])?;
            let Some(text) = decode(&buf[..count], encoding, last) else {
                // A long ASCII preface is inconclusive. Retry only BOM-less
                // input, indexing the entire file in one consistent encoding.
                if skip == 0 && encoding == UTF_8 {
                    encoding = WINDOWS_1251;
                    file.rewind()?;
                    parts.clear();
                    sample = Sample::default();
                    offset = 0;
                    retained = 0;
                    continue;
                }
                return Err(Error::Document("invalid TXT encoding".into()));
            };
            let part = if last { &text[..] } else { split_prefix(&text) };
            let consumed = if encoding == UTF_8 {
                part.len()
            } else if encoding == WINDOWS_1251 {
                part.chars().count()
            } else {
                part.encode_utf16().count() * 2
            };
            if !part.trim().is_empty() {
                if parts.len() == MAX_PARTS {
                    return Err(Error::Limit("TXT chapters"));
                }
                sample.add(part);
                parts.push(offset..offset + consumed as u64);
            }
            // The unused suffix can include an incomplete UTF-8 scalar or
            // UTF-16 surrogate pair. Keep its original bytes for the next read.
            buf.copy_within(consumed..count, 0);
            retained = count - consumed;
            offset += consumed as u64;
        }
        if parts.is_empty() {
            parts.push(0..0);
        }
        Ok(Self {
            file,
            encoding,
            parts,
            language: sample.language(),
        })
    }

    pub(super) fn weights(&self) -> Vec<u64> {
        self.parts
            .iter()
            .map(|r| (r.end - r.start).max(1))
            .collect()
    }

    pub(super) fn language(&self) -> &'static str {
        self.language
    }

    pub(super) fn chapter(&mut self, index: usize, blocks: &mut Vec<Block>) -> Result<()> {
        let part = self
            .parts
            .get(index)
            .ok_or_else(|| Error::Document("chapter out of range".into()))?;
        let mut bytes = vec![0; (part.end - part.start) as usize];
        self.file.seek(SeekFrom::Start(part.start))?;
        self.file.read_exact(&mut bytes)?;
        let text = decode(&bytes, self.encoding, true)
            .ok_or_else(|| Error::Document("invalid TXT encoding".into()))?;
        text_blocks(&text, blocks);
        Ok(())
    }
}

fn decode<'a>(bytes: &'a [u8], encoding: &'static Encoding, last: bool) -> Option<Cow<'a, str>> {
    if encoding == UTF_8 {
        return match str::from_utf8(bytes) {
            Ok(text) => Some(Cow::Borrowed(text)),
            Err(e) if !last && e.error_len().is_none() => str::from_utf8(&bytes[..e.valid_up_to()])
                .ok()
                .map(Cow::Borrowed),
            Err(_) => None,
        };
    }
    let mut input = bytes;
    if !last && (encoding == UTF_16LE || encoding == UTF_16BE) {
        let top = bytes[bytes.len() - if encoding == UTF_16LE { 1 } else { 2 }];
        if (0xD8..=0xDB).contains(&top) {
            input = &bytes[..bytes.len() - 2];
        }
    }
    encoding.decode_without_bom_handling_and_without_replacement(input)
}

fn split_prefix(text: &str) -> &str {
    // Prefer paragraph boundaries, then lines and words. Never take a tiny
    // prefix when a long paragraph follows a short title.
    let min = text.len() / 2;
    for separator in ["\r\n\r\n", "\n\n", "\n", " "] {
        if let Some(at) = text.rfind(separator)
            && at >= min
        {
            return &text[..at + separator.len()];
        }
    }
    match text.grapheme_indices(true).next_back() {
        Some((at, _)) if at >= min => &text[..at],
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn open(bytes: &[u8]) -> Result<Plain> {
        let mut file = tempfile::tempfile()?;
        file.write_all(bytes)?;
        Plain::open(file)
    }

    fn paragraphs(plain: &mut Plain, index: usize) -> Vec<String> {
        let mut blocks = Vec::new();
        plain.chapter(index, &mut blocks).unwrap();
        blocks
            .into_iter()
            .map(|b| match b {
                Block::Text(p) => p.text,
                Block::Image(_) => panic!("unexpected image"),
            })
            .collect()
    }

    #[test]
    fn small_books_keep_their_paragraphs_and_ignore_the_bom() {
        let mut book =
            open("\u{feff}Ёжик\r\nв тумане\r\n\r\n  Глава вторая.  ".as_bytes()).unwrap();
        assert_eq!(book.language(), "ru");
        assert_eq!(
            paragraphs(&mut book, 0),
            ["Ёжик\nв тумане", "Глава вторая."]
        );
        assert_eq!(
            detect_language("English с одним word and more words"),
            "und"
        );
        assert_eq!(detect_language("123"), "und");
        assert_eq!(detect_language("Съешь ещё этих мягких булок!"), "ru");
    }

    #[test]
    fn legacy_text_after_a_large_ascii_header() {
        let mut data = vec![b'\n'; WINDOW * 2];
        let body = "Привет, ёж!\n\n".repeat(5000);
        let (bytes, _, errors) = WINDOWS_1251.encode(&body);
        assert!(!errors);
        data.extend_from_slice(&bytes);
        let mut book = open(&data).unwrap();
        assert_eq!(book.language(), "ru");
        let all: Vec<_> = (0..book.parts.len())
            .flat_map(|i| paragraphs(&mut book, i))
            .collect();
        assert_eq!(all.len(), 5000);
        assert!(all.iter().all(|p| p == "Привет, ёж!"));
    }

    #[test]
    fn utf16_byte_orders_keep_surrogate_pairs_across_windows() {
        let text = "Ж".repeat(WINDOW / 2 - 1) + "🌲ёж";
        for little in [true, false] {
            let bytes: Vec<_> = "\u{feff}"
                .encode_utf16()
                .chain(text.encode_utf16())
                .flat_map(|u| {
                    if little {
                        u.to_le_bytes()
                    } else {
                        u.to_be_bytes()
                    }
                })
                .collect();
            let mut book = open(&bytes).unwrap();
            assert_eq!(book.language(), "ru");
            assert_eq!(book.parts.len(), 2);
            let last = paragraphs(&mut book, 1);
            assert_eq!(paragraphs(&mut book, 0).concat() + &last.concat(), text);
        }
        assert!(open(&[0xFF, 0xFE, 0x34]).is_err());
        assert!(open(&[0xEF, 0xBB, 0xBF, 0xC0]).is_err());
    }

    #[test]
    fn giant_line_is_seekable_and_never_splits_a_scalar() {
        let text = "Ёж🌳—".repeat(120_000);
        let mut book = open(text.as_bytes()).unwrap();
        assert!(book.parts.len() > 32);
        assert_eq!(book.weights().iter().sum::<u64>(), text.len() as u64);
        assert!(book.weights().iter().all(|&n| n > 0 && n <= WINDOW as u64));
        for i in (0..book.parts.len()).rev() {
            let r = book.parts[i].clone();
            assert_eq!(
                paragraphs(&mut book, i),
                [&text[r.start as usize..r.end as usize]]
            );
        }
        assert!(book.chapter(book.parts.len(), &mut vec![]).is_err());
    }

    #[test]
    fn blank_windows_do_not_create_empty_intermediate_chapters() {
        let text = "начало".to_owned() + &"\r\n".repeat(WINDOW * 3) + "конец";
        let mut book = open(text.as_bytes()).unwrap();
        assert_eq!(book.parts.len(), 2);
        assert_eq!(paragraphs(&mut book, 0), ["начало"]);
        assert_eq!(paragraphs(&mut book, 1), ["конец"]);
        for data in [&[][..], &vec![b'\n'; WINDOW * 3]] {
            let mut empty = open(data).unwrap();
            assert_eq!(empty.weights(), [1]);
            assert!(paragraphs(&mut empty, 0).is_empty());
        }
    }
}
