//! FolioWake guest discovery, explicit confirmation and restoration.
//! Never fall back to the public LAN connection on a trusted request.
use super::{
    Action, BasicAuth, CatalogMenu, Jobs, Request, Search, SourceKind, TransportFactory, pairing,
    request_transport, tr, valid_url,
};
use folioink_catalog::http;
use folioink_reader::ui::ReaderUi;
use std::{net::Ipv4Addr, sync::Arc};

pub(super) struct Connection {
    paired: Option<Arc<pairing::Profile>>,
    auth: Option<BasicAuth>,
    factory: Option<TransportFactory>,
    origins: Vec<String>,
}

impl Connection {
    pub(super) fn open(self) -> Result<(Box<dyn http::Transport>, Option<BasicAuth>), http::Error> {
        if let Some(profile) = self.paired {
            return Ok((profile.transport()?, Some(profile.auth()?)));
        }
        Ok((
            request_transport(self.factory.as_ref(), &self.origins)?,
            self.auth,
        ))
    }
}

impl CatalogMenu {
    #[cfg(not(target_os = "espidf"))]
    pub(crate) fn set_foliowake_state(&mut self, state: &std::path::Path) {
        self.profiles.set_state_path(state);
    }

    pub(super) fn connection(&self) -> Connection {
        Connection {
            paired: self.paired.clone(),
            auth: if self.configured_active {
                self.auth.clone()
            } else {
                None
            },
            factory: self.transport.clone(),
            origins: self.origins.clone(),
        }
    }

    fn routed(&self, url: &str) -> bool {
        self.origins
            .iter()
            .any(|origin| valid_url(origin).is_ok_and(|v| v.as_str() == url))
    }

    pub(super) fn can_pair(&self, source: &str) -> bool {
        if self.active_kind != SourceKind::FolioWake
            || self.configured_active
            || self.paired.is_some()
            || self.routed(source)
        {
            return false;
        }
        valid_url(source).is_ok_and(|url| {
            url.scheme() == "http"
                && url.path() == "/"
                && url.query().is_none()
                && url
                    .host_str()
                    .and_then(|s| s.parse::<Ipv4Addr>().ok())
                    .is_some_and(|ip| ip.is_private())
        })
    }

    pub(super) fn start_source(
        &self,
        url: &str,
        kind: SourceKind,
        configured: bool,
        ui: &ReaderUi,
    ) -> Result<(String, Option<Arc<pairing::Profile>>), String> {
        if kind == SourceKind::FolioWake && !configured {
            let problem = tr(
                ui,
                "Check FolioWake pairing",
                "Проверьте привязку FolioWake",
                "FolioWake байланысын тексеріңіз",
            );
            if let Some(profile) = self.profiles.load(url).map_err(|_| problem)? {
                if self.routed(url) || self.routed(&profile.address) {
                    return Err(tr(
                        ui,
                        "Pairing requires LAN",
                        "Привязка работает в локальной сети",
                        "Жергілікті желі қажет",
                    )
                    .into());
                }
                return Ok((profile.address.clone(), Some(Arc::new(profile))));
            }
        }
        Ok((url.into(), None))
    }

    pub(super) fn show_fingerprint(
        &mut self,
        manifest: Box<pairing::Manifest>,
        ui: &mut ReaderUi,
    ) -> Result<(), String> {
        let hex = &manifest.sha256;
        if hex.len() != 64
            || !hex.bytes().all(|b| b.is_ascii_hexdigit())
            || self.routed(&manifest.address)
            || !self.can_pair(&manifest.source)
            || !self
                .browser
                .as_ref()
                .is_some_and(|b| b.current().source == manifest.source)
        {
            return Err(tr(
                ui,
                "Check server address",
                "Проверьте адрес сервера",
                "Сервер мекенжайын тексеріңіз",
            )
            .into());
        }
        let group = |start: usize| {
            format!(
                "{} {}\n{} {}",
                &hex[start..start + 8],
                &hex[start + 8..start + 16],
                &hex[start + 16..start + 24],
                &hex[start + 24..start + 32]
            )
        };
        let rows = [
            format!("FolioWake\n{}", manifest.address),
            tr(
                ui,
                "Compare SHA-256 with your server",
                "Сверьте SHA-256 с сервером",
                "SHA-256 мәнін сервермен салыстырыңыз",
            )
            .into(),
            group(0),
            group(32),
            tr(ui, "Cancel", "Отмена", "Бас тарту").into(),
            tr(
                ui,
                "Match · Connect",
                "Совпадает · Подключить",
                "Сәйкес · Қосу",
            )
            .into(),
        ];
        ui.set_catalog_view(
            tr(
                ui,
                "Verify fingerprint",
                "Проверка ключа",
                "Таңбаны тексеру",
            ),
            &rows,
        )
        .map_err(|e| e.to_string())?;
        self.detail = true;
        self.actions = vec![
            Action::None,
            Action::None,
            Action::None,
            Action::None,
            Action::Back,
            Action::Trust,
        ];
        ui.set_catalog_icons(self.actions.iter().map(Action::icon));
        ui.set_catalog_position(4);
        self.fingerprint = Some(manifest);
        Ok(())
    }

    pub(super) fn save_pair(
        &mut self,
        profile: pairing::Profile,
        worker: &mut Jobs,
        ui: &mut ReaderUi,
    ) -> Result<(), String> {
        if !self.can_pair(&profile.source)
            || self.routed(&profile.address)
            || !self
                .browser
                .as_ref()
                .is_some_and(|b| b.current().source == profile.source)
        {
            return Err(tr(
                ui,
                "Catalog has changed",
                "Каталог изменился",
                "Каталог өзгерді",
            )
            .into());
        }
        self.profiles.save(&profile).map_err(|_| {
            tr(
                ui,
                "Could not save pairing",
                "Не удалось сохранить привязку",
                "Байланыс сақталмады",
            )
        })?;
        let url = profile.address.clone();
        self.paired = Some(Arc::new(profile));
        self.detail = false;
        self.browser = None;
        self.above.clear();
        self.want(Request::Enter(Search::Feed(url)), worker, ui)
    }

    pub(super) fn forget_pair(&self, source: &str, ui: &ReaderUi) -> Result<(), String> {
        self.profiles.forget(source).map_err(|_| {
            tr(
                ui,
                "Could not remove pairing",
                "Не удалось удалить привязку",
                "Байланыс үзілмеді",
            )
            .to_owned()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{EditAction, Editor, SOURCES};
    use super::*;
    use folioink_catalog::{Catalog, browser::Browser};
    use folioink_reader::ui::{
        CatalogEvent::{self, Activate, Back, Open},
        Language,
    };
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
    };

    const GUEST: &str = "http://10.0.0.2:17410/";
    const SECURE: &str = "https://10.0.0.2:17411/";

    #[test]
    fn address_editor_accepts_a_library_link_and_does_not_mix_source_types() {
        let dir = tempfile::tempdir().unwrap();
        let mut menu = CatalogMenu::presets(dir.path().into());
        let mut ui = ReaderUi::default();
        let mut jobs = Jobs::default();
        menu.event(Open, &mut jobs, &mut ui).unwrap();
        for _ in 0..2 {
            let index = menu
                .actions
                .iter()
                .position(|a| matches!(a, Action::AddSource(SourceKind::FolioWake)))
                .unwrap();
            menu.event(Activate(index), &mut jobs, &mut ui).unwrap();
            assert_eq!(ui.query(), "http://");
            for c in "10.0.0.2:17410/#library".chars() {
                ui.type_char(c);
            }
            ui.submit_search();
            assert_eq!(ui.take_catalog_event(), Some(CatalogEvent::AddSource));
            menu.event(CatalogEvent::AddSource, &mut jobs, &mut ui)
                .unwrap();
            assert_eq!(ui.catalog_position(), Some(1));
        }
        assert_eq!(
            fs::read_to_string(dir.path().join(SOURCES)).unwrap(),
            format!("foliowake\t{GUEST}\n")
        );
        assert!(!jobs.is_busy());
        let mut restarted = CatalogMenu::presets(dir.path().into());
        restarted.event(Open, &mut jobs, &mut ui).unwrap();
        assert!(
            matches!(&restarted.actions[1], Action::Source { kind:SourceKind::FolioWake, url, configured:false } if url == GUEST)
        );
        restarted.event(Activate(3), &mut jobs, &mut ui).unwrap();
        for c in "10.0.0.2/?token=hidden".chars() {
            ui.type_char(c);
        }
        assert!(
            restarted
                .event(CatalogEvent::AddSource, &mut jobs, &mut ui)
                .is_err()
        );
        assert!(
            !fs::read_to_string(dir.path().join(SOURCES))
                .unwrap()
                .contains("hidden")
        );
    }

    #[test]
    fn manual_profile_accepts_a_token_only_for_https() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        let profile =
            |url| CatalogMenu::foliowake_profile(url, vec![], "example-token", folder.into());
        assert!(profile(GUEST).is_err());
        assert!(profile(SECURE).unwrap().auth.is_some());
        fs::write(folder.join("catalog.url"), format!("foliowake\t{GUEST}")).unwrap();
        fs::write(
            folder.join("catalog-auth.json"),
            r#"{"token":"example-token"}"#,
        )
        .unwrap();
        assert!(CatalogMenu::load_from(folder).is_err());
        fs::write(folder.join("catalog.url"), format!("foliowake\t{SECURE}")).unwrap();
        let mut menu = CatalogMenu::load_from(folder).unwrap().unwrap();
        menu.sources(&mut ReaderUi::default()).unwrap();
        assert!(matches!(
            menu.actions.first(),
            Some(Action::Source {
                kind: SourceKind::FolioWake,
                configured: true,
                ..
            })
        ));
        assert!(menu.connection().open().unwrap().1.is_none());
        menu.configured_active = true;
        assert!(menu.connection().open().unwrap().1.is_some());
    }

    #[test]
    fn fingerprint_confirmation_is_local_and_cancel_restores_guest_navigation() {
        let dir = tempfile::tempdir().unwrap();
        let mut menu = CatalogMenu::presets(dir.path().into());
        let mut ui = ReaderUi::default();
        ui.set_language(Language::Russian);
        let mut jobs = Jobs::default();
        menu.active_kind = SourceKind::FolioWake;
        let feed = Catalog::parse(br#"{"metadata":{"title":"FolioWake"},"links":[{"href":"/","rel":"self","type":"application/opds+json"}],"navigation":[{"href":"/api/v1/books/1","title":"Book","type":"application/json"}]}"#, GUEST).unwrap();
        menu.browser = Some(Browser::new(feed));
        menu.show(&mut ui).unwrap();
        assert!(matches!(menu.actions[0], Action::Pair));
        let profile = pairing::test_profile(GUEST, SECURE);
        menu.show_fingerprint(
            Box::new(pairing::Manifest {
                source: profile.source,
                address: profile.address,
                ca: profile.ca,
                sha256: profile.sha256,
            }),
            &mut ui,
        )
        .unwrap();
        assert_eq!(ui.catalog_position(), Some(4));
        assert!(matches!(menu.actions[4], Action::Back));
        menu.event(Back, &mut jobs, &mut ui).unwrap();
        assert!(menu.fingerprint.is_none() && !jobs.is_busy());
        assert!(matches!(menu.actions[0], Action::Pair));
        assert!(matches!(menu.actions[1], Action::Book(_)));
        assert!(!menu.can_pair(SECURE));
        menu.origins.push(GUEST.into());
        assert!(!menu.can_pair(GUEST));
    }

    #[test]
    fn only_the_paired_source_restores_trust_and_forget_preserves_the_source() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join("state.json");
        let sources = dir.path().join(SOURCES);
        fs::write(&sources, format!("foliowake\t{GUEST}\tBooks\n")).unwrap();
        let mut menu = CatalogMenu::presets(dir.path().into());
        menu.set_foliowake_state(&state);
        let profile = pairing::test_profile(GUEST, SECURE);
        menu.profiles.save(&profile).unwrap();
        assert!(menu.profiles.save(&profile).is_err());
        assert!(
            !fs::read_to_string(&sources)
                .unwrap()
                .contains(profile.token.as_str())
        );
        let private = dir.path().join("state.json.foliowake");
        let file = fs::read_dir(&private)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(
            fs::metadata(&private).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let mut menu = CatalogMenu::presets(dir.path().into());
        menu.set_foliowake_state(&state);
        let mut ui = ReaderUi::default();
        menu.sources(&mut ui).unwrap();
        let (url, restored) = menu
            .start_source(GUEST, SourceKind::FolioWake, false, &ui)
            .unwrap();
        assert_eq!(url, SECURE);
        assert!(restored.is_some());
        assert!(
            menu.start_source(GUEST, SourceKind::Opds, false, &ui)
                .unwrap()
                .1
                .is_none()
        );
        assert!(
            menu.start_source("http://10.0.0.3:17410/", SourceKind::FolioWake, false, &ui)
                .unwrap()
                .1
                .is_none()
        );
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(
            menu.start_source(GUEST, SourceKind::FolioWake, false, &ui)
                .is_err()
        );
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        let mut jobs = Jobs::default();
        for event in [Activate(4), Activate(0), Activate(3)] {
            menu.event(event, &mut jobs, &mut ui).unwrap();
        }
        assert!(matches!(menu.editor, Some(Editor::Forget(_))));
        menu.manage(EditAction::ConfirmForget, &mut ui).unwrap();
        assert!(!file.exists() && sources.exists());
        symlink(&sources, &file).unwrap();
        assert!(menu.profiles.load(GUEST).is_err());
    }

    #[test]
    fn a_broken_or_misplaced_profile_is_never_used_overwritten_or_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let mut menu = CatalogMenu::presets(dir.path().into());
        menu.set_foliowake_state(&dir.path().join("state"));
        let profile = pairing::test_profile(GUEST, SECURE);
        menu.profiles.save(&profile).unwrap();
        let file = fs::read_dir(dir.path().join("state.foliowake"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let other = pairing::test_profile("http://10.0.0.3/", "https://10.0.0.3/");
        for bytes in [serde_json::to_vec(&other).unwrap(), b"{bad data".to_vec()] {
            fs::write(&file, &bytes).unwrap();
            assert!(menu.profiles.load(GUEST).is_err());
            assert!(menu.profiles.save(&profile).is_err());
            assert!(menu.profiles.forget(GUEST).is_err());
            assert_eq!(fs::read(&file).unwrap(), bytes);
        }
    }

    #[test]
    fn authorization_failure_and_local_logout_leave_other_profiles_and_books_intact() {
        use super::super::{Limit, Pending};
        use std::time::{Duration, Instant};
        let dir = tempfile::tempdir().unwrap();
        let mut menu = CatalogMenu::presets(dir.path().into());
        menu.set_foliowake_state(&dir.path().join("state"));
        let first = pairing::test_profile(GUEST, SECURE);
        let other = pairing::test_profile("http://10.0.0.3/", "https://10.0.0.3/");
        menu.profiles.save(&first).unwrap();
        menu.profiles.save(&other).unwrap();
        let book = dir.path().join("book.fb2");
        fs::write(&book, "existing").unwrap();
        let sources = dir.path().join(SOURCES);
        let list = format!("foliowake\t{GUEST}\nfoliowake\t{}\n", other.source);
        fs::write(&sources, &list).unwrap();
        let mut ui = ReaderUi::default();
        let mut jobs = Jobs::default();
        for status in [401, 403] {
            menu.event(Open, &mut jobs, &mut ui).unwrap();
            menu.paired = Some(Arc::new(first.clone()));
            let id = jobs
                .submit(Limit::SILENCE, move |_, _| Err(http::Error::Status(status)))
                .unwrap();
            menu.pending = Some((id, Pending::Enter));
            let end = Instant::now() + Duration::from_secs(5);
            while jobs.is_busy() {
                menu.poll(&mut jobs, &mut ui, 6);
                assert!(Instant::now() < end);
                std::thread::yield_now();
            }
            assert!(menu.paired.is_none());
            assert!(menu.profiles.load(GUEST).unwrap().is_some());
            assert!(menu.profiles.load(&other.source).unwrap().is_some());
        }
        for event in [Open, Activate(5), Activate(0), Activate(3)] {
            menu.event(event, &mut jobs, &mut ui).unwrap();
        }
        fs::write(&sources, format!("foliowake\t{}\n", other.source)).unwrap();
        assert!(menu.manage(EditAction::ConfirmForget, &mut ui).is_err());
        assert!(menu.profiles.load(GUEST).unwrap().is_some());
        fs::write(&sources, &list).unwrap();
        menu.manage(EditAction::ConfirmForget, &mut ui).unwrap();
        assert!(menu.profiles.load(GUEST).unwrap().is_none());
        assert!(menu.profiles.load(&other.source).unwrap().is_some());
        assert_eq!(fs::read_to_string(sources).unwrap(), list);
        assert_eq!(fs::read_to_string(book).unwrap(), "existing");
    }
}
