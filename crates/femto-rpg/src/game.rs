#[path = "mud/mod.rs"]
mod mud;

use crate::{
    Adventure, Choice, Result, Roll, Status, View,
    package::{Action, Counts, Metadata, Scene},
    save,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Rules version 1 awards one point of experience per non-final move.
/// Derive XP and level from the turn to keep these consistent on recovery.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct State {
    pub generation: u64,
    id: String,
    revision: u32,
    fingerprint: u32,
    role: usize,
    scene: String,
    seed: u32,
    turn: u16,
    ending: bool,
    values: [u16; 3],
    pools: Counts,
    roll: Option<Roll>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mud: Option<Box<mud::Progress>>,
}
impl State {
    fn new(a: &Adventure, m: &Metadata, role: usize, seed: u32) -> Result<Self> {
        let r = m.roles.get(role).ok_or("Неизвестная роль")?;
        let mut pools = Counts::from([("hp".into(), r.hp), ("gold".into(), r.gold)]);
        pools.extend(m.items.iter().map(|(k, v)| (k.clone(), v.count)));
        Ok(Self {
            generation: 0,
            id: m.id.clone(),
            revision: m.revision,
            fingerprint: a.save_key,
            role,
            scene: m.start.clone(),
            seed,
            turn: 0,
            ending: false,
            values: r.values.map(u16::from),
            pools,
            roll: None,
            mud: None,
        })
    }
    pub fn status(&self) -> Status {
        if self.ending && self.roll.is_none() {
            Status::Finished(self.turn)
        } else {
            Status::Playing(self.turn)
        }
    }
    fn experience(&self) -> u16 {
        self.mud.as_ref().map_or_else(
            || self.turn.saturating_sub(u16::from(self.ending)),
            |p| p.xp,
        )
    }
    fn upgrades(&self) -> u16 {
        self.experience() / 3
    }
    fn max_hp(&self, m: &Metadata) -> u16 {
        m.roles[self.role].hp + self.upgrades()
    }
    fn spent(&self, m: &Metadata) -> u32 {
        self.values
            .iter()
            .zip(m.roles[self.role].values)
            .map(|(&v, base)| u32::from(v.saturating_sub(base.into())))
            .sum()
    }
    fn points(&self, m: &Metadata) -> u16 {
        self.upgrades() - self.spent(m) as u16
    }
    pub fn valid(&self, a: &Adventure, m: &Metadata) -> bool {
        let Some(role) = m.roles.get(self.role) else {
            return false;
        };
        let dynamic = a.is_mud();
        self.mud.is_some() == dynamic
            && self.id == m.id
            && self.revision == m.revision
            && self.fingerprint == a.save_key
            && self.id == a.id
            && self.revision == a.revision
            && !self.scene.is_empty()
            && self.scene.len() <= 32
            && self
                .values
                .iter()
                .zip(role.values)
                .all(|(&v, base)| v >= base.into())
            && self.spent(m) <= u32::from(self.upgrades())
            && self.pools.len() == m.items.len() + 2
            && self
                .pools
                .get("hp")
                .is_some_and(|n| (u16::from(!dynamic || !self.ending)..=self.max_hp(m)).contains(n))
            && self
                .pools
                .get("gold")
                .is_some_and(|&n| n <= if dynamic { 9999 } else { 99 })
            && m.items
                .keys()
                .all(|k| self.pools.get(k).is_some_and(|&n| n <= 99))
            && self.roll.as_ref().is_none_or(|r| {
                self.turn > 0
                    && r.dice.iter().all(|d| (1..=6).contains(d))
                    && (2..=if dynamic { 24 } else { 18 }).contains(&r.dc)
                    && r.label.chars().count() <= if dynamic { 48 } else { 27 }
                    && r.text.chars().count() <= if dynamic { 200 } else { 125 }
                    && m.skills
                        .iter()
                        .zip(self.values)
                        .any(|(s, v)| *s == r.skill && v == r.bonus)
                    && r.total == r.bonus + u16::from(r.dice[0] + r.dice[1])
                    && r.success == (r.total >= r.dc.into())
            })
    }
    fn enabled(&self, c: &Action) -> bool {
        c.need.iter().all(|(k, n)| self.pools[k] >= *n)
            && c.cost
                .iter()
                .all(|(k, n)| self.pools[k] >= *n + u16::from(k == "hp"))
    }
    fn choices(&self, m: &Metadata, s: &Scene) -> Vec<Choice> {
        s.choices
            .iter()
            .map(|c| {
                let (hint, chance) = if let (Some(i), Some(dc)) = (c.skill, c.dc) {
                    let bonus = self.values[i];
                    (
                        format!("{} +{} · Сложность {}", m.skills[i], bonus, dc),
                        Some(percent(bonus, dc)),
                    )
                } else {
                    (c.hint.clone(), None)
                };
                Choice {
                    timed: true,
                    label: c.label.clone(),
                    icon: c.icon.clone(),
                    hint,
                    chance,
                    enabled: self.enabled(c),
                }
            })
            .collect()
    }
    fn resolve(&mut self, m: &Metadata, c: &Action) {
        let mut success = true;
        if let (Some(i), Some(dc)) = (c.skill, c.dc) {
            let dice = [d6(&mut self.seed), d6(&mut self.seed)];
            let bonus = self.values[i];
            let total = bonus + u16::from(dice[0] + dice[1]);
            success = total >= dc.into();
            let text = if success { &c.success } else { &c.failure };
            self.roll = Some(Roll {
                label: c.label.clone(),
                skill: m.skills[i].clone(),
                dice,
                bonus,
                total,
                dc,
                success,
                text: text.clone().unwrap_or_default(),
            });
        }
        self.scene = if success {
            c.to.clone()
        } else {
            c.fail.clone().unwrap_or_default()
        };
        let hp_limit = self.max_hp(m);
        for (k, n) in &mut self.pools {
            *n -= c.cost.get(k).copied().unwrap_or(0);
            if success {
                let max = if k == "hp" { hp_limit } else { 99 };
                *n = (*n + c.gain.get(k).copied().unwrap_or(0)).min(max);
            }
        }
    }

    fn view(&self, m: &Metadata, s: &Scene, art: Option<Vec<u8>>) -> Box<View> {
        let mut view = self.base(m, art);
        view.title = s.title.clone();
        view.text = s.text.clone();
        view.phase = s.phase.clone();
        view.choices = self.choices(m, s);
        view
    }
    fn base(&self, m: &Metadata, art: Option<Vec<u8>>) -> Box<View> {
        Box::new(View {
            mud: None,
            title: String::new(),
            text: String::new(),
            phase: String::new(),
            art,
            choices: Vec::new(),
            ending: self.ending,
            roll: self.roll.clone(),
            turn: self.turn,
            hp: self.pools["hp"],
            max_hp: self.max_hp(m),
            gold: self.pools["gold"],
            xp: self.experience() % 3,
            level: 1 + self.upgrades(),
            points: self.points(m),
            name: m.name.clone(),
            role: m.roles[self.role].clone(),
            skills: m.skills.clone(),
            values: self.values,
            items: m
                .items
                .iter()
                .map(|(k, item)| (item.label.clone(), self.pools[k]))
                .collect(),
        })
    }
}

// Match the desktop prototype's unsigned 32-bit RNG without floating point.
fn d6(seed: &mut u32) -> u8 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    ((u64::from(*seed) * 6) >> 32) as u8 + 1
}
fn percent(bonus: u16, dc: u8) -> u8 {
    let hits: u16 = (1..=6)
        .map(|d| (7 + d + bonus).saturating_sub(u16::from(dc)).min(6))
        .sum();
    ((100 * hits + 18) / 36) as u8
}

#[derive(Clone, Debug)]
enum Runtime {
    Story(Arc<Scene>),
    World(Box<mud::Runtime>),
}

/// An active game holds no open files. Public actions commit a new state to
/// disk before making it visible. Rejected choices never consume a roll.
#[derive(Clone, Debug)]
pub struct Game {
    pub view: Box<View>,
    module: Arc<Adventure>,
    meta: Arc<Metadata>,
    runtime: Runtime,
    state: Box<State>,
}
impl Game {
    pub(crate) fn open(a: &Adventure, start: Option<(usize, u32)>, restart: bool) -> Result<Self> {
        let mut p = a.open()?;
        let meta = Arc::new(p.metadata()?);
        let mut state = match start {
            Some((role, seed)) => Box::new(State::new(a, &meta, role, seed)?),
            None => save::load(a, &meta)?.ok_or("У этой игры нет сохранения")?,
        };
        let (runtime, view) = if let Some(crc) = meta.world_crc {
            let (runtime, view) = mud::Runtime::open(&mut p, crc, &meta, &mut state)?;
            (Runtime::World(runtime), view)
        } else {
            let scene = Arc::new(p.scene(&state.scene, &meta)?);
            if scene.ending != state.ending {
                return Err("Сохранение не соответствует сцене".into());
            }
            let art = scene.art.as_deref().map(|key| p.image(key)).transpose()?;
            let view = state.view(&meta, &scene, art);
            (Runtime::Story(scene), view)
        };
        drop(p);
        if start.is_some() {
            save::commit(a, &meta, &mut state, restart)?;
        }
        let mut game = Self {
            view,
            module: Arc::new(a.clone()),
            meta,
            runtime,
            state,
        };
        game.present();
        Ok(game)
    }
    pub fn status(&self) -> Status {
        self.state.status()
    }
    pub fn scene_id(&self) -> &str {
        &self.state.scene
    }

    /// Localize only the presentation. Dice, IDs, progress and journal
    /// contents stay in the canonical language, including pending rolls.
    pub fn set_language(&mut self, language: &str) -> Result<()> {
        Arc::make_mut(&mut self.module).set_language(language)?;
        let art = self.view.art.take();
        self.view = match &mut self.runtime {
            Runtime::Story(scene) => self.state.view(&self.meta, scene, art),
            Runtime::World(runtime) => runtime.view(&self.meta, &self.state, art),
        };
        self.present();
        Ok(())
    }

    fn present(&mut self) {
        self.module.translate_view(&mut self.view);
        if let Runtime::World(runtime) = &self.runtime {
            runtime.shorten(&mut self.view);
        }
    }

    /// Resolve one action by zero-based index, possibly pausing on a skill check.
    pub fn choose(&mut self, index: usize) -> Result<()> {
        if self.state.roll.is_some() {
            return Err("Сначала завершите проверку".into());
        }
        let Runtime::Story(current) = &self.runtime else {
            return self.world_choice(index);
        };
        let c = current
            .choices
            .get(index)
            .filter(|c| self.state.enabled(c))
            .ok_or("Действие недоступно")?;
        let mut next = self.state.clone();
        next.resolve(&self.meta, c);
        next.turn = next.turn.checked_add(1).ok_or("Слишком много ходов")?;
        let mut p = self.module.open()?;
        let scene = Arc::new(p.scene(&next.scene, &self.meta)?);
        next.ending = scene.ending;
        if next.upgrades() > self.state.upgrades() {
            *next.pools.get_mut("hp").ok_or("Нет здоровья")? += 1;
        }
        let reuse = scene.art == current.art;
        let image = if reuse {
            None
        } else {
            scene.art.as_deref().map(|key| p.image(key)).transpose()?
        };
        drop(p);
        save::commit(&self.module, &self.meta, &mut next, false)?;
        let art = if reuse { self.view.art.take() } else { image };
        self.view = next.view(&self.meta, &scene, art);
        self.runtime = Runtime::Story(scene);
        self.state = next;
        self.present();
        Ok(())
    }

    /// Dismiss a saved roll without rolling again or consuming a turn.
    pub fn advance(&mut self) -> Result<()> {
        let mut next = self.state.clone();
        next.roll.take().ok_or("Нет незавершённой проверки")?;
        self.update(next)
    }
    /// Spend one level-up point without advancing the world.
    pub fn raise(&mut self, index: usize) -> Result<()> {
        if self.state.ending || self.state.roll.is_some() || self.state.points(&self.meta) == 0 {
            return Err("Улучшение навыка недоступно".into());
        }
        let mut next = self.state.clone();
        *next.values.get_mut(index).ok_or("Нет такого навыка")? += 1;
        self.update(next)
    }
    fn update(&mut self, mut next: Box<State>) -> Result<()> {
        drop(self.module.open()?);
        save::commit(&self.module, &self.meta, &mut next, false)?;
        self.view = match &mut self.runtime {
            Runtime::Story(scene) => next.view(&self.meta, scene, self.view.art.take()),
            Runtime::World(runtime) => runtime.view(&self.meta, &next, self.view.art.take()),
        };
        self.state = next;
        self.present();
        Ok(())
    }
}
