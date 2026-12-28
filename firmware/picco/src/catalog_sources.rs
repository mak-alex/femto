//! Public sources are deliberately independent of the optional authenticated
//! profile. Each line in catalog.urls is URL or URL<TAB>name. Older URL-only
//! files are also accepted. Never include secrets in display names.
use super::{Action, CatalogMenu, FLIBUSTA, MAX_SOURCE_BYTES, MAX_SOURCES, SOURCES, tr, valid_url};
use femto_reader::ui::ReaderUi;
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

const HIDE: &str = "# hide-flibusta";
const MAX_NAME: usize = 96;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Entry {
    url: String,
    name: String,
}
impl Entry {
    fn label(&self) -> Result<String, String> {
        let parsed = valid_url(&self.url)?;
        let name = if self.name.is_empty() {
            parsed.host_str().unwrap_or("OPDS")
        } else {
            &self.name
        };
        // Query strings can contain credentials. Show them only in the URL editor.
        Ok(format!(
            "{name}\n{}{}",
            parsed.origin().ascii_serialization(),
            parsed.path()
        ))
    }
}

#[derive(Default)]
struct Sources {
    hidden: bool,
    entries: Vec<Entry>,
}
impl Sources {
    fn load(root: &Path, ui: &ReaderUi) -> Result<Self, String> {
        let problem = tr(ui, "Check catalog.urls", "Проверьте catalog.urls");
        let mut list = Self::default();
        let file = match File::open(root.join(SOURCES)) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(list),
            Err(_) => return Err(problem.into()),
        };
        let mut text = String::new();
        file.take(MAX_SOURCE_BYTES + 1)
            .read_to_string(&mut text)
            .map_err(|_| problem)?;
        if text.len() as u64 > MAX_SOURCE_BYTES {
            return Err(problem.into());
        }
        for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
            if line == HIDE {
                list.hidden = true;
                continue;
            }
            let (url, name) = line.split_once('\t').unwrap_or((line, ""));
            valid_url(url).map_err(|_| problem)?;
            if name.len() > MAX_NAME
                || name.chars().any(char::is_control)
                || list.entries.len() == MAX_SOURCES
            {
                return Err(problem.into());
            }
            list.entries.push(Entry {
                url: url.to_owned(),
                name: name.to_owned(),
            });
        }
        Ok(list)
    }
    fn save(&self, root: &Path, ui: &ReaderUi) -> Result<(), String> {
        let mut text = String::new();
        if self.hidden {
            text.push_str(HIDE);
            text.push('\n');
        }
        for entry in &self.entries {
            text.push_str(&entry.url);
            if !entry.name.is_empty() {
                text.push('\t');
                text.push_str(&entry.name);
            }
            text.push('\n');
        }
        if text.len() as u64 > MAX_SOURCE_BYTES || self.entries.len() > MAX_SOURCES {
            return Err(tr(ui, "Catalog list full", "Список каталогов заполнен").into());
        }
        femto_reader::state::atomic_write(&root.join(SOURCES), text.as_bytes())
            .map_err(|_| tr(ui, "Cannot save catalogs", "Не удалось сохранить каталоги").to_owned())
    }
    /// A card/file may have changed since the edit or confirmation opened.
    fn index(&self, entry: &Entry, ui: &ReaderUi) -> Result<usize, String> {
        self.entries
            .iter()
            .position(|e| e == entry)
            .ok_or_else(|| tr(ui, "Catalog list changed", "Список каталогов изменился").into())
    }
}

pub(super) enum Editor {
    Manage,
    Edit(Entry),
    Confirm(Entry),
}

#[derive(Clone)]
pub(super) enum EditAction {
    Manage,
    ToggleFlibusta,
    Edit(Entry),
    Name,
    Address,
    Delete,
    Confirm,
    Cancel,
}

impl CatalogMenu {
    pub(super) fn sources(&mut self, ui: &mut ReaderUi) -> Result<(), String> {
        self.detail = false;
        self.editor = None;
        self.search = None;
        self.browser = None;
        self.next_page = None;
        self.above.clear();
        self.configured_active = false;
        self.actions.clear();
        let mut rows = Vec::new();
        let saved = Sources::load(&self.directory, ui);
        let configured = (!self.source.is_empty()).then_some(self.source.as_str());
        let builtin = (!saved.as_ref().is_ok_and(|s| s.hidden)).then_some(FLIBUSTA);
        let entries = configured
            .into_iter()
            .map(|url| Entry {
                url: url.into(),
                name: tr(ui, "My catalog", "Мой каталог").into(),
            })
            .chain(builtin.map(|url| Entry {
                url: url.into(),
                name: tr(ui, "Flibusta", "Флибуста").into(),
            }))
            .chain(
                saved
                    .as_ref()
                    .into_iter()
                    .flat_map(|s| s.entries.iter().cloned()),
            );
        for entry in entries {
            if self
                .actions
                .iter()
                .any(|a| matches!(a,Action::Source{url,..} if *url==entry.url))
            {
                continue;
            }
            rows.push(entry.label()?);
            self.actions.push(Action::Source {
                configured: configured == Some(entry.url.as_str()),
                url: entry.url,
            });
        }
        rows.push(
            tr(
                ui,
                "Add catalog\nHTTP or HTTPS address",
                "Добавить каталог\nАдрес HTTP или HTTPS",
            )
            .into(),
        );
        self.actions.push(Action::AddSource);
        rows.push(
            tr(
                ui,
                "Manage catalogs\nEdit, hide or remove",
                "Управление\nИзменить, скрыть или удалить",
            )
            .into(),
        );
        self.actions.push(Action::Manage(EditAction::Manage));
        #[cfg(target_os = "espidf")]
        {
            rows.push(
                tr(
                    ui,
                    "Wi-Fi settings\nChoose a network",
                    "Настроить Wi-Fi\nВыбрать сеть",
                )
                .into(),
            );
            self.actions.push(Action::Wifi);
        }
        ui.set_catalog_view(tr(ui, "OPDS catalogs", "Каталоги OPDS"), &rows)
            .map_err(|e| e.to_string())?;
        ui.set_catalog_icons(self.actions.iter().map(Action::icon));
        ui.set_catalog_position(self.source_position.min(rows.len() - 1));
        if let Err(e) = saved {
            ui.show_error(e);
        }
        Ok(())
    }
    fn editor(&mut self, next: Editor, ui: &mut ReaderUi) -> Result<(), String> {
        let mut rows = Vec::new();
        let mut actions = Vec::new();
        let mut add = |label: String, action: EditAction| {
            rows.push(label);
            actions.push(Action::Manage(action));
        };
        let title = match &next {
            Editor::Manage => {
                let saved = Sources::load(&self.directory, ui)?;
                for entry in saved.entries {
                    add(entry.label()?, EditAction::Edit(entry));
                }
                if self.source != FLIBUSTA {
                    add(
                        if saved.hidden {
                            tr(ui, "Show Flibusta", "Показать Флибусту")
                        } else {
                            tr(ui, "Hide Flibusta", "Скрыть Флибусту")
                        }
                        .into(),
                        EditAction::ToggleFlibusta,
                    );
                }
                add(tr(ui, "Done", "Готово").into(), EditAction::Cancel);
                tr(ui, "Manage catalogs", "Управление")
            }
            Editor::Edit(entry) => {
                let label = entry.label()?;
                let (name, address) = label.split_once('\n').unwrap();
                add(
                    format!("{}\n{name}", tr(ui, "Rename", "Изменить название")),
                    EditAction::Name,
                );
                add(
                    format!("{}\n{address}", tr(ui, "Change URL", "Изменить адрес")),
                    EditAction::Address,
                );
                add(
                    tr(ui, "Remove from list", "Удалить из списка").into(),
                    EditAction::Delete,
                );
                add(tr(ui, "Done", "Готово").into(), EditAction::Cancel);
                tr(ui, "Edit catalog", "Изменить каталог")
            }
            Editor::Confirm(entry) => {
                add(tr(ui, "Cancel", "Отмена").into(), EditAction::Cancel);
                add(
                    format!(
                        "{}\n{}",
                        tr(ui, "Remove", "Удалить"),
                        entry.label()?.lines().next().unwrap_or("OPDS")
                    ),
                    EditAction::Confirm,
                );
                tr(ui, "Remove catalog?", "Удалить каталог?")
            }
        };
        ui.set_catalog_view(title, &rows)
            .map_err(|e| e.to_string())?;
        ui.set_catalog_icons(actions.iter().map(Action::icon));
        ui.set_catalog_position(0);
        self.actions = actions;
        self.editor = Some(next);
        Ok(())
    }
    pub(super) fn editor_back(&mut self, ui: &mut ReaderUi) -> Result<(), String> {
        match &self.editor {
            Some(Editor::Confirm(entry)) => self.editor(Editor::Edit(entry.clone()), ui),
            Some(Editor::Edit(entry)) if ui.is_editing() => {
                self.editor(Editor::Edit(entry.clone()), ui)
            }
            Some(Editor::Edit(_)) => self.editor(Editor::Manage, ui),
            _ => self.sources(ui),
        }
    }
    pub(super) fn manage(&mut self, action: EditAction, ui: &mut ReaderUi) -> Result<(), String> {
        match (action, &self.editor) {
            (EditAction::Manage, _) => self.editor(Editor::Manage, ui),
            (EditAction::Edit(entry), _) => self.editor(Editor::Edit(entry), ui),
            (EditAction::Delete, Some(Editor::Edit(entry))) => {
                self.editor(Editor::Confirm(entry.clone()), ui)
            }
            (EditAction::Name, Some(Editor::Edit(entry))) => {
                ui.open_catalog_name(&entry.name);
                Ok(())
            }
            (EditAction::Address, Some(Editor::Edit(entry))) => {
                ui.open_catalog_url(&entry.url);
                Ok(())
            }
            (EditAction::ToggleFlibusta, Some(Editor::Manage)) => {
                let mut saved = Sources::load(&self.directory, ui)?;
                saved.hidden = !saved.hidden;
                saved.save(&self.directory, ui)?;
                self.editor(Editor::Manage, ui)
            }
            (EditAction::Confirm, Some(Editor::Confirm(entry))) => {
                let mut saved = Sources::load(&self.directory, ui)?;
                saved.entries.remove(saved.index(entry, ui)?);
                saved.save(&self.directory, ui)?;
                self.editor(Editor::Manage, ui)
            }
            _ => self.editor_back(ui),
        }
    }
    pub(super) fn save_source(&mut self, name: bool, ui: &mut ReaderUi) -> Result<(), String> {
        let mut saved = Sources::load(&self.directory, ui)?;
        let editing = match &self.editor {
            Some(Editor::Edit(entry)) => Some(saved.index(entry, ui)?),
            None if !name => None,
            _ => return Ok(()),
        };
        let input = ui.query().trim();
        if let (true, Some(i)) = (name, editing) {
            if input.len() > MAX_NAME || input.chars().any(char::is_control) {
                return Err(tr(ui, "Invalid name", "Проверьте название").into());
            }
            saved.entries[i].name = input.into();
        } else {
            let parsed = valid_url(input)
                .map_err(|_| tr(ui, "Invalid catalog URL", "Проверьте адрес каталога"))?;
            let same = |url: &str| valid_url(url).ok().as_ref() == Some(&parsed);
            if editing.is_none()
                && let Some(i) = self
                    .actions
                    .iter()
                    .position(|a| matches!(a,Action::Source{url,..} if same(url)))
            {
                self.source_position = i;
                return self.sources(ui);
            }
            if same(&self.source)
                || same(FLIBUSTA)
                || saved
                    .entries
                    .iter()
                    .enumerate()
                    .any(|(i, e)| editing != Some(i) && same(&e.url))
            {
                return Err(tr(ui, "Catalog already exists", "Каталог уже есть в списке").into());
            }
            if let Some(i) = editing {
                saved.entries[i].url = input.into();
            } else {
                saved.entries.push(Entry {
                    url: input.into(),
                    name: String::new(),
                });
            }
        }
        saved.save(&self.directory, ui)?;
        if let Some(i) = editing {
            self.editor(Editor::Edit(saved.entries[i].clone()), ui)
        } else {
            self.sources(ui)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Jobs;
    use super::*;
    use femto_reader::ui::CatalogEvent;

    #[test]
    fn edit_public_source_then_cancel_and_confirm_deletion() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(SOURCES);
        let profile = root.path().join("catalog.url");
        std::fs::write(&profile, "https://private.test/opds").unwrap();
        std::fs::write(&path, "https://books.test/opds\n").unwrap();
        let mut menu = CatalogMenu::load_from(root.path()).unwrap().unwrap();
        let mut worker = Jobs::default();
        let mut ui = ReaderUi::default();
        macro_rules! step {
            ($e:expr) => {{
                menu.event($e, &mut worker, &mut ui).unwrap();
                assert!(!worker.is_busy());
            }};
        }
        use CatalogEvent::{Activate, Back, Open};
        step!(Open);
        assert!(matches!(
            menu.actions[0],
            Action::Source {
                configured: true,
                ..
            }
        ));
        step!(Activate(4)); // manage
        step!(Activate(0)); // public entry
        step!(Activate(0)); // edit name
        for c in "Моя полка".chars() {
            ui.type_char(c);
        }
        ui.submit_search();
        let submit = ui.take_catalog_event().unwrap();
        assert_eq!(submit, CatalogEvent::SetName);
        step!(submit);
        step!(Activate(1)); // edit URL
        assert_eq!(ui.query(), "https://books.test/opds");
        ui.type_char('2');
        ui.submit_search();
        let submit = ui.take_catalog_event().unwrap();
        step!(submit);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "https://books.test/opds2\tМоя полка\n"
        );
        step!(Activate(2)); // remove?
        step!(Back);
        assert_eq!(Sources::load(root.path(), &ui).unwrap().entries.len(), 1);
        step!(Activate(2));
        step!(Activate(1));
        assert!(Sources::load(root.path(), &ui).unwrap().entries.is_empty());
        step!(Activate(0)); // hide Flibusta
        step!(Back);
        assert!(matches!(menu.actions[1], Action::AddSource));
        step!(Activate(2)); // manage
        step!(Activate(0)); // restore
        step!(Back);
        assert!(matches!(&menu.actions[1],Action::Source{url,..} if url==FLIBUSTA));
        assert_eq!(
            std::fs::read_to_string(&profile).unwrap(),
            "https://private.test/opds"
        );
    }

    #[test]
    fn invalid_or_changed_card_cannot_overwrite_another_list() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(SOURCES);
        let mut menu = CatalogMenu::presets(root.path().into());
        let mut ui = ReaderUi::default();
        let mut jobs = Jobs::default();
        use CatalogEvent::{Activate, Open};
        std::fs::write(&path, "https://one.example/opds").unwrap();
        for e in [Open, Activate(3), Activate(0), Activate(2)] {
            menu.event(e, &mut jobs, &mut ui).unwrap();
        }
        for changed in [
            "https://two.example/opds",
            "Broken",
            "https://user:pass@host/opds",
            "https://host/opds\tname\tbad",
        ] {
            std::fs::write(&path, changed).unwrap();
            assert!(menu.event(Activate(1), &mut jobs, &mut ui).is_err());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), changed);
        }
    }
}
