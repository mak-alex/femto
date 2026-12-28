//! The renderer, touch hit tests and wheel navigation share each key's bounds
//! and command. The only content above the keyboard is the active field.
use super::{
    Canvas, Command, DeviceRowKind, Effect, Language, Panel, Reader, ReaderUi, Result,
    home::{Area, Sheet},
};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy)]
pub(super) enum Action {
    Shift,
    Symbols,
    Language,
    Reveal,
    Clear,
    Cursor(bool, bool),
    Insert(&'static str),
}

#[derive(Default)]
pub(super) struct State {
    language: Language,
    symbols: bool,
    upper: bool,
    pub(super) reveal: bool,
    pub(super) foliowake: bool,
}

impl State {
    pub(super) fn new(language: Language) -> Self {
        Self {
            language,
            ..Self::default()
        }
    }
}

pub(super) struct Key {
    pub(super) command: Command,
    pub(super) label: String,
    area: Area,
}

struct Grid {
    width: usize,
    height: usize,
    top: usize,
    header: usize,
    tools: usize,
}

impl Grid {
    fn new(reader: &Reader) -> Self {
        let layout = reader.state.layout;
        let (width, height) = (layout.width as usize, layout.height as usize);
        let top = (height * 2 / 5).max(height.saturating_sub(420));
        Self {
            width,
            height,
            top,
            header: (top / 5).clamp(44, 72),
            tools: (top / 4).min(68),
        }
    }

    fn input(&self) -> Area {
        Area(
            0,
            self.header,
            self.width,
            self.top - self.tools - self.header,
        )
    }

    // Weighted horizontal divisions let Shift, Delete and Space use the
    // extra room on shorter rows without leaving gaps in their hit targets.
    fn row(
        &self,
        keys: &mut Vec<Key>,
        row: usize,
        inset: usize,
        entries: Vec<(String, Command, usize)>,
    ) {
        let y = |i| self.top + (self.height - self.top) * i / 5;
        let (top, bottom) = if row == 5 {
            (self.top - self.tools, self.top - 6)
        } else {
            (y(row), y(row + 1))
        };
        let sum: usize = entries.iter().map(|(_, _, w)| w).sum();
        let edge = |weight| inset + (self.width - 2 * inset) * weight / sum;
        let mut n = 0;
        for (label, command, weight) in entries {
            let x = edge(n);
            n += weight;
            keys.push(Key {
                label,
                command,
                area: Area(x, top, edge(n) - x, bottom - top),
            });
        }
    }
}

impl ReaderUi {
    fn secret(&self) -> bool {
        matches!(self.panel, Some(Panel::DeviceText(i)) if matches!(self.device_rows[i].kind, DeviceRowKind::Text { secret: true, .. }))
    }

    pub(super) fn key_action(&mut self, action: Action) -> Effect {
        let state = &mut self.keyboard;
        match action {
            Action::Shift => state.upper = !state.upper,
            Action::Language => {
                state.language = match state.language {
                    Language::English => Language::Russian,
                    Language::Russian => Language::English,
                };
                state.symbols = false;
                state.upper = false;
            }
            Action::Symbols => {
                state.symbols = !state.symbols;
                state.upper = false;
            }
            Action::Reveal => state.reveal = !state.reveal,
            Action::Clear => {
                self.edit_query().clear();
                if self.panel == Some(Panel::WorkshopText) {
                    self.workshop.as_mut().unwrap().move_caret(false, true);
                }
            }
            Action::Cursor(forward, jump) => {
                self.workshop.as_mut().unwrap().move_caret(forward, jump);
                return Effect::Redraw;
            }
            Action::Insert(value) => {
                let limit = self.text_limit();
                let query = self.edit_query();
                if value.ends_with("://") {
                    let end = query
                        .strip_prefix("https://")
                        .map(|_| 8)
                        .or_else(|| query.strip_prefix("http://").map(|_| 7))
                        .unwrap_or(0);
                    if query.len() - end + value.len() <= limit {
                        query.replace_range(..end, value);
                    }
                } else if query.len() + value.len() <= limit {
                    query.push_str(value);
                }
            }
        }
        Effect::Redraw
    }

    pub(super) fn key_character(&mut self, c: char) -> Effect {
        let result = self.type_char(c);
        if c.is_uppercase() && result == Effect::Redraw {
            self.keyboard.upper = false;
        }
        result
    }

    pub(super) fn keys(&self, reader: &Reader) -> Vec<Key> {
        let grid = Grid::new(reader);
        let mut keys = Vec::with_capacity(56);
        let labels = self.language.labels();
        let ru = self.keyboard.language == Language::Russian;
        let url = self.panel == Some(Panel::CatalogUrl);
        let action = |name: &str, key, w| (name.to_owned(), Command::Key(key), w);
        let letter = |c: char| (c.to_string(), Command::Character(c), 10);
        let letters = |text: &str| text.chars().map(letter).collect::<Vec<_>>();
        let rows = if self.keyboard.symbols {
            ["!@#$%&*()-", "_=+[]{}<>?", ".,:;/\\|~^\"", "'`äöüé"]
        } else if ru {
            ["1234567890", "йцукенгшщзхъ", "фывапролджэ", "ячсмитьбю"]
        } else {
            ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"]
        };
        for (i, text) in rows.into_iter().enumerate() {
            let mut row = if self.keyboard.upper {
                letters(&text.to_uppercase())
            } else {
                letters(text)
            };
            let inset = if i == 2 && !self.keyboard.symbols {
                grid.width / if ru { 24 } else { 20 }
            } else {
                0
            };
            if i == 3 {
                if !self.keyboard.symbols {
                    row.insert(0, action("Shift", Action::Shift, 15));
                }
                row.push((labels.delete.into(), Command::Delete, 15));
            }
            grid.row(&mut keys, i, inset, row);
        }
        let mode = if !self.keyboard.symbols {
            "?123"
        } else if ru {
            "АБВ"
        } else {
            "ABC"
        };
        let mut row = vec![
            action(mode, Action::Symbols, 16),
            action(if ru { "EN" } else { "RU" }, Action::Language, 13),
        ];
        if url {
            row.extend(".:/-".chars().map(letter));
        } else {
            row.push(letter(if ru && !self.keyboard.symbols {
                if self.keyboard.upper { 'Ё' } else { 'ё' }
            } else {
                ','
            }));
            row.push((labels.space.into(), Command::Character(' '), 27));
            row.push(letter('.'));
        }
        let done = if matches!(self.panel, Some(Panel::Search | Panel::CatalogSearch)) {
            match self.language {
                Language::Russian => "Найти",
                Language::English => "Search",
            }
        } else {
            labels.done
        };
        row.push((done.into(), Command::Find, 24));
        grid.row(&mut keys, 4, 0, row);
        let local = |ru, en| {
            if self.language == Language::Russian {
                ru
            } else {
                en
            }
        };
        let mut tools = vec![];
        let prose = self.panel == Some(Panel::WorkshopText);
        if prose {
            tools.push(action(
                local("В начало", "Start"),
                Action::Cursor(false, true),
                1,
            ));
            tools.push(action(
                local("Влево", "Left"),
                Action::Cursor(false, false),
                1,
            ));
        }
        if url {
            let endpoint = if self.keyboard.foliowake {
                ":17410"
            } else {
                "/opds"
            };
            for text in ["https://", "http://", "192.168.", endpoint] {
                tools.push(action(text, Action::Insert(text), 10));
            }
        } else if self.secret() {
            tools.push(action(
                if self.keyboard.reveal {
                    local("Скрыть", "Hide")
                } else {
                    local("Показать", "Show")
                },
                Action::Reveal,
                1,
            ));
        }
        tools.push(action(
            local("Очистить", "Clear"),
            Action::Clear,
            if url {
                12
            } else if prose {
                2
            } else {
                1
            },
        ));
        if prose {
            tools.push(action(
                local("Вправо", "Right"),
                Action::Cursor(true, false),
                1,
            ));
            tools.push(action(
                local("В конец", "End"),
                Action::Cursor(true, true),
                1,
            ));
        }
        grid.row(
            &mut keys,
            5,
            if url || self.secret() || prose {
                8
            } else {
                grid.width / 3
            },
            tools,
        );
        keys
    }

    pub(super) fn tap_keyboard(&mut self, reader: &mut Reader, x: u32, y: u32) -> Result<Effect> {
        crate::menu::Geometry::new(reader.state.layout.width, reader.state.layout.height)?
            .keyboard()?;
        let (x, y) = (x as usize, y as usize);
        if y < Grid::new(reader).header {
            return self.back(reader);
        }
        if self.panel == Some(Panel::WorkshopText) {
            let state = self.workshop.as_mut().unwrap();
            if let Some(pos) = state
                .input_view(self.error.as_deref(), Grid::new(reader).input())
                .hit(x, y)
            {
                state.place_caret(pos);
                return Ok(Effect::Redraw);
            }
        }
        let keys = self.keys(reader);
        let Some(index) = keys.iter().position(|key| {
            let Area(left, top, w, h) = key.area;
            (left..left + w).contains(&x) && (top..top + h).contains(&y)
        }) else {
            return Ok(Effect::Unchanged);
        };
        let moved = self.selected != index;
        self.selected = index;
        Ok(match self.activate(reader, keys[index].command)? {
            Effect::Unchanged if moved => Effect::Redraw,
            effect => effect,
        })
    }

    pub(super) fn render_keyboard(&self, reader: &Reader, levels: u16) -> Result<Vec<u8>> {
        let grid = Grid::new(reader);
        let (width, height) = (grid.width, grid.height);
        crate::menu::Geometry::new(width as u32, height as u32)?.keyboard()?;
        let mut view = Sheet {
            canvas: Canvas {
                pixels: vec![255; width * height],
                width,
            },
            reader,
            levels,
            ru: self.language == Language::Russian,
        };
        let mut context = match self.panel {
            Some(Panel::CatalogUrl) if self.keyboard.foliowake => {
                view.local("Адрес сервера и порт", "Server address and port")
            }
            Some(Panel::CatalogUrl) => view.local("Ссылка на каталог", "Catalog link"),
            Some(Panel::CatalogSearch | Panel::Search) => {
                view.local("Автор или название", "Title or author")
            }
            Some(Panel::CatalogName) => {
                view.local("Имя в списке каталогов", "Name in the source list")
            }
            Some(Panel::BookmarkName(_)) => &reader.document.metadata.title,
            _ => "",
        };
        let title = match self.panel {
            Some(Panel::WorkshopText) => {
                let state = self.workshop.as_ref().unwrap();
                &state.field
            }
            Some(Panel::CatalogSearch) => view.local("Поиск в каталоге", "Search catalog"),
            Some(Panel::CatalogUrl) if self.keyboard.foliowake => {
                view.local("Адрес FolioWake", "FolioWake URL")
            }
            Some(Panel::CatalogUrl) => view.local("Адрес каталога OPDS", "OPDS catalog URL"),
            Some(Panel::CatalogName) => view.local("Название каталога", "Catalog name"),
            Some(Panel::BookmarkName(_)) => view.local("Имя закладки", "Bookmark name"),
            Some(Panel::EditGenres) => {
                context = view.local(
                    "Через запятую · Пусто — сброс",
                    "Comma-separated · Blank resets",
                );
                view.local("Жанры", "Genres")
            }
            Some(Panel::DeviceText(i)) => {
                context = &self.device_title;
                if self.secret() && self.text_limit() == 63 {
                    view.local("Пароль Wi-Fi", "Wi-Fi password")
                } else {
                    &self.device_rows[i].label
                }
            }
            _ => view.local("Поиск в библиотеке", "Search library"),
        };
        view.canvas.chevron(26, grid.header / 2, false, 0);
        view.label(
            title,
            Area(54, (grid.header - 40) / 2, width - 70, 40),
            24,
            true,
            false,
        )?;
        view.canvas.rule(grid.header - 1);
        if self.panel == Some(Panel::WorkshopText) {
            self.workshop
                .as_ref()
                .unwrap()
                .input_view(self.error.as_deref(), grid.input())
                .draw(&mut view)?;
        } else {
            let info_h = (grid.top - grid.tools - grid.header) / 3;
            let info = self.error.as_deref().unwrap_or(context);
            view.label(
                info,
                Area(20, grid.header, width - 168, info_h.min(76)),
                18,
                true,
                false,
            )?;
            if self.secret() || self.query().len() + 16 >= self.text_limit() {
                view.label(
                    &format!(
                        "{} / {} {}",
                        self.query().len(),
                        self.text_limit(),
                        view.local("байт", "bytes")
                    ),
                    Area(width - 140, grid.header, 130, info_h),
                    16,
                    false,
                    true,
                )?;
            }
            let top = grid.header + info_h;
            let h = grid.top - grid.tools - top - 6;
            view.canvas.border(Area(10, top, width - 20, h), 10, 2);
            let masked = self.secret() && !self.keyboard.reveal;
            let data = if masked {
                "•".repeat(self.query().graphemes(true).count())
            } else {
                self.query().to_owned()
            };
            let field = reader.input_lines(
                &data,
                (width - 48) as u32,
                ((h - 8) / 36).clamp(1, 3),
                levels,
            )?;
            view.canvas.blit(
                24,
                top + (h - field.len() / (width - 48)) / 2,
                &field,
                width - 48,
                false,
            );
        }
        let keys = self.keys(reader);
        let selected = self.selected.min(keys.len() - 1);
        for (index, key) in keys.iter().enumerate() {
            let Area(x, y, w, h) = key.area;
            let shift = matches!(key.command, Command::Key(Action::Shift));
            let weight = if selected == index || shift && self.keyboard.upper {
                3
            } else if matches!(key.command, Command::Find) {
                2
            } else {
                1
            };
            view.canvas
                .border(Area(x + 3, y + 3, w - 6, h - 6), 8, weight);
            let (cx, cy) = (x + w / 2, y + h / 2);
            match key.command {
                Command::Delete => {
                    for i in 0..=10 {
                        view.canvas.fill(cx - 15 + i, cy - i, 3, 2, 0);
                        view.canvas.fill(cx - 15 + i, cy + i, 3, 2, 0);
                    }
                    view.canvas.fill(cx - 5, cy - 10, 20, 2, 0);
                    view.canvas.fill(cx - 5, cy + 10, 20, 2, 0);
                    view.canvas.fill(cx + 13, cy - 10, 2, 20, 0);
                    for i in 0..9 {
                        view.canvas.fill(cx + i, cy + i - 4, 2, 2, 0);
                        view.canvas.fill(cx + i, cy + 4 - i, 2, 2, 0);
                    }
                }
                Command::Key(Action::Cursor(forward, jump)) => {
                    view.canvas.chevron(cx, cy, forward, 0);
                    if jump {
                        view.canvas.fill(
                            if forward { cx + 11 } else { cx - 12 },
                            cy - 10,
                            2,
                            20,
                            0,
                        );
                    }
                }
                Command::Key(Action::Shift) => {
                    for i in 0..=10 {
                        view.canvas.fill(cx - i, cy + i - 10, i * 2 + 1, 2, 0);
                    }
                    view.canvas.fill(cx - 5, cy + 1, 11, 9, 0);
                    if self.keyboard.upper {
                        view.canvas.fill(cx - 10, cy + 14, 21, 3, 0);
                    }
                }
                _ => {
                    let size = if key.label.chars().count() == 1 {
                        if w < 45 { 24 } else { 27 }
                    } else if matches!(key.command, Command::Key(Action::Insert(_))) || w < 110 {
                        16
                    } else {
                        19
                    };
                    let height = (h - 12).min(40);
                    view.label(
                        &key.label,
                        Area(x + 5, cy - height / 2, w - 10, height),
                        size,
                        true,
                        true,
                    )?;
                }
            }
        }
        Ok(view.canvas.pixels)
    }
}
