//! Data-only schema. Validate references and scalar bounds before a campaign
//! can spend a turn or replace an existing save.
use crate::Result;
use crate::package::{Counts, Metadata, id, text};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct World {
    pub rooms: Vec<Room>,
    #[serde(default)]
    pub items: Vec<Item>,
    #[serde(default)]
    pub npcs: Vec<Npc>,
    #[serde(default)]
    pub enemies: Vec<Enemy>,
    #[serde(default)]
    pub quests: Vec<Quest>,
    #[serde(default)]
    pub events: Vec<Event>,
    pub endings: Vec<Ending>,
    pub death: String,
    pub timeout: String,
    pub limit: u16,
    #[serde(default)]
    pub gear: BTreeMap<String, Counts>,
    pub living: Option<super::living::Config>,
    pub tactics: Option<super::combat::Config>,
    #[serde(skip)]
    room_index: BTreeMap<String, usize>,
    #[serde(skip)]
    item_index: BTreeMap<String, usize>,
    #[serde(skip)]
    pub flags: Vec<String>,
    #[serde(skip)]
    pub actions: Vec<String>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Room {
    pub id: String,
    pub title: String,
    pub page: Option<Directory>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub variants: Vec<Variant>,
    pub art: Option<String>,
    pub exits: Vec<String>,
    #[serde(default)]
    pub rest: bool,
    #[serde(default)]
    pub requires: Vec<String>,
    pub locked: Option<String>,
    #[serde(default)]
    pub actions: Vec<Action>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Variant {
    #[serde(default)]
    pub requires: Vec<String>,
    pub night: Option<bool>,
    pub text: String,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Item {
    pub id: String,
    pub label: String,
    pub text: String,
    pub price: u16,
    #[serde(default)]
    pub heal: u16,
    #[serde(default)]
    pub weapon: u16,
    #[serde(default)]
    pub armor: u16,
    #[serde(default)]
    pub count: u16,
}
fn period() -> u16 {
    4
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Npc {
    pub id: String,
    pub name: String,
    pub page: Option<Directory>,
    #[serde(default)]
    pub text: String,
    pub route: Vec<String>,
    #[serde(default = "period")]
    pub period: u16,
    #[serde(default)]
    pub stock: Counts,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(default)]
    pub shuffle: bool,
}

#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub(super) enum Style {
    Brute,
    Quick,
    Guard,
}
fn reward() -> u16 {
    2
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Enemy {
    pub id: String,
    pub name: String,
    pub text: String,
    pub room: String,
    #[serde(default)]
    pub aggressive: bool,
    pub hp: u16,
    pub dc: u8,
    pub attack: u16,
    pub speed: u8,
    pub style: Style,
    #[serde(default)]
    pub loot: Counts,
    #[serde(default)]
    pub gold: u16,
    #[serde(default = "reward")]
    pub xp: u16,
    pub flag: Option<String>,
    #[serde(default)]
    pub route: Vec<String>,
    #[serde(default = "period")]
    pub period: u16,
    #[serde(default)]
    pub shuffle: bool,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Quest {
    pub id: String,
    pub title: String,
    pub text: String,
    pub start: String,
    pub done: String,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Event {
    pub at: u16,
    pub text: String,
    pub flag: Option<String>,
    #[serde(default)]
    pub threat: i16,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Ending {
    pub id: String,
    pub title: String,
    pub text: String,
    pub art: Option<String>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Action {
    pub id: String,
    pub label: String,
    pub hint: Option<String>,
    pub icon: Option<String>,
    #[serde(default)]
    pub need: Counts,
    #[serde(default)]
    pub cost: Counts,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub unless: Vec<String>,
    pub rep: Option<i16>,
    pub role: Option<String>,
    pub skill: Option<usize>,
    pub dc: Option<u8>,
    pub success: Effect,
    pub failure: Option<Effect>,
    pub locked: Option<String>,
    pub from: Option<u16>,
    pub through: Option<u16>,
    pub night: Option<bool>,
    #[serde(default)]
    pub vigil: bool,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Effect {
    pub text: String,
    #[serde(default)]
    pub flags: Vec<String>,
    #[serde(default)]
    pub gain: Counts,
    #[serde(default)]
    pub xp: u16,
    #[serde(default)]
    pub rep: i16,
    #[serde(default)]
    pub hp: i16,
    #[serde(default)]
    pub threat: i16,
    pub ending: Option<String>,
}

/// Only the directory for a v3 page is resident. The CRC links a page to
/// this specific version of the world, including the order of its commands.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Directory {
    pub crc: u32,
    pub actions: Vec<String>,
    pub flags: Vec<String>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Section {
    pub text: String,
    #[serde(default)]
    pub variants: Vec<Variant>,
    #[serde(default)]
    pub actions: Vec<Action>,
}

fn small(v: i16) -> bool {
    (-99..=99).contains(&v)
}
fn keys<'a>(ids: impl Iterator<Item = &'a String>, max: usize) -> Result<BTreeSet<&'a String>> {
    let mut seen = BTreeSet::new();
    for k in ids {
        if !id(k) || !seen.insert(k) || seen.len() > max {
            return Err(format!("Проверьте количество и коды объектов: {k}").into());
        }
    }
    Ok(seen)
}

impl World {
    pub fn decode(bytes: &[u8], m: &Metadata) -> Result<Arc<Self>> {
        let mut w: World = serde_json::from_slice(bytes)?;
        let paged = m.format == 3;
        let max = |v2, v3| if paged { v3 } else { v2 };
        let rooms = keys(w.rooms.iter().map(|r| &r.id), max(32, 2048))?;
        let items = keys(w.items.iter().map(|i| &i.id), max(24, 2048))?;
        let ends = keys(w.endings.iter().map(|e| &e.id), max(16, 256))?;
        keys(w.npcs.iter().map(|r| &r.id), max(16, 512))?;
        keys(w.enemies.iter().map(|r| &r.id), max(16, 512))?;
        keys(w.quests.iter().map(|r| &r.id), max(16, 1024))?;
        let roles = |id: &str| m.roles.iter().any(|r| r.id == id);
        let amounts = |c: &Counts| {
            c.iter()
                .all(|(i, v)| items.contains(i) && (1..=99).contains(v))
        };
        let route = |r: &[String]| r.len() <= 24 && r.iter().all(|id| rooms.contains(id));
        let mut flags = BTreeSet::new();
        let horizon = if paged { 10000 } else { 1000 };
        if !rooms.contains(&m.start)
            || !ends.contains(&w.timeout)
            || !ends.contains(&w.death)
            || !rooms.is_disjoint(&ends)
            || !(1..=horizon).contains(&w.limit)
            || w.events.len() > max(32, 2048)
            || (!paged && (w.living.is_some() || w.tactics.is_some()))
            || !w.gear.iter().all(|(k, v)| roles(k) && amounts(v))
            || !w.endings.iter().all(|e| {
                text(&e.title, 28) && text(&e.text, 150) && e.art.as_deref().is_none_or(id)
            })
        {
            return Err("Проверьте старт, финалы, часы и начальные вещи".into());
        }
        for r in &w.rooms {
            if !text(&r.title, 28)
                || r.page.is_some() != paged
                || paged && (!r.text.is_empty() || !r.variants.is_empty() || !r.actions.is_empty())
                || !r.art.as_deref().is_none_or(id)
                || r.exits.len() > 12
                || !route(&r.exits)
                || r.locked.as_ref().is_some_and(|l| !text(l, 40))
            {
                return Err(format!("Неверная локация {}", r.id).into());
            }
        }
        for it in &w.items {
            if matches!(it.id.as_str(), "hp" | "gold")
                || !text(&it.label, 28)
                || !text(&it.text, 150)
                || it.price > 999
                || it.count > 99
                || it.heal > 99
                || it.weapon > 9
                || it.armor > 9
                || [it.heal, it.weapon, it.armor]
                    .iter()
                    .filter(|v| **v != 0)
                    .count()
                    > 1
            {
                return Err(format!("Неверный предмет {}", it.id).into());
            }
        }
        for n in &w.npcs {
            if !text(&n.name, 28)
                || n.page.is_some() != paged
                || paged && (!n.text.is_empty() || !n.actions.is_empty())
                || n.route.is_empty()
                || !route(&n.route)
                || !(1..=48).contains(&n.period)
                || !amounts(&n.stock)
            {
                return Err(format!("Неверный персонаж {}", n.id).into());
            }
        }
        for e in &w.enemies {
            if !text(&e.name, 28)
                || !text(&e.text, 150)
                || !rooms.contains(&e.room)
                || !route(&e.route)
                || !(1..=48).contains(&e.period)
                || !(1..=99).contains(&e.hp)
                || !(2..=18).contains(&e.dc)
                || !(1..=15).contains(&e.attack)
                || e.speed > 9
                || e.gold > 999
                || e.xp > 9
                || !amounts(&e.loot)
            {
                return Err(format!("Неверный противник {}", e.id).into());
            }
            flags.extend(e.flag.iter().cloned());
        }
        for e in &w.events {
            if e.at > horizon || !text(&e.text, 150) || !small(e.threat) {
                return Err("Неверное мировое событие".into());
            }
            flags.extend(e.flag.iter().cloned());
        }
        let embedded = w
            .rooms
            .iter()
            .flat_map(|r| &r.actions)
            .chain(w.npcs.iter().flat_map(|r| &r.actions));
        let pages = w
            .rooms
            .iter()
            .filter_map(|r| r.page.as_ref())
            .chain(w.npcs.iter().filter_map(|r| r.page.as_ref()));
        let ids = keys(
            embedded
                .clone()
                .map(|a| &a.id)
                .chain(pages.clone().flat_map(|dir| &dir.actions)),
            max(128, 16384),
        )?;
        for a in embedded {
            for effect in std::iter::once(&a.success).chain(&a.failure) {
                flags.extend(effect.flags.iter().cloned());
            }
        }
        for dir in pages {
            flags.extend(dir.flags.iter().cloned());
        }
        w.actions = ids.into_iter().cloned().collect();
        w.room_index = w
            .rooms
            .iter()
            .enumerate()
            .map(|(i, r)| (r.id.clone(), i))
            .collect();
        w.item_index = w
            .items
            .iter()
            .enumerate()
            .map(|(i, r)| (r.id.clone(), i))
            .collect();
        if w.tactics.is_some() {
            super::combat::flags(&w, &mut flags);
        }
        if w.living.is_some() {
            super::living::validate(&w, m, &mut flags)?;
        }
        if w.tactics.is_some() {
            super::combat::validate(&w, m, &mut flags)?;
        }
        if flags.len() > max(128, 8192)
            || !flags.iter().all(|f| id(f))
            || w.rooms
                .iter()
                .flat_map(|r| &r.requires)
                .any(|f| !flags.contains(f))
            || w.quests.iter().any(|q| {
                !text(&q.title, 28)
                    || !text(&q.text, 150)
                    || !flags.contains(&q.start)
                    || !flags.contains(&q.done)
            })
        {
            return Err("Проверьте задания и условия мира".into());
        }
        w.events.sort_by_key(|event| event.at);
        w.flags = flags.into_iter().collect();
        if !paged {
            for room in &w.rooms {
                w.check_section(m, &room.text, &room.variants, &room.actions)?;
            }
            for npc in &w.npcs {
                w.check_section(m, &npc.text, &[], &npc.actions)?;
            }
        }
        Ok(Arc::new(w))
    }

    /// Shared validation for v2 inline data and v3 pages. Never expose a
    /// button whose references are not valid in this campaign.
    pub fn check_section(
        &self,
        m: &Metadata,
        description: &str,
        variants: &[Variant],
        actions: &[Action],
    ) -> Result<()> {
        let allowed = |f: &String| self.flags.binary_search(f).is_ok();
        let amounts = |c: &Counts| {
            c.iter().all(|(k, n)| {
                (k == "gold" || self.item_index.contains_key(k)) && (1..=99).contains(n)
            })
        };
        if !text(description, 150)
            || variants.len() > 16
            || variants
                .iter()
                .any(|v| !text(&v.text, 150) || !v.requires.iter().all(allowed))
        {
            return Err("Неверное описание места или персонажа".into());
        }
        let horizon = if m.format == 3 { 10000 } else { 1000 };
        for a in actions {
            if !text(&a.label, 28)
                || a.hint.as_ref().is_some_and(|x| !text(x, 40))
                || a.locked.as_ref().is_some_and(|x| !text(x, 40))
                || a.icon.as_deref().is_some_and(|k| !id(k))
                || a.role
                    .as_ref()
                    .is_some_and(|k| !m.roles.iter().any(|r| r.id == *k))
                || !a.requires.iter().chain(&a.unless).all(allowed)
                || !amounts(&a.need)
                || !amounts(&a.cost)
                || !small(a.rep.unwrap_or_default())
                || a.through.unwrap_or_default() > horizon
                || a.from.unwrap_or_default() > a.through.unwrap_or(horizon)
                || !matches!(
                    (a.skill, a.dc, &a.failure),
                    (None, None, None) | (Some(0..=2), Some(2..=18), Some(_))
                )
            {
                return Err(format!("Неверное действие {}", a.id).into());
            }
            for fx in std::iter::once(&a.success).chain(&a.failure) {
                if !text(&fx.text, 150)
                    || !amounts(&fx.gain)
                    || !fx.flags.iter().all(allowed)
                    || fx.xp > 9
                    || !small(fx.rep)
                    || !small(fx.hp)
                    || !small(fx.threat)
                    || fx
                        .ending
                        .as_ref()
                        .is_some_and(|k| !self.endings.iter().any(|e| e.id == *k))
                {
                    return Err(format!("Неверное последствие {}", a.id).into());
                }
            }
        }
        Ok(())
    }

    // All keys have been checked while loading the manifest or relevant page.
    pub fn room(&self, key: &str) -> usize {
        self.room_index[key]
    }
    pub fn item(&self, key: &str) -> usize {
        self.item_index[key]
    }
    pub fn flag(&self, key: &str) -> usize {
        self.flags
            .binary_search_by(|x| x.as_str().cmp(key))
            .expect("verified flag")
    }
    pub fn action(&self, key: &str) -> usize {
        self.actions
            .binary_search_by(|x| x.as_str().cmp(key))
            .expect("verified action")
    }
}
