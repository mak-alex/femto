//! Native, offline workshop. Hardware selection, touch and console commands
//! share one list. Only an explicit open, check, test or publish touches SD.
use super::{
    Canvas, Command, Effect, Language, Panel, Reader, ReaderUi, Result,
    home::{Area, Sheet},
    keyboard,
    library_view::Icon,
};
use folioink_rpg::{
    Adventure,
    workshop::{Draft, Trial},
};
use serde_json::{Value, json};

mod fields;
mod input;
mod paint;
mod translations;
use translations::{Catalog, Pair, Step};
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct Studio {
    sources: Vec<Adventure>,
    draft: Option<Draft>,
    pub(super) trial: Option<Trial>,
    translated: bool,
    catalog: Catalog,
    dirty: bool,
    page: Page,
    history: Vec<(Page, usize)>,
    pub(super) text: String,
    caret: usize,
    pub(super) field: String,
    context: String,
    editing: Option<Field>,
    focus: usize,
    notice: String,
}

#[derive(Default)]
enum Page {
    #[default]
    Start,
    Project,
    Browse(String, String),
    Pair(Pair),
    Links(String),
    Endings(String),
    Discard,
}

#[derive(Clone)]
struct Field {
    path: String,
    limit: usize,
    translate: bool,
}

enum Job {
    Browser,
    New,
    Copy(usize),
    Go(Page),
    Pair(Option<String>),
    Step(Step),
    Accept,
    Field(Field),
    Set(String, Value),
    ToggleLink(String, String),
    AddRoom(String),
    AddAction(String),
    AddEnd,
    AddNpc(String),
    Mode,
    SwitchTranslation,
    UndoExit,
    Discard,
    Check,
    Play,
    Publish,
}

struct Row {
    label: String,
    hint: String,
    icon: Icon,
    job: Job,
}

impl Row {
    fn new(label: impl Into<String>, hint: impl Into<String>, icon: Icon, job: Job) -> Self {
        Self {
            label: label.into(),
            hint: hint.into(),
            icon,
            job,
        }
    }
}

/// A badge distinguishes identical copies without changing any authored text.
pub(super) fn copy_badge(
    entries: &[Adventure],
    index: usize,
    language: Language,
) -> Option<String> {
    let n = folioink_rpg::workshop::copy_number(entries, index)?;
    Some(format!("{} {n}", language.tr3("Копия", "Copy", "Көшірме")))
}

pub(super) fn shelf_title(title: &str, badge: Option<&str>) -> String {
    badge.map_or_else(|| title.to_owned(), |tag| format!("{title} · {tag}"))
}

impl Studio {
    fn visit(&mut self, new: Page, selected: usize) {
        self.history
            .push((std::mem::replace(&mut self.page, new), selected));
    }

    fn project(&mut self, mut draft: Draft, language: Language, new: bool) {
        if draft.alternate() == language.code() {
            draft.switch_translation();
        }
        self.dirty = new;
        self.catalog = Catalog::new(&draft);
        self.draft = Some(draft);
        self.translated = self
            .draft
            .as_ref()
            .is_some_and(|d| d.language == language.code() && !d.words.is_empty());
        self.page = Page::Project;
        self.history.clear();
    }

    fn switch_translation(&mut self) {
        let d = self.draft.as_mut().unwrap();
        d.switch_translation();
        self.catalog.switch_translation(d);
        self.translated = true;
    }

    fn translated_text<'a>(&'a self, t: &'a str) -> &'a str {
        self.draft
            .as_ref()
            .filter(|_| self.translated)
            .and_then(|d| d.words.get(t))
            .map_or(t, String::as_str)
    }

    fn set(&mut self, path: &str, new: Value) {
        let data = &mut self.draft.as_mut().unwrap().data;
        if !new.is_null()
            && let Some(old) = data.pointer_mut(path)
        {
            *old = new;
        } else if let Some((parent, field)) = path.rsplit_once('/')
            && let Some(object) = data.pointer_mut(parent).and_then(Value::as_object_mut)
        {
            if new.is_null() {
                object.remove(field);
            } else {
                object.insert(field.into(), new);
            }
        }
        self.dirty = true;
    }

    fn begin(&mut self, field: Field, label: String, language: Language, selected: usize) {
        let d = self.draft.as_ref().unwrap();
        let v = d.data.pointer(&field.path).unwrap_or(&Value::Null);
        self.field = label;
        self.focus = selected;
        self.text = if field.translate {
            let key = v.as_str().unwrap_or_default();
            self.context = key.to_owned();
            d.words
                .get(key)
                .or_else(|| self.catalog.review.get(key))
                .cloned()
                .unwrap_or_default()
        } else if field.limit == 0 {
            self.context = language
                .tr3("Целое число", "Whole number", "Бүтін сан")
                .into();
            v.to_string()
        } else {
            self.context = format!(
                "{} · {} {}",
                language.tr3("Оригинал", "Original", "Түпнұсқа"),
                field.limit,
                language.tr3("зн.", "chars", "таңба")
            );
            v.as_str().unwrap_or_default().into()
        };
        self.caret = self.text.len();
        self.editing = Some(field);
    }

    fn edit(&mut self, language: Language) -> std::result::Result<(), &'static str> {
        let field = self.editing.clone().unwrap();
        let value = self.text.trim();
        if field.translate {
            if value.chars().count() > 512 {
                return Err(language.tr3(
                    "Максимум 512 знаков",
                    "Up to 512 characters",
                    "Ең көбі 512 таңба",
                ));
            }
            let map = &mut self.draft.as_mut().unwrap().words;
            self.catalog.review.remove(&self.context);
            if value.is_empty() {
                map.remove(&self.context);
            } else {
                map.insert(self.context.clone(), value.into());
            }
            self.dirty = true;
        } else {
            let new = if field.limit == 0 {
                json!(value.parse::<i32>().map_err(|_| language.tr3(
                    "Нужно целое число",
                    "Enter a whole number",
                    "Бүтін сан керек"
                ))?)
            } else {
                if value.is_empty() {
                    return Err(language.tr3(
                        "Поле обязательно",
                        "Required field",
                        "Міндетті өріс",
                    ));
                }
                if value.chars().count() > field.limit {
                    return Err(language.tr3(
                        "Слишком длинный текст",
                        "Text is too long",
                        "Мәтін тым ұзын",
                    ));
                }
                json!(value)
            };
            let path = field.path.clone();
            if field.limit > 0 {
                self.catalog.revise(
                    self.draft.as_ref().unwrap(),
                    &path,
                    value,
                    language,
                    &mut self.notice,
                );
            }
            self.set(&path, new);
        }
        if field.limit > 0 {
            self.translated = field.translate;
            let d = self.draft.as_ref().unwrap();
            if !field.translate {
                self.catalog.refresh(d);
            }
            if let Page::Pair(pair) = &mut self.page {
                pair.scroll = [0; 2];
                if field.translate {
                    self.catalog
                        .set_missing(pair.index, !d.words.contains_key(&self.context));
                } else {
                    pair.index = self.catalog.index(d, &pair.path).unwrap_or(0);
                }
            }
        }
        self.editing = None;
        Ok(())
    }
}

impl ReaderUi {
    pub(super) fn enter_workshop(&mut self) {
        if self.workshop.is_none() {
            let mut s = Box::<Studio>::default();
            if let Some(root) = &self.games_root {
                match folioink_rpg::scan(root) {
                    Ok(all) => {
                        s.sources = all
                            .into_iter()
                            .filter(Adventure::editable)
                            .map(|mut a| {
                                let _ = a.preview_language(self.language.code());
                                a.release_translation();
                                a
                            })
                            .collect()
                    }
                    Err(_) => {
                        s.notice = self
                            .language
                            .tr3(
                                "Не удалось открыть папку игр",
                                "Cannot open games folder",
                                "Ойындар қалтасы ашылмады",
                            )
                            .into()
                    }
                }
            }
            self.workshop = Some(s);
        }
        self.games = None;
        self.panel = Some(Panel::Workshop);
        self.error = None;
        self.selected = 0;
    }

    pub(super) fn finish_trial(&mut self) {
        let s = self.workshop.as_mut().unwrap();
        self.games = None;
        self.panel = Some(Panel::Workshop);
        s.trial = None;
        self.selected = s.focus;
        s.notice = self
            .language
            .tr3(
                "Пробная партия завершена",
                "Playtest finished",
                "Сынақ ойыны аяқталды",
            )
            .into();
    }

    pub(super) fn workshop_back(&mut self) -> Result<Effect> {
        let s = self.workshop.as_mut().unwrap();
        self.error = None;
        s.notice.clear();
        if self.panel == Some(Panel::WorkshopText) {
            self.panel = Some(Panel::Workshop);
            self.selected = s.focus;
            s.editing = None;
        } else if let Some((page, selected)) = s.history.pop() {
            s.page = page;
            self.selected = selected;
        } else if matches!(s.page, Page::Start) {
            self.workshop = None;
            self.open_games();
            self.panel = Some(Panel::Games);
            self.selected = 0;
        } else if s.dirty {
            s.visit(Page::Discard, self.selected);
            self.selected = 0;
        } else {
            self.workshop = None;
            self.enter_workshop();
        }
        Ok(Effect::Redraw)
    }

    pub(super) fn submit_workshop(&mut self) -> Effect {
        let s = self.workshop.as_mut().unwrap();
        match s.edit(self.language) {
            Ok(()) => {
                self.panel = Some(Panel::Workshop);
                self.selected = s.focus;
                self.error = None;
            }
            Err(e) => self.error = Some(e.into()),
        }
        Effect::Redraw
    }

    pub(super) fn workshop_menu(&self) -> Vec<(String, Command)> {
        self.workshop
            .as_ref()
            .unwrap()
            .rows(self.language, self.device_available)
            .into_iter()
            .enumerate()
            .map(|(i, row)| (row.label, Command::Workshop(i)))
            .collect()
    }

    pub(super) fn workshop_command(&mut self, index: usize) -> Result<Effect> {
        let language = self.language;
        let t = |r, e, k| language.tr3(r, e, k);
        let Some(s) = self.workshop.as_mut() else {
            return Ok(Effect::Unchanged);
        };
        let Some(row) = s
            .rows(language, self.device_available)
            .into_iter()
            .nth(index)
        else {
            return Ok(Effect::Unchanged);
        };
        self.error = None;
        s.notice.clear();
        if !matches!(row.job, Job::Check | Job::Play | Job::Publish | Job::Mode) {
            self.selected = index;
        }
        match row.job {
            Job::UndoExit => return self.workshop_back(),
            Job::Discard => {
                self.workshop = None;
                self.enter_workshop();
            }
            Job::Browser => {
                self.device_event = Some(super::DeviceEvent::Workshop);
            }
            Job::New => {
                s.project(Draft::localized(language.code()), self.language, true);
                self.selected = 0;
            }
            Job::Copy(i) => match Draft::open(&s.sources[i]) {
                Ok(d) => {
                    s.project(d, self.language, false);
                    self.selected = 0;
                }
                Err(e) => s.notice = issue(language, &*e),
            },
            Job::SwitchTranslation => s.switch_translation(),
            Job::Mode => {
                s.translated = !s.translated;
            }
            Job::Go(page) => {
                s.visit(page, index);
                self.selected = 0;
            }
            Job::Pair(path) => {
                if let Some(selected) = s.open_pair(path, index) {
                    self.selected = selected;
                } else {
                    s.notice = t("Фраза не найдена", "Phrase not found", "Тіркес табылмады").into();
                }
            }
            Job::Step(step) => self.selected = s.move_pair(step),
            Job::Accept => {
                s.accept();
                self.selected = 1;
            }
            Job::Field(field) => {
                self.keyboard = keyboard::State::new(if field.limit > 0 {
                    s.text_language(field.translate)
                } else {
                    self.language
                });
                s.begin(field, row.label, language, index);
                self.panel = Some(Panel::WorkshopText);
                self.selected = 0;
            }
            Job::Set(path, value) => {
                s.set(&path, value);
                if matches!(s.page, Page::Endings(_)) {
                    return self.workshop_back();
                }
            }
            Job::ToggleLink(path, id) => {
                let data = &mut s.draft.as_mut().unwrap().data;
                let links = data.pointer_mut(&path).unwrap()["exits"]
                    .as_array_mut()
                    .unwrap();
                if let Some(i) = links.iter().position(|v| *v == id) {
                    links.remove(i);
                } else if links.len() < 12 {
                    links.push(json!(id));
                } else {
                    s.notice = t("Уже 12 переходов", "Already 12 exits", "12 өткел бар").into();
                    return Ok(Effect::Redraw);
                }
                s.dirty = true;
            }
            Job::Check | Job::Play | Job::Publish => {
                if matches!(row.job, Job::Publish)
                    && s.catalog.review.is_empty()
                    && s.catalog.has_other_reviews()
                {
                    s.switch_translation();
                }
                if matches!(row.job, Job::Publish)
                    && let Some(path) = s.review_path()
                {
                    self.selected = s.open_pair(Some(path), self.selected).unwrap_or(0);
                    s.notice = t(
                        "Проверьте перевод перед публикацией",
                        "Review translation before publishing",
                        "Жарияламас бұрын аударманы тексеріңіз",
                    )
                    .into();
                    return Ok(Effect::Redraw);
                }
                let Some(root) = &self.games_root else {
                    s.notice = t(
                        "Нужна папка библиотеки",
                        "Choose a library folder first",
                        "Кітапхана қалтасы қажет",
                    )
                    .into();
                    return Ok(Effect::Redraw);
                };
                let trial = match s.draft.as_ref().unwrap().stage(root) {
                    Ok(x) => x,
                    Err(e) => {
                        s.notice = issue(language, &*e);
                        return Ok(Effect::Redraw);
                    }
                };
                match row.job {
                    Job::Check => {
                        s.notice = t(
                            "Проверено · ошибок нет",
                            "Verified · no errors",
                            "Тексерілді · қате жоқ",
                        )
                        .into()
                    }
                    Job::Play => {
                        let a = trial.adventure().clone();
                        let language = s.text_language(s.translated);
                        s.focus = self.selected;
                        s.trial = Some(trial);
                        return self.start_trial(a, language);
                    }
                    _ => match trial.publish() {
                        Err(e) => s.notice = issue(language, &*e),
                        Ok(id) => {
                            self.workshop = None;
                            self.open_games();
                            self.panel = Some(Panel::Games);
                            self.show_published(&id);
                        }
                    },
                }
            }
            job => match s.add(job, s.text_language(false)) {
                Some(page) => {
                    s.catalog.refresh(s.draft.as_ref().unwrap());
                    s.visit(page, index);
                    self.selected = 0;
                }
                None => s.notice = t("Достигнут предел", "Limit reached", "Шекке жеттіңіз").into(),
            },
        }
        Ok(Effect::Redraw)
    }
}

fn issue(language: Language, e: &(dyn std::error::Error + Send + Sync + 'static)) -> String {
    let t = |r, e, k| language.tr3(r, e, k);
    let msg = e.to_string();
    if msg.contains("KiB") || msg.contains("MiB") || msg == "translations" {
        t(
            "Для этого модуля нужна Мастерская на ПК",
            "Open this large module on desktop",
            "Бұл модульді компьютердегі шеберханада ашыңыз",
        )
        .into()
    } else if msg == "128" {
        t(
            "На полке уже 128 игр",
            "Shelf full · 128 games",
            "Сөреде 128 ойын бар",
        )
        .into()
    } else if e.is::<std::io::Error>() {
        t(
            "Проверьте карту и свободное место",
            "Check storage and free space",
            "Карта мен бос орынды тексеріңіз",
        )
        .into()
    } else if language == Language::Russian {
        msg
    } else {
        t(
            "Ошибка проверки",
            "Invalid data · check values and links",
            "Тексеру қатесі",
        )
        .into()
    }
}
