//! Optional v3 combat rules. Immutable profiles belong to the adventure.
//! Runtime memory contains only the people in our party, active fighters
//! and the opponents we've actually met.
use super::*;
use crate::package::{id, text};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Job {
    Guard,
    Scout,
    Cantor,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Companion {
    name: String,
    after: String,
    job: Job,
    hp: u16,
    power: u16,
    speed: u8,
}

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Terrain {
    #[default]
    Open,
    Cover,
    Dark,
    Heights,
    Swamp,
}

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Weak {
    #[default]
    None,
    Steel,
    Shot,
    Rite,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Opponent {
    weak: Weak,
    morale: u8,
    #[serde(default)]
    dread: u8,
    #[serde(default)]
    ranged: bool,
    #[serde(default)]
    negotiate: bool,
    stolen: Option<String>,
    distract: Option<String>,
}
const ORDINARY: Opponent = Opponent {
    weak: Weak::None,
    morale: 4,
    dread: 0,
    ranged: false,
    negotiate: false,
    stolen: None,
    distract: None,
};

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(in super::super) struct Config {
    flags: Vec<String>,
    companions: Vec<Companion>,
    terrain: BTreeMap<String, Terrain>,
    opponents: BTreeMap<String, Opponent>,
}

impl World {
    fn rules(&self) -> &Config {
        self.tactics.as_ref().expect("v3 tactics hook")
    }
    fn terrain(&self, room: usize) -> Terrain {
        self.rules()
            .terrain
            .get(&self.rooms[room].id)
            .copied()
            .unwrap_or_default()
    }
    fn opponent(&self, i: usize) -> &Opponent {
        self.rules()
            .opponents
            .get(&self.enemies[i].id)
            .unwrap_or(&ORDINARY)
    }
}

pub(in super::super) fn flags(w: &World, flags: &mut BTreeSet<String>) {
    if let Some(c) = &w.tactics {
        flags.extend(c.flags.iter().cloned());
    }
}

pub(in super::super) fn validate(
    w: &World,
    _m: &Metadata,
    flags: &mut BTreeSet<String>,
) -> Result<()> {
    let Some(rules) = &w.tactics else {
        return Ok(());
    };
    let mut recruits = BTreeSet::new();
    if !(rules.flags.is_empty() || rules.flags.len() == 2 && rules.flags[0] != rules.flags[1])
        || rules.flags.iter().any(|key| !id(key))
        || rules.companions.len() > 8
        || rules.companions.iter().any(|c| {
            !text(&c.name, 16)
                || !flags.contains(&c.after)
                || !recruits.insert(&c.name)
                || c.speed > 9
                || !(1..=99).contains(&c.hp)
                || !(1..=9).contains(&c.power)
        })
        || rules
            .terrain
            .keys()
            .any(|key| !w.rooms.iter().any(|room| &room.id == key))
        || rules.opponents.iter().any(|(id, e)| {
            !w.enemies.iter().any(|foe| &foe.id == id)
                || !(1..=12).contains(&e.morale)
                || e.dread > 4
                || e.stolen.as_ref().is_some_and(|f| !flags.contains(f))
                || e.distract.as_ref().is_some_and(|a| !w.actions.contains(a))
        })
    {
        return Err("Проверьте спутников, местность и поведение противников".into());
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Ally {
    hp: u16,
    initiative: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Rival {
    morale: u8,
    far: bool,
    truce: bool,
    away: u16,
    hero: u16,
    previous: Option<Attack>,
}
impl Rival {
    fn new(w: &World, i: usize) -> Self {
        Self {
            morale: w.opponent(i).morale,
            far: false,
            truce: false,
            away: 0,
            hero: 0,
            previous: None,
        }
    }
}

const MAX_FOES: usize = 4;
const MAX_STAMINA: u8 = 6;
const ARM: u8 = 1;
const LEG: u8 = 2;
const HEAD: u8 = 4;
const ARTS: [(&str, &str); 6] = [
    ("Фехтование", "−1 к сложности ударов вблизи"),
    ("Стрельба", "−1 к сложности выстрела и +1 к урону"),
    ("Тайнопись", "−1 к сложности обряда и +1 к урону"),
    ("Проницательность", "Замечать ложь, убеждать противника"),
    ("Стойкость", "Устоять перед ужасом, удержать дух"),
    ("Знахарство", "Перевязка и помощь раненым спутникам"),
];

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in super::super) struct Memory {
    stamina: u8,
    fear: u8,
    wounds: u8,
    ranks: [u8; 6],
    allies: Vec<Ally>,
    rivals: BTreeMap<usize, Rival>,
    active: Vec<usize>,
    initiative: u16,
}

impl Memory {
    pub(in super::super) fn insight(&self) -> u16 {
        self.ranks[3].into()
    }
    pub(in super::super) fn resolve(&self) -> u16 {
        self.ranks[4].into()
    }
    fn free(&self, xp: u16) -> u16 {
        (xp / 3).saturating_sub(self.ranks.iter().copied().map(u16::from).sum::<u16>())
    }
    fn end(&mut self) {
        self.active.clear();
        self.initiative = 0;
    }
    fn rival(&mut self, w: &World, i: usize) -> &mut Rival {
        self.rivals.entry(i).or_insert_with(|| Rival::new(w, i))
    }
    fn condition(&self) -> String {
        let mut line = format!("Силы {}/6 · Страх {}/6", self.stamina, self.fear);
        for (bit, name) in [(ARM, "рука"), (LEG, "нога"), (HEAD, "голова")] {
            if self.wounds & bit != 0 {
                line.push_str(&format!(" · Рана ({name})"));
            }
        }
        line
    }
}

pub(in super::super) fn start(p: &mut Progress, w: &World, _m: &Metadata, s: &mut State) {
    p.tactics = Memory {
        stamina: MAX_STAMINA,
        allies: w
            .rules()
            .companions
            .iter()
            .map(|c| Ally {
                hp: c.hp,
                initiative: d6(&mut s.seed) + d6(&mut s.seed) + c.speed,
            })
            .collect(),
        ..Memory::default()
    };
}

pub(in super::super) fn valid(p: &Progress, w: &World, s: &State) -> bool {
    let t = &p.tactics;
    let Some(config) = &w.tactics else {
        return t == &Memory::default();
    };
    t.stamina <= MAX_STAMINA
        && t.fear <= 6
        && t.wounds < 8
        && t.ranks.iter().all(|&rank| rank <= 2)
        && t.ranks.iter().map(|&rank| u16::from(rank)).sum::<u16>() <= p.xp / 3
        && t.allies.len() == config.companions.len()
        && t.allies
            .iter()
            .zip(&config.companions)
            .all(|(a, c)| a.hp <= c.hp && (2 + c.speed..=12 + c.speed).contains(&a.initiative))
        && t.rivals.iter().all(|(&i, r)| {
            i < w.enemies.len() && r.morale <= w.opponent(i).morale && (r.hero == 0 || r.hero >= 2)
        })
        && p.foes
            .iter()
            .enumerate()
            .all(|(i, f)| f.round == 0 || t.rivals.get(&i).is_some_and(|r| r.hero >= 2))
        && t.active.len() <= MAX_FOES
        && t.active.iter().enumerate().all(|(n, &i)| {
            !t.active[..n].contains(&i)
                && t.rivals
                    .get(&i)
                    .is_some_and(|r| r.hero >= 2 && r.away == 0 && !r.truce)
                && p.foes[i].hp > 0
                && p.foes[i].round > 0
        })
        && (s.ending
            || match p.battle {
                None => t.active.is_empty() && t.initiative == 0,
                Some(i) => t.active.contains(&i) && t.initiative >= 2,
            })
}

pub(in super::super) fn engaged(p: &Progress, i: usize) -> bool {
    p.battle.is_some() && p.tactics.active.contains(&i)
}
pub(in super::super) fn pacified(p: &Progress, _w: &World, i: usize) -> bool {
    p.tactics
        .rivals
        .get(&i)
        .is_some_and(|r| r.truce || r.away > 0)
}
pub(in super::super) fn needs_rest(p: &Progress, w: &World) -> bool {
    let t = &p.tactics;
    w.tactics.as_ref().is_some_and(|rules| {
        t.wounds != 0
            || t.fear > 0
            || t.stamina < MAX_STAMINA
            || t.allies
                .iter()
                .zip(&rules.companions)
                .any(|(a, c)| a.hp < c.hp && p.has(w, &c.after))
    })
}
pub(in super::super) fn tick(
    p: &mut Progress,
    w: &World,
    _m: &Metadata,
    s: &mut State,
    rest: bool,
    travel_or_wait: bool,
) {
    let t = &mut p.tactics;
    for r in t.rivals.values_mut() {
        r.away = r.away.saturating_sub(1);
    }
    if rest {
        t.stamina = MAX_STAMINA;
        t.fear = 0;
        t.wounds = 0;
        for (a, c) in t.allies.iter_mut().zip(&w.rules().companions) {
            a.hp = c.hp.min(a.hp + 5 + u16::from(t.ranks[5]));
        }
    } else if travel_or_wait && p.battle.is_none() {
        t.stamina = MAX_STAMINA.min(t.stamina + 1);
        t.fear = t.fear.saturating_sub(1);
    }
    if s.ending {
        t.end()
    }
}

pub(in super::super) fn script(p: &mut Progress, w: &World, s: &mut State, id: &str, ok: bool) {
    if !ok {
        return;
    }
    for (i, e) in w.enemies.iter().enumerate() {
        if w.rules()
            .opponents
            .get(&e.id)
            .and_then(|c| c.distract.as_deref())
            == Some(id)
        {
            p.tactics.rival(w, i).away = u16::from(17 + 24 - hour(s.turn)) % 24 + 1;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Tab {
    Party,
    Arts,
    Target(usize),
    Targets,
    Tactics(usize),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub(in super::super) enum Attack {
    Strike,
    Heavy,
    Special,
    Guard,
    Shot,
    Retreat,
    Close,
    Flee,
    Rite,
    Appeal,
    Capture,
    Yield,
    Bandage,
}

#[derive(Debug, Clone, Copy)]
pub(in super::super) enum Order {
    Train(usize),
    Fight(usize, Attack),
}

pub(in super::super) fn focus(panel: Panel, i: usize) -> usize {
    match panel {
        Panel::Tactics(Tab::Target(j) | Tab::Tactics(j)) => j,
        _ => i,
    }
}

mod moves;
mod panels;
mod rounds;
pub(in super::super) use panels::{amend, battle};
pub(in super::super) use rounds::act;
pub(super) use rounds::{engage, pass};

/// Compute the displayed intent and the actual action from the same state.
fn forecast(p: &Progress, w: &World, i: usize) -> Intent {
    let rival = &p.tactics.rivals[&i];
    if rival.morale == 0 {
        return Intent {
            label: "Опустил руки",
            damage: 0,
            block: 0,
        };
    }
    if rival.far && !w.opponent(i).ranged {
        return Intent {
            label: "Сближение",
            damage: 0,
            block: 0,
        };
    }
    let mut intent = p.intent(w, i);
    if rival.far {
        intent.label = "Обстрел";
        intent.damage =
            w.enemies[i]
                .attack
                .saturating_sub(if w.terrain(p.room) == Terrain::Cover {
                    2
                } else {
                    0
                });
    } else if rival.previous == Some(Attack::Guard) && intent.damage > 0 {
        intent.label = "Обходит щит";
        intent.damage += 1;
    } else if rival.morale == 1 && intent.damage > 0 {
        intent.label = "Отчаяние";
        intent.damage += 2;
    }
    intent
}

pub(super) fn view(p: &Progress, w: &World, i: usize) -> BattleView {
    let e = &w.enemies[i];
    let f = &p.foes[i];
    let intent = forecast(p, w, i);
    BattleView {
        name: e.name.clone(),
        hp: f.hp,
        max_hp: e.hp,
        damage: intent.damage,
        block: intent.block,
        round: f.round,
        intent: format!(
            "{} · урон {} · дух {}",
            intent.label, intent.damage, p.tactics.rivals[&i].morale
        ),
    }
}

pub(in super::super) fn summary(p: &Progress, w: &World) -> crate::TacticsView {
    crate::TacticsView {
        condition: p.tactics.condition(),
        companions: p
            .support(w)
            .into_iter()
            .map(|j| {
                let c = &w.rules().companions[j];
                format!("{} {}/{}", c.name, p.tactics.allies[j].hp, c.hp)
            })
            .collect(),
        skills: p
            .tactics
            .ranks
            .iter()
            .enumerate()
            .filter(|(_, r)| **r > 0)
            .map(|(i, n)| format!("{} +{n}", ARTS[i].0))
            .collect(),
        points: p.tactics.free(p.xp),
        opponents: p.tactics.active.len(),
    }
}

impl Game {
    /// Open the party directly from a character sheet. A fight allows
    /// inspection on the sheet itself, but no training or regrouping.
    pub fn mud_party(&mut self) -> Result<()> {
        if !self
            .view
            .mud
            .as_ref()
            .is_some_and(|v| v.tactics.is_some() && v.battle.is_none())
        {
            return Err("Отряд сейчас недоступен".into());
        }
        self.switch_panel(Panel::Tactics(Tab::Party))
    }
}
