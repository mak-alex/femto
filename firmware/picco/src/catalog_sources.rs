//! Public sources are deliberately independent of the optional authenticated
//! profile. Each line in catalog.urls is URL or URL<TAB>name, optionally
//! prefixed by foliowake<TAB>. Never include secrets in display names.
use super::{
    Action, CatalogMenu, FLIBUSTA, MAX_SOURCE_BYTES, MAX_SOURCES, SOURCES, SourceKind, foliowake,
    tr, valid_url,
};
use folioink_reader::ui::ReaderUi;
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

const HIDE: &str = "# hide-flibusta";
const MAX_NAME: usize = 96;
const FOLIOWAKE: &str = "foliowake\t";

fn address(kind: SourceKind, url: &str) -> Result<String, String> {
    match kind {
        SourceKind::Opds => valid_url(url).map(|_| url.to_owned()),
        SourceKind::FolioWake => {
            foliowake::normalize(url).map_err(|_| "Invalid FolioWake address".into())
        }
    }
}

fn kind_of(line: &str) -> (SourceKind, &str) {
    match line.strip_prefix(FOLIOWAKE) {
        Some(url) => (SourceKind::FolioWake, url),
        None => (SourceKind::Opds, line),
    }
}

pub(super) fn parse_address(line: &str) -> Result<(SourceKind, String), String> {
    let (kind, url) = kind_of(line);
    Ok((kind, address(kind, url)?))
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Entry {
    kind: SourceKind,
    url: String,
    name: String,
}
impl Entry {
    fn label(&self) -> Result<String, String> {
        let parsed = valid_url(&self.url)?;
        let name = if self.name.is_empty() && self.kind == SourceKind::FolioWake {
            "FolioWake"
        } else if self.name.is_empty() {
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
        let problem = tr(
            ui,
            "Check catalog.urls",
            "Проверьте catalog.urls",
            "catalog.urls файлын тексеріңіз",
        );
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
            let (kind, rest) = kind_of(line);
            let (source, name) = rest.split_once('\t').unwrap_or((rest, ""));
            let url = address(kind, source).map_err(|_| problem)?;
            if name.len() > MAX_NAME
                || name.chars().any(char::is_control)
                || list.entries.len() == MAX_SOURCES
            {
                return Err(problem.into());
            }
            list.entries.push(Entry {
                kind,
                url,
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
            if entry.kind == SourceKind::FolioWake {
                text.push_str(FOLIOWAKE);
            }
            text.push_str(&entry.url);
            if !entry.name.is_empty() {
                text.push('\t');
                text.push_str(&entry.name);
            }
            text.push('\n');
        }
        if text.len() as u64 > MAX_SOURCE_BYTES || self.entries.len() > MAX_SOURCES {
            return Err(tr(
                ui,
                "Catalog list full",
                "Список каталогов заполнен",
                "Каталог тізімі толды",
            )
            .into());
        }
        folioink_reader::state::atomic_write(&root.join(SOURCES), text.as_bytes()).map_err(|_| {
            tr(
                ui,
                "Cannot save catalogs",
                "Не удалось сохранить каталоги",
                "Каталогтар сақталмады",
            )
            .to_owned()
        })
    }
    /// Keep credentials if writing the SD card fails, or another entry still
    /// refers to this pairing. Only forget the exact old URL after commit.
    fn save_replacing(
        &self,
        menu: &CatalogMenu,
        previous: Option<&Entry>,
        ui: &ReaderUi,
    ) -> Result<(), String> {
        self.save(&menu.directory, ui)?;
        if let Some(old) = previous
            && old.kind == SourceKind::FolioWake
            && !self
                .entries
                .iter()
                .any(|e| e.kind == old.kind && e.url == old.url)
        {
            menu.forget_pair(&old.url, ui)?;
        }
        Ok(())
    }
    /// A card/file may have changed since the edit or confirmation opened.
    fn index(&self, entry: &Entry, ui: &ReaderUi) -> Result<usize, String> {
        self.entries.iter().position(|e| e == entry).ok_or_else(|| {
            tr(
                ui,
                "Catalog list changed",
                "Список каталогов изменился",
                "Каталог тізімі өзгерді",
            )
            .into()
        })
    }
}

pub(super) enum Editor {
    Add(SourceKind),
    Manage,
    Edit(Entry),
    Confirm(Entry),
    Forget(Entry),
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
    Forget,
    ConfirmForget,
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
        self.active_kind = SourceKind::Opds;
        self.adjacent = [None, None];
        self.paired = None;
        self.fingerprint = None;
        self.actions.clear();
        let mut rows = Vec::new();
        let saved = Sources::load(&self.directory, ui);
        let configured = (!self.source.is_empty()).then_some(self.source.as_str());
        let builtin = (!saved.as_ref().is_ok_and(|s| s.hidden)).then_some(FLIBUSTA);
        let entries = configured
            .into_iter()
            .map(|url| Entry {
                kind: self.profile_kind,
                url: url.into(),
                name: match self.profile_kind {
                    SourceKind::FolioWake => tr(
                        ui,
                        "FolioWake · My catalog",
                        "FolioWake · Мой каталог",
                        "FolioWake · Менің каталогым",
                    ),
                    SourceKind::Opds => tr(ui, "My catalog", "Мой каталог", "Менің каталогым"),
                }
                .into(),
            })
            .chain(builtin.map(|url| Entry {
                kind: SourceKind::Opds,
                url: url.into(),
                name: tr(ui, "Flibusta", "Флибуста", "Флибуста").into(),
            }))
            .chain(
                saved
                    .as_ref()
                    .into_iter()
                    .flat_map(|s| s.entries.iter().cloned()),
            );
        for entry in entries {
            if self.actions.iter().any(
                |a| matches!(a,Action::Source{url,kind,..} if *url==entry.url && *kind==entry.kind),
            ) {
                continue;
            }
            rows.push(entry.label()?);
            self.actions.push(Action::Source {
                configured: self.profile_kind == entry.kind
                    && configured == Some(entry.url.as_str()),
                kind: entry.kind,
                url: entry.url,
            });
        }
        rows.push(
            tr(
                ui,
                "Add OPDS catalog\nHTTP or HTTPS address",
                "Добавить каталог OPDS\nАдрес HTTP или HTTPS",
                "OPDS каталогын қосу\nHTTP немесе HTTPS мекенжайы",
            )
            .into(),
        );
        self.actions.push(Action::AddSource(SourceKind::Opds));
        rows.push(
            tr(
                ui,
                "Add FolioWake\nRead online as a guest",
                "Добавить FolioWake\nЧтение онлайн в гостевом режиме",
                "FolioWake қосу\nҚонақ ретінде онлайн оқу",
            )
            .into(),
        );
        self.actions.push(Action::AddSource(SourceKind::FolioWake));
        rows.push(
            tr(
                ui,
                "Manage catalogs\nEdit, hide or remove",
                "Управление\nИзменить, скрыть или удалить",
                "Каталогтарды басқару\nӨңдеу, жасыру немесе жою",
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
                    "Wi-Fi баптаулары\nЖеліні таңдау",
                )
                .into(),
            );
            self.actions.push(Action::Wifi);
        }
        ui.set_catalog_view(
            tr(ui, "OPDS catalogs", "Каталоги OPDS", "OPDS каталогтары"),
            &rows,
        )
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
            Editor::Add(_) => return self.sources(ui),
            Editor::Manage => {
                let saved = Sources::load(&self.directory, ui)?;
                for entry in saved.entries {
                    add(entry.label()?, EditAction::Edit(entry));
                }
                if self.source != FLIBUSTA {
                    add(
                        if saved.hidden {
                            tr(
                                ui,
                                "Show Flibusta",
                                "Показать Флибусту",
                                "Флибустаны көрсету",
                            )
                        } else {
                            tr(ui, "Hide Flibusta", "Скрыть Флибусту", "Флибустаны жасыру")
                        }
                        .into(),
                        EditAction::ToggleFlibusta,
                    );
                }
                add(tr(ui, "Done", "Готово", "Дайын").into(), EditAction::Cancel);
                tr(ui, "Manage catalogs", "Управление", "Каталогтарды басқару")
            }
            Editor::Edit(entry) => {
                let label = entry.label()?;
                let (name, address) = label.split_once('\n').unwrap();
                add(
                    format!(
                        "{}\n{name}",
                        tr(ui, "Rename", "Изменить название", "Атауын өзгерту")
                    ),
                    EditAction::Name,
                );
                add(
                    format!(
                        "{}\n{address}",
                        tr(ui, "Change URL", "Изменить адрес", "URL өзгерту")
                    ),
                    EditAction::Address,
                );
                add(
                    tr(ui, "Remove from list", "Удалить из списка", "Тізімнен жою").into(),
                    EditAction::Delete,
                );
                if entry.kind == SourceKind::FolioWake
                    && !matches!(self.profiles.load(&entry.url), Ok(None))
                {
                    add(
                        tr(
                            ui,
                            "Forget device pairing",
                            "Удалить привязку",
                            "Құрылғы байланысын үзу",
                        )
                        .into(),
                        EditAction::Forget,
                    );
                }
                add(tr(ui, "Done", "Готово", "Дайын").into(), EditAction::Cancel);
                tr(ui, "Edit catalog", "Изменить каталог", "Каталогты өңдеу")
            }
            Editor::Forget(entry) => {
                add(
                    tr(ui, "Cancel", "Отмена", "Бас тарту").into(),
                    EditAction::Cancel,
                );
                add(
                    format!(
                        "{}\n{}",
                        tr(ui, "Forget pairing", "Удалить привязку", "Байланысты үзу"),
                        entry.url
                    ),
                    EditAction::ConfirmForget,
                );
                tr(
                    ui,
                    "Forget pairing?",
                    "Удалить привязку?",
                    "Байланыс үзілсін бе?",
                )
            }
            Editor::Confirm(entry) => {
                add(
                    tr(ui, "Cancel", "Отмена", "Бас тарту").into(),
                    EditAction::Cancel,
                );
                add(
                    format!(
                        "{}\n{}",
                        tr(ui, "Remove", "Удалить", "Жою"),
                        entry.label()?.lines().next().unwrap_or("OPDS")
                    ),
                    EditAction::Confirm,
                );
                tr(
                    ui,
                    "Remove catalog?",
                    "Удалить каталог?",
                    "Каталог жойылсын ба?",
                )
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
            Some(Editor::Confirm(entry) | Editor::Forget(entry)) => {
                self.editor(Editor::Edit(entry.clone()), ui)
            }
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
            (EditAction::Forget, Some(Editor::Edit(entry))) => {
                self.editor(Editor::Forget(entry.clone()), ui)
            }
            (EditAction::ConfirmForget, Some(Editor::Forget(entry))) => {
                Sources::load(&self.directory, ui)?.index(entry, ui)?;
                self.forget_pair(&entry.url, ui)?;
                self.editor(Editor::Edit(entry.clone()), ui)
            }
            (EditAction::Name, Some(Editor::Edit(entry))) => {
                ui.open_catalog_name(&entry.name);
                Ok(())
            }
            (EditAction::Address, Some(Editor::Edit(entry))) => {
                match entry.kind {
                    SourceKind::Opds => ui.open_catalog_url(&entry.url),
                    SourceKind::FolioWake => ui.open_foliowake_url(&entry.url),
                }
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
                let i = saved.index(entry, ui)?;
                saved.entries.remove(i);
                saved.save_replacing(self, Some(entry), ui)?;
                self.editor(Editor::Manage, ui)
            }
            _ => self.editor_back(ui),
        }
    }
    pub(super) fn save_source(&mut self, name: bool, ui: &mut ReaderUi) -> Result<(), String> {
        let mut saved = Sources::load(&self.directory, ui)?;
        let (editing, kind, previous) = match &self.editor {
            Some(Editor::Edit(entry)) => (Some(saved.index(entry, ui)?), entry.kind, Some(entry)),
            Some(Editor::Add(kind)) if !name => (None, *kind, None),
            _ => return Ok(()),
        };
        let input = ui.query().trim();
        if let (true, Some(i)) = (name, editing) {
            if input.len() > MAX_NAME || input.chars().any(char::is_control) {
                return Err(tr(ui, "Invalid name", "Проверьте название", "Атауы жарамсыз").into());
            }
            saved.entries[i].name = input.into();
        } else {
            let input = address(kind, input).map_err(|_| {
                tr(
                    ui,
                    "Invalid catalog URL",
                    "Проверьте адрес каталога",
                    "Каталог URL-і жарамсыз",
                )
            })?;
            let parsed = valid_url(&input)?;
            let same = |url: &str| valid_url(url).ok().as_ref() == Some(&parsed);
            if editing.is_none()
                && let Some(i) = self.actions.iter().position(
                    |a| matches!(a,Action::Source{url,kind:k,..} if *k==kind && same(url)),
                )
            {
                self.source_position = i;
                return self.sources(ui);
            }
            if (kind == self.profile_kind && same(&self.source))
                || (kind == SourceKind::Opds && same(FLIBUSTA))
                || saved
                    .entries
                    .iter()
                    .enumerate()
                    .any(|(i, e)| editing != Some(i) && e.kind == kind && same(&e.url))
            {
                return Err(tr(
                    ui,
                    "Catalog already exists",
                    "Каталог уже есть в списке",
                    "Каталог бар",
                )
                .into());
            }
            if let Some(i) = editing {
                saved.entries[i].url = input;
            } else {
                self.source_position = self
                    .actions
                    .iter()
                    .take_while(|a| matches!(a, Action::Source { .. }))
                    .count();
                saved.entries.push(Entry {
                    kind,
                    url: input,
                    name: String::new(),
                });
            }
        }
        saved.save_replacing(self, previous, ui)?;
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
    use folioink_reader::ui::CatalogEvent;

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
        step!(Activate(5)); // manage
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
        assert!(matches!(
            menu.actions[1],
            Action::AddSource(SourceKind::Opds)
        ));
        step!(Activate(3)); // manage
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
        for e in [Open, Activate(4), Activate(0), Activate(2)] {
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

    #[test]
    fn pairing_changes_only_after_the_last_matching_source_was_saved() {
        use std::fs;
        const GUEST: &str = "http://10.0.0.2/";
        const NEW: &str = "http://10.0.0.4:17410/";
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(SOURCES);
        let mut menu = CatalogMenu::presets(root.path().into());
        menu.set_foliowake_state(&root.path().join("state"));
        let profile = super::super::pairing::test_profile(GUEST, "https://10.0.0.2/");
        menu.profiles.save(&profile).unwrap();
        let mut ui = ReaderUi::default();
        let line = format!("foliowake\t{GUEST}\n");
        // A valid list at its size limit cannot accept the longer new URL.
        let mut full = line.clone();
        for n in 0..5 {
            full.push_str(&format!("https://books{n}.test/"));
            let remaining = MAX_SOURCE_BYTES as usize - full.len();
            full.push_str(&"a".repeat(remaining / (5 - n) - 1));
            full.push('\n');
        }
        fs::write(&path, &full).unwrap();
        let entry = Sources::load(root.path(), &ui).unwrap().entries.remove(0);
        menu.editor = Some(Editor::Edit(entry.clone()));
        ui.open_foliowake_url(NEW);
        assert!(menu.save_source(false, &mut ui).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), full);
        assert!(menu.profiles.load(GUEST).unwrap().is_some());

        // Manually edited cards can have duplicates. Keep their shared key.
        fs::write(&path, line.repeat(2)).unwrap();
        menu.editor = Some(Editor::Confirm(entry.clone()));
        menu.manage(EditAction::Confirm, &mut ui).unwrap();
        assert!(menu.profiles.load(GUEST).unwrap().is_some());
        menu.editor = Some(Editor::Edit(entry));
        ui.open_foliowake_url(NEW);
        menu.save_source(false, &mut ui).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            format!("foliowake\t{NEW}\n")
        );
        assert!(menu.profiles.load(GUEST).unwrap().is_none());
        assert!(menu.profiles.load(NEW).unwrap().is_none());
    }
}
