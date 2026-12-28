//! One alternate text per distinct player-facing phrase, like the FQST
//! dictionary. Keep paths, not another copy of the story or translations.
use super::*;
use std::collections::HashMap;

pub(super) struct Pair {
    pub path: String,
    pub index: usize,
    pub scroll: [usize; 2],
}

pub(super) enum Step {
    Previous,
    Next,
    Gap,
}

struct Phrase {
    path: String,
    uses: usize,
    missing: bool,
}

#[derive(Default)]
pub(super) struct Catalog {
    entries: Vec<Phrase>,
    pub review: HashMap<String, String>,
    other_review: HashMap<String, String>,
    missing: usize,
}

fn phrase<'a>(d: &'a Draft, path: &str) -> &'a str {
    d.data
        .pointer(path)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

pub(super) fn limit(path: &str) -> usize {
    let (parent, key) = path.rsplit_once('/').unwrap();
    match (parent, key) {
        ("", "title") => 25,
        ("", "blurb") => 92,
        ("", "author") => 30,
        ("", "name") => 15,
        ("/skills", _) => 12,
        ("/world/living/factions", _) => 28,
        (_, "label") if path.starts_with("/roles/") => 20,
        (_, "story") => 125,
        (_, "hint") if path.starts_with("/roles/") => 32,
        (_, "hint" | "locked" | "nature") => 40,
        (_, "goal") => 80,
        (_, "name") if path.starts_with("/world/tactics/companions/") => 16,
        (_, "name") if parent.ends_with("/voice") => 24,
        (_, "title" | "name" | "label") => 28,
        _ => 150,
    }
}

// Visit only visible strings. In particular, do not translate IDs, paths,
// flags or references. These are always identifiers, even when they match
// a word from a dialogue.
fn collect<'a>(value: &'a Value, path: &mut String, f: &mut impl FnMut(&'a str, &str)) {
    use std::fmt::Write;
    let end = path.len();
    match value {
        Value::Object(o) => {
            const FIRST: [&str; 4] = ["title", "label", "name", "text"];
            for (key, v) in FIRST
                .into_iter()
                .filter_map(|k| o.get(k).map(|v| (k, v)))
                .chain(
                    o.iter()
                        .filter(|(k, _)| !FIRST.contains(&k.as_str()))
                        .map(|(k, v)| (k.as_str(), v)),
                )
            {
                let visible = path == "/world/living/factions"
                    || matches!(
                        key,
                        "title"
                            | "author"
                            | "blurb"
                            | "name"
                            | "label"
                            | "text"
                            | "hint"
                            | "story"
                            | "locked"
                            | "nature"
                            | "goal"
                            | "favour"
                            | "miss"
                    );
                if !v.is_object() && !v.is_array() && !(visible && v.is_string()) {
                    continue;
                }
                path.push('/');
                if key.contains(['/', '~']) {
                    path.push_str(&key.replace('~', "~0").replace('/', "~1"));
                } else {
                    path.push_str(key);
                }
                collect(v, path, f);
                path.truncate(end);
            }
        }
        Value::Array(a) => {
            for (i, v) in a.iter().enumerate() {
                if v.is_object() || v.is_array() || path == "/skills" {
                    write!(path, "/{i}").unwrap();
                    collect(v, path, f);
                    path.truncate(end);
                }
            }
        }
        Value::String(text) if !text.trim().is_empty() => f(text, path),
        _ => {}
    }
}

impl Catalog {
    pub fn new(d: &Draft) -> Self {
        let mut catalog = Self::default();
        catalog.refresh(d);
        catalog
    }
    pub fn refresh(&mut self, d: &Draft) {
        self.entries.clear();
        self.missing = 0;
        let mut seen = HashMap::<&str, usize>::new();
        collect(&d.data, &mut String::new(), &mut |text, path| {
            if let Some(&i) = seen.get(text) {
                self.entries[i].uses += 1;
            } else {
                seen.insert(text, self.entries.len());
                let missing = !d.words.contains_key(text);
                self.missing += usize::from(missing);
                self.entries.push(Phrase {
                    path: path.into(),
                    uses: 1,
                    missing,
                });
            }
        });
        self.other_review
            .retain(|s, _| seen.contains_key(s.as_str()));
        self.review.retain(|s, _| seen.contains_key(s.as_str()));
    }
    pub fn switch_translation(&mut self, d: &Draft) {
        std::mem::swap(&mut self.review, &mut self.other_review);
        self.refresh(d);
    }
    pub fn has_other_reviews(&self) -> bool {
        !self.other_review.is_empty()
    }
    pub fn index(&self, d: &Draft, path: &str) -> Option<usize> {
        if let Some(i) = self.entries.iter().position(|e| e.path == path) {
            return Some(i);
        }
        let key = phrase(d, path);
        self.entries.iter().position(|e| phrase(d, &e.path) == key)
    }
    pub fn set_missing(&mut self, index: usize, missing: bool) {
        let e = &mut self.entries[index];
        self.missing = self.missing - usize::from(e.missing) + usize::from(missing);
        e.missing = missing;
    }

    pub fn revise(
        &mut self,
        d: &Draft,
        path: &str,
        new: &str,
        language: Language,
        notice: &mut String,
    ) {
        let old = phrase(d, path);
        if old == new {
            return;
        }
        if !d.other_words().contains_key(new)
            && !self.other_review.contains_key(new)
            && let Some(prev) = d
                .other_words()
                .get(old)
                .or_else(|| self.other_review.get(old))
        {
            self.other_review.insert(new.into(), prev.clone());
        }
        if d.words.contains_key(new) {
            *notice = language
                .tr3(
                    "У этой фразы уже есть перевод",
                    "This phrase already has a translation",
                    "Бұл тіркес аударылған",
                )
                .into();
        } else if !self.review.contains_key(new)
            && let Some(prev) = d.words.get(old).or_else(|| self.review.get(old))
        {
            // Never mark the old translation as valid for a revised source.
            // Keep the original dictionary entry for other uses or undo.
            self.review.insert(new.into(), prev.clone());
        }
    }
}

impl Studio {
    pub(super) fn text_language(&self, translated: bool) -> Language {
        let d = self.draft.as_ref().unwrap();
        let code = if translated { d.language } else { d.original() };
        Language::ALL
            .into_iter()
            .find(|l| l.code() == code)
            .unwrap()
    }

    pub(super) fn progress(&self, language: Language) -> String {
        let n = self.catalog.entries.len();
        let count = self.catalog.missing;
        let original = self.text_language(false).code().to_uppercase();
        let dest = self.text_language(true).code().to_uppercase();
        let status = if count == 0 {
            language.tr3("Готово", "Complete", "Дайын").to_owned()
        } else {
            format!("{} {count}", language.tr3("Осталось", "Left", "Қалды"))
        };
        format!("{original} → {dest}  ·  {}/{n}  ·  {status}", n - count)
    }
    pub(super) fn review_path(&self) -> Option<String> {
        if self.catalog.review.is_empty() {
            return None;
        }
        let d = self.draft.as_ref().unwrap();
        self.catalog
            .entries
            .iter()
            .find(|e| self.catalog.review.contains_key(phrase(d, &e.path)))
            .map(|e| e.path.clone())
    }
    pub(super) fn open_pair(&mut self, path: Option<String>, selected: usize) -> Option<usize> {
        let d = self.draft.as_ref().unwrap();
        let entries = &self.catalog.entries;
        let focus = usize::from(path.is_none() || self.translated);
        let (index, path) = if let Some(path) = path {
            (self.catalog.index(d, &path)?, path)
        } else {
            let i = entries.iter().position(|e| e.missing).unwrap_or(0);
            (i, entries.get(i)?.path.clone())
        };
        self.visit(
            Page::Pair(Pair {
                path,
                index,
                scroll: [0; 2],
            }),
            selected,
        );
        Some(focus)
    }
    pub(super) fn move_pair(&mut self, step: Step) -> usize {
        let Page::Pair(pair) = &mut self.page else {
            unreachable!()
        };
        let entries = &self.catalog.entries;
        let n = entries.len();
        let i = pair.index;
        pair.index = match step {
            Step::Previous => (i + n - 1) % n,
            Step::Next => (i + 1) % n,
            Step::Gap => (1..=n)
                .map(|j| (i + j) % n)
                .find(|&j| entries[j].missing)
                .unwrap_or(i),
        };
        pair.path.clone_from(&entries[pair.index].path);
        pair.scroll = [0; 2];
        usize::from(matches!(step, Step::Gap) || self.translated)
    }
    pub(super) fn accept(&mut self) {
        let Page::Pair(pair) = &self.page else {
            unreachable!()
        };
        let d = self.draft.as_mut().unwrap();
        let key = phrase(d, &pair.path).to_owned();
        if let Some(prev) = self.catalog.review.remove(&key) {
            d.words.insert(key, prev);
            self.catalog.set_missing(pair.index, false);
            self.translated = true;
            self.dirty = true;
        }
    }

    pub(super) fn pair_rows(&self, pair: &Pair, language: Language) -> Vec<Row> {
        let t = |r, e, k| language.tr3(r, e, k);
        let d = self.draft.as_ref().unwrap();
        let source = phrase(d, &pair.path);
        let review = self.catalog.review.get(source);
        let target = d.words.get(source).or(review);
        let field = |translate| {
            Job::Field(Field {
                path: pair.path.clone(),
                limit: limit(&pair.path),
                translate,
            })
        };
        let middle = if review.is_some() {
            Row::new(
                t("Принять", "Accept", "Қабылдау"),
                "",
                Icon::Verify,
                Job::Accept,
            )
        } else if self.catalog.missing > 0 {
            Row::new(
                format!(
                    "{} · {}",
                    t("Пропуски", "Missing", "Бос орындар"),
                    self.catalog.missing
                ),
                "",
                Icon::Search,
                Job::Step(Step::Gap),
            )
        } else {
            Row::new(
                t("Готово", "Done", "Дайын"),
                "",
                Icon::Verify,
                Job::UndoExit,
            )
        };
        vec![
            Row::new(
                format!(
                    "{} · {}",
                    t("Оригинал", "Original", "Түпнұсқа"),
                    self.text_language(false).native_name()
                ),
                source,
                Icon::Edit,
                field(false),
            ),
            Row::new(
                format!(
                    "{} · {}",
                    t("Перевод", "Translation", "Аударма"),
                    self.text_language(true).native_name()
                ),
                target.map_or("", String::as_str),
                Icon::Edit,
                field(true),
            ),
            Row::new(
                t("Предыдущая", "Previous", "Алдыңғы"),
                "",
                Icon::Back,
                Job::Step(Step::Previous),
            ),
            middle,
            Row::new(
                t("Следующая", "Next", "Келесі"),
                "",
                Icon::Back,
                Job::Step(Step::Next),
            ),
        ]
    }
}

pub(super) fn buttons(w: usize, h: usize) -> [Area; 5] {
    let card = |i: usize| {
        if w > h {
            Area(14 + i * (w - 14) / 2, 114, (w - 42) / 2, h - 202)
        } else {
            Area(14, 114 + i * (h - 190) / 2, w - 28, (h - 214) / 2)
        }
    };
    let foot = |i: usize| Area(i * w / 3, h - 76, w / 3, 76);
    [card(0), card(1), foot(0), foot(1), foot(2)]
}

struct Card<'a> {
    lines: Vec<&'a str>,
    size: usize,
    per: usize,
    more: Area,
}

impl<'a> Card<'a> {
    fn new(area: Area, text: &'a str) -> Self {
        let Area(x, y, w, h) = area;
        let width = w - 40;
        // The normal single-line label truncates long fields. Wrap by glyph
        // advance first and paginate both texts independently if necessary.
        let mut size = 21;
        loop {
            let lines = crate::ui::games::wrap_game_text(text, width, size, false);
            let per = (h.saturating_sub(104) / (size + 6)).max(1);
            if lines.len() <= per || size == 17 {
                return Self {
                    lines,
                    size,
                    per,
                    more: Area(x + w - 132, y + h - 49, 128, 46),
                };
            }
            size -= 2;
        }
    }
    fn pages(&self) -> usize {
        self.lines.len().div_ceil(self.per).max(1)
    }
}

impl Studio {
    pub(super) fn turn_card(&mut self, i: usize, area: Area, x: usize, y: usize) -> bool {
        let Page::Pair(pair) = &mut self.page else {
            return false;
        };
        let d = self.draft.as_ref().unwrap();
        let source = phrase(d, &pair.path);
        let value = if i == 0 {
            source
        } else {
            d.words
                .get(source)
                .or_else(|| self.catalog.review.get(source))
                .map_or("", String::as_str)
        };
        let card = Card::new(area, value);
        if card.pages() < 2 || !card.more.contains(x, y) {
            return false;
        }
        pair.scroll[i] = (pair.scroll[i] + 1) % card.pages();
        true
    }
    pub(super) fn draw_pair(
        &self,
        sheet: &mut Sheet<'_>,
        pair: &Pair,
        rows: &[Row],
        selected: usize,
    ) -> Result<()> {
        let w = sheet.canvas.width;
        let h = sheet.canvas.pixels.len() / w;
        let buttons = buttons(w, h);
        let language = sheet.language;
        let t = |r, e, k| language.tr3(r, e, k);
        let (path, key) = pair.path.rsplit_once('/').unwrap();
        let kind = match path {
            "/skills" => t("Навык", "Skill", "Дағды"),
            "/world/living/factions" => t("Фракция", "Faction", "Топ"),
            _ => fields::title(language, key),
        };
        let entries = &self.catalog.entries;
        let uses = entries[pair.index].uses;
        let review = self.catalog.review.contains_key(&rows[0].hint);
        let total = entries.len();
        let done = total - self.catalog.missing;
        sheet.canvas.chevron(28, 31, false, 0);
        sheet.label(kind, Area(58, 4, w - 235, 54), 24, true, false)?;
        sheet.label(
            &format!("{} / {total}", pair.index + 1),
            Area(w - 178, 4, 164, 54),
            19,
            true,
            true,
        )?;
        let info = if !self.notice.is_empty() {
            self.notice.clone()
        } else if uses > 1 {
            format!(
                "{}  ×  {uses}",
                t("Общий перевод", "Shared translation", "Ортақ аударма")
            )
        } else {
            format!(
                "{}   {done} / {total}",
                t("Переведено", "Translated", "Аударылды")
            )
        };
        sheet.label(&info, Area(22, 59, w - 44, 33), 17, false, false)?;
        sheet.canvas.fill(22, 97, w - 44, 1, 0);
        sheet.canvas.fill(22, 95, (w - 44) * done / total, 5, 0);
        for (i, row) in rows.iter().enumerate() {
            let a @ Area(x, y, b, bh) = buttons[i];
            if i >= 2 {
                if i == 2 {
                    sheet.canvas.rule(y);
                }
                if i > 2 {
                    sheet.canvas.fill(x, y + 12, 1, bh - 24, 0);
                }
                if i == 3 {
                    sheet.canvas.icon(row.icon, x + b / 2, y + 23, 0);
                } else {
                    sheet.canvas.chevron(x + b / 2, y + 23, i == 4, 0);
                }
                sheet.label(&row.label, Area(x + 2, y + 39, b - 4, 30), 16, true, true)?;
                if selected == i {
                    sheet.canvas.border(Area(x + 4, y + 4, b - 8, bh - 8), 8, 2);
                }
                continue;
            }
            sheet
                .canvas
                .border(a, 12, if selected == i { 3 } else { 1 });
            sheet.label(&row.label, Area(x + 19, y + 8, b - 74, 37), 18, true, false)?;
            sheet.canvas.icon(row.icon, x + b - 31, y + 26, 0);
            sheet.canvas.fill(x + 18, y + 52, b - 36, 1, 0);
            if row.hint.is_empty() {
                sheet.canvas.icon(Icon::Add, x + b / 2, y + bh / 2 - 20, 0);
                sheet.label(
                    t("Нет перевода", "No translation", "Аударма жоқ"),
                    Area(x + 20, y + bh / 2 + 8, b - 40, 34),
                    21,
                    true,
                    true,
                )?;
                sheet.label(
                    t(
                        "Нажмите, чтобы добавить",
                        "Tap to add one",
                        "Қосу үшін басыңыз",
                    ),
                    Area(x + 20, y + bh / 2 + 46, b - 40, 31),
                    17,
                    false,
                    true,
                )?;
                continue;
            }
            let card = Card::new(a, &row.hint);
            let page = pair.scroll[i] % card.pages();
            let height = card.size + 6;
            for (j, line) in card
                .lines
                .iter()
                .skip(card.per * page)
                .take(card.per)
                .enumerate()
            {
                sheet.label(
                    line,
                    Area(x + 20, y + 64 + j * height, b - 40, height),
                    card.size as u32,
                    false,
                    false,
                )?;
            }
            if card.pages() > 1 {
                let Area(mx, my, mw, mh) = card.more;
                sheet.label(
                    &format!("{} / {}", page + 1, card.pages()),
                    Area(mx, my, mw - 23, mh),
                    16,
                    true,
                    true,
                )?;
                sheet.canvas.chevron(mx + mw - 21, my + mh / 2, true, 0);
            }
            if i == 1 && review {
                sheet.label(
                    t("Проверьте перевод", "Needs review", "Аударманы тексеріңіз"),
                    Area(x + 20, y + bh - 45, b - 145, 36),
                    16,
                    true,
                    false,
                )?;
            }
        }
        Ok(())
    }
}
