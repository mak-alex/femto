//! Turn-based adventures loaded from a removable library volume.
//!
//! Pass the library directory (e.g. /sdcard/folioink) to [scan]. The caller
//! owns one active game at a time. No file handle survives a public call.
mod game;
mod locale;
mod package;
mod save;
pub mod workshop;

pub use game::Game;
/// Desktop-only campaign audit. Unfinished walks are distinguished from endings.
#[cfg(not(target_os = "espidf"))]
#[derive(Default, Debug, Serialize, PartialEq, Eq)]
pub struct CampaignReport {
    pub rooms: usize,
    pub actors: usize,
    pub actions: usize,
    pub flags: usize,
    pub walks: u32,
    pub turns: usize,
    pub reached: usize,
    pub endings: std::collections::BTreeMap<String, u32>,
}
use package::Package;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
/// Bound the number of paths, save descriptions and titles held by the shelf.
pub const SHELF_LIMIT: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Fresh,
    Playing(u16),
    Finished(u16),
    Damaged,
    Invalid,
}

#[derive(Clone, Debug)]
pub struct Adventure {
    pub id: String,
    pub revision: u32,
    pub title: String,
    pub author: String,
    pub blurb: String,
    pub status: Status,
    path: PathBuf,
    saves: PathBuf,
    header: [u8; 24],
    save_key: u32,
    locale: locale::Locale,
    languages: Vec<&'static str>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Role {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub story: String,
    pub icon: String,
    pub hp: u16,
    pub gold: u16,
    pub values: [u8; 3],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub icon: String,
    pub hint: String,
    pub enabled: bool,
    pub chance: Option<u8>,
    /// False for submenus, inspection and other commands that freeze time.
    pub timed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MudMenu {
    Room,
    Travel,
    Talk,
    Trade,
    Bag,
    Journal,
    Map,
    Battle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MudView {
    pub menu: MudMenu,
    pub detail: bool,
    pub room: String,
    pub day: u16,
    pub hour: u8,
    pub threat: u16,
    pub limit: u16,
    pub reputation: i16,
    pub weapon: Option<String>,
    pub armor: Option<String>,
    pub message: String,
    pub nearby: Vec<String>,
    pub objective: Option<String>,
    pub objective_text: Option<String>,
    pub battle: Option<BattleView>,
    pub tactics: Option<TacticsView>,
    /// Latest revealed passive check during this hour, including after resume.
    pub voice: Option<VoiceView>,
    /// Most recent entries first.
    pub log: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceView {
    pub name: String,
    pub score: u16,
    pub dc: u16,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TacticsView {
    pub condition: String,
    pub companions: Vec<String>,
    pub skills: Vec<String>,
    pub points: u16,
    pub opponents: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BattleView {
    pub name: String,
    pub hp: u16,
    pub max_hp: u16,
    /// Raw damage of the next attack, before armor and guarding.
    pub damage: u16,
    /// Enemy damage reduction against a quick strike.
    pub block: u16,
    pub intent: String,
    pub round: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Roll {
    pub label: String,
    pub skill: String,
    pub dice: [u8; 2],
    pub bonus: u16,
    pub total: u16,
    pub dc: u8,
    pub success: bool,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct View {
    pub mud: Option<Box<MudView>>,
    pub title: String,
    pub text: String,
    pub phase: String,
    /// 432 × 164 pixels, one bit per pixel, MSB first, black = 1.
    pub art: Option<Vec<u8>>,
    pub choices: Vec<Choice>,
    pub ending: bool,
    /// Show this result before exposing the next scene and choices.
    pub roll: Option<Roll>,
    pub turn: u16,
    pub hp: u16,
    pub max_hp: u16,
    pub gold: u16,
    pub xp: u16,
    pub level: u16,
    pub points: u16,
    pub name: String,
    pub role: Role,
    pub skills: [String; 3],
    pub values: [u16; 3],
    pub items: Vec<(String, u16)>,
}

impl Adventure {
    pub fn is_mud(&self) -> bool {
        matches!(self.header[4], 2 | 3)
    }
    fn read(path: &Path, saves: &Path, read_saves: bool) -> Result<Self> {
        let mut p = Package::open(path)?;
        let meta = p.metadata()?;
        let mut adventure = Self {
            id: meta.id.clone(),
            revision: meta.revision,
            title: meta.title.clone(),
            author: meta.author.clone(),
            blurb: meta.blurb.clone(),
            status: Status::Fresh,
            path: path.into(),
            saves: saves.into(),
            header: p.header,
            save_key: p.save_key,
            locale: Default::default(),
            languages: p.translations.keys().copied().collect(),
        };
        drop(p);
        if read_saves {
            adventure.status = match save::load(&adventure, &meta) {
                Ok(Some(s)) => s.status(),
                Ok(None) => Status::Fresh,
                Err(_) => Status::Damaged,
            };
        }
        Ok(adventure)
    }

    fn open(&self) -> Result<Package> {
        if self.status == Status::Invalid {
            return Err(self.blurb.clone().into());
        }
        let p = Package::open(&self.path)?;
        if p.header != self.header {
            return Err("Модуль изменился. Откройте список игр заново".into());
        }
        Ok(p)
    }

    /// Cover bytes use the same layout as [View::art].
    pub fn cover(&self) -> Result<Vec<u8>> {
        let mut p = self.open()?;
        let meta = p.metadata()?;
        p.image(&meta.cover)
    }
    pub fn roles(&self) -> Result<Vec<Role>> {
        let mut roles = self.open()?.metadata()?.roles;
        let mut tr = self.translator();
        for role in &mut roles {
            tr.role(role);
        }
        Ok(roles)
    }

    /// Start a new campaign after any UI confirmation. Indices start at zero.
    pub fn start(&self, role: usize, seed: u32) -> Result<Game> {
        Game::open(self, Some((role, seed)), true)
    }
    /// Start from a shelf marked fresh. The entry may have become stale
    /// while the player chose a role, so never replace an existing game.
    pub fn start_if_empty(&self, role: usize, seed: u32) -> Result<Game> {
        Game::open(self, Some((role, seed)), false)
    }
    pub fn resume(&self) -> Result<Game> {
        Game::open(self, None, false)
    }
}

/// Read up to [SHELF_LIMIT] module descriptions and save status.
/// Invalid files and an overflow warning each get their own row.
pub fn scan(root: &Path) -> Result<Vec<Adventure>> {
    shelf(root, true)
}

// Authoring needs the same collision checks and limits, but no saved
// character state. Never expose that abbreviated status on the game shelf.
fn shelf(root: &Path, read_saves: bool) -> Result<Vec<Adventure>> {
    let directory = root.join("games");
    #[cfg(all(unix, not(target_os = "espidf")))]
    if directory.is_symlink() {
        return Err("Папка игр не может быть ссылкой".into());
    }
    let dir = match fs::read_dir(directory) {
        Ok(dir) => dir,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    };
    let mut games = Vec::new();
    let saves = root.join(".saves");
    let mut more = false;
    for entry in dir {
        let entry = entry?;
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("fquest"))
            || !entry.file_type()?.is_file()
        {
            continue;
        }
        if games.len() == SHELF_LIMIT {
            more = true;
            break;
        }
        let game = Adventure::read(&path, &saves, read_saves).unwrap_or_else(|e| Adventure {
            id: String::new(),
            revision: 0,
            title: entry.file_name().to_string_lossy().into_owned(),
            author: String::new(),
            blurb: e.to_string().chars().take(96).collect(),
            status: Status::Invalid,
            path,
            saves: saves.clone(),
            header: [0; 24],
            save_key: 0,
            locale: Default::default(),
            languages: Vec::new(),
        });
        games.push(game);
    }
    games.sort_unstable_by(|a, b| (&a.id, a.revision).cmp(&(&b.id, b.revision)));
    for group in games.chunk_by_mut(|a, b| a.id == b.id && a.revision == b.revision) {
        if group.len() < 2 || group[0].status == Status::Invalid {
            continue;
        }
        // The same header can describe different scene data. Don't select
        // a winner based on directory order and risk replacing a saved game.
        for game in group {
            game.status = Status::Invalid;
            game.title = game
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            game.blurb = "Конфликт версий. Оставьте один модуль с этим кодом.".into();
        }
    }
    games.sort_unstable_by(|a, b| a.title.cmp(&b.title).then_with(|| a.path.cmp(&b.path)));
    if more {
        games.reserve_exact(1);
        games.push(Adventure {
            id: String::new(),
            revision: 0,
            title: format!("Показаны первые {SHELF_LIMIT} игр"),
            blurb: "Чтобы увидеть остальные игры, освободите место на полке.".into(),
            author: String::new(),
            status: Status::Invalid,
            path: PathBuf::new(),
            saves,
            header: [0; 24],
            save_key: 0,
            locale: Default::default(),
            languages: Vec::new(),
        });
    }
    Ok(games)
}
