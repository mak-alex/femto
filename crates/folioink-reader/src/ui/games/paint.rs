use super::*;
use crate::{controller::CellStyle, layout::Hyphenation, state::BookTypography};

impl Canvas {
    pub(in crate::ui) fn die(&mut self, x: usize, y: usize, size: usize, value: u8) {
        self.border(
            Area(x - size / 2, y - size / 2, size, size),
            size / 5,
            (size / 16).max(2),
        );
        let mut dot = |i, j| {
            let radius = size / 13;
            let cx = x - size / 4 + i * (size / 4);
            let cy = y - size / 4 + j * (size / 4);
            for row in 0..=radius * 2 {
                let dy = row.abs_diff(radius);
                let r = (radius * radius - dy * dy).isqrt();
                self.fill(cx - r, cy - radius + row, 2 * r + 1, 1, 0);
            }
        };
        if value % 2 == 1 {
            dot(1, 1);
        }
        if value >= 2 {
            dot(0, 0);
            dot(2, 2);
        }
        if value >= 4 {
            dot(0, 2);
            dot(2, 0);
        }
        if value == 6 {
            dot(0, 1);
            dot(2, 1);
        }
    }

    pub(super) fn engraving(&mut self, area: Area, art: &[u8]) {
        let Area(x, y, width, height) = area;
        if art.len() != 54 * 164 {
            return;
        }
        let w = width.min(height * 432 / 164).min(432);
        let h = w * 164 / 432;
        let offset = (y + (height - h) / 2) * self.width + x + (width - w) / 2;
        for row in 0..h {
            let at = offset + row * self.width;
            let input = &art[(row * 164 / h) * 54..];
            for (i, pixel) in self.pixels[at..at + w].iter_mut().enumerate() {
                let col = i * 432 / w;
                if input[col / 8] & (128 >> (col % 8)) != 0 {
                    *pixel = 0;
                }
            }
        }
    }

    pub(super) fn heart(&mut self, x: usize, y: usize) {
        for (i, span) in [4, 8, 10, 11, 11, 11, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]
            .into_iter()
            .enumerate()
        {
            let gap = 3usize.saturating_sub(i);
            self.fill(x - span, y + i - 8, span * 2, 1, 0);
            self.fill(x - gap, y + i - 8, gap * 2, 1, 255);
        }
    }
}

impl Sheet<'_> {
    // Keep conditional font sizes integral across this call. Xtensa LLVM
    // otherwise emits an unsupported PC-relative table of floating constants.
    #[inline(never)]
    pub(super) fn prose(&mut self, text: &str, area: Area, size: u16) -> Result<()> {
        let Area(x, y, w, h) = area;
        if text.is_empty() {
            return Ok(());
        }
        let body = BookTypography {
            margin: 0,
            font_size: f32::from(size),
            line_height: 1.2,
            text_raster: crate::display::TextRaster {
                stroke: 0.35,
                coverage_gamma: 0.85,
                ..Default::default()
            },
            hyphenation: Hyphenation::Book,
        };
        let pixels = self.reader.render_styled_cell(
            text,
            w as u32,
            h as u32,
            self.levels,
            CellStyle::BookLabel(body, self.language.code()),
        )?;
        self.canvas.blit(x, y, &pixels, w, false);
        Ok(())
    }

    fn game_heading(&mut self, layout: &Layout, games: &Games) -> Result<()> {
        let w = layout.w;
        let cx = w / 2;
        self.canvas.icon(Icon::Back, 34, HEAD / 2, 0);
        self.canvas.icon(Icon::Read, w - 35, HEAD / 2, 0);
        if let Some(v) = games.view()
            && matches!(games.screen, Screen::World | Screen::Hero | Screen::Bag)
        {
            self.canvas.heart(cx - 145, 31);
            self.label(
                &format!("{}/{}", v.hp, v.max_hp),
                Area(cx - 126, 11, 74, 40),
                17,
                true,
                false,
            )?;
            self.canvas.ring(cx - 38, 31, 10, 0);
            self.canvas.ring(cx - 38, 31, 5, 0);
            self.label(
                &v.gold.to_string(),
                Area(cx - 20, 11, 50, 40),
                17,
                true,
                false,
            )?;
            self.canvas.fill(cx + 28, 20, 1, 23, 0);
            if let Some(m) = v.mud.as_deref() {
                let time = format!(
                    "{} {} · {:02}:00",
                    self.local("День", "Day", "Күн"),
                    m.day,
                    m.hour
                );
                self.label(&time, Area(cx + 33, 18, 140, 26), 16, true, true)?;
            } else {
                let turn = format!("{} {}", self.local("Ход", "Turn", "Жүріс"), v.turn);
                self.label(&turn, Area(cx + 45, 11, 115, 40), 17, true, true)?;
            }
        } else {
            let title = if games.trial {
                self.local("Пробная игра", "Playtest", "Сынақ ойыны")
            } else if cfg!(target_os = "espidf") && games.screen == Screen::Shelf {
                self.local("Переплёт", "Adventures", "Мұқаба")
            } else {
                self.local("Игры", "Games", "Ойындар")
            };
            self.label(title, Area(76, 5, w - 152, 54), 26, true, true)?;
        }
        self.canvas.fill(18, HEAD - 2, w - 36, 2, 0);
        Ok(())
    }

    fn adventure_card(
        &mut self,
        g: &Games,
        index: usize,
        area: Area,
        selected: bool,
    ) -> Result<()> {
        let Area(x, y, w, h) = area;
        let a = &g.entries[index];
        let art = Area(x + 24, y + 15, w - 48, 164);
        if let Some(image) = &g.covers[index % 2] {
            self.canvas.engraving(art, image);
        } else {
            self.canvas.die(x + w / 2, y + 86, 68, 5);
        }
        if let Some(tag) = crate::ui::workshop::copy_badge(&g.entries, index, self.language) {
            let badge = Area(x + 32, y + 22, 116, 34);
            self.canvas
                .fill(badge.0 - 2, badge.1 - 2, badge.2 + 4, badge.3 + 4, 255);
            self.label(&tag, badge, 16, true, true)?;
            self.canvas.border(badge, 4, 2);
        }
        let status = match a.status {
            Status::Fresh => self.local("Начать", "Start", "Бастау").to_string(),
            Status::Playing(turn) => format!("{} {}", self.local("Ход", "Turn", "Жүріс"), turn),
            Status::Finished(_) => self.local("Финал", "Finished", "Аяқталу").into(),
            Status::Damaged => self
                .local("Сбой записи", "Save error", "Жазу қатесі")
                .into(),
            Status::Invalid => self.local("Ошибка", "Error", "Қате").into(),
        };
        let width = w - 48;
        self.label(
            &a.author,
            Area(x + 24, y + 181, width - 124, 30),
            15,
            true,
            false,
        )?;
        self.label(
            &status,
            Area(x + width - 88, y + 181, 102, 30),
            15,
            true,
            true,
        )?;
        self.label(
            &a.title,
            Area(x + 24, y + 208, width - 28, 40),
            22,
            true,
            false,
        )?;
        self.canvas.chevron(x + w - 35, y + 228, true, 0);
        self.prose(
            &a.blurb,
            Area(x + 24, y + 249, width, h - 261),
            if w < 440 && h >= 341 { 15 } else { 17 },
        )?;
        if selected {
            self.canvas
                .border(Area(x + 9, y + 5, w - 18, h - 10), 12, 2);
            self.canvas.fill(x + 9, y + 22, 5, h - 44, 0);
        }
        Ok(())
    }

    fn game_button(
        &mut self,
        games: &Games,
        button: &Button,
        index: usize,
        selected: bool,
    ) -> Result<()> {
        let Area(x, y, w, h) = button.area;
        let mid = y + h / 2;
        if button.footer {
            if x != 0 {
                self.canvas.fill(x, y + 11, 1, h - 22, 0);
            }
            let icon = match button.action {
                Action::Hero => Some(Icon::Author),
                Action::Bag => Some(Icon::Bag),
                Action::Shelf => Some(Icon::Books),
                _ => None,
            };
            let shift = if let Some(icon) = icon {
                self.canvas.icon(icon, x + w / 2, mid - 12, 0);
                31
            } else {
                0
            };
            self.label(
                &button.label,
                Area(x + 9, y + 9 + shift, w - 18, h - 16 - shift),
                if w < 190 { 16 } else { 18 },
                true,
                true,
            )?;
        } else {
            self.canvas.fill(x + 20, y, w - 40, 1, 0);
            let right = x + w - 38;
            let width = if button.chance.is_some() {
                w - 174
            } else {
                w - 116
            };
            let size = if w < 460 { 16 } else { 18 };
            if button.hint.is_empty() {
                self.label(
                    &button.label,
                    Area(x + 64, mid - 18, width, 36),
                    size,
                    true,
                    false,
                )?;
            } else {
                self.label(
                    &button.label,
                    Area(x + 64, mid - 25, width, 27),
                    size,
                    true,
                    false,
                )?;
                self.label(
                    &button.hint,
                    Area(x + 64, mid + 1, width + 8, 24),
                    15,
                    false,
                    false,
                )?;
            }
            if let Some(chance) = button.chance {
                self.canvas.die(x + 38, mid, 27, 5);
                self.label(
                    &format!("{chance}%"),
                    Area(right - 75, mid - 16, 62, 32),
                    16,
                    true,
                    true,
                )?;
            } else if let Action::Choose(i) | Action::Role(i) = button.action {
                let name = if matches!(button.action, Action::Choose(_)) {
                    &games.view().unwrap().choices[i].icon
                } else {
                    &games.roles[i].icon
                };
                let cx = x + 38;
                match name.as_str() {
                    "heart" => self.canvas.heart(cx, mid),
                    "coin" => {
                        self.canvas.ring(cx, mid, 12, 0);
                        self.canvas.ring(cx, mid, 6, 0);
                    }
                    "moon" => self.canvas.moon(cx, mid),
                    name => {
                        let icon = match name {
                            "torch" => Icon::Candle,
                            "eye" => Icon::Eye,
                            "shield" => Icon::Shield,
                            "skull" => Icon::Skull,
                            "clock" => Icon::Clock,
                            "book" => Icon::Read,
                            "bell" => Icon::Bell,
                            "boots" => Icon::Boot,
                            _ => Icon::Book,
                        };
                        self.canvas.icon(icon, cx, mid, 0);
                    }
                }
            } else if matches!(button.action, Action::Advance | Action::Resume) {
                self.canvas.fill(x + 27, mid - 1, 22, 3, 0);
                self.canvas.chevron(x + 46, mid, true, 0);
            } else {
                self.canvas.border(Area(x + 24, mid - 14, 28, 28), 7, 2);
                self.label(
                    &(index + 1).to_string(),
                    Area(x + 28, mid - 11, 20, 22),
                    15,
                    true,
                    true,
                )?;
            }
            if button.disabled {
                self.canvas.ring(right, mid - 4, 6, 0);
                self.canvas.fill(right - 9, mid - 1, 18, 13, 0);
                self.canvas.fill(right - 1, mid + 2, 3, 7, 255);
            } else {
                self.canvas.chevron(right, mid, true, 0);
            }
        }
        if selected {
            self.canvas.border(Area(x + 8, y + 4, w - 16, h - 8), 10, 2);
            self.canvas.fill(x + 8, y + 15, 6, h - 30, 0);
        }
        Ok(())
    }

    pub(super) fn dice_roll(&mut self, roll: &folioink_rpg::Roll, area: Area) -> Result<()> {
        let Area(x, y, w, h) = area;
        let cx = x + w / 2;
        self.label(&roll.label, Area(x + 10, y + 7, w - 20, 28), 16, true, true)?;
        self.label(
            if roll.success {
                self.local("Успех", "Success", "Сәтті")
            } else {
                self.local("Неудача", "Failure", "Сәтсіздік")
            },
            Area(x + 4, y + 37, w - 8, 43),
            28,
            true,
            true,
        )?;
        let mid = if h < 400 { y + 135 } else { y + 206 };
        let d = if h < 400 { 57 } else { 74 };
        self.canvas.die(cx - 104, mid, d, roll.dice[0]);
        self.canvas.die(cx - 15, mid, d, roll.dice[1]);
        self.label(
            &format!("+{} = {}", roll.bonus, roll.total),
            Area(cx + 34, mid - 26, 130, 52),
            25,
            true,
            true,
        )?;
        let detail = format!(
            "{} +{}   ·   {} {}",
            roll.skill,
            roll.bonus,
            self.local("Сложность", "Target", "Қиындық"),
            roll.dc
        );
        self.label(
            &detail,
            Area(x + 9, mid + d / 2 + 8, w - 18, 36),
            17,
            true,
            true,
        )?;
        let top = mid + d / 2 + 56;
        self.prose(
            &roll.text,
            Area(x + 5, top + (y + h - top) / 2 - 57, w - 10, 114),
            if w < 400 { 17 } else { 20 },
        )
    }

    fn game_content(&mut self, g: &Games, a: Area) -> Result<()> {
        let Area(x, y, w, h) = a;
        let tr = |ru, en, kk| self.language.tr3(ru, en, kk);
        let mut art = None;
        let mut footer = String::new();
        let (heading, title, body) = if let Some(e) = &g.error {
            (
                tr("Файл игры", "Adventure file", "Ойын файлы"),
                tr("Ошибка", "Error", "Қате"),
                e.as_str(),
            )
        } else {
            match g.screen {
                #[cfg(not(target_os = "espidf"))]
                Screen::Help | Screen::Shelf => (
                    g.shelf_pattern(),
                    tr("Как добавить игру", "Add a game", "Ойын қосу жолы"),
                    if g.desktop_path.is_some() {
                        tr(
                            "Скопируйте файл .fquest в папку games в каталоге библиотеки. На главной снова выберите «Игры».",
                            "Copy a .fquest file into the games folder in your library. Return to Home and open Games again.",
                            ".fquest файлын кітапханадағы games қалтасына көшіріңіз. Басты беттен «Ойындар» тармағын қайта ашыңыз.",
                        )
                    } else {
                        tr(
                            "Укажите папку библиотеки через --library при запуске. Скопируйте файл .fquest в её папку games.",
                            "Start the simulator with --library and your library path. Copy a .fquest file into its games folder.",
                            "Іске қосқанда --library арқылы кітапхана қалтасын көрсетіңіз. .fquest файлын оның games қалтасына көшіріңіз.",
                        )
                    },
                ),
                #[cfg(target_os = "espidf")]
                Screen::Help | Screen::Shelf => (
                    tr(
                        "Игры на карте памяти",
                        "Adventures on SD",
                        "Жад картасындағы ойындар",
                    ),
                    tr("Как добавить игру", "Add a game", "Ойын қосу жолы"),
                    tr(
                        "Включите «USB-накопитель». Скопируйте файл .fquest в папку /folioink/games/ и извлеките устройство на компьютере.",
                        "Enable USB storage. Copy a .fquest file into /folioink/games/ on the card, then eject the reader.",
                        "«USB жинақтауышын» қосыңыз. .fquest файлын /folioink/games/ қалтасына көшіріп, құрылғыны компьютерден қауіпсіз ажыратыңыз.",
                    ),
                ),
                Screen::Languages => {
                    art = g.covers[g.current % 2].as_deref();
                    let book = &g.entries[g.current];
                    footer = format!(
                        "{} · {}",
                        tr("Язык устройства", "Device language", "Құрылғы тілі"),
                        g.device.native_name()
                    );
                    (
                        book.title.as_str(),
                        tr("Язык игры", "Game language", "Ойын тілі"),
                        if book.translation().is_some() {
                            tr(
                                "Здесь можно сменить язык текста и меню этой игры. Ход и броски сохранятся.",
                                "Change the story and menus for this game. Your turn and dice rolls stay the same.",
                                "Осы ойынның мәтінін және мәзір тілін өзгертіңіз. Жүріс пен сүйек нәтижесі сақталады.",
                            )
                        } else {
                            tr(
                                "У этой игры нет перевода. Изменится язык игровых меню, авторский текст останется прежним.",
                                "This game has no translation. Only the game menus will change language.",
                                "Бұл ойын аударылмаған. Мәзір тілі өзгереді, автор мәтіні сол қалпында қалады.",
                            )
                        },
                    )
                }
                Screen::Confirm(i) => (
                    g.roles[i].label.as_str(),
                    tr("Начать заново?", "Start over?", "Қайта бастайсыз ба?"),
                    tr(
                        "Текущая партия будет заменена. Сохранения других игр останутся на месте.",
                        "This will replace the current game. Other adventures will keep their saves.",
                        "Қазіргі ойын ауыстырылады. Басқа ойындардың барысы сақталады.",
                    ),
                ),
                Screen::Saved | Screen::Roles => {
                    let book = &g.entries[g.current];
                    art = g.covers[g.current % 2].as_deref();
                    footer = if g.screen == Screen::Roles {
                        tr("Выберите роль", "Choose a role", "Рөл таңдаңыз").to_owned()
                    } else {
                        match book.status {
                            Status::Playing(t) => {
                                format!(
                                    "{} {t}",
                                    tr("Сохранено  ·  Ход", "Saved  ·  Turn", "Сақталды  ·  Жүріс")
                                )
                            }
                            Status::Finished(_) => tr(
                                "Приключение завершено",
                                "Adventure complete",
                                "Шытырман аяқталды",
                            )
                            .into(),
                            Status::Damaged => tr(
                                "Сохранение недоступно",
                                "Save unavailable",
                                "Ойынды сақтау мүмкін емес",
                            )
                            .into(),
                            _ => String::new(),
                        }
                    };
                    (
                        book.author.as_str(),
                        book.title.as_str(),
                        book.blurb.as_str(),
                    )
                }
                Screen::World => {
                    let v = g.view().unwrap();
                    if let Some(roll) = &v.roll {
                        return self.dice_roll(roll, a);
                    }
                    art = v.art.as_deref().or(g.covers[g.current % 2].as_deref());
                    footer = inventory(v);
                    (v.phase.as_str(), v.title.as_str(), v.text.as_str())
                }
                Screen::Hero | Screen::Bag => return self.game_stats(g, a),
            }
        };
        let short = h < 390;
        self.label(heading, Area(x + 6, y + 5, w - 12, 29), 16, true, true)?;
        self.label(
            title,
            Area(x, y + 32, w, 46),
            if w < 400 { 22 } else { 26 },
            true,
            true,
        )?;
        let bottom = y + h - 38;
        let mut top = y + 79;
        if let Some(image) = art {
            let height = if short { h - 232 } else { 164 };
            self.canvas.engraving(Area(x, top, w, height), image);
            top += height;
        } else if h >= 390 {
            self.canvas.die(x + w / 2, top + 76, 68, 5);
            top += 152;
        }
        let lines = (bottom - top).min(120);
        self.prose(
            body,
            Area(x, (bottom + top - lines) / 2, w, lines),
            if w < 400 { 17 } else { 19 },
        )?;
        self.label(
            &footer,
            Area(x, y + h - 36, w, 31),
            if w < 400 { 14 } else { 16 },
            true,
            true,
        )
    }

    fn game_stats(&mut self, g: &Games, area: Area) -> Result<()> {
        let Area(x, y, w, h) = area;
        let v = g.view().unwrap();
        let bag = g.screen == Screen::Bag;
        let sub = format!(
            "{}   ·   {} {}",
            v.role.label,
            self.local("Уровень", "Level", "Деңгей"),
            v.level
        );
        self.label(&sub, Area(x, y + 7, w, 31), 16, true, true)?;
        self.label(
            if bag {
                self.local("Сумка", "Bag", "Сөмке")
            } else {
                &v.name
            },
            Area(x, y + 40, w, 45),
            26,
            true,
            true,
        )?;
        let body = if bag {
            self.local(
                "Предметы расходуются при выборе действия.",
                "Items are used by your choices.",
                "Әрекет таңдағанда заттар жұмсалады.",
            )
        } else {
            &v.role.story
        };
        self.prose(body, Area(x, y + 87, w, 119), if w < 400 { 17 } else { 19 })?;
        let top = y + h - 145;
        let stats = if bag {
            v.items.to_vec()
        } else {
            v.skills.iter().cloned().zip(v.values).collect()
        };
        let count = stats.len().max(1);
        self.canvas.fill(x, top, w, 1, 0);
        for (i, (label, n)) in stats.iter().enumerate() {
            let at = x + i * w / count;
            if i > 0 {
                self.canvas.fill(at, top + 11, 1, 57, 0);
            }
            self.label(
                label,
                Area(at + 3, top + 5, w / count - 6, 32),
                16,
                false,
                true,
            )?;
            self.label(
                &n.to_string(),
                Area(at + 3, top + 37, w / count - 6, 38),
                21,
                true,
                true,
            )?;
        }
        self.canvas.fill(x, top + 83, w, 1, 0);
        let status = if bag {
            format!("{}  {}", self.local("Монеты", "Coins", "Тиын"), v.gold)
        } else {
            format!(
                "{}  {}/3    ·    {}  {}",
                self.local("Опыт", "XP", "Тәжірибе"),
                v.xp,
                self.local("Очки навыков", "Skill points", "Дағды ұпайлары"),
                v.points
            )
        };
        self.label(&status, Area(x, top + 91, w, 44), 17, true, true)
    }
}

fn inventory(v: &View) -> String {
    v.items
        .iter()
        .map(|(name, n)| format!("{name} {n}"))
        .collect::<Vec<_>>()
        .join("  ·  ")
}

impl ReaderUi {
    pub(in crate::ui) fn render_games(&self, reader: &Reader, levels: u16) -> Result<Vec<u8>> {
        if !supported(reader) {
            return Err(crate::Error::Layout("game viewport too small"));
        }
        let layout = self.game_layout(reader);
        let (w, h) = (layout.w, layout.h);
        let games = self.games.as_ref().unwrap();
        let mut sheet = Sheet {
            canvas: Canvas {
                pixels: vec![255; w * h],
                width: w,
            },
            reader,
            levels,
            language: layout.language,
        };
        let buttons = games.buttons(&layout);
        sheet.game_heading(&layout, games)?;
        if let Some(page) = games.world_page() {
            page.paint(&mut sheet, &layout, &buttons, self.selected)?;
            return Ok(sheet.canvas.pixels);
        }
        if games.screen == Screen::Shelf && games.error.is_none() {
            if games.entries.is_empty() {
                let text = if self.games_root.is_none() {
                    if cfg!(target_os = "espidf") {
                        sheet.local(
                            "Вставьте карту памяти",
                            "Insert SD card",
                            "Жад картасын салыңыз",
                        )
                    } else {
                        sheet.local(
                            "Задайте папку через --library",
                            "Set the --library directory",
                            "Қалтаны --library арқылы көрсетіңіз",
                        )
                    }
                } else if cfg!(target_os = "espidf") {
                    sheet.local(
                        "На карте пока нет игр",
                        "No adventures yet",
                        "Картада әзірге ойын жоқ",
                    )
                } else {
                    sheet.local(
                        "В библиотеке пока нет игр",
                        "No games in this library yet",
                        "Кітапханада әзірге ойын жоқ",
                    )
                };
                sheet.canvas.die(w / 2, HEAD + 83, 70, 5);
                sheet.label(text, Area(24, HEAD + 144, w - 48, 44), 24, true, true)?;
                sheet.label(
                    games.shelf_pattern(),
                    Area(24, HEAD + 202, w - 48, 39),
                    18,
                    false,
                    true,
                )?;
            } else if !games.entries.len().is_multiple_of(2)
                && games.page + 1 == games.entries.len().div_ceil(2)
            {
                let Area(x, y, cw, ch) = layout.card(1);
                sheet.canvas.die(x + cw / 2, y + ch / 2 - 52, 48, 3);
                sheet.label(
                    sheet.local("Другие приключения", "More adventures", "Басқа шытырмандар"),
                    Area(x + 16, y + ch / 2 - 16, cw - 32, 36),
                    20,
                    true,
                    true,
                )?;
                sheet.label(
                    games.shelf_pattern(),
                    Area(x + 16, y + ch / 2 + 24, cw - 32, 36),
                    17,
                    false,
                    true,
                )?;
            }
        } else {
            let bottom = buttons[0].area.1;
            let story = if layout.wide {
                sheet.canvas.fill(w / 2, HEAD, 1, h - HEAD - FOOT, 0);
                Area(18, HEAD, w / 2 - 36, h - HEAD - FOOT)
            } else {
                Area(24, HEAD, w - 48, bottom - HEAD)
            };
            sheet.game_content(games, story)?;
        }
        sheet.canvas.fill(0, h - FOOT, w, 2, 0);
        for (i, b) in buttons.iter().enumerate() {
            if let Action::Open(index) = b.action {
                sheet.adventure_card(games, index, b.area, i == self.selected)?;
            } else {
                sheet.game_button(games, b, i, i == self.selected)?;
            }
        }
        Ok(sheet.canvas.pixels)
    }
}
