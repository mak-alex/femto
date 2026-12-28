//! Persistent, turn-based worlds. The presentation layer only receives
//! enumerated options. Menus never run the clock, RNG or save journal.
#[cfg(not(target_os = "espidf"))]
mod audit;
mod combat;
mod living;
mod menu;
mod pages;
use pages::Pages;
mod turns;
mod world;
use super::{Game, State, d6, percent};
use crate::{
    BattleView, Choice, MudMenu as Menu, MudView, Result, Roll, View,
    package::{Counts, Metadata, Package},
    save,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use world::{Action, Style, World};

impl crate::Adventure {
    /// Check all references before publishing a native workshop draft.
    pub(crate) fn verify_workshop(&self) -> Result<()> {
        let mut pkg = self.open()?;
        let meta = pkg.metadata()?;
        let world = World::decode(&pkg.world(meta.world_crc.ok_or("FQST v3")?)?, &meta)?;
        Pages::verify(&world, &meta, &mut pkg)
    }
}

/// Preserve the v2 save representation (scalar visited/met, four-word flags).
/// V3 can span multiple words; a campaign only pays for the words it needs.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum Bits {
    Small(u32),
    Large(Vec<u32>),
}
impl Default for Bits {
    fn default() -> Self {
        Self::Large(vec![0; 4])
    }
}
impl Bits {
    fn new(len: usize, min_words: usize) -> Self {
        match len.div_ceil(32).max(min_words) {
            1 => Self::Small(0),
            n => Self::Large(vec![0; n]),
        }
    }
    fn words(&self) -> &[u32] {
        match self {
            Self::Small(v) => std::slice::from_ref(v),
            Self::Large(v) => v,
        }
    }
    fn fits(&self, len: usize, min_words: usize) -> bool {
        self.words().len() == len.div_ceil(32).max(min_words)
            && self.words().iter().enumerate().all(|(i, &word)| {
                let bits = len.saturating_sub(i * 32);
                bits >= 32 || word >> bits == 0
            })
    }
    fn has(&self, n: usize) -> bool {
        self.words()[n / 32] & (1 << (n % 32)) != 0
    }
    fn set(&mut self, n: usize) {
        let word = match self {
            Self::Small(v) => v,
            Self::Large(v) => &mut v[n / 32],
        };
        *word |= 1 << (n % 32);
    }
}

fn empty<T: Default + PartialEq>(value: &T) -> bool {
    value == &T::default()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Foe {
    hp: u16,
    phase: u8,
    offset: u8,
    round: u16,
    special: bool,
    initiative: u8,
}

/// Compact IDs refer to one immutable, checksummed world. No item descriptions,
/// scripts or room text are copied into a save.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Progress {
    pub(super) xp: u16,
    room: usize,
    visited: Bits,
    met: Bits,
    threat: u16,
    reputation: i16,
    flags: Bits,
    done: Bits,
    #[serde(default)]
    attempted: Bits,
    vigil: Option<u16>,
    weapon: Option<usize>,
    armor: Option<usize>,
    bag: Vec<u8>,
    // Keep old saves readable. V3 stores only non-empty (NPC,item) pairs.
    stock: Vec<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stalls: Option<std::collections::BTreeMap<u32, u8>>,
    #[serde(default, skip_serializing_if = "empty")]
    living: living::Memory,
    #[serde(default, skip_serializing_if = "empty")]
    tactics: combat::Memory,
    offsets: Vec<u8>,
    foes: Vec<Foe>,
    battle: Option<usize>,
    log: Vec<String>,
}

fn hour(turn: u16) -> u8 {
    ((u32::from(turn) + 6) % 24) as u8
}
fn day(turn: u16) -> u16 {
    ((u32::from(turn) + 6) / 24) as u16 + 1
}
fn night(turn: u16) -> bool {
    hour(turn) >= 18
}
fn draw(seed: &mut u32, n: usize) -> u8 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    ((u64::from(*seed) * n as u64) >> 32) as u8
}
fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.into();
    }
    let mut result: String = s.chars().take(n - 1).collect();
    result.push('…');
    result
}

impl Progress {
    fn get_stock(&self, npc: usize, item: usize) -> u8 {
        match &self.stalls {
            Some(stalls) => stalls
                .get(&(((npc as u32) << 16) | item as u32))
                .copied()
                .unwrap_or_default(),
            None => self.stock[npc][item],
        }
    }
    fn set_stock(&mut self, npc: usize, item: usize, qty: u8) {
        if let Some(stalls) = &mut self.stalls {
            let key = ((npc as u32) << 16) | item as u32;
            if qty == 0 {
                stalls.remove(&key);
            } else {
                stalls.insert(key, qty);
            }
        } else {
            self.stock[npc][item] = qty;
        }
    }
    fn create(w: &World, m: &Metadata, s: &mut State) -> Box<Self> {
        let room = w.room(&m.start);
        let counts = |map: &Counts| {
            w.items
                .iter()
                .map(|i| map.get(&i.id).copied().unwrap_or_default() as u8)
                .collect::<Vec<_>>()
        };
        let mut p = Box::new(Self {
            xp: 0,
            room,
            visited: Bits::new(w.rooms.len(), 1),
            met: Bits::new(w.npcs.len(), 1),
            threat: 0,
            reputation: 0,
            flags: Bits::new(w.flags.len(), 4),
            done: Bits::new(w.actions.len(), 4),
            attempted: Bits::new(w.actions.len(), 4),
            vigil: None,
            weapon: None,
            armor: None,
            bag: w.items.iter().map(|it| it.count as u8).collect(),
            stock: if m.format == 3 {
                Vec::new()
            } else {
                w.npcs.iter().map(|n| counts(&n.stock)).collect()
            },
            stalls: (m.format == 3).then(Default::default),
            living: Default::default(),
            tactics: Default::default(),
            offsets: w
                .npcs
                .iter()
                .map(|n| {
                    if n.shuffle {
                        draw(&mut s.seed, n.route.len())
                    } else {
                        0
                    }
                })
                .collect(),
            foes: w
                .enemies
                .iter()
                .map(|e| Foe {
                    hp: e.hp,
                    phase: draw(&mut s.seed, 3),
                    offset: if e.shuffle {
                        draw(&mut s.seed, e.route.len())
                    } else {
                        0
                    },
                    round: 0,
                    special: false,
                    initiative: d6(&mut s.seed) + d6(&mut s.seed) + e.speed,
                })
                .collect(),
            battle: None,
            log: vec![],
        });
        p.visited.set(room);
        if m.format == 3 {
            for (i, person) in w.npcs.iter().enumerate() {
                for (key, &qty) in &person.stock {
                    p.set_stock(i, w.item(key), qty as u8);
                }
            }
        }
        if let Some(kit) = w.gear.get(&m.roles[s.role].id) {
            for (key, &amount) in kit {
                let i = w.item(key);
                p.bag[i] = (p.bag[i] + amount as u8).min(99);
                if w.items[i].weapon > 0 {
                    p.weapon = Some(i);
                }
                if w.items[i].armor > 0 {
                    p.armor = Some(i);
                }
            }
        }
        if w.living.is_some() {
            living::start(&mut p, w, m, s);
        }
        if w.tactics.is_some() {
            combat::start(&mut p, w, m, s);
        }
        p.events(w, 0);
        p.news(w, 0, 0);
        if p.threat >= w.limit {
            s.scene = w.timeout.clone();
            s.ending = true;
        }
        p
    }

    fn valid(&self, w: &World, s: &State) -> bool {
        let n = w.items.len();
        let equip = |slot: usize| slot < n && self.bag[slot] > 0;
        self.room < w.rooms.len()
            && self.visited.fits(w.rooms.len(),1)
            && self.visited.has(self.room)
            && self.met.fits(w.npcs.len(),1)
            && self.flags.fits(w.flags.len(),4)
            && self.done.fits(w.actions.len(),4)
            && self.attempted.fits(w.actions.len(),4)
            && if s.ending {
                w.endings.iter().any(|e| e.id == s.scene)
            } else {
                w.rooms[self.room].id == s.scene
            }
            && self.threat <= w.limit
            && (s.ending || self.threat < w.limit)
            && (-99..=99).contains(&self.reputation)
            && self.bag.len() == n
            && self.bag.iter().all(|&v| v <= 99)
            && self
                .weapon
                .is_none_or(|i| equip(i) && w.items[i].weapon > 0)
            && self.armor.is_none_or(|i| equip(i) && w.items[i].armor > 0)
            && match &self.stalls {
                Some(stalls) => w.rooms[0].page.is_some() && self.stock.is_empty()
                    && stalls.iter().all(|(&k,&q)| ((k>>16) as usize)<w.npcs.len() && ((k&65535) as usize)<n && (1..=99).contains(&q)),
                None => w.rooms[0].page.is_none() && self.stock.len() == w.npcs.len()
                    && self.stock.iter().all(|r| r.len() == n && r.iter().all(|&v| v <= 99)),
            }
            && self.offsets.len() == w.npcs.len()
            && self
                .offsets
                .iter()
                .zip(&w.npcs)
                .all(|(&o, n)| usize::from(o) < n.route.len())
            && self.foes.len() == w.enemies.len()
            && self.foes.iter().zip(&w.enemies).all(|(f, e)| {
                f.hp <= e.hp
                    && f.phase < 3
                    && (2..=21).contains(&f.initiative)
                    && usize::from(f.offset) < e.route.len().max(1)
                    && f.round <= s.turn
            })
            && self.battle.is_none_or(|i| {
                !s.ending && self.foes.get(i).is_some_and(|f| f.hp > 0 && f.round > 0)
            })
            && self.log.len() <= 6
            && self.log.iter().all(|v| v.chars().count() <= 180)
            // First failure and eventual success can both give experience.
            && (w.rooms[0].page.is_some() || self.xp <= (2*128+16)*9)
            && if w.living.is_some() { living::valid(self,w,s) } else { empty(&self.living) }
            && if w.tactics.is_some() { combat::valid(self,w,s) } else { empty(&self.tactics) }
    }

    fn record(&mut self, line: impl AsRef<str>) {
        self.log.insert(0, short(line.as_ref(), 180));
        self.log.truncate(6);
    }
    fn has(&self, w: &World, f: &str) -> bool {
        self.flags.has(w.flag(f))
    }
    fn present(&self, w: &World, i: usize, turn: u16) -> bool {
        self.npc_at(w, i, turn) == w.rooms[self.room].id
    }
    fn npc_at<'a>(&self, w: &'a World, i: usize, turn: u16) -> &'a str {
        if w.living.is_some()
            && let Some(place) = living::position(self, w, i, turn)
        {
            return place;
        }
        let n = &w.npcs[i];
        &n.route[(usize::from(turn / n.period) + usize::from(self.offsets[i])) % n.route.len()]
    }
    fn known_place<'a>(&self, w: &'a World, i: usize) -> &'a str {
        if !self.visited.has(i) {
            "Неизведанное место"
        } else {
            &w.rooms[i].title
        }
    }
    fn hostile(&self, w: &World, i: usize, turn: u16) -> bool {
        let e = &w.enemies[i];
        let f = &self.foes[i];
        let room = if e.route.is_empty() {
            &e.room
        } else {
            &e.route[(usize::from(turn / e.period) + usize::from(f.offset)) % e.route.len()]
        };
        f.hp > 0
            && (w.living.is_none() || living::hostile(self, w, i))
            && (w.tactics.is_none() || !combat::pacified(self, w, i))
            && (self.battle == Some(i)
                || (w.tactics.is_some() && combat::engaged(self, i))
                || *room == w.rooms[self.room].id)
    }
    fn default_panel(&self) -> Panel {
        Panel::Main(if self.battle.is_some() {
            Menu::Battle
        } else {
            Menu::Room
        })
    }
    fn art<'a>(&self, w: &'a World, s: &State) -> Option<&'a str> {
        if s.ending {
            w.endings.iter().find(|e| e.id == s.scene)?.art.as_deref()
        } else {
            w.rooms[self.room].art.as_deref()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Panel {
    Main(Menu),
    Conversation(usize),
    Shop(usize, bool),
    Item(usize),
    Quest(usize),
    Contacts,
    Contact(usize),
    Log,
    Entry(usize),
    Place(usize),
    Inspect(usize),
    Living(living::Tab),
    Tactics(combat::Tab),
}
impl Panel {
    fn parent(self, root: Self) -> Self {
        match self {
            Self::Living(tab) => tab.parent(),
            Self::Item(_) => Self::Main(Menu::Bag),
            Self::Quest(_) | Self::Log | Self::Contacts => Self::Main(Menu::Journal),
            Self::Contact(_) => Self::Contacts,
            Self::Entry(_) => Self::Log,
            Self::Place(_) => Self::Main(Menu::Map),
            _ => root,
        }
    }
}
#[derive(Clone, Copy, Debug)]
enum Command {
    Open(Panel),
    Travel(usize),
    Script(Option<usize>, usize),
    Rest,
    Wait(u16),
    Buy(usize, usize),
    Sell(usize, usize),
    Use(usize),
    Equip(usize),
    Engage(usize),
    Combat(combat::Move),
    Living(living::Move),
    Tactics(combat::Order),
}

#[derive(Clone, Debug)]
pub(super) struct Runtime {
    world: Arc<World>,
    pages: Pages,
    panel: Panel,
    commands: Vec<Option<Command>>,
}

impl Runtime {
    // Translate the complete key before applying the e-ink line limits.
    pub(super) fn shorten(&self, view: &mut View) {
        for choice in &mut view.choices {
            for (text, n) in [(&mut choice.label, 28), (&mut choice.hint, 40)] {
                if text.chars().count() > n {
                    *text = short(text, n);
                }
            }
        }
        if matches!(self.panel, Panel::Living(living::Tab::News)) {
            view.text = short(&view.text, 108);
        }
    }
    pub(super) fn open(
        pkg: &mut Package,
        crc: u32,
        m: &Metadata,
        s: &mut State,
    ) -> Result<(Box<Self>, Box<View>)> {
        let w = World::decode(&pkg.world(crc)?, m)?;
        if s.mud.is_none() {
            s.mud = Some(Progress::create(&w, m, s));
        }
        let p = s.progress();
        if !p.valid(&w, s) {
            return Err("Сохранение не соответствует миру".into());
        }
        let image = p.art(&w, s).map(|key| pkg.image(key)).transpose()?;
        let mut pages = Pages::default();
        pages.prepare(&w, m, pkg, p.room, p.default_panel())?;
        let mut runtime = Box::new(Self {
            pages,
            world: w,
            panel: p.default_panel(),
            commands: vec![],
        });
        let view = runtime.view(m, s, image);
        Ok((runtime, view))
    }
}

impl State {
    fn progress(&self) -> &Progress {
        self.mud.as_deref().expect("world state")
    }
}

impl Game {
    fn switch_panel(&mut self, panel: Panel) -> Result<()> {
        let super::Runtime::World(r) = &mut self.runtime else {
            return Err("Нет открытого мира".into());
        };
        if self.state.ending || self.state.roll.is_some() {
            return Err("Завершите текущее действие".into());
        }
        if r.pages.needs_detail(panel) {
            r.pages.prepare(
                &r.world,
                &self.meta,
                &mut self.module.open()?,
                self.state.progress().room,
                panel,
            )?;
        }
        r.panel = panel;
        self.view = r.view(&self.meta, &self.state, self.view.art.take());
        self.present();
        Ok(())
    }
    /// Open a local tab. Only indexed NPC and remote location details may read a page.
    pub fn mud_menu(&mut self, menu: Menu) -> Result<()> {
        let p = self.state.mud.as_ref().ok_or("Нет открытого мира")?;
        let panel = match (p.battle, menu) {
            (Some(_), Menu::Room | Menu::Battle) => Panel::Main(Menu::Battle),
            (Some(_), Menu::Bag) => Panel::Main(Menu::Bag),
            (Some(_), _) => return Err("Сначала выйдите из боя".into()),
            (None, Menu::Battle) => return Err("Нет активного боя".into()),
            (None, m) => Panel::Main(m),
        };
        self.switch_panel(panel)
    }
    /// Return false if already at the root of a location or fight.
    pub fn mud_back(&mut self) -> Result<bool> {
        let super::Runtime::World(r) = &self.runtime else {
            return Ok(false);
        };
        if self.state.ending || self.state.roll.is_some() {
            return Ok(false);
        }
        let root = self.state.progress().default_panel();
        if r.panel == root {
            return Ok(false);
        }
        self.switch_panel(r.panel.parent(root))?;
        Ok(true)
    }
    pub(super) fn world_choice(&mut self, index: usize) -> Result<()> {
        let super::Runtime::World(r) = &mut self.runtime else {
            unreachable!()
        };
        let command = r
            .commands
            .get(index)
            .copied()
            .flatten()
            .ok_or("Действие недоступно")?;
        if let Command::Open(panel) = command {
            return self.switch_panel(panel);
        }
        let mut next = self.state.clone();
        let mut p = next.mud.take().expect("world state");
        let w = &r.world;
        let panel = p.act(w, &self.meta, &mut next, command, &r.pages)?;
        let mut pkg = self.module.open()?;
        let mut pages = r.pages.clone();
        pages.prepare(w, &self.meta, &mut pkg, p.room, panel)?;
        let key = p.art(w, &next);
        let reuse = key == self.state.progress().art(w, &self.state);
        let art = if reuse {
            None
        } else {
            key.map(|id| pkg.image(id)).transpose()?
        };
        drop(pkg);
        if !p.valid(w, &next) {
            return Err("Неверное состояние мира".into());
        }
        next.mud = Some(p);
        save::commit(&self.module, &self.meta, &mut next, false)?;
        r.pages = pages;
        r.panel = panel;
        let image = if reuse { self.view.art.take() } else { art };
        self.view = r.view(&self.meta, &next, image);
        self.state = next;
        self.present();
        Ok(())
    }
}
