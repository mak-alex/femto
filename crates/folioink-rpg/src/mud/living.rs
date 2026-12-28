//! Data-driven social simulation. A deal is made once at creation. Its flags,
//! each person's memories and a private random stream survive reloads. Looking
//! at a dossier, an objective or a menu must never consume a draw or advance time.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
mod journal;
mod validate;
pub(super) use journal::{amend, objective, voice};
pub(super) use validate::{valid, validate};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Config {
    /// For each deck choose one eligible card. Later decks may test earlier deals.
    #[serde(default)]
    decks: Vec<Vec<Card>>,
    #[serde(default)]
    factions: BTreeMap<String, String>,
    #[serde(default)]
    people: BTreeMap<String, Person>,
    #[serde(default)]
    rules: Vec<Rule>,
    #[serde(default)]
    notes: Vec<Note>,
    #[serde(default)]
    gates: BTreeMap<String, Condition>,
    #[serde(default)]
    pacify: BTreeMap<String, String>,
}

fn one() -> u16 {
    1
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Card {
    #[serde(default = "one")]
    weight: u16,
    #[serde(default)]
    requires: Vec<String>,
    flags: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Person {
    faction: String,
    nature: String,
    goal: String,
    #[serde(default)]
    trust: i8,
    /// Social assistance costs time, and works only once per person.
    favour: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Condition {
    #[serde(default)]
    requires: Vec<String>,
    #[serde(default)]
    unless: Vec<String>,
    room: Option<String>,
    with: Option<String>,
    trust: Option<(String, i8)>,
    influence: Option<(String, i8)>,
    before: Option<u16>,
    after: Option<u16>,
    night: Option<bool>,
    min_gold: Option<u16>,
    low_hp: Option<u16>,
    min_threat: Option<u16>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Note {
    title: String,
    text: String,
    #[serde(default)]
    objective: bool,
    #[serde(default)]
    when: Condition,
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Trigger {
    Success,
    Failure,
    Plan,
    Intent,
    Chance,
    Voice,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Voice {
    name: String,
    skill: usize,
    dc: u16,
    miss: Option<String>,
}

/// Each hour a person picks at most one feasible goal. A positive score
/// beats waiting. Coefficients can be negative (rivalry or distrust).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Intent {
    actor: String,
    priority: i16,
    #[serde(default)]
    trust: i8,
    #[serde(default)]
    loyalties: BTreeMap<String, i8>,
    /// merchant, good, desired stock, score per missing unit
    shortage: Option<(String, String, u8, i8)>,
}
impl Intent {
    fn score(&self, p: &Progress, w: &World) -> i32 {
        let mut score = i32::from(self.priority)
            + i32::from(self.trust) * i32::from(p.living.actors[&self.actor].trust);
        for (key, weight) in &self.loyalties {
            score += i32::from(*weight) * i32::from(p.living.influence[key]);
        }
        if let Some((merchant, item, want, weight)) = &self.shortage {
            let have = p.get_stock(npc(w, merchant), w.item(item));
            score += i32::from(want.saturating_sub(have)) * i32::from(*weight);
        }
        score
    }
}

/// Scripts and NPC plans share a small vocabulary of effects. A price change
/// affects the local market, stock is per merchant, memories are per observer.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    on: Trigger,
    title: String,
    text: String,
    #[serde(default)]
    when: Condition,
    action: Option<String>,
    voice: Option<Voice>,
    intent: Option<Intent>,
    #[serde(default = "one")]
    weight: u16,
    #[serde(default = "one")]
    cooldown: u16,
    #[serde(default = "one")]
    limit: u16,
    #[serde(default)]
    flags: Vec<String>,
    /// Observer and the change in their disposition.
    observer: Option<(String, i8)>,
    standing: Option<(String, i8)>,
    /// NPC, destination. Empty destination means permanent departure.
    send: Option<(String, String)>,
    /// Seller, commodity, quantity.
    supply: Option<(String, String, i8)>,
    /// Merchant-to-merchant exchange, one unit only if available.
    transfer: Option<(String, String, String)>,
    market: Option<(String, i8)>,
    #[serde(default)]
    threat: i16,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Memory {
    seed: u32,
    /// Deck choices are stored by index. Never regenerate history on load.
    deals: Vec<usize>,
    actors: BTreeMap<String, Actor>,
    influence: BTreeMap<String, i8>,
    prices: BTreeMap<String, i8>,
    fired: BTreeMap<usize, (u16, u16)>,
    /// Rule IDs and outcomes only. Text always comes from this exact package.
    history: Vec<News>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Actor {
    trust: i8,
    at: Option<String>,
    helped: bool,
    memories: Vec<usize>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct News {
    rule: usize,
    turn: u16,
    score: Option<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    Notebook,
    Note(usize),
    News,
    Report(usize),
    Person(usize),
    Memory(usize, usize),
    Guilds,
    Guild(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Move {
    Favour(usize),
}

const REPORTS: usize = 32;
const REMEMBER: usize = 6;
const RANGE: i8 = 9;

fn change(v: &mut i8, by: i8) {
    *v = v.saturating_add(by).clamp(-RANGE, RANGE);
}

impl Memory {
    /// Full-width selector, including decks with more than 255 total weight.
    fn random(&mut self, upper: u32) -> u32 {
        self.seed = self.seed.wrapping_add(0x9e3779b9);
        let mut x = self.seed;
        x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
        x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
        x ^= x >> 16;
        ((u64::from(x) * u64::from(upper)) >> 32) as u32
    }
}

fn config(w: &World) -> &Config {
    w.living.as_ref().expect("living hook")
}

pub(super) fn start(p: &mut Progress, w: &World, _m: &Metadata, s: &mut State) {
    let c = config(w);
    let mem = &mut p.living;
    mem.seed = s.seed;
    for (key, who) in &c.people {
        mem.actors.insert(
            key.clone(),
            Actor {
                trust: who.trust,
                at: None,
                helped: false,
                memories: vec![],
            },
        );
    }
    for id in c.factions.keys() {
        mem.influence.insert(id.clone(), 0);
    }
    for deck in &c.decks {
        let eligible = |card: &Card| card.requires.iter().all(|f| p.flags.has(w.flag(f)));
        let sum: u32 = deck
            .iter()
            .filter(|c| eligible(c))
            .map(|c| u32::from(c.weight))
            .sum();
        let mut pick = mem.random(sum);
        let (index, card) = deck
            .iter()
            .enumerate()
            .find(|(_, c)| {
                if !eligible(c) {
                    return false;
                }
                let weight = u32::from(c.weight);
                if pick < weight {
                    return true;
                }
                pick -= weight;
                false
            })
            .expect("every deck has a guaranteed choice");
        mem.deals.push(index);
        for f in &card.flags {
            p.flags.set(w.flag(f));
        }
    }
}

pub(super) fn position<'a>(p: &Progress, w: &'a World, i: usize, _turn: u16) -> Option<&'a str> {
    let id = p.living.actors.get(&w.npcs[i].id)?.at.as_deref()?;
    if id.is_empty() {
        return Some("");
    }
    Some(&w.rooms[w.room(id)].id)
}

pub(super) fn price(p: &Progress, w: &World, i: usize, base: u16) -> u16 {
    let delta = p
        .living
        .prices
        .get(&w.items[i].id)
        .copied()
        .unwrap_or_default();
    base.saturating_add_signed(delta.into())
        .max(1)
        .max(w.items[i].price / 2)
}

pub(super) fn hostile(p: &Progress, w: &World, i: usize) -> bool {
    config(w)
        .pacify
        .get(&w.enemies[i].id)
        .is_none_or(|f| !p.has(w, f))
}

impl Condition {
    fn matches(&self, p: &Progress, w: &World, s: Option<&State>) -> bool {
        let m = &p.living;
        self.requires.iter().all(|f| p.has(w, f))
            && self.unless.iter().all(|f| !p.has(w, f))
            && self
                .room
                .as_ref()
                .is_none_or(|id| *id == w.rooms[p.room].id)
            && self
                .trust
                .as_ref()
                .is_none_or(|(id, t)| m.actors[id].trust >= *t)
            && self
                .influence
                .as_ref()
                .is_none_or(|(id, t)| m.influence[id] >= *t)
            && self.min_threat.is_none_or(|v| p.threat >= v)
            && self
                .with
                .as_ref()
                .is_none_or(|id| s.is_some_and(|s| p.present(w, npc(w, id), s.turn)))
            && self.before.is_none_or(|v| s.is_some_and(|s| s.turn < v))
            && self.after.is_none_or(|v| s.is_some_and(|s| s.turn >= v))
            && self
                .night
                .is_none_or(|v| s.is_some_and(|s| night(s.turn) == v))
            && self
                .min_gold
                .is_none_or(|v| s.is_some_and(|s| s.pools["gold"] >= v))
            && self
                .low_hp
                .is_none_or(|v| s.is_some_and(|s| s.pools["hp"] <= v))
    }
}

pub(super) fn available(p: &Progress, w: &World, id: &str) -> bool {
    config(w)
        .gates
        .get(id)
        .is_none_or(|gate| gate.matches(p, w, None))
}

fn npc(w: &World, id: &str) -> usize {
    w.npcs.iter().position(|n| n.id == id).expect("known NPC")
}

fn can_fire(p: &Progress, w: &World, s: &State, i: usize, r: &Rule) -> bool {
    p.living
        .fired
        .get(&i)
        .is_none_or(|&(last, count)| count < r.limit && s.turn.saturating_sub(last) >= r.cooldown)
        && r.when.matches(p, w, Some(s))
        && r.transfer.as_ref().is_none_or(|(a, b, id)| {
            let item = w.item(id);
            p.get_stock(npc(w, a), item) > 0 && p.get_stock(npc(w, b), item) < 99
        })
}

fn fire(p: &mut Progress, w: &World, s: &State, i: usize, r: &Rule) {
    let mem = &mut p.living;
    let score = r.voice.as_ref().map(|v| {
        let dice = (2 + mem.random(6) + mem.random(6)) as u16;
        let bonus = if v.skill == 0 {
            p.tactics.resolve()
        } else {
            p.tactics.insight()
        };
        dice.saturating_add(s.values[v.skill]).saturating_add(bonus)
    });
    let news = News {
        rule: i,
        turn: s.turn,
        score,
    };
    let fired = mem.fired.entry(i).or_default();
    fired.0 = s.turn;
    fired.1 += 1;
    let passed = score
        .zip(r.voice.as_ref())
        .is_none_or(|(total, v)| total >= v.dc);
    if passed || r.voice.as_ref().is_some_and(|v| v.miss.is_some()) {
        mem.history.insert(0, news);
        mem.history.truncate(REPORTS);
    }
    if !passed {
        if let Some(miss) = r.voice.as_ref().and_then(|v| v.miss.as_ref()) {
            p.record(miss);
        }
        return;
    }
    for f in &r.flags {
        p.flags.set(w.flag(f));
    }
    if let Some((name, by)) = &r.observer {
        let actor = mem.actors.get_mut(name).unwrap();
        change(&mut actor.trust, *by);
        actor.memories.insert(0, i);
        actor.memories.truncate(REMEMBER);
    }
    if let Some((name, by)) = &r.standing {
        change(mem.influence.get_mut(name).unwrap(), *by)
    }
    if let Some((name, dest)) = &r.send {
        mem.actors.get_mut(name).unwrap().at = Some(dest.clone())
    }
    if let Some((name, by)) = &r.market {
        change(mem.prices.entry(name.clone()).or_default(), *by)
    }
    if let Some((name, id, qty)) = &r.supply {
        let person = npc(w, name);
        let item = w.item(id);
        p.set_stock(
            person,
            item,
            p.get_stock(person, item)
                .saturating_add_signed(*qty)
                .min(99),
        );
    }
    if let Some((a, b, id)) = &r.transfer {
        let (a, b, item) = (npc(w, a), npc(w, b), w.item(id));
        p.set_stock(a, item, p.get_stock(a, item) - 1);
        p.set_stock(b, item, p.get_stock(b, item) + 1);
    }
    p.threat = p.threat.saturating_add_signed(r.threat).min(w.limit);
    p.record(&r.text);
}

pub(super) fn script(
    p: &mut Progress,
    w: &World,
    s: &mut State,
    id: &str,
    ok: bool,
    rewarded: bool,
) {
    if !rewarded {
        return;
    }
    let trigger = if ok {
        Trigger::Success
    } else {
        Trigger::Failure
    };
    for (i, r) in config(w).rules.iter().enumerate() {
        if r.on == trigger && r.action.as_deref() == Some(id) && can_fire(p, w, s, i, r) {
            fire(p, w, s, i, r);
        }
    }
}

pub(super) fn tick(p: &mut Progress, w: &World, _m: &Metadata, s: &mut State) {
    if s.ending || s.pools["hp"] == 0 {
        return;
    }
    let rules = &config(w).rules;
    // Plans play out even during a long wait. Only one chance event per hour.
    // Voice checks happen on entry to their context, never while browsing.
    let mut total = 0u32;
    let mut pending = None;
    for (i, r) in rules.iter().enumerate() {
        if matches!(r.on, Trigger::Plan | Trigger::Voice) && can_fire(p, w, s, i, r) {
            fire(p, w, s, i, r);
        }
    }
    // Evaluate all intents against the same snapshot. A transaction committed
    // by an earlier actor may consume the last item or cancel a rival's plan.
    // Re-check feasibility before writing. No allocations in a quiet hour.
    let mut decisions = BTreeMap::<&str, (i32, usize)>::new();
    for (i, r) in rules.iter().enumerate() {
        if let Some(intent) = &r.intent
            && p.living.actors[&intent.actor].at.as_deref() != Some("")
            && can_fire(p, w, s, i, r)
        {
            let score = intent.score(p, w);
            if score > 0
                && decisions
                    .get(intent.actor.as_str())
                    .is_none_or(|&(old, _)| score > old)
            {
                decisions.insert(&intent.actor, (score, i));
            }
        }
    }
    for (who, (_, i)) in decisions {
        if p.living.actors[who].at.as_deref() != Some("") && can_fire(p, w, s, i, &rules[i]) {
            fire(p, w, s, i, &rules[i]);
        }
    }
    // Weight is relative to a fixed "quiet hour" of 100.
    for (i, r) in rules.iter().enumerate() {
        if r.on == Trigger::Chance && can_fire(p, w, s, i, r) {
            total += u32::from(r.weight);
            if p.living.random(total + 100) < u32::from(r.weight) {
                pending = Some(i);
            }
        }
    }
    if let Some(i) = pending {
        fire(p, w, s, i, &rules[i]);
    }
}

pub(super) fn act(p: &mut Progress, w: &World, _m: &Metadata, _s: &mut State, mv: Move) -> String {
    let Move::Favour(i) = mv;
    let id = &w.npcs[i].id;
    let who = &config(w).people[id];
    let actor = p.living.actors.get_mut(id).unwrap();
    actor.helped = true;
    change(&mut actor.trust, 1);
    change(p.living.influence.get_mut(&who.faction).unwrap(), 1);
    p.met.set(i);
    who.favour.clone().expect("available favour")
}
