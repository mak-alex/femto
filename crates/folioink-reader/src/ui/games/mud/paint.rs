use super::*;
use MudMenu as M;

impl Canvas {
    fn badge(&mut self, name: &str, x: usize, y: usize) {
        let icon = match name {
            "heart" => return self.heart(x, y),
            "dice" => return self.die(x, y, 28, 5),
            "moon" => return self.moon(x, y),
            "coin" => {
                self.ring(x, y, 13, 0);
                return self.ring(x, y, 6, 0);
            }
            "map" => Icon::Map,
            "talk" => Icon::Talk,
            "shop" => Icon::Shop,
            "bag" => Icon::Bag,
            "clock" => Icon::Clock,
            "vial" => Icon::Vial,
            "sword" => Icon::Sword,
            "shield" => Icon::Shield,
            "skull" => Icon::Skull,
            "boots" | "arrow" => Icon::Boot,
            "eye" => Icon::Eye,
            "star" => Icon::Star,
            "torch" => Icon::Candle,
            "book" => Icon::Read,
            "bell" => Icon::Bell,
            "scroll" => Icon::Book,
            _ => Icon::Compass,
        };
        self.icon(icon, x, y, 0);
    }

    fn meter(&mut self, x: usize, y: usize, width: usize, value: u16, limit: u16) {
        self.frame(x, y, width, 12, 0);
        let len = (width - 8) * usize::from(value.min(limit)) / usize::from(limit.max(1));
        self.fill(x + 4, y + 4, len, 4, 0);
    }

    fn cost(&mut self, x: usize, y: usize) {
        self.ring(x, y, 9, 0);
        self.fill(x - 1, y - 5, 2, 6, 0);
        self.fill(x - 1, y - 1, 6, 2, 0);
    }

    fn enemy_crest(&mut self, cx: usize, cy: usize) {
        // A shield with a light inset and a skull. Keep all text on paper.
        for (dy, half, ink) in [(0, 36, 0), (4, 32, 255), (8, 28, 0)] {
            for i in 0..2 * half + 12 {
                let r = if i < half + 11 {
                    half
                } else {
                    let t = i - half - 11;
                    half - t * t / half
                };
                self.fill(cx - r, cy + dy + i - 42, 2 * r + 1, 1, ink);
            }
        }
        self.icon(Icon::Skull, cx, cy - 5, 255);
        for px in [cx - 19, cx + 19] {
            self.fill(px - 2, cy - 26, 5, 5, 255);
        }
    }

    fn focus(&mut self, area: Area) {
        let Area(x, y, w, h) = area;
        self.border(Area(x + 7, y + 3, w - 14, h - 6), 9, 2);
        self.fill(x + 7, y + 13, 5, h - 26, 0);
    }
}

impl Sheet<'_> {
    fn single(
        &mut self,
        text: &str,
        area: Area,
        preferred: u32,
        bold: bool,
        center: bool,
    ) -> Result<()> {
        let font = face(bold);
        let units = text
            .chars()
            .map(|c| advance(&font, c))
            .sum::<usize>()
            .max(1);
        let size = preferred
            .min(((area.2.saturating_sub(4) * font.units_per_em() as usize) / units) as u32)
            .max(14);
        self.label(text, area, size, bold, center)
    }

    // Keep the complete version under «Подробнее» even when a long event
    // or several simultaneous consequences overflow the current room.
    fn paragraph(&mut self, text: &str, area: Area, size: usize, bold: bool) -> Result<()> {
        let Area(x, y, w, h) = area;
        let wrapped = lines(text, w, size, bold);
        let line = (h / wrapped.len().max(1)).clamp(size + 3, size + 5);
        let n = (h / line).min(wrapped.len());
        let mut top = y + (h - n * line) / 2;
        for (i, s) in wrapped.iter().take(n).enumerate() {
            let area = Area(x, top, w, line);
            if i + 1 == n && wrapped.len() > n {
                self.single(&format!("{s}…"), area, size as u32, bold, false)?;
            } else {
                self.label(s, area, size as u32, bold, false)?;
            }
            top += line;
        }
        Ok(())
    }

    fn ornament(&mut self, area: Area, icon: Icon) {
        let Area(x, y, w, h) = area;
        let (cx, cy) = (x + w / 2, y + h / 2);
        self.canvas.icon(icon, cx, cy, 0);
        self.canvas.fill(cx - 98, cy, 63, 1, 0);
        self.canvas.fill(cx + 35, cy, 63, 1, 0);
        for i in 0..7 {
            let r = i.min(6 - i);
            for at in [cx - 35, cx + 35] {
                self.canvas.fill(at - r, cy + i - 3, r * 2 + 1, 1, 0);
            }
        }
    }

    fn tag(&mut self, area: Area, text: &str, title: &str) -> Result<()> {
        let Area(x, y, w, _) = area;
        self.single(text, Area(x + 8, y + 4, w - 16, 24), 15, true, true)?;
        // Short headings use the book face, centred on the painted glyphs.
        // Long names keep the scalable interface font and an explicit width.
        if lines(title, w - 24, 30, true).len() == 1 {
            let top = y + 30;
            self.prose(title, Area(x, top, w, 38), 30)?;
            let rows =
                &mut self.canvas.pixels[top * self.canvas.width..(top + 38) * self.canvas.width];
            let span = rows
                .chunks_exact(self.canvas.width)
                .filter_map(|row| row[x..x + w].iter().rposition(|p| *p != 255))
                .max()
                .unwrap_or(0);
            let dx = (w - span) / 2;
            for row in rows.chunks_exact_mut(self.canvas.width) {
                row[x..x + w].rotate_right(dx);
            }
            Ok(())
        } else {
            self.single(title, Area(x + 2, y + 28, w - 4, 36), 26, true, true)
        }
    }

    fn command(&mut self, v: &View, b: &Button) -> Result<()> {
        let Area(x, y, w, h) = b.area;
        let mid = y + h / 2;
        self.canvas.fill(x + 18, y, w - 36, 1, 0);
        let mut right = x + w - 29;
        let mut timed = false;
        let icon = match b.action {
            Action::Choose(i) => {
                let c = &v.choices[i];
                timed = c.timed;
                if c.icon == "arrow" && !timed {
                    "return"
                } else {
                    c.icon.as_str()
                }
            }
            Action::Raise(_) => "star",
            Action::Party => "shield",
            Action::Back => "return",
            Action::Shelf => "scroll",
            Action::Advance => "continue",
            Action::Restart => "restart",
            _ => "book",
        };
        match icon {
            "return" => self.canvas.icon(Icon::Back, x + 35, mid, 0),
            "restart" => self.canvas.icon(Icon::Refresh, x + 35, mid, 0),
            "continue" => self.canvas.icon(Icon::Read, x + 35, mid, 0),
            _ => self.canvas.badge(icon, x + 35, mid),
        }
        if b.disabled {
            self.canvas.ring(right, mid - 5, 7, 0);
            self.canvas.fill(right - 9, mid - 1, 18, 13, 0);
            self.canvas.fill(right - 1, mid + 2, 3, 7, 255);
        } else if timed {
            self.canvas.cost(right, mid);
        } else {
            self.canvas.chevron(right, mid, true, 0);
        }
        right -= 17;
        let hint_width = right - x - 61;
        let stack = v.mud.as_ref().is_some_and(|m| m.tactics.is_some()) && !b.hint.is_empty();
        if let Some(chance) = b.chance {
            let cy = if stack { mid - 12 } else { mid };
            self.canvas.die(right - 58, cy, 19, 5);
            self.label(
                &format!("{chance}%"),
                Area(right - 44, cy - 12, 44, 24),
                15,
                true,
                true,
            )?;
            right -= 75;
        }
        let width = right - x - 61;
        if b.hint.is_empty() {
            self.single(&b.label, Area(x + 61, mid - 13, width, 26), 18, true, false)?;
        } else if stack && h >= 74 && lines(&b.hint, hint_width, 14, false).len() > 1 {
            self.single(&b.label, Area(x + 61, mid - 28, width, 24), 18, true, false)?;
            self.paragraph(&b.hint, Area(x + 61, mid - 5, hint_width, 38), 14, false)?;
        } else {
            self.single(&b.label, Area(x + 61, mid - 24, width, 25), 18, true, false)?;
            self.single(
                &b.hint,
                Area(x + 61, mid, if stack { hint_width } else { width }, 23),
                16,
                false,
                false,
            )?;
        }
        Ok(())
    }
}

impl Page<'_> {
    pub(in crate::ui::games) fn paint(
        &self,
        s: &mut Sheet<'_>,
        l: &Layout,
        buttons: &[Button],
        selected: usize,
    ) -> Result<()> {
        if let Some(i) = self.details {
            let lines = self.article(l);
            let n = self.article_size(l);
            let pages = lines.len().div_ceil(n).max(1);
            let page = i.min(pages - 1);
            s.label(
                &format!(
                    "{}     {} / {pages}",
                    l.local("Подробности", "Details", "Толығырақ"),
                    page + 1
                ),
                Area(20, HEAD + 7, l.w - 40, 40),
                22,
                true,
                true,
            )?;
            for (j, line) in lines.iter().skip(page * n).take(n).enumerate() {
                s.label(
                    line,
                    Area(24, HEAD + 53 + j * LINE, l.w - 48, LINE),
                    20,
                    false,
                    false,
                )?;
            }
        } else {
            let strip = buttons
                .iter()
                .find(|b| matches!(b.action, Action::Details(_)))
                .unwrap()
                .area;
            if l.wide {
                s.canvas.fill(l.w / 2, HEAD, 1, l.h - HEAD - FOOT, 0);
            }
            self.body(s, l.mud_body(strip.1))?;
            self.strip(s, l, strip)?;
        }
        s.canvas.fill(0, l.h - FOOT, l.w, 2, 0);
        for (i, b) in buttons.iter().enumerate() {
            if b.footer {
                self.footer(s, b)?;
            } else if !matches!(
                b.action,
                Action::Details(_) | Action::Actions(_) | Action::Languages
            ) {
                s.command(self.view, b)?;
            }
            if i == selected {
                s.canvas.focus(b.area);
            }
        }
        Ok(())
    }

    fn strip(&self, s: &mut Sheet<'_>, l: &Layout, area: Area) -> Result<()> {
        let Area(x, y, w, h) = area;
        let cy = y + h / 2;
        let r = x + w;
        s.canvas.fill(x + 18, y, l.w - x - 36, 2, 0);
        s.canvas.icon(Icon::Eye, x + 35, cy, 0);
        let timed = self.standard()
            && self
                .view
                .choices
                .iter()
                .skip(self.page * PER_PAGE)
                .take(PER_PAGE)
                .any(|c| c.timed && c.enabled);
        let legend = self.pages() > 1 && timed;
        let label = if legend && w < 235 {
            l.local("Текст", "Text", "Мәтін")
        } else {
            l.local("Подробнее", "Details", "Толығырақ")
        };
        let reserved = if legend { 147 } else { 66 };
        s.single(
            label,
            Area(x + 61, y + 8, w - reserved, h - 16),
            16,
            true,
            false,
        )?;
        if self.pages() > 1 {
            if legend {
                s.canvas.cost(r - 70, cy);
                s.label(
                    l.local("Ход", "Turn", "Жүріс"),
                    Area(r - 53, y + 10, 46, 22),
                    14,
                    false,
                    false,
                )?;
            }
            s.canvas.fill(r, y + 9, 1, h - 18, 0);
            if self.page > 0 {
                s.canvas.chevron(r + 36, cy, false, 0);
            }
            if self.page + 1 < self.pages() {
                s.canvas.chevron(l.w - 36, cy, true, 0);
            }
            s.label(
                &format!("{} / {}", self.page + 1, self.pages()),
                Area(r + 53, y + 9, w - 106, h - 18),
                16,
                true,
                true,
            )?;
        } else if self.hero {
            s.canvas.fill(r, y + 9, 1, h - 18, 0);
            s.single(
                l.local("Язык игры", "Game language", "Ойын тілі"),
                Area(r + 8, y + 9, w - 44, h - 18),
                16,
                true,
                true,
            )?;
            s.canvas.chevron(l.w - 28, cy, true, 0);
        } else if timed {
            s.canvas.cost(r + 33, cy);
            s.single(
                l.local("Занимает ход", "Takes a turn", "Бір жүріс кетеді"),
                Area(r + 51, y + 9, w - 65, h - 18),
                15,
                false,
                false,
            )?;
        } else {
            let label = format!("{}  {}", l.local("Ход", "Turn", "Жүріс"), self.view.turn);
            s.label(&label, Area(r + 12, y + 9, w - 24, h - 18), 16, false, true)?;
        }
        Ok(())
    }

    fn footer(&self, s: &mut Sheet<'_>, b: &Button) -> Result<()> {
        let Area(x, y, w, h) = b.area;
        let cx = x + w / 2;
        if x > 0 {
            s.canvas.fill(x, y + 12, 1, h - 24, 0);
        }
        let (icon, active) = match b.action {
            Action::Tab(menu) => {
                let icon = match menu {
                    M::Room => Icon::Compass,
                    M::Map => Icon::Map,
                    M::Bag => Icon::Bag,
                    M::Battle => Icon::Sword,
                    _ => Icon::Read,
                };
                let active = menu == self.world.menu
                    || (menu == M::Room
                        && matches!(self.world.menu, M::Travel | M::Talk | M::Trade));
                (icon, !self.hero && active)
            }
            Action::Hero => (Icon::Author, false),
            Action::Back if self.hero && self.details.is_none() => (Icon::Author, true),
            Action::Back => (Icon::Back, false),
            Action::Shelf => (Icon::Books, false),
            Action::Book => (Icon::Read, false),
            _ => {
                if let Action::Details(i) = b.action {
                    s.canvas
                        .chevron(cx, y + 21, i > self.details.unwrap_or(0), 0);
                }
                return s.single(&b.label, Area(x + 8, y + 37, w - 16, 23), 16, true, true);
            }
        };
        s.canvas.icon(icon, cx, y + 23, 0);
        s.single(&b.label, Area(x + 7, y + 40, w - 14, 23), 16, active, true)?;
        if active {
            s.canvas.fill(x + 11, y, w - 22, 5, 0);
        }
        Ok(())
    }

    fn body(&self, s: &mut Sheet<'_>, area: Area) -> Result<()> {
        let Area(x, y, w, h) = area;
        let v = self.view;
        let m = self.world;
        if self.hero {
            return self.character(s, area);
        }
        if let Some(roll) = &v.roll {
            return s.dice_roll(roll, area);
        }
        if m.menu == M::Battle
            && !v.ending
            && let Some(foe) = &m.battle
        {
            return self.combat(s, area, foe);
        }
        let language = s.language;
        let tr = |ru, en, kk| language.tr3(ru, en, kk);
        let tag = if v.ending {
            format!(
                "{}   ·   {} {}",
                tr("ФИНАЛ", "ENDING", "СОҢЫ"),
                tr("ХОД", "TURN", "ЖҮРІС"),
                v.turn
            )
        } else if m.menu == M::Room && !m.detail {
            format!(
                "{} {}   ·   {} {}/{}   ·   {} {}",
                tr("Ход", "Turn", "Жүріс"),
                v.turn,
                tr("Угроза", "Threat", "Қауіп"),
                m.threat,
                m.limit,
                tr("Молва", "Reputation", "Бедел"),
                m.reputation
            )
        } else {
            format!(
                "{}    ·    {} {}",
                m.room,
                tr("Ход", "Turn", "Жүріс"),
                v.turn
            )
        };
        s.tag(area, &tag, &v.title)?;
        if m.detail && matches!(m.menu, M::Map | M::Journal) {
            if v.text.contains('\n') && self.itinerary(s, area)? {
                return Ok(());
            }
            // The way back, the full daily routine and the event record
            // take priority over decoration in a narrow two-column pane.
            let mut size = if w < 400 { 18 } else { 20 };
            let room = h - 85;
            while size > 16 && lines(&v.text, w, size, false).len() * (size + 5) > room {
                size -= 1;
            }
            let used = lines(&v.text, w, size, false).len() * (size + 5);
            let extra = room.saturating_sub(used);
            if extra >= 115
                && m.menu == M::Journal
                && m.tactics.is_some()
                && matches!(&v.choices[..], [back] if back.icon == "arrow")
                && let Some(art) = &v.art
            {
                let art_h = (extra - 15).min(164);
                s.canvas.engraving(Area(x, y + 80, w, art_h), art);
                return s.paragraph(
                    &v.text,
                    Area(x, y + 89 + art_h, w, room - art_h - 15),
                    size,
                    false,
                );
            }
            let ornament = if extra >= 60 { extra.min(100) } else { 0 };
            if ornament > 0 {
                let icon = if m.menu == M::Map {
                    Icon::Map
                } else {
                    Icon::Read
                };
                s.ornament(Area(x, y + 74, w, ornament), icon);
            }
            return s.paragraph(
                &v.text,
                Area(x, y + 74 + ornament, w, room - ornament),
                size,
                false,
            );
        }
        if !m.detail && !v.ending {
            if m.menu == M::Journal {
                return self.journal(s, area);
            }
            if matches!(m.menu, M::Map | M::Travel) {
                return self.routes(s, area);
            }
        }
        let mut bottom = y + h - 5;
        let mut top = y + 71;
        let room = m.menu == M::Room && !m.detail;
        let context = if self.shows_goal() {
            bottom -= 42;
            let label = format!(
                "{}  ·  {}",
                tr("Цель", "Goal", "Мақсат"),
                m.objective.as_deref().unwrap_or_default()
            );
            s.canvas.fill(x, bottom, w, 1, 0);
            s.canvas.icon(Icon::Read, x + 16, bottom + 23, 0);
            s.single(
                &label,
                Area(x + 39, bottom + 7, w - 74, 31),
                17,
                true,
                false,
            )?;
            s.canvas.chevron(x + w - 15, bottom + 23, true, 0);
            None
        } else if room && !v.ending {
            if !m.nearby.is_empty() {
                Some((Icon::Author, m.nearby.join("  ·  ")))
            } else {
                m.objective.as_ref().map(|t| (Icon::Book, t.clone()))
            }
        } else {
            None
        };
        if let Some((icon, name)) = context {
            bottom -= 36;
            s.canvas.icon(icon, x + 17, bottom + 16, 0);
            s.single(&name, Area(x + 43, bottom + 3, w - 43, 27), 16, true, false)?;
        }
        let mut text_size = if h < 350 {
            17
        } else if h < 435 {
            19
        } else {
            21
        };
        let message = if (room || v.ending || self.after_action) && !v.text.contains(&m.message) {
            m.message.as_str()
        } else {
            ""
        };
        let mut note_size = 16;
        let voice = self.voice(language);
        let scene_height = |size| {
            let count = lines(&v.text, w, size, false).len();
            if size == 16 {
                count * (size + 3)
            } else {
                count * (size + 5) + 5
            }
        };
        let note_line = |size| if size == 14 { size + 3 } else { size + 5 };
        if let Some((title, thought)) = &voice {
            // A passive roll replaces the illustration for this hour. Budget
            // space for both the scene and the consequence before painting it.
            let mut voice_h = 0;
            for (body, small) in [(text_size, 16), (17, 15), (16, 14)] {
                let line = note_line(small);
                let note = lines(message, w - 17, small, true).len() * line;
                let wanted = 34 + lines(thought, w, small, false).len() * line;
                let available = (bottom - top).saturating_sub(scene_height(body) + note + 8);
                voice_h = wanted.min(available.max(34 + 2 * line));
                text_size = body;
                note_size = small;
                if available >= wanted {
                    break;
                }
            }
            s.canvas.icon(Icon::Eye, x + 16, top + 14, 0);
            s.single(title, Area(x + 40, top, w - 40, 27), 17, true, false)?;
            s.paragraph(
                thought,
                Area(x, top + 28, w, voice_h - 34),
                note_size,
                false,
            )?;
            top += voice_h;
            s.canvas.fill(x, top - 3, w, 1, 0);
        }
        let main_h = scene_height(text_size).min(143);
        if !message.is_empty() {
            let line = note_line(note_size);
            let wanted = lines(message, w - 17, note_size, true).len() * line;
            let height = wanted.min((bottom - top).saturating_sub(main_h + 8).max(3 * line));
            if height > 0 {
                bottom -= height;
                s.canvas.fill(x, bottom + 2, 4, height - 4, 0);
                s.paragraph(
                    message,
                    Area(x + 16, bottom, w - 16, height),
                    note_size,
                    true,
                )?;
                bottom -= 8;
            }
        }
        let free = if voice.is_some() {
            0
        } else {
            (bottom - top).saturating_sub(main_h + 6)
        };
        if matches!(m.menu, M::Trade | M::Bag) && free >= 85 {
            self.possessions(s, Area(x, top, w, free))?;
            top += free.min(175);
        } else if let Some(art) = v
            .art
            .as_deref()
            .filter(|_| (room || m.menu == M::Talk || v.ending) && free >= 55)
        {
            let art_h = free.min(164);
            s.canvas.engraving(Area(x, top, w, art_h), art);
            top += art_h + 4;
        } else if free >= 65 {
            let icon = match m.menu {
                M::Room if m.detail => Icon::Eye,
                M::Room => Icon::Compass,
                M::Battle => Icon::Sword,
                M::Map => Icon::Map,
                M::Travel => Icon::Boot,
                M::Journal => Icon::Read,
                M::Bag => Icon::Bag,
                M::Trade => Icon::Shop,
                M::Talk => Icon::Talk,
            };
            let icon_h = free.min(90);
            s.ornament(Area(x, top, w, icon_h), icon);
            top += icon_h;
        }
        let available = bottom - top;
        let mut size = text_size;
        let mut text_h = main_h;
        while text_h > available && size > 16 {
            size -= 1;
            text_h = scene_height(size);
        }
        if !v.text.is_empty() {
            let height = (text_h + 6).min(available);
            // BookLabel's four-line surface for a 16 px face can be smaller
            // than the layout engine's minimum 80 px viewport.
            if size == 16 {
                return s.paragraph(&v.text, Area(x, top, w, available), size, false);
            }
            s.prose(
                &v.text,
                Area(x, top + (available - height) / 2, w, height),
                size as u16,
            )?;
        }
        Ok(())
    }

    // A schedule is a series of short captions and places. Give each stop
    // its own row when it fits. Long journeys retain full-width wrapping.
    fn itinerary(&self, s: &mut Sheet<'_>, area: Area) -> Result<bool> {
        let Area(x, y, w, h) = area;
        let size = if w < 400 { 16 } else { 18 };
        let split = w * 2 / 5;
        let mut rows = Vec::new();
        let mut need = 0;
        for text in self.view.text.lines().filter(|t| !t.is_empty()) {
            let (when, where_to) = text
                .split_once(" · ")
                .filter(|(t, _)| t.chars().count() <= 14)
                .unwrap_or(("", text));
            let offset = if when.is_empty() { 0 } else { split };
            let height = (lines(where_to, w - offset, size, false).len() * (size + 5)).max(26);
            need += height;
            rows.push((when, where_to, offset, height));
        }
        let free = (h - 86).saturating_sub(need);
        if rows.is_empty() || free < 10 * rows.len() {
            return Ok(false);
        }
        let gap = (free / rows.len()).min(if w < 400 { 25 } else { 50 });
        let mut at = y + 76;
        let extra = free - gap * rows.len();
        if extra >= 48 {
            let icon = if self.world.menu == M::Map {
                Icon::Map
            } else {
                Icon::Clock
            };
            s.ornament(Area(x, at, w, extra.min(120)), icon);
            at += extra.min(120);
        }
        for (when, where_to, offset, height) in rows {
            let row_h = height + gap;
            s.canvas.fill(x, at, w, 1, 0);
            if !when.is_empty() {
                s.single(
                    when,
                    Area(x + 3, at + row_h / 2 - 12, split - 15, 24),
                    size as u32,
                    true,
                    false,
                )?;
            }
            s.paragraph(
                where_to,
                Area(x + offset, at, w - offset, row_h),
                size,
                false,
            )?;
            at += row_h;
        }
        s.canvas.fill(x, at, w, 1, 0);
        Ok(true)
    }

    fn possessions(&self, s: &mut Sheet<'_>, area: Area) -> Result<()> {
        let Area(x, y, w, h) = area;
        let m = self.world;
        let v = self.view;
        let count = v.items.iter().map(|(_, n)| usize::from(*n)).sum::<usize>();
        let stats = if m.menu == M::Trade {
            [
                (
                    Icon::Shop,
                    s.local("Монеты", "Coins", "Тиын"),
                    v.gold.to_string(),
                ),
                (
                    Icon::Star,
                    s.local("Молва", "Reputation", "Бедел"),
                    format!("{:+}", m.reputation),
                ),
                (
                    Icon::Bag,
                    s.local("Вещей", "Items", "Заттар"),
                    count.to_string(),
                ),
            ]
        } else {
            [
                (
                    Icon::Bag,
                    s.local("Вещей", "Items", "Заттар"),
                    count.to_string(),
                ),
                (
                    Icon::Sword,
                    s.local("Оружие", "Weapon", "Қару"),
                    m.weapon.clone().unwrap_or_else(|| "—".into()),
                ),
                (
                    Icon::Shield,
                    s.local("Броня", "Armor", "Сауыт"),
                    m.armor.clone().unwrap_or_else(|| "—".into()),
                ),
            ]
        };
        let height = h.min(175);
        let top = y + (height.saturating_sub(98)) / 2;
        for (i, (icon, label, value)) in stats.into_iter().enumerate() {
            let left = x + i * w / 3;
            if i > 0 {
                s.canvas.fill(left, top + 3, 1, height.min(93) - 6, 0);
            }
            s.canvas.icon(icon, left + w / 6, top + 16, 0);
            s.single(
                &value,
                Area(left + 5, top + 35, w / 3 - 10, 27),
                19,
                true,
                true,
            )?;
            s.single(
                label,
                Area(left + 5, top + 63, w / 3 - 10, 22),
                15,
                false,
                true,
            )?;
        }
        Ok(())
    }

    fn journal(&self, s: &mut Sheet<'_>, area: Area) -> Result<()> {
        let Area(x, y, w, h) = area;
        let m = self.world;
        let threat = format!(
            "{}   {} / {}",
            s.local("Угроза", "Threat", "Қауіп"),
            m.threat,
            m.limit
        );
        s.canvas.icon(Icon::Bell, x + 17, y + 97, 0);
        s.label(&threat, Area(x + 43, y + 82, w - 46, 29), 18, true, false)?;
        s.canvas.meter(x, y + 124, w, m.threat, m.limit);
        let mut top = y + 154;
        if let Some(title) = &m.objective {
            s.canvas.icon(Icon::Read, x + 17, top + 16, 0);
            s.single(title, Area(x + 43, top, w - 46, 32), 21, true, false)?;
            top += 43;
        }
        let text = m.objective_text.as_deref().unwrap_or(&self.view.text);
        let height = (y + h - top - 8).min(137);
        s.prose(text, Area(x, top, w, height), if w < 400 { 17 } else { 19 })?;
        top += height + 7;
        let free = (y + h).saturating_sub(top + 10);
        if !m.message.is_empty() && free >= 63 {
            s.canvas.fill(x, top + 6, 4, free - 12, 0);
            s.paragraph(&m.message, Area(x + 15, top, w - 15, free), 16, true)?;
        }
        Ok(())
    }

    // These links indicate adjacency only. A remembered, distant room is
    // inspectable in the list but must never be drawn as a direct exit.
    fn routes(&self, s: &mut Sheet<'_>, area: Area) -> Result<()> {
        let Area(x, y, w, h) = area;
        let v = self.view;
        let m = self.world;
        let cx = x + w / 2;
        let cy = y + (h + 20) / 2;
        let exits = v
            .choices
            .iter()
            .skip(self.page * PER_PAGE)
            .take(PER_PAGE)
            .enumerate()
            .filter(|(_, c)| c.timed);
        if exits.clone().next().is_none() {
            s.ornament(Area(x, y + 76, w, 83), Icon::Eye);
            return s.paragraph(
                s.local(
                    "Уже знакомые места. Можно осмотреть их, оставаясь здесь.",
                    "Inspect visited places without leaving this location.",
                    "Таныс жерлерді осы жерден шолуға болады.",
                ),
                Area(x, y + 159, w, h - 180),
                18,
                false,
            );
        }
        for (i, c) in exits {
            let up = i < 2;
            let Area(left, top, _, _) = landmark(area, i);
            let node = left + w / 4;
            let ny = if up { top + 43 } else { top + 21 };
            for step in 0..16 {
                let px = if node < cx {
                    node + step * (cx - node) / 16
                } else {
                    node - step * (node - cx) / 16
                };
                let py = if up {
                    ny + step * 40 / 16
                } else {
                    ny - step * 40 / 16
                };
                s.canvas.fill(px - 1, py - 1, 3, 2, 0);
            }
            if c.enabled {
                s.canvas.ring(node, ny, 6, 0);
                s.canvas.fill(node - 3, ny - 3, 7, 7, 0);
            } else {
                s.canvas.ring(node, ny - 4, 6, 0);
                s.canvas.fill(node - 8, ny - 1, 16, 10, 0);
                s.canvas.fill(node - 1, ny + 1, 3, 5, 255);
            }
            let text_y = if up { ny - 37 } else { ny + 11 };
            s.single(
                &c.label,
                Area(left + 3, text_y, w / 2 - 6, 24),
                16,
                false,
                true,
            )?;
        }
        let width = w.min(266);
        s.canvas
            .border(Area(cx - width / 2, cy - 23, width, 46), 14, 2);
        s.canvas.icon(Icon::Compass, cx - width / 2 + 28, cy, 0);
        s.single(
            &m.room,
            Area(cx - width / 2 + 50, cy - 14, width - 64, 28),
            18,
            true,
            true,
        )?;
        let top = cy + 110;
        let height = (y + h - top).saturating_sub(4);
        s.paragraph(&v.text, Area(x, top, w, height), 16, false)
    }

    fn character(&self, s: &mut Sheet<'_>, area: Area) -> Result<()> {
        let Area(x, y, w, h) = area;
        let v = self.view;
        let m = self.world;
        let language = s.language;
        let tr = |ru, en, kk| language.tr3(ru, en, kk);
        let tag = format!(
            "{}   ·   {} {}   ·   {} {:+}",
            v.role.label,
            tr("Уровень", "Level", "Деңгей"),
            v.level,
            tr("Молва", "Reputation", "Бедел"),
            m.reputation
        );
        s.tag(area, &tag, &v.name)?;
        let split = w / 2;
        for (i, (icon, name, current, limit)) in [
            (
                "heart",
                tr("Здоровье", "Health", "Денсаулық"),
                v.hp,
                v.max_hp,
            ),
            ("star", tr("Опыт", "XP", "Тәжірибе"), v.xp, 3),
        ]
        .into_iter()
        .enumerate()
        {
            let left = x + i * split;
            s.canvas.badge(icon, left + 16, y + 94);
            s.single(
                &format!("{name}  {current}/{limit}"),
                Area(left + 39, y + 80, split - 46, 28),
                17,
                true,
                false,
            )?;
            s.canvas
                .meter(left + 6, y + 116, split - 14, current, limit);
        }
        let mut at = y + 143;
        if h > 470 {
            s.prose(&v.role.story, Area(x, at + 7, w, 110), 19)?;
            at += 124;
        }
        s.canvas.fill(x, at, w, 1, 0);
        for (i, label) in v.skills.iter().enumerate() {
            let left = x + i * w / 3;
            if i > 0 {
                s.canvas.fill(left, at + 8, 1, 58, 0);
            }
            s.label(
                &format!("+{}", v.values[i]),
                Area(left + 7, at + 5, w / 3 - 14, 34),
                23,
                true,
                true,
            )?;
            s.single(
                label,
                Area(left + 5, at + 40, w / 3 - 10, 27),
                17,
                false,
                true,
            )?;
        }
        at += 75;
        s.canvas.fill(x, at, w, 1, 0);
        let slots = [
            (
                Icon::Sword,
                m.weapon
                    .as_deref()
                    .unwrap_or(tr("Без оружия", "Unarmed", "Қарусыз")),
            ),
            (
                Icon::Shield,
                m.armor
                    .as_deref()
                    .unwrap_or(tr("Без брони", "No armor", "Сауытсыз")),
            ),
        ];
        for (i, (icon, name)) in slots.into_iter().enumerate() {
            let left = x + i * split;
            s.canvas.icon(icon, left + 16, at + 33, 0);
            s.single(
                name,
                Area(left + 39, at + 14, split - 43, 36),
                16,
                true,
                false,
            )?;
        }
        at += 65;
        if let Some(party) = &m.tactics {
            s.canvas.fill(x, at, w, 1, 0);
            let mut rows = vec![party.condition.clone()];
            if !party.companions.is_empty() {
                rows.push(party.companions.join(" · "));
            } else {
                rows.push(tr("Пока вы один", "Travelling alone", "Әзірге жалғызсыз").into());
            }
            let available = y + h - at;
            if available >= 80 && !party.skills.is_empty() {
                rows.push(party.skills.join(" · "));
            }
            let step = available / rows.len();
            for (i, row) in rows.iter().enumerate() {
                s.single(
                    row,
                    Area(x + 2, at + i * step, w - 4, step),
                    16,
                    i == 0,
                    true,
                )?;
            }
            return Ok(());
        }
        let text = if v.points > 0 {
            format!(
                "{}  ·  {}",
                tr("Улучшить навык", "Improve a skill", "Дағдыны жетілдіру"),
                v.points
            )
        } else {
            tr(
                "Три очка опыта дают новый уровень",
                "Three XP grant a level",
                "Үш тәжірибе ұпайы жаңа деңгей береді",
            )
            .into()
        };
        s.single(&text, Area(x, at, w, y + h - at), 16, true, true)
    }

    fn combat(&self, s: &mut Sheet<'_>, area: Area, foe: &folioink_rpg::BattleView) -> Result<()> {
        let Area(x, y, w, h) = area;
        let v = self.view;
        let m = self.world;
        let language = s.language;
        let tr = |ru, en, kk| language.tr3(ru, en, kk);
        let tag = if let Some(t) = &m.tactics {
            format!(
                "{}  ·  {} {}  ·  {} {}",
                m.room,
                tr("Раунд", "Round", "Раунд"),
                foe.round,
                tr("Врагов", "Foes", "Жаулар"),
                t.opponents
            )
        } else {
            format!(
                "{}   ·   {} {}",
                m.room,
                tr("Раунд", "Round", "Раунд"),
                foe.round
            )
        };
        s.tag(area, &tag, &foe.name)?;
        if let Some(t) = &m.tactics {
            s.canvas.enemy_crest(x + 36, y + 109);
            let left = x + 90;
            let width = w - 90;
            s.single(
                &format!(
                    "{}  {}/{}",
                    tr("Здоровье", "Health", "Денсаулық"),
                    foe.hp,
                    foe.max_hp
                ),
                Area(left, y + 69, width, 24),
                17,
                true,
                false,
            )?;
            s.canvas.meter(left, y + 96, width, foe.hp, foe.max_hp);
            s.single(&foe.intent, Area(left, y + 117, width, 27), 17, true, false)?;
            s.canvas.fill(x, y + 158, w, 1, 0);
            let mut top = y + 163;
            for (i, line) in v.text.lines().enumerate() {
                s.single(line, Area(x, top, w, 23), 16, i == 0, false)?;
                top += 23;
            }
            if !t.companions.is_empty() {
                s.single(
                    &t.companions.join(" · "),
                    Area(x, top, w, 23),
                    16,
                    false,
                    false,
                )?;
                top += 23;
            }
            top += 3;
            let room = y + h - top - 6;
            if !m.message.is_empty() {
                let size = if lines(&m.message, w - 16, 16, true).len() * 21 > room {
                    15
                } else {
                    16
                };
                s.canvas.fill(x, top + 4, 4, room - 8, 0);
                s.paragraph(&m.message, Area(x + 15, top, w - 15, room), size, true)?;
            }
            return Ok(());
        }
        s.canvas.enemy_crest(x + 36, y + 123);
        let left = x + 88;
        s.single(
            tr("Здоровье врага", "Enemy health", "Жаудың денсаулығы"),
            Area(left, y + 75, w - 180, 28),
            17,
            true,
            false,
        )?;
        s.label(
            &format!("{} / {}", foe.hp, foe.max_hp),
            Area(x + w - 98, y + 75, 98, 28),
            17,
            true,
            true,
        )?;
        s.canvas.meter(left, y + 111, w - 88, foe.hp, foe.max_hp);
        let intent = match (foe.damage, foe.block) {
            (0, _) => "moon",
            (_, 1..) => "shield",
            _ => "sword",
        };
        s.canvas.badge(intent, left + 15, y + 151);
        s.single(
            &foe.intent,
            Area(left + 40, y + 137, w - 128, 28),
            18,
            true,
            false,
        )?;
        s.canvas.fill(x, y + 185, w, 1, 0);
        let mut at = y + 193;
        let bottom = y + h - 6;
        if !v.text.is_empty() && v.text != m.message && v.text != foe.intent {
            let story = (lines(&v.text, w, 17, false).len() * 22).min((bottom - at) / 2);
            s.paragraph(&v.text, Area(x, at, w, story), 17, false)?;
            at += story + 5;
        }
        if !m.message.is_empty() {
            let height = bottom - at;
            s.canvas.fill(x, at + 3, 4, height - 6, 0);
            s.paragraph(&m.message, Area(x + 16, at, w - 16, height), 16, true)?;
        }
        Ok(())
    }
}
