//! Free exploration and timed choices use the engine's single command list.
//! Focus, touch and paint always see the same slice, even after a rotation.
use super::*;
use folioink_rpg::MudView;
use rustybuzz::ttf_parser::Face;

mod paint;
#[cfg(test)]
mod tests;

pub(super) const PER_PAGE: usize = 4;
const STRIP: usize = 43;
const LINE: usize = 26;

/// A long list can start with a whole page of locked choices (for example
/// after a night watch). Start at the first usable action, preserving order.
pub(super) fn initial_page(view: &View) -> usize {
    // A list of talents is useful even when there's no point to spend.
    if view
        .mud
        .as_ref()
        .is_some_and(|m| m.tactics.is_some() && m.detail && m.menu == MudMenu::Journal)
    {
        return 0;
    }
    if view.mud.is_some() && !view.ending && view.roll.is_none() {
        view.choices.iter().position(|c| c.enabled).unwrap_or(0) / PER_PAGE
    } else {
        0
    }
}

impl Layout {
    fn mud_body(&self, strip: usize) -> Area {
        if self.wide {
            Area(19, HEAD, self.w / 2 - 38, self.h - FOOT - HEAD)
        } else {
            Area(22, HEAD, self.w - 44, strip - HEAD)
        }
    }
}

/// The label, marker and corresponding row are one command. A disabled
/// route cannot be entered by touching a different part of the diagram.
fn landmark(Area(x, y, w, h): Area, index: usize) -> Area {
    let cy = y + (h + 20) / 2;
    let left = x + index % 2 * (w / 2);
    Area(left, if index < 2 { cy - 109 } else { cy + 45 }, w / 2, 64)
}

pub(super) struct Page<'a> {
    view: &'a View,
    world: &'a MudView,
    hero: bool,
    page: usize,
    details: Option<usize>,
    after_action: bool,
}

impl Games {
    pub(super) fn world_page(&self) -> Option<Page<'_>> {
        if self.error.is_some() || !matches!(self.screen, Screen::Hero | Screen::World) {
            return None;
        }
        let view = self.view()?;
        Some(Page {
            view,
            world: view.mud.as_deref()?,
            hero: self.screen == Screen::Hero,
            page: self.action_page,
            details: self.details,
            after_action: self.after_action,
        })
    }
}

fn face(bold: bool) -> Face<'static> {
    let data: &[u8] = if bold {
        include_bytes!("../../../fonts/DejaVuSansUI-Bold.ttf")
    } else {
        include_bytes!("../../../fonts/DejaVuSansUI-Regular.ttf")
    };
    Face::parse(data, 0).expect("built-in UI font")
}

fn advance(face: &Face<'_>, c: char) -> usize {
    face.glyph_index(c)
        .and_then(|g| face.glyph_hor_advance(g))
        .unwrap_or(face.units_per_em()) as usize
}

// Measure the same face as Sheet::label. Preserve explicit paragraph breaks
// and split long, unspaced names without skipping any part of the message.
pub(in crate::ui) fn lines(text: &str, width: usize, size: usize, bold: bool) -> Vec<&str> {
    let font = face(bold);
    let width = width.saturating_sub(6) * font.units_per_em() as usize / size;
    let mut out = vec![];
    for mut part in text.lines().map(str::trim) {
        while !part.is_empty() {
            let mut split = 0;
            let mut used = 0;
            let mut end = part.len();
            for (at, c) in part.char_indices() {
                used += advance(&font, c);
                if used > width && at > 0 {
                    end = if split > 0 { split } else { at };
                    break;
                }
                if c.is_whitespace() {
                    split = at;
                }
            }
            out.push(part[..end].trim_end());
            part = part[end..].trim_start();
        }
    }
    out
}

impl Page<'_> {
    fn voice(&self, language: Language) -> Option<(String, &str)> {
        if self.view.ending || !matches!(self.world.menu, MudMenu::Room | MudMenu::Talk) {
            return None;
        }
        let v = self.world.voice.as_ref()?;
        let outcome = if v.score >= v.dc {
            language.tr3("успех", "success", "сәтті")
        } else {
            language.tr3("провал", "failure", "сәтсіз")
        };
        Some((
            format!("{}   ·   {}/{}   ·   {outcome}", v.name, v.score, v.dc),
            &v.text,
        ))
    }

    fn standard(&self) -> bool {
        !self.hero && !self.view.ending && self.view.roll.is_none()
    }

    fn shows_goal(&self) -> bool {
        self.standard()
            && self.world.menu == MudMenu::Room
            && !self.world.detail
            && self.world.tactics.is_some()
            && self.world.objective.is_some()
    }

    fn pages(&self) -> usize {
        if self.standard() {
            self.view.choices.len().div_ceil(PER_PAGE).max(1)
        } else {
            1
        }
    }

    pub(super) fn first_enabled(&self) -> usize {
        if self.details.is_none() && self.standard() {
            self.view
                .choices
                .iter()
                .skip(self.page * PER_PAGE)
                .take(PER_PAGE)
                .position(|c| c.enabled)
                .unwrap_or(0)
        } else {
            0
        }
    }

    fn article(&self, l: &Layout) -> Vec<String> {
        let m = self.world;
        let v = self.view;
        let tr = |ru, en, kk| l.local(ru, en, kk);
        let mut parts = vec![];
        if let Some(roll) = &v.roll {
            parts.push(roll.label.clone());
            parts.push(roll.text.clone());
        } else if self.hero {
            parts.push(v.role.story.clone());
            if let Some(party) = &m.tactics {
                parts.push(party.condition.clone());
                parts.extend(party.companions.iter().cloned());
                parts.extend(party.skills.iter().cloned());
            }
        } else {
            if let Some((title, text)) = self.voice(l.language) {
                parts.push(title);
                parts.push(text.to_owned());
            }
            parts.push(v.text.clone());
            if let Some(enemy) = &m.battle {
                parts.push(enemy.intent.clone());
            }
            if !m.nearby.is_empty() {
                parts.push(format!(
                    "{}  ·  {}",
                    tr("Рядом", "Nearby", "Жақын"),
                    m.nearby.join(", ")
                ));
            }
            if let Some(goal) = &m.objective {
                parts.push(format!("{}  ·  {goal}", tr("Цель", "Goal", "Мақсат")));
                if let Some(text) = &m.objective_text
                    && *text != v.text
                {
                    parts.push(text.clone());
                }
            }
        }
        if v.roll.is_none() {
            if !m.message.is_empty() {
                parts.push(m.message.clone());
            }
            for entry in &m.log {
                if entry != &m.message {
                    parts.push(entry.clone());
                }
            }
            if !v.ending && !self.hero {
                for c in v.choices.iter().skip(self.page * PER_PAGE).take(PER_PAGE) {
                    let cost = if !c.enabled {
                        tr("Закрыто", "Locked", "Жабық")
                    } else if c.timed {
                        tr("Ход", "Turn", "Жүріс")
                    } else {
                        tr("Без хода", "Free", "Жүріссіз")
                    };
                    let mut row = format!("{cost}  ·  {}", c.label);
                    if !c.hint.is_empty() {
                        row.push_str("  —  ");
                        row.push_str(&c.hint);
                    }
                    parts.push(row);
                }
            }
        }
        let mut result = vec![];
        for part in parts.into_iter().filter(|p| !p.is_empty()) {
            if !result.is_empty() {
                result.push(String::new());
            }
            result.extend(
                lines(&part, l.w - 48, 20, false)
                    .into_iter()
                    .map(str::to_owned),
            );
        }
        result
    }

    fn article_size(&self, l: &Layout) -> usize {
        (l.h - HEAD - FOOT - 64) / LINE
    }

    fn article_pages(&self, l: &Layout) -> usize {
        self.article(l).len().div_ceil(self.article_size(l)).max(1)
    }

    pub(super) fn swipe(&self, l: &Layout, next: bool) -> Option<Action> {
        let step = if next { 1 } else { -1 };
        if let Some(page) = self.details {
            let count = self.article_pages(l);
            let current = page.min(count - 1);
            Some(Action::Details(
                current.saturating_add_signed(step).min(count - 1),
            ))
        } else if self.pages() > 1 {
            Some(Action::Actions(
                self.page.saturating_add_signed(step).min(self.pages() - 1),
            ))
        } else {
            None
        }
    }

    pub(super) fn buttons(&self, l: &Layout) -> Vec<Button> {
        use Action::*;
        use MudMenu as M;
        let tr = |ru, en, kk| l.local(ru, en, kk);
        let mut rows = Vec::with_capacity(12);
        let v = self.view;
        let back = (tr("Назад", "Back", "Артқа"), Back);
        let shelf = (tr("К играм", "Games", "Ойындарға"), Shelf);
        if let Some(i) = self.details {
            let pages = self.article_pages(l);
            let page = i.min(pages - 1);
            let mut links = vec![back];
            if page > 0 {
                links.push((tr("Раньше", "Previous", "Бұрынғы"), Details(page - 1)));
            }
            if page + 1 < pages {
                links.push((tr("Дальше", "Next", "Әрі қарай"), Details(page + 1)));
            }
            l.footer(&mut rows, &links);
            return rows;
        }
        if self.hero {
            if v.points > 0 {
                for (i, skill) in v.skills.iter().enumerate() {
                    rows.push(Button::new(
                        &format!("{}  +{} → +{}", skill, v.values[i], v.values[i] + 1),
                        Raise(i),
                    ));
                }
            }
            if let Some(party) = &self.world.tactics
                && self.world.battle.is_none()
            {
                let hint = format!(
                    "{} · {}   /   {} · {}",
                    tr("Спутники", "Companions", "Серіктер"),
                    party.companions.len(),
                    tr("Очки навыков", "Skill points", "Дағды ұпайлары"),
                    party.points
                );
                rows.push(
                    Button::new(
                        tr("Отряд и навыки", "Party and skills", "Жасақ пен дағдылар"),
                        Party,
                    )
                    .hint(&hint),
                );
            }
            if rows.len() < PER_PAGE {
                rows.push(Button::new(tr("Вернуться", "Return", "Оралу"), Back));
            }
        } else if v.roll.is_some() {
            rows.push(Button::new(
                tr("Продолжить", "Continue", "Жалғастыру"),
                Advance,
            ));
        } else if v.ending {
            rows.push(Button::new(shelf.0, Shelf));
            rows.push(Button::new(
                tr("Новая партия", "New game", "Жаңа ойын"),
                Restart,
            ));
        } else {
            for (i, c) in v
                .choices
                .iter()
                .enumerate()
                .skip(self.page * PER_PAGE)
                .take(PER_PAGE)
            {
                let mut row = Button::new(&c.label, Choose(i)).hint(&c.hint);
                row.chance = c.chance;
                row.disabled = !c.enabled;
                rows.push(row);
            }
            if rows.is_empty() {
                rows.push(Button::new(back.0, Back));
            }
        }
        let bottom = l.h - FOOT;
        let x = if l.wide { l.w / 2 } else { 0 };
        let top = if l.wide {
            HEAD + STRIP
        } else {
            bottom - rows.len() * 62
        };
        let n = rows.len();
        let slack = (bottom - top).saturating_sub(n * 90) / 2;
        let edge = |i| top + slack + (bottom - top - 2 * slack) * i / n;
        for (i, b) in rows.iter_mut().enumerate() {
            b.area = Area(x, edge(i), l.w - x, edge(i + 1) - edge(i));
        }
        let pages = self.pages();
        let strip = top - STRIP;
        if self.standard() && !self.world.detail && matches!(self.world.menu, M::Map | M::Travel) {
            for (slot, row) in rows.iter_mut().enumerate() {
                if let Choose(i) = row.action
                    && self.view.choices[i].timed
                {
                    row.landmark = Some(landmark(l.mud_body(strip), slot));
                }
            }
        }
        let mid = x + (l.w - x) / 2;
        let mut detail = Button::new(tr("Подробнее", "Details", "Толығырақ"), Details(0));
        detail.area = Area(x, strip, mid - x, STRIP);
        rows.push(detail);
        // Always available, including when skill upgrades fill all four rows.
        if self.hero {
            let mut language =
                Button::new(tr("Язык игры", "Game language", "Ойын тілі"), Languages);
            language.area = Area(mid, strip, l.w - mid, STRIP);
            rows.push(language);
        }
        if pages > 1 {
            for (i, (label, page)) in [
                (
                    tr("Раньше", "Previous", "Бұрынғы"),
                    self.page.checked_sub(1),
                ),
                (
                    tr("Дальше", "Next", "Әрі қарай"),
                    (self.page + 1 < pages).then_some(self.page + 1),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                if let Some(page) = page {
                    let mut b = Button::new(label, Actions(page));
                    let w = (l.w - mid) / 2;
                    b.area = Area(mid + i * w, strip, w, STRIP);
                    rows.push(b);
                }
            }
        }
        if v.roll.is_some() || v.ending {
            l.footer(
                &mut rows,
                &[
                    if v.ending { back } else { shelf },
                    (tr("В книгу", "Read", "Кітапқа"), Book),
                ],
            );
        } else {
            let hero = if v.points > 0 || self.world.tactics.as_ref().is_some_and(|p| p.points > 0)
            {
                tr("Герой +", "Hero +", "Кейіпкер +")
            } else {
                tr("Герой", "Hero", "Кейіпкер")
            };
            let hero = (hero, if self.hero { Back } else { Hero });
            let bag = (tr("Сумка", "Bag", "Сөмке"), Tab(M::Bag));
            if self.world.battle.is_some() {
                l.footer(
                    &mut rows,
                    &[(tr("Бой", "Battle", "Шайқас"), Tab(M::Battle)), bag, hero],
                );
            } else {
                l.footer(
                    &mut rows,
                    &[
                        (tr("Мир", "World", "Әлем"), Tab(M::Room)),
                        (tr("Карта", "Map", "Карта"), Tab(M::Map)),
                        (tr("Журнал", "Journal", "Күнделік"), Tab(M::Journal)),
                        bag,
                        hero,
                    ],
                );
                if self.shows_goal()
                    && let Some(journal) = rows.iter_mut().find(|b| b.action == Tab(M::Journal))
                {
                    let Area(x, y, w, h) = l.mud_body(strip);
                    journal.landmark = Some(Area(x, y + h - 47, w, 47));
                }
            }
        }
        rows
    }
}
