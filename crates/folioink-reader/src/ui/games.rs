//! One menu supplies console commands, focus order, hit targets and paint.
//! Opening a shelf page reads at most two covers. Focus and redraw never use SD.
use super::{
    Canvas, Command, Effect, Language, Panel, Reader, ReaderUi, Result,
    home::{Area, Sheet},
    library_view::Icon,
};
use folioink_rpg::{Adventure, Game, MudMenu, Role, Status, View};
use std::{path::PathBuf, time::SystemTime};

mod mud;
mod paint;
pub(super) use mud::lines as wrap_game_text;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Open(usize),
    Languages,
    PickLanguage(Option<Language>),
    Page(usize),
    Workshop,
    Help,
    Resume,
    Restart,
    Role(usize),
    Start(usize),
    Choose(usize),
    Advance,
    Raise(usize),
    Hero,
    Party,
    Bag,
    Back,
    Shelf,
    Book,
    Tab(MudMenu),
    Actions(usize),
    Details(usize),
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Screen {
    #[default]
    Shelf,
    Help,
    Saved,
    Languages,
    Roles,
    Confirm(usize),
    World,
    Hero,
    Bag,
}

#[derive(Default)]
pub(super) struct Games {
    #[cfg(not(target_os = "espidf"))]
    desktop_path: Option<String>,
    entries: Vec<Adventure>,
    device: Language,
    trial: bool,
    preferred: [Option<Language>; 2],
    before_language: Screen,
    covers: [Option<Vec<u8>>; 2],
    page: usize,
    current: usize,
    roles: Vec<Role>,
    game: Option<Game>,
    action_page: usize,
    details: Option<usize>,
    /// A previous room's message must not appear as a new NPC's response.
    after_action: bool,
    screen: Screen,
    error: Option<String>,
}

const HEAD: usize = 64;
const FOOT: usize = 68;

struct Button {
    label: String,
    hint: String,
    chance: Option<u8>,
    disabled: bool,
    action: Action,
    area: Area,
    landmark: Option<Area>,
    footer: bool,
}

impl Button {
    fn new(label: &str, action: Action) -> Self {
        Self {
            label: label.to_owned(),
            hint: String::new(),
            action,
            chance: None,
            disabled: false,
            area: Area(0, 0, 0, 0),
            landmark: None,
            footer: false,
        }
    }

    fn hint(mut self, hint: &str) -> Self {
        self.hint = hint.to_owned();
        self
    }
}

// Portrait stacks the narrative above actions. Landscape puts them side by side.
struct Layout {
    w: usize,
    h: usize,
    wide: bool,
    language: Language,
}

pub(super) fn supported(reader: &Reader) -> bool {
    let l = reader.state.layout;
    (l.width >= 480 && l.height >= 760) || (l.width >= 760 && l.height >= 480)
}

impl Layout {
    fn new(reader: &Reader, lang: Language) -> Self {
        let l = reader.state.layout;
        Self {
            w: l.width as usize,
            h: l.height as usize,
            wide: l.height < 760,
            language: lang,
        }
    }

    fn local(&self, ru: &'static str, en: &'static str, kk: &'static str) -> &'static str {
        self.language.tr3(ru, en, kk)
    }

    fn card(&self, i: usize) -> Area {
        let h = self.h - HEAD - FOOT;
        if self.wide {
            Area(i * (self.w / 2), HEAD, self.w / 2, h)
        } else {
            Area(0, HEAD + i * (h / 2), self.w, h / 2)
        }
    }

    fn arrange(&self, rows: &mut [Button]) {
        let n = rows.len().max(1);
        let bottom = self.h - FOOT;
        let (x, top) = if self.wide {
            (self.w / 2, HEAD)
        } else {
            (0, bottom - (bottom - 464).min(n * 82))
        };
        let edge = |i| top + (bottom - top) * i / n;
        for (i, row) in rows.iter_mut().enumerate() {
            row.area = Area(x, edge(i), self.w - x, edge(i + 1) - edge(i));
        }
    }

    fn footer(&self, rows: &mut Vec<Button>, links: &[(&str, Action)]) {
        for (i, (label, action)) in links.iter().enumerate() {
            let x = i * self.w / links.len();
            let mut row = Button::new(label, *action);
            row.area = Area(x, self.h - FOOT, (i + 1) * self.w / links.len() - x, FOOT);
            row.footer = true;
            rows.push(row);
        }
    }
}

// Keep technical diagnostics in the engine. Reader-facing recovery messages
// should follow the currently active language even for a broken module.
fn error_text(language: Language, detail: String) -> String {
    if language == Language::Russian {
        return detail;
    }
    if language == Language::Kazakh {
        return match detail.as_str() {
            "Партия изменилась. Откройте её заново" => {
                "Ойын өзгерді. Қайта ашыңыз"
            }
            "Модуль изменился. Откройте список игр заново" => {
                "Модуль өзгерді. Ойындар тізімін қайта ашыңыз"
            }
            "Сохранение повреждено или относится к другой версии игры" => {
                "Сақталған ойын бүлінген немесе басқа нұсқаға тиесілі"
            }
            "Некорректное сохранение игры" => "Сақталған ойын жарамсыз",
            "Конфликт версий. Оставьте один модуль с этим кодом." => {
                "Нұсқалар қайшылығы. Осы кодпен бір модуль қалдырыңыз."
            }
            "Чтобы увидеть остальные игры, освободите место на полке." => {
                "Қалған ойындарды көру үшін сөреден орын босатыңыз."
            }
            "Неподдерживаемая версия модуля или движка" => {
                "Модуль не қозғалтқыш нұсқасына қолдау жоқ"
            }
            "Повреждён перевод игры" => "Ойын аудармасы бүлінген",
            "Некорректная таблица перевода" => {
                "Аударма кестесі жарамсыз"
            }
            "Невозможно сохранить язык игры" => {
                "Ойын тілін сақтау мүмкін емес"
            }
            "Действие недоступно" => "Әрекет қолжетімсіз",
            "Сначала выйдите из боя" => "Алдымен шайқастан шығыңыз",
            _ if detail.chars().any(|c| ('А'..='я').contains(&c)) => {
                "Ойын файлдарын тексеріп, ойынды қайта ашыңыз."
            }
            _ => return detail,
        }
        .into();
    }
    match detail.as_str() {
        "Партия изменилась. Откройте её заново"
        | "Модуль изменился. Откройте список игр заново" => {
            "The adventure has changed. Return to Games and reopen it."
        }
        "Сохранение повреждено или относится к другой версии игры"
        | "Некорректное сохранение игры" => {
            "The saved game is damaged or belongs to another version."
        }
        "Конфликт версий. Оставьте один модуль с этим кодом." => {
            "Two copies share an ID and version. Keep only one on the shelf."
        }
        "Чтобы увидеть остальные игры, освободите место на полке." => {
            "Remove some games to see the rest."
        }
        "Неподдерживаемая версия модуля или движка" => {
            "This adventure needs a different engine version."
        }
        "Повреждён перевод игры" | "Некорректная таблица перевода" => {
            "The translation is damaged. Try the original language."
        }
        "Невозможно сохранить язык игры" => {
            "Cannot save this language preference."
        }
        "Действие недоступно" => "This action is currently unavailable.",
        "Сначала выйдите из боя" => "Leave battle first.",
        _ if detail.chars().any(|c| ('А'..='я').contains(&c)) => {
            "Check the game and save files, then reopen the adventure."
        }
        _ => return detail,
    }
    .to_owned()
}

impl Games {
    #[cfg(not(target_os = "espidf"))]
    fn desktop_pattern(root: &std::path::Path) -> String {
        let cwd = std::env::current_dir().ok();
        let relative = cwd
            .as_deref()
            .and_then(|p| root.strip_prefix(p).ok())
            .unwrap_or(root);
        let path = relative
            .strip_prefix(".")
            .unwrap_or(relative)
            .join("games")
            .join("*.fquest");
        // Keep the pattern on one line even in the narrow landscape column.
        if !path.is_absolute()
            && let Some(text) = path.to_str()
            && text.chars().count() <= 30
            && !text.chars().any(char::is_control)
        {
            text.into()
        } else {
            "games/*.fquest".into()
        }
    }

    fn shelf_pattern(&self) -> &str {
        #[cfg(target_os = "espidf")]
        {
            "/folioink/games/*.fquest"
        }
        #[cfg(not(target_os = "espidf"))]
        {
            self.desktop_path.as_deref().unwrap_or("games/*.fquest")
        }
    }

    fn language(&self) -> Language {
        if matches!(
            self.screen,
            Screen::Shelf | Screen::Help | Screen::Languages
        ) {
            self.device
        } else {
            self.preferred[self.current % 2].unwrap_or(self.device)
        }
    }

    fn pick_language(&mut self, choice: Option<Language>) -> folioink_rpg::Result<()> {
        let language = choice.unwrap_or(self.device).code();
        let mut entry = self.entries[self.current].clone();
        entry.set_language(language)?;
        let roles = entry.roles()?;
        entry.prefer_language(choice.map(Language::code))?;
        if let Some(game) = self.game.as_mut() {
            game.set_language(language)?;
        }
        self.roles = roles;
        self.entries[self.current] = entry;
        self.preferred[self.current % 2] = choice;
        self.screen = self.before_language;
        Ok(())
    }

    fn load_covers(&mut self) {
        self.preferred = [None; 2];
        self.covers = std::array::from_fn(|i| {
            let entry = self.entries.get_mut(self.page * 2 + i)?;
            if entry.status == Status::Invalid {
                None
            } else {
                self.preferred[i] = match entry.preferred_language() {
                    Some("ru") => Some(Language::Russian),
                    Some("en") => Some(Language::English),
                    Some("kk") => Some(Language::Kazakh),
                    _ => None,
                };
                let lang = self.preferred[i].unwrap_or(self.device);
                // A damaged optional dictionary must not hide the original.
                let _ = entry.preview_language(lang.code());
                entry.cover().ok()
            }
        });
    }

    fn shelf(&mut self) -> usize {
        self.screen = Screen::Shelf;
        self.game = None;
        if let Some(entry) = self.entries.get_mut(self.current) {
            entry.release_translation();
        }
        self.details = None;
        self.after_action = false;
        self.action_page = 0;
        self.roles.clear();
        self.current % 2
    }

    fn back(&mut self) -> usize {
        if self.error.take().is_some() {
            return 0;
        }
        if self.details.take().is_some() {
            return self.first_enabled();
        }
        if self.screen == Screen::World
            && let Some(game) = self.game.as_mut()
            && game.view.mud.is_some()
            && !game.view.ending
            && game.view.roll.is_none()
        {
            match game.mud_back() {
                Ok(true) => {
                    self.action_page = mud::initial_page(&game.view);
                    self.after_action = false;
                    return self.first_enabled();
                }
                Ok(false) => return self.shelf(),
                Err(e) => {
                    self.error = Some(error_text(self.language(), e.to_string()));
                    return 0;
                }
            }
        }
        let mut selected = 0;
        self.screen = match self.screen {
            Screen::Languages => self.before_language,
            Screen::Hero | Screen::Bag => Screen::World,
            Screen::Confirm(i) => {
                selected = i;
                Screen::Roles
            }
            Screen::Roles if self.entries[self.current].status != Status::Fresh => Screen::Saved,
            _ => return self.shelf(),
        };
        if self.screen == Screen::World {
            self.first_enabled()
        } else {
            selected
        }
    }

    fn view(&self) -> Option<&View> {
        self.game.as_ref().map(|g| &*g.view)
    }

    fn first_enabled(&self) -> usize {
        if let Some(page) = self.world_page() {
            return page.first_enabled();
        }
        if self.screen == Screen::World
            && let Some(v) = self.view()
            && v.roll.is_none()
        {
            return v.choices.iter().position(|c| c.enabled).unwrap_or(0);
        }
        0
    }

    fn action(&mut self, action: Action) -> folioink_rpg::Result<usize> {
        match action {
            Action::Page(i) => {
                self.page = i;
                self.current = i * 2;
                self.load_covers();
            }
            Action::Languages => {
                self.before_language = self.screen;
                self.screen = Screen::Languages;
                return Ok(match self.preferred[self.current % 2] {
                    None => 0,
                    Some(Language::Russian) => 1,
                    Some(Language::English) => 2,
                    Some(Language::Kazakh) => 3,
                });
            }
            Action::PickLanguage(choice) => self.pick_language(choice)?,
            Action::Help => self.screen = Screen::Help,
            Action::Back => return Ok(self.back()),
            Action::Shelf => return Ok(self.shelf()),
            Action::Open(i) => {
                self.current = i;
                let entry = &mut self.entries[i];
                if entry.status == Status::Invalid {
                    self.error = Some(error_text(self.device, entry.blurb.clone()));
                } else {
                    let language = self.preferred[i % 2].unwrap_or(self.device);
                    if entry.set_language(language.code()).is_err() {
                        // Keep the canonical adventure playable even if the
                        // optional record was damaged during a transfer.
                        let source = Language::ALL
                            .into_iter()
                            .find(|l| !entry.translations().contains(&l.code()))
                            .unwrap();
                        entry.set_language(source.code())?;
                    }
                    self.roles = entry.roles()?;
                    self.screen = if entry.status == Status::Fresh {
                        Screen::Roles
                    } else {
                        Screen::Saved
                    };
                }
            }
            Action::Role(i) if self.entries[self.current].status != Status::Fresh => {
                self.screen = Screen::Confirm(i);
            }
            Action::Restart => self.screen = Screen::Roles,
            Action::Start(i) | Action::Role(i) => {
                let seed = SystemTime::now()
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos() as u32;
                let entry = &self.entries[self.current];
                self.game = Some(if entry.status == Status::Fresh {
                    entry.start_if_empty(i, seed)?
                } else {
                    entry.start(i, seed)?
                });
                self.screen = Screen::World;
            }
            Action::Resume => {
                self.game = Some(self.entries[self.current].resume()?);
                self.screen = Screen::World;
            }
            Action::Choose(i) => {
                let game = self.game.as_mut().unwrap();
                if !game.view.choices[i].enabled {
                    return Ok(i.saturating_sub(self.action_page * mud::PER_PAGE));
                }
                let timed = game.view.choices[i].timed;
                game.choose(i)?;
                self.after_action = timed;
                self.action_page = 0;
            }
            Action::Advance => self.game.as_mut().unwrap().advance()?,
            Action::Raise(i) => self.game.as_mut().unwrap().raise(i)?,
            Action::Hero => self.screen = Screen::Hero,
            Action::Party => {
                self.game.as_mut().unwrap().mud_party()?;
                self.screen = Screen::World;
                self.after_action = false;
            }
            Action::Bag => self.screen = Screen::Bag,
            Action::Actions(i) => self.action_page = i,
            Action::Details(i) => self.details = Some(i),
            Action::Tab(menu) => {
                self.game.as_mut().unwrap().mud_menu(menu)?;
                self.screen = Screen::World;
                self.action_page = 0;
                self.after_action = false;
            }
            Action::Book | Action::Workshop => unreachable!("handled by reader"),
        }
        if let Some(game) = &self.game {
            self.entries[self.current].status = game.status();
            if self.screen == Screen::World
                && !matches!(action, Action::Actions(_) | Action::Details(_))
            {
                self.action_page = mud::initial_page(&game.view);
            }
        }
        Ok(self.first_enabled())
    }

    fn buttons(&self, layout: &Layout) -> Vec<Button> {
        if let Some(page) = self.world_page() {
            return page.buttons(layout);
        }
        use Action::*;
        let tr = |ru, en, kk| layout.local(ru, en, kk);
        let mut rows = Vec::with_capacity(7);
        let book = (tr("В книгу", "Read", "Кітапқа"), Book);
        let shelf = (tr("К играм", "Games", "Ойындарға"), Shelf);
        let back = (tr("Назад", "Back", "Артқа"), Back);
        let new = tr("Новая партия", "New game", "Жаңа ойын");
        if self.error.is_some() {
            rows.push(Button::new(tr("Понятно", "Dismiss", "Түсінікті"), Back));
            layout.arrange(&mut rows);
            layout.footer(&mut rows, &[book]);
            return rows;
        }
        match self.screen {
            Screen::Shelf => {
                for (i, entry) in self.entries.iter().skip(self.page * 2).take(2).enumerate() {
                    let index = self.page * 2 + i;
                    let badge = super::workshop::copy_badge(&self.entries, index, layout.language);
                    let title = super::workshop::shelf_title(&entry.title, badge.as_deref());
                    let mut row = Button::new(&title, Open(index));
                    row.area = layout.card(i);
                    rows.push(row);
                }
                let mut links = Vec::with_capacity(4);
                if self.page > 0 {
                    links.push((tr("Раньше", "Previous", "Бұрынғы"), Page(self.page - 1)));
                }
                links.push((tr("Как добавить", "Add games", "Қалай қосамын?"), Help));
                links.push((tr("Мастерская", "Workshop", "Шеберхана"), Workshop));
                if (self.page + 1) * 2 < self.entries.len() {
                    links.push((tr("Дальше", "Next", "Әрі қарай"), Page(self.page + 1)));
                }
                layout.footer(&mut rows, &links);
                return rows;
            }
            Screen::Languages => {
                for choice in [
                    None,
                    Some(Language::Russian),
                    Some(Language::English),
                    Some(Language::Kazakh),
                ] {
                    let label = choice.map_or_else(
                        || tr("Как на устройстве", "Use device language", "Құрылғыдағыдай"),
                        Language::native_name,
                    );
                    let mut row = Button::new(label, PickLanguage(choice));
                    if choice == self.preferred[self.current % 2] {
                        row = row.hint(tr("Выбрано", "Selected", "Таңдалды"));
                    }
                    rows.push(row);
                }
            }
            Screen::Help => rows.push(Button::new(shelf.0, Shelf)),
            Screen::Saved => {
                let status = self.entries[self.current].status;
                if status != Status::Damaged {
                    rows.push(Button::new(
                        if matches!(status, Status::Finished(_)) {
                            tr("Посмотреть финал", "See ending", "Соңын көру")
                        } else {
                            tr("Продолжить", "Continue", "Жалғастыру")
                        },
                        Resume,
                    ));
                }
                rows.push(Button::new(new, Restart).hint(tr(
                    "Выбрать роль",
                    "Choose a role",
                    "Рөл таңдау",
                )));
            }
            Screen::Roles => {
                for (i, role) in self.roles.iter().enumerate() {
                    rows.push(Button::new(&role.label, Role(i)).hint(&role.hint));
                }
            }
            Screen::Confirm(i) => {
                rows.push(Button::new(tr("Отмена", "Cancel", "Бас тарту"), Back));
                rows.push(
                    Button::new(tr("Начать заново", "Start over", "Қайта бастау"), Start(i)).hint(
                        tr(
                            "Заменить сохранение",
                            "Replace saved game",
                            "Сақталған ойынды ауыстыру",
                        ),
                    ),
                );
            }
            Screen::World => {
                let v = self.view().unwrap();
                if v.roll.is_some() {
                    rows.push(Button::new(
                        tr("Продолжить", "Continue", "Жалғастыру"),
                        Advance,
                    ));
                } else if v.ending {
                    rows.push(Button::new(shelf.0, Shelf));
                    rows.push(Button::new(new, Restart));
                } else {
                    for (i, c) in v.choices.iter().enumerate() {
                        let mut row = Button::new(&c.label, Choose(i)).hint(&c.hint);
                        row.chance = c.chance;
                        row.disabled = !c.enabled;
                        rows.push(row);
                    }
                }
            }
            Screen::Hero | Screen::Bag => {
                let v = self.view().unwrap();
                if self.screen == Screen::Hero && v.points > 0 && !v.ending && v.roll.is_none() {
                    for (i, skill) in v.skills.iter().enumerate() {
                        rows.push(Button::new(
                            &format!("{}  +{} → +{}", skill, v.values[i], v.values[i] + 1),
                            Raise(i),
                        ));
                    }
                }
                rows.push(Button::new(
                    tr("Вернуться в игру", "Return to game", "Ойынға оралу"),
                    Back,
                ));
            }
        }
        layout.arrange(&mut rows);
        match self.screen {
            Screen::World => {
                let v = self.view().unwrap();
                let hero = if v.points > 0 && !v.ending && v.roll.is_none() {
                    tr("Герой +", "Hero +", "Кейіпкер +")
                } else {
                    tr("Герой", "Hero", "Кейіпкер")
                };
                layout.footer(
                    &mut rows,
                    &[shelf, (hero, Hero), (tr("Сумка", "Bag", "Сөмке"), Bag)],
                );
            }
            Screen::Help => layout.footer(&mut rows, &[book]),
            Screen::Hero | Screen::Roles | Screen::Saved => layout.footer(
                &mut rows,
                &[
                    back,
                    (tr("Язык игры", "Language", "Ойын тілі"), Languages),
                    book,
                ],
            ),
            Screen::Languages => layout.footer(&mut rows, &[back]),
            _ => layout.footer(&mut rows, &[back, book]),
        }
        rows
    }
}

impl ReaderUi {
    /// Directory containing games/ and the independent game journals.
    pub fn configure_games(&mut self, root: PathBuf) {
        self.games_root = Some(root);
    }

    pub fn is_game_open(&self) -> bool {
        matches!(
            self.panel,
            Some(Panel::Games | Panel::Workshop | Panel::WorkshopText)
        )
    }

    pub(super) fn open_games(&mut self) {
        let mut games = Box::new(Games {
            device: self.language,
            ..Games::default()
        });
        if let Some(root) = &self.games_root {
            #[cfg(not(target_os = "espidf"))]
            {
                games.desktop_path = Some(Games::desktop_pattern(root));
            }
            match folioink_rpg::scan(root) {
                Ok(entries) => {
                    games.entries = entries;
                    games.load_covers();
                }
                Err(e) => games.error = Some(error_text(self.language, e.to_string())),
            }
        }
        self.games = Some(games);
    }

    pub(super) fn start_trial(&mut self, entry: Adventure, language: Language) -> Result<Effect> {
        let mut games = Box::new(Games {
            entries: vec![entry],
            trial: true,
            device: self.language,
            ..Games::default()
        });
        games.load_covers();
        games.preferred[0] = (language != self.language).then_some(language);
        self.games = Some(games);
        self.panel = Some(Panel::Games);
        self.game_action(Action::Open(0))
    }

    pub(super) fn show_published(&mut self, id: &str) {
        let games = self.games.as_mut().unwrap();
        let i = games.entries.iter().position(|a| a.id == id).unwrap_or(0);
        games.page = i / 2;
        games.current = i;
        games.load_covers();
        self.selected = i % 2;
    }

    fn return_from_trial(&mut self) {
        if self
            .games
            .as_ref()
            .is_some_and(|g| g.screen == Screen::Shelf && g.error.is_none())
            && self.workshop.as_ref().is_some_and(|s| s.trial.is_some())
        {
            self.finish_trial();
        }
    }

    pub(super) fn game_back(&mut self) -> Result<Effect> {
        let games = self.games.as_mut().unwrap();
        if games.screen == Screen::Shelf && games.error.is_none() {
            self.games = None;
            self.leave();
        } else {
            self.selected = games.back();
            self.return_from_trial();
        }
        Ok(Effect::Redraw)
    }

    pub(super) fn game_action(&mut self, action: Action) -> Result<Effect> {
        if action == Action::Workshop {
            self.enter_workshop();
            return Ok(Effect::Redraw);
        }
        if action == Action::Book {
            self.open();
            self.panel = None;
            return Ok(Effect::Redraw);
        }
        let games = self.games.as_mut().unwrap();
        match games.action(action) {
            Ok(selected) => self.selected = selected,
            Err(err) => {
                games.error = Some(error_text(games.language(), err.to_string()));
                self.selected = 0;
            }
        }
        self.return_from_trial();
        Ok(Effect::Redraw)
    }

    fn game_layout(&self, reader: &Reader) -> Layout {
        Layout::new(
            reader,
            self.games.as_ref().map_or(self.language, |g| g.language()),
        )
    }

    pub(super) fn game_menu(&self, reader: &Reader) -> Vec<(String, Command)> {
        let layout = self.game_layout(reader);
        self.games
            .as_ref()
            .unwrap()
            .buttons(&layout)
            .into_iter()
            .map(|row| (row.label, Command::Game(row.action)))
            .collect()
    }

    pub(super) fn game_tap(&mut self, reader: &mut Reader, x: usize, y: usize) -> Result<Effect> {
        let layout = self.game_layout(reader);
        if y < HEAD {
            if x < 76 {
                return self.game_back();
            }
            if x >= layout.w - 76 {
                return self.game_action(Action::Book);
            }
        }
        let buttons = self.games.as_ref().unwrap().buttons(&layout);
        if let Some(row) = buttons.iter().find(|row| {
            row.area.contains(x, y) || row.landmark.is_some_and(|area| area.contains(x, y))
        }) {
            if row.disabled {
                return Ok(Effect::Unchanged);
            }
            return self.game_action(row.action);
        }
        // Tapping the illustration or prose expands the full account as well.
        if y >= HEAD
            && y < layout.h - FOOT
            && let Some(strip) = buttons
                .iter()
                .find(|row| !row.footer && matches!(row.action, Action::Details(0)))
            && (x < strip.area.0 || y < strip.area.1)
        {
            return self.game_action(Action::Details(0));
        }
        Ok(Effect::Unchanged)
    }

    pub(super) fn game_swipe(&mut self, reader: &mut Reader, next: bool) -> Result<Effect> {
        let g = self.games.as_ref().unwrap();
        if g.screen == Screen::Shelf && g.error.is_none() {
            if let Some(page) = g.page.checked_add_signed(if next { 1 } else { -1 })
                && page < g.entries.len().div_ceil(2)
            {
                return self.game_action(Action::Page(page));
            }
            return Ok(Effect::Unchanged);
        }
        if let Some(page) = g.world_page()
            && let Some(action) = page.swipe(&self.game_layout(reader), next)
        {
            return self.game_action(action);
        }
        self.turn(reader, next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::reader;

    #[cfg(not(target_os = "espidf"))]
    #[test]
    fn desktop_game_shelf_uses_the_actual_library_or_a_relative_hint() {
        let root = std::path::Path::new("output/viy");
        let absolute = std::env::current_dir().unwrap().join(root);
        for dir in [root, absolute.as_path()] {
            assert_eq!(
                Games::desktop_pattern(dir).replace('\\', "/"),
                "output/viy/games/*.fquest"
            );
        }
        let long = std::path::Path::new("some-very-long-folder-name-for-a-private-library");
        assert_eq!(Games::desktop_pattern(long), "games/*.fquest");
        let mut ui = ReaderUi::default();
        let mut r = reader();
        ui.open();
        ui.choose(&mut r, "Games").unwrap();
        assert_eq!(ui.games.as_ref().unwrap().shelf_pattern(), "games/*.fquest");
        ui.choose(&mut r, "Add games").unwrap();
        assert_eq!(ui.render(&mut r, 2).unwrap().len(), 480 * 800);
    }

    fn fixture() -> (tempfile::TempDir, Reader, ReaderUi) {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("games");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(
            dir.join("Вий.fquest"),
            include_bytes!("../../../folioink-rpg/tests/fixtures/Вий.fquest"),
        )
        .unwrap();
        let mut ui = ReaderUi::default();
        ui.configure_library_scan(root.path().into(), 512).unwrap();
        ui.configure_games(root.path().into());
        ui.set_language(Language::Russian);
        ui.open();
        (root, reader(), ui)
    }

    fn game(ui: &ReaderUi) -> &Game {
        ui.games.as_ref().unwrap().game.as_ref().unwrap()
    }

    #[test]
    fn home_tap_touch_choices_upgrade_and_book_return() {
        let (_root, mut r, mut ui) = fixture();
        let start = r.position();
        ui.tap(&mut r, 174, 386).unwrap();
        assert!(ui.panel == Some(Panel::Recent));
        ui.edge_back(&mut r).unwrap();
        ui.tap(&mut r, 357, 496).unwrap();
        assert!(ui.is_game_open());
        ui.tap(&mut r, 220, 150).unwrap(); // Вий
        ui.tap(&mut r, 140, 520).unwrap(); // Философ
        assert_eq!(game(&ui).view.role.label, "Философ");
        ui.tap(&mut r, 181, 683).unwrap(); // Очертить круг мелом
        ui.tap(&mut r, 181, 606).unwrap(); // Замкнуть круг воском
        ui.tap(&mut r, 181, 520).unwrap(); // Купить свечу
        assert_eq!(game(&ui).scene_id(), "flight");
        ui.tap(&mut r, 240, 760).unwrap(); // Герой
        ui.tap(&mut r, 143, 500).unwrap(); // Воля +1
        assert_eq!(game(&ui).view.values[0], 3);
        ui.edge_back(&mut r).unwrap();
        ui.tap(&mut r, 384, 762).unwrap(); // Сумка
        ui.back(&mut r).unwrap();
        assert_eq!(game(&ui).view.turn, 3);
        ui.tap(&mut r, 143, 680).unwrap(); // Заслонить черту
        assert_eq!(game(&ui).scene_id(), "eve");
        assert_eq!(ui.tap(&mut r, 140, 490).unwrap(), Effect::Unchanged);
        assert_eq!(game(&ui).view.turn, 4);
        ui.tap(&mut r, 140, 560).unwrap(); // Зажечь свечу в круге
        assert_eq!(game(&ui).scene_id(), "dawn");
        assert_eq!(game(&ui).status(), Status::Finished(5));
        ui.tap(&mut r, 445, 34).unwrap(); // В книгу
        assert!(!ui.is_open() && ui.games.is_none() && ui.remembered.is_empty());
        assert_eq!(r.position(), start);
    }

    #[test]
    fn buttons_resume_exact_dice_then_cancel_restart() {
        let (_root, mut r, mut ui) = fixture();
        ui.turn(&mut r, true).unwrap();
        ui.turn(&mut r, true).unwrap();
        for _ in 0..4 {
            ui.select(&mut r).unwrap();
        }
        ui.turn(&mut r, true).unwrap();
        ui.select(&mut r).unwrap();
        let roll = game(&ui).view.roll.clone().unwrap();
        assert_eq!(game(&ui).view.turn, 2);
        ui.home(&mut r).unwrap();
        assert!(ui.home_active(&r) && ui.games.is_none());
        for label in [
            "Игры",
            "Вий",
            "Новая партия",
            "Плясун",
            "Отмена",
            "Назад",
            "Продолжить",
        ] {
            ui.choose(&mut r, label).unwrap();
        }
        assert_eq!(game(&ui).view.role.label, "Философ");
        assert_eq!(game(&ui).view.roll.as_ref(), Some(&roll));
        ui.select(&mut r).unwrap();
        assert!(game(&ui).view.roll.is_none());
        assert_eq!(game(&ui).view.turn, 2);
        ui.back(&mut r).unwrap();
        for label in ["Вий", "Новая партия", "Певчий", "Начать заново"]
        {
            ui.choose(&mut r, label).unwrap();
        }
        assert_eq!(game(&ui).view.turn, 0);
        assert_eq!(game(&ui).view.role.label, "Певчий");
    }

    #[test]
    fn malformed_files_do_not_hide_working_games_and_landscape_is_playable() {
        let (root, mut r, mut ui) = fixture();
        for name in ["a.fquest", "b.fquest"] {
            std::fs::write(root.path().join("games").join(name), b"broken").unwrap();
        }
        r.state.layout.width = 800;
        r.state.layout.height = 480;
        ui.choose(&mut r, "Игры").unwrap();
        ui.select(&mut r).unwrap();
        assert!(ui.games.as_ref().unwrap().error.is_some());
        assert_eq!(ui.render(&mut r, 2).unwrap().len(), 800 * 480);
        ui.edge_back(&mut r).unwrap();
        ui.swipe(&mut r, true).unwrap();
        ui.tap(&mut r, 180, 140).unwrap();
        ui.tap(&mut r, 490, 113).unwrap();
        assert_eq!(game(&ui).scene_id(), "yard");
        assert_eq!(ui.render(&mut r, 4).unwrap().len(), 800 * 480);
        ui.edge_back(&mut r).unwrap();
        ui.edge_back(&mut r).unwrap();
        assert!(ui.panel == Some(Panel::Root));
    }
}
