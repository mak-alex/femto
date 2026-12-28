use super::{CHALK, Game, MIRROR, NAME, PER_PAGE, Panel, ResultText, SALT, Scene};
use crate::graphics::{BODY, CAPTION, Canvas, TITLE, UI};

// The story is word-wrapped at glyph boundaries. Tests measure every passage
// against the actual embedded typeface, including the longest translations.
pub(super) fn lines(mut text: &str, mut put: impl FnMut(usize, &str)) -> usize {
    let mut count = 0;
    while !text.is_empty() {
        let end = BODY[0].fit(text, 432);
        let end = if end == text.len() {
            end
        } else {
            text[..end].rfind(' ').unwrap_or(end)
        };
        put(count, &text[..end]);
        count += 1;
        text = text[end..].trim_start();
    }
    count
}

fn bell(d: &mut Canvas<'_>) {
    d.rect(35, 12, 8, 7, false);
    for (y, half) in [5, 9, 11, 12, 13, 13, 13, 13, 14, 15, 17, 19]
        .iter()
        .enumerate()
    {
        d.rect(39 - half, 17 + y * 3, half * 2, 3, false);
    }
    d.rect(34, 55, 10, 4, false);
    d.rect(30, 27, 3, 11, true);
}

fn die(d: &mut Canvas<'_>, n: u8) {
    d.rect(24, 371, 34, 34, false);
    d.rect(26, 373, 30, 30, true);
    let dots = [0, 0x010, 0x101, 0x111, 0x145, 0x155, 0x16d][n as usize];
    for i in 0..9 {
        if dots & (1 << i) != 0 {
            d.rect(29 + i % 3 * 9, 376 + i / 3 * 9, 5, 5, false);
        }
    }
}

fn hints(d: &mut Canvas<'_>, lang: usize, bindings: u8, count: usize, guide: bool) {
    use crate::view::Arrows;
    let swapped = bindings & 1 != 0;
    let pages = count > usize::from(PER_PAGE);
    let arrows = match (swapped, pages) {
        (true, true) => Arrows::Pages,
        (false, _) if count > 1 => Arrows::Rows,
        _ => Arrows::Inactive,
    };
    if pages || (swapped && count > 1) {
        let side = if bindings & 4 == 0 {
            "↑ ↓"
        } else {
            "↓ ↑"
        };
        let action = if swapped {
            ["Actions", "Действия", "Әрекеттер"][lang]
        } else {
            ["Pages", "Страницы", "Беттер"][lang]
        };
        let x = (480 - CAPTION.width(side) - 14 - CAPTION.width(action)) / 2;
        d.text(x, 725, CAPTION, side, false);
        d.text(x + CAPTION.width(side) + 14, 725, CAPTION, action, false);
    }
    let select = if guide {
        ["Close", "Закрыть", "Жабу"][lang]
    } else {
        ["Select", "Выбрать", "Таңдау"][lang]
    };
    d.footer(
        lang,
        bindings,
        select,
        ["Back", "Назад", "Артқа"][lang],
        arrows,
    );
}

impl Game {
    pub(crate) fn draw(&self, d: &mut Canvas<'_>, language: usize, bindings: u8) {
        let lang = language.min(2);
        d.clear();
        bell(d);
        d.text(74, 47, TITLE, ["Viy", "Вий", "Вий"][lang], false);
        let end = matches!(
            self.scene,
            Scene::Dawn | Scene::Freed | Scene::Keeper | Scene::Lost | Scene::Fled
        );
        let chapter = match self.panel {
            Panel::Play if end => ["The end", "Конец истории", "Ойын соңы"],
            Panel::Play if self.foe > 0 => ["Battle", "Бой", "Шайқас"],
            Panel::Play => ["The third toll", "Третий звон", "Үшінші қоңырау"],
            _ => ["FolioInk • X4"; 3],
        };
        d.right(458, 43, CAPTION, chapter[lang], false);
        d.rule(70);
        d.text(22, 111, TITLE, self.title()[lang], false);
        if self.panel == Panel::Play && !end {
            d.text(23, 146, CAPTION, ["Life", "Жизнь", "Жан"][lang], false);
            for i in 0..6 {
                d.rect(100 + 19 * i, 133, 15, 13, false);
                if i >= self.life as usize {
                    d.rect(102 + 19 * i, 135, 11, 9, true);
                }
            }
            if self.foe > 0 {
                d.text(274, 146, CAPTION, ["Foe", "Враг", "Жау"][lang], false);
                for i in 0..self.foe as usize {
                    d.rect(352 + 21 * i, 133, 17, 13, false);
                }
            }
        } else if self.panel == Panel::Cover {
            d.text(
                23,
                146,
                CAPTION,
                [
                    "Inspired by Nikolai Gogol",
                    "По мотивам повести Н. Гоголя",
                    "Н. Гоголь повесінің желісімен",
                ][lang],
                false,
            );
        }
        lines(self.passage()[lang], |line, text| {
            d.text(23, 185 + 27 * line, BODY[0], text, false);
        });
        if self.panel == Panel::Play {
            if self.roll != 0 {
                die(d, self.roll);
            }
            if self.result != ResultText::Quiet {
                d.text(
                    if self.roll != 0 { 72 } else { 23 },
                    395,
                    CAPTION,
                    self.result.label()[lang],
                    false,
                );
            }
            let mut x = 23;
            for (bit, names) in [
                (NAME, ["Maria", "Мария", "Мария"]),
                (SALT, ["Salt", "Соль", "Тұз"]),
                (CHALK, ["Chalk", "Мел", "Бор"]),
                (MIRROR, ["Mirror", "Зеркало", "Айна"]),
            ] {
                if self.flags & bit != 0 {
                    d.text(x, 431, CAPTION, names[lang], false);
                    x += CAPTION.width(names[lang]) + 21;
                }
            }
        }
        let choices = self.choices();
        let current = self.selected();
        let first = current / PER_PAGE * PER_PAGE;
        d.number(416, 431, current as usize + 1, false);
        d.text(423, 431, CAPTION, "/", false);
        d.number(456, 431, choices.len(), false);
        d.rule(446);
        for (i, choice) in choices
            .iter()
            .skip(first as usize)
            .take(PER_PAGE as usize)
            .enumerate()
        {
            let y = 454 + i * 52;
            if first as usize + i == current as usize {
                d.focus(y, 48);
            }
            d.text(33, y + 32, UI, choice.label()[lang], false);
        }
        hints(d, lang, bindings, choices.len(), self.panel == Panel::Guide);
    }
}
