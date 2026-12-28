//! Navigation and compact, checksummed preferences for the original X4.
use crate::{Indicator, PER_SCREEN, REFRESH_INTERVALS, Reader, Screen, books};

#[derive(Copy, Clone, Default)]
pub(super) struct Recent {
    pub id: u64,
    pub percent: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Theme {
    Reading,
    Shelf,
    Classic,
}

impl Reader {
    pub(super) fn load_settings(&mut self) {
        self.stored_settings = None;
        self.language = 0;
        self.size = 1;
        self.theme = Theme::Reading;
        self.long_titles = true;
        self.cover = false;
        self.bindings = 0;
        self.priority = 0;
        self.interval = 0;
        self.fast_mode = false;
        self.indicator = Indicator::Voltage;
        self.recent = [Recent::default(); 3];
        if !self.scanned {
            return;
        }
        let mut data = [0; 57];
        let len = self.books.read_settings(&mut data);
        if data[4] > 2 || data[5] > 2 {
            return;
        }
        if len == 8 && &data[..4] == b"FIX1" && data[6] == !data[4] && data[7] == !data[5] {
            self.size = data[4] as usize;
            self.language = data[5] as usize;
            return;
        }
        if len != 56
            || &data[..4] != b"FIX2"
            || data[6] > 2
            || data[7] > 3
            || data[8] > 15
            || data[44] as usize >= crate::SECTIONS.len()
            || data[45] as usize >= REFRESH_INTERVALS.len()
            || data[46] > 2
            || data[47] > 1
            || data[48..56] != books::hash(0, &data[..48]).to_le_bytes()
        {
            return;
        }
        self.size = data[4] as usize;
        self.language = data[5] as usize;
        self.stored_settings = Some(key(&data[48..56]));
        self.theme = [Theme::Reading, Theme::Shelf, Theme::Classic][data[6] as usize];
        self.cover = data[7] & 1 != 0;
        self.long_titles = data[7] & 2 != 0;
        self.bindings = data[8];
        self.priority = data[44] as usize;
        self.interval = data[45] as usize;
        self.fast_mode = data[47] == 1;
        self.indicator =
            [Indicator::Voltage, Indicator::Language, Indicator::Hidden][data[46] as usize];
        self.selected = self.find(key(&data[9..17])).unwrap_or(0);
        for (recent, row) in self.recent.iter_mut().zip(data[17..44].as_chunks::<9>().0) {
            *recent = Recent {
                id: key(row),
                percent: row[8].min(100),
            };
        }
        self.prune();
    }

    pub(super) fn settings(&mut self) {
        let mut data = [0; 56];
        data[..4].copy_from_slice(b"FIX2");
        data[4] = self.size as u8;
        data[5] = self.language as u8;
        data[6] = self.theme as u8;
        data[7] = self.cover as u8 | (self.long_titles as u8) << 1;
        data[8] = self.bindings;
        data[44] = self.priority as u8;
        // Reserved FIX2 bytes were zero in older releases.
        data[45] = self.interval as u8;
        data[46] = self.indicator as u8;
        data[47] = self.fast_mode as u8;
        data[9..17].copy_from_slice(&self.books.file_key(self.selected).to_le_bytes());
        for (recent, row) in self.recent.iter().zip(data[17..44].as_chunks_mut::<9>().0) {
            row[..8].copy_from_slice(&recent.id.to_le_bytes());
            row[8] = recent.percent;
        }
        let checksum = books::hash(0, &data[..48]);
        // Reuse the FIX2 checksum to avoid opening/truncating the same file
        // on every standby. A failed write invalidates the previous checksum.
        if self.scanned && self.stored_settings == Some(checksum) {
            self.settings_failed = false;
            return;
        }
        data[48..].copy_from_slice(&checksum.to_le_bytes());
        self.settings_failed = !self.scanned || !self.books.save_settings(&data);
        self.stored_settings = (!self.settings_failed).then_some(checksum);
    }

    pub(super) fn find(&self, id: u64) -> Option<usize> {
        (id != 0)
            .then(|| (0..self.count()).find(|&i| self.books.file_key(i) == id))
            .flatten()
    }

    pub(super) fn prune(&mut self) {
        let mut kept = 0;
        for recent in self.recent {
            if self.find(recent.id).is_some() {
                self.recent[kept] = recent;
                kept += 1;
            }
        }
        self.recent[kept..].fill(Recent::default());
        self.home_row = self.home_row.min(self.home_books());
    }

    pub(super) fn remember(&mut self) {
        let id = self.books.file_key(self.selected);
        let slot = self.recent.iter().position(|r| r.id == id).unwrap_or(2);
        self.recent[..=slot].rotate_right(1);
        let percent = self.books.percent(self.page.start, self.page.next);
        self.recent[0] = Recent { id, percent };
    }

    pub(super) fn home_books(&self) -> usize {
        self.recent.iter().take_while(|r| r.id != 0).count().max(1)
    }

    pub(super) fn current(&self) -> usize {
        self.find(self.recent[0].id).unwrap_or(0)
    }

    pub(super) fn compact(&self) -> bool {
        self.screen == Screen::Home && self.theme == Theme::Shelf
    }

    // The compact shelf leads with the current book. The rest stay sorted.
    pub(super) fn shelf_index(&self, row: usize) -> usize {
        let first = if self.compact() { self.current() } else { 0 };
        match row {
            0 => first,
            n if n <= first => n - 1,
            n => n,
        }
    }

    pub(super) fn shelf_row(&self) -> usize {
        let first = if self.compact() { self.current() } else { 0 };
        match self.selected {
            n if n == first => 0,
            n if n < first => n + 1,
            n => n,
        }
    }

    pub(super) fn move_focus(&mut self, key: u8) {
        let forward = key == 2 || key == 4;
        if self.screen == Screen::Home && self.theme == Theme::Reading {
            if key <= 2 {
                self.home_row = step(self.home_row, self.home_books() + 1, forward);
            }
            return;
        }
        let row = self.shelf_row();
        let next = if key <= 2 {
            self.preferred = None;
            step(row, self.count(), forward)
        } else {
            let page = row / PER_SCREEN;
            let target = step(page, self.count().div_ceil(PER_SCREEN), forward);
            if target == page {
                return;
            }
            let within = *self.preferred.get_or_insert(row % PER_SCREEN);
            (target * PER_SCREEN + within).min(self.count() - 1)
        };
        self.selected = self.shelf_index(next);
    }

    // The four independent swaps are bijective. Debug shortcuts stay fixed.
    pub(super) fn mapped(&self, physical: u8) -> u8 {
        match physical {
            1..=4 => {
                let group = (physical - 1) / 2;
                let direction = (physical - 1) % 2;
                let reversed = (self.bindings >> (group + 1)) & 1;
                1 + 2 * (group ^ (self.bindings & 1)) + (direction ^ reversed)
            }
            5 | 6 if self.bindings & 8 != 0 => 11 - physical,
            _ => physical,
        }
    }
}

pub(super) fn step(row: usize, count: usize, forward: bool) -> usize {
    if forward {
        (row + 1).min(count.saturating_sub(1))
    } else {
        row.saturating_sub(1)
    }
}

fn key(row: &[u8]) -> u64 {
    let mut bytes = [0; 8];
    bytes.copy_from_slice(&row[..8]);
    u64::from_le_bytes(bytes)
}
