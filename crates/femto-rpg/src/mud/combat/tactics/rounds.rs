//! The simulation pauses at the hero's initiative. Between player turns,
//! slower actors finish this round, then faster actors start the next.
//! Entering a menu or switching targets never advances this queue.
use super::*;
use std::cmp::Reverse;

#[derive(Clone, Copy)]
enum Actor {
    Foe(usize),
    Ally(usize),
}

fn log_roll(s: &mut State, msg: &str) {
    if let Some(r) = &mut s.roll {
        r.text = short(msg, 180);
    }
}

pub(in super::super) fn engage(
    p: &mut Progress,
    w: &World,
    m: &Metadata,
    s: &mut State,
    i: usize,
) -> String {
    let mut group = vec![i];
    group.extend(
        (0..w.enemies.len())
            .filter(|&j| j != i && p.hostile(w, j, s.turn))
            .take(MAX_FOES - 1),
    );
    let fresh = p.foes[i].round == 0;
    let initiative = if fresh {
        Progress::check(s, m, "Инициатива", 1, p.foes[i].initiative);
        s.roll.as_ref().unwrap().total
    } else {
        p.tactics.rivals[&i].hero
    };
    let mut dread = 0;
    for &j in &group {
        if p.foes[j].round == 0 {
            p.foes[j].round = 1;
            let r = p.tactics.rival(w, j);
            r.hero = initiative;
            r.far = w.terrain(p.room) == Terrain::Heights;
            dread = dread.max(w.opponent(j).dread);
        }
    }
    p.battle = Some(i);
    p.tactics.active = group;
    p.tactics.initiative = initiative;
    p.tactics.fear = (p.tactics.fear + dread.saturating_sub(p.tactics.ranks[4])).min(6);
    let mut msg = format!(
        "Инициатива {initiative}. Врагов {}. Спутников {}.",
        p.tactics.active.len(),
        p.standing(w).len()
    );
    if fresh {
        reactions(
            p,
            w,
            s,
            Response {
                opening: true,
                ..Default::default()
            },
            &mut msg,
        );
    } else {
        msg.push_str(" Бой продолжается.");
    }
    log_roll(s, &msg);
    msg
}

enum Outcome {
    Killed,
    Spared,
    Captured,
    Yielded,
}

fn finish(p: &mut Progress, w: &World, s: &mut State, i: usize, result: Outcome, msg: &mut String) {
    let e = &w.enemies[i];
    p.tactics.active.retain(|&idx| idx != i);
    if p.battle == Some(i) {
        p.battle = p.tactics.active.first().copied();
    }
    if p.battle.is_none() {
        p.tactics.end();
    }
    if !matches!(result, Outcome::Killed) {
        p.tactics.rival(w, i).truce = true;
    }
    let rules = w.rules();
    match result {
        Outcome::Killed => {
            p.reward(s, e.xp);
            p.gold(s, e.gold, true);
            if let Some(flag) = &e.flag {
                p.flags.set(w.flag(flag));
            }
            msg.push_str(&format!(" Победа! {} · +{} опыта.", e.name, e.xp));
            if e.gold > 0 {
                msg.push_str(&format!(" +{} мон.", e.gold));
            }
            if !w
                .opponent(i)
                .stolen
                .as_ref()
                .is_some_and(|flag| p.has(w, flag))
            {
                p.change(w, s, &e.loot, true);
                for (key, n) in &e.loot {
                    msg.push_str(&format!(" {} ×{n}.", w.items[w.item(key)].label));
                }
            }
            for &j in &p.tactics.active {
                let r = p.tactics.rivals.get_mut(&j).unwrap();
                r.morale = r.morale.saturating_sub(1);
            }
        }
        Outcome::Captured | Outcome::Spared => {
            let capture = matches!(result, Outcome::Captured);
            if let Some(key) = rules.flags.get(usize::from(capture)) {
                p.flags.set(w.flag(key));
            }
            let xp = if capture { e.xp } else { e.xp.div_ceil(2) };
            p.reward(s, xp);
            if capture {
                msg.push_str(&format!(" {} в плену. +{xp} опыта.", e.name));
            } else {
                p.reputation = (p.reputation + 1).min(99);
                msg.push_str(&format!(" {} отступает. Молва +1. +{xp} опыта.", e.name));
            }
        }
        Outcome::Yielded => {
            let fee = s.pools["gold"].min(5);
            p.gold(s, fee, false);
            p.reputation = (p.reputation - 1).max(-99);
            msg.push_str(&format!(" Вы сдались. Отдали {fee} мон. Молва −1."));
        }
    }
}

fn hurt(p: &mut Progress, w: &World, s: &mut State, i: usize, n: u16, msg: &mut String) {
    let f = &mut p.foes[i];
    f.hp = f.hp.saturating_sub(n);
    if f.hp == 0 {
        finish(p, w, s, i, Outcome::Killed, msg);
    } else if n > 0 {
        let r = p.tactics.rival(w, i);
        r.morale = r.morale.saturating_sub(if n >= 5 { 2 } else { 1 });
    }
}

fn companion(p: &mut Progress, w: &World, s: &mut State, j: usize, msg: &mut String) {
    let c = &w.rules().companions[j];
    if p.tactics.allies[j].hp == 0 {
        return;
    }
    let i = p.battle.unwrap();
    let name = &c.name;
    let r = &p.tactics.rivals[&i];
    if r.morale == 0 {
        return;
    }
    match c.job {
        Job::Cantor => {
            let rival = p.tactics.rival(w, i);
            rival.morale = rival.morale.saturating_sub(c.power as u8);
            p.tactics.fear = p.tactics.fear.saturating_sub(1);
            msg.push_str(&format!(" {name} поёт. Дух −{}.", c.power));
        }
        Job::Guard if r.far => {}
        _ => {
            let damage = c.power.saturating_sub(forecast(p, w, i).block).max(1);
            msg.push_str(&format!(" {name} наносит {damage}."));
            hurt(p, w, s, i, damage, msg);
        }
    }
}

#[derive(Default, Copy, Clone)]
struct Response {
    opening: bool,
    guard: u16,
    stun: Option<usize>,
    retreat: bool,
}

fn foe(p: &mut Progress, w: &World, s: &mut State, i: usize, response: Response, msg: &mut String) {
    if !p.tactics.active.contains(&i) || response.stun == Some(i) {
        return;
    }
    let name = &w.enemies[i].name;
    let r = &p.tactics.rivals[&i];
    if r.morale == 0 {
        msg.push_str(&format!(" {name} просит пощады."));
        return;
    }
    if r.far && !w.opponent(i).ranged {
        if !response.retreat {
            p.tactics.rival(w, i).far = false;
            msg.push_str(&format!(" {name} подходит."));
        }
        return;
    }
    let intent = forecast(p, w, i);
    p.foes[i].phase = (p.foes[i].phase + 1) % 3;
    if intent.damage == 0 {
        msg.push_str(&format!(" {name} медлит."));
        return;
    }
    let standing = p.standing(w);
    let target = standing
        .iter()
        .copied()
        .find(|&j| matches!(w.rules().companions[j].job, Job::Guard))
        .or_else(|| {
            if standing.is_empty() || p.foes[i].phase != 0 {
                None
            } else {
                standing.first().copied()
            }
        });
    let guard = if !r.far && r.previous == Some(Attack::Guard) {
        response.guard / 2
    } else {
        response.guard
    };
    if let Some(j) = target {
        let ally = &mut p.tactics.allies[j];
        let c = &w.rules().companions[j];
        let n = intent
            .damage
            .saturating_sub(guard + u16::from(matches!(c.job, Job::Guard)));
        ally.hp = ally.hp.saturating_sub(n);
        if n == 0 {
            msg.push_str(&format!(" {name} → {} без урона.", c.name));
        } else {
            msg.push_str(&format!(" {name} → {} −{n}.", c.name));
        }
        if ally.hp == 0 {
            p.tactics.fear = (p.tactics.fear + 1).min(6);
            msg.push_str(" Спутник ранен.");
        }
    } else {
        let armor = p.armor.map_or(0, |j| w.items[j].armor);
        let n = intent.damage.saturating_sub(guard + armor);
        let hp = s.pools.get_mut("hp").unwrap();
        *hp = hp.saturating_sub(n);
        if n == 0 {
            msg.push_str(&format!(" {name} → вы без урона."));
        } else {
            msg.push_str(&format!(" {name} → вы −{n}."));
        }
        if *hp == 0 {
            p.battle = None;
            p.tactics.end();
            msg.push_str(" Смертельная рана.");
            return;
        }
        if n >= 4 {
            let (bit, label) = match draw(&mut s.seed, 3) {
                0 => (ARM, "Ранена рука."),
                1 => (LEG, "Ранена нога."),
                _ => (HEAD, "Оглушение."),
            };
            p.tactics.wounds |= bit;
            let terror = 1 + u8::from(p.tactics.wounds & HEAD != 0);
            p.tactics.fear = (p.tactics.fear + terror.saturating_sub(p.tactics.ranks[4])).min(6);
            msg.push_str(&format!(" {label}"));
        }
    }
    if guard >= 4 && intent.damage >= 3 && !p.tactics.rivals[&i].far {
        msg.push_str(" Ответ −2.");
        hurt(p, w, s, i, 2, msg);
    }
}

fn reactions(p: &mut Progress, w: &World, s: &mut State, response: Response, msg: &mut String) {
    let mut queue = vec![];
    for &j in &p.tactics.active {
        queue.push((u16::from(p.foes[j].initiative), Actor::Foe(j)));
    }
    for j in p.standing(w) {
        queue.push((u16::from(p.tactics.allies[j].initiative), Actor::Ally(j)));
    }
    let hero = p.tactics.initiative;
    queue.sort_by_key(|(ini, _)| (*ini > hero, Reverse(*ini)));
    for (ini, actor) in queue {
        if p.battle.is_none() {
            break;
        }
        if response.opening && ini <= hero {
            continue;
        }
        match actor {
            Actor::Foe(i) => foe(p, w, s, i, response, msg),
            Actor::Ally(j) => companion(p, w, s, j, msg),
        }
    }
}

fn begin(p: &mut Progress, i: usize) {
    p.battle = Some(i);
    for &j in &p.tactics.active {
        p.foes[j].round = p.foes[j].round.saturating_add(1);
    }
}

/// Medicine consumes the same initiative interval as an ordinary attack.
pub(in super::super) fn pass(p: &mut Progress, w: &World, s: &mut State, msg: &mut String) {
    begin(p, p.battle.unwrap());
    reactions(p, w, s, Response::default(), msg);
}

pub(in super::super::super) fn act(
    p: &mut Progress,
    w: &World,
    m: &Metadata,
    s: &mut State,
    order: Order,
) -> String {
    use Attack::*;
    let (i, mv) = match order {
        Order::Train(j) => {
            p.tactics.ranks[j] += 1;
            return format!(
                "{} · ступень {}. {}",
                ARTS[j].0, p.tactics.ranks[j], ARTS[j].1
            );
        }
        Order::Fight(i, mv) => (i, mv),
    };
    let rule = moves::plan(p, w, m, s, i, mv);
    debug_assert!(rule.locked.is_none());
    begin(p, i);
    let ok = rule.dc == 0 || Progress::check(s, m, rule.label, rule.skill, rule.dc);
    p.tactics.stamina -= rule.cost;
    if mv == Special {
        p.foes[i].special = true;
    }
    let mut msg = String::new();
    let mut response = Response::default();
    if !ok {
        msg.push_str("Неудача.");
    } else {
        match mv {
            Strike | Heavy | Special | Shot | Rite => {
                msg.push_str(&format!("{} · −{} ОЗ.", rule.label, rule.damage));
                if mv == Special {
                    response.stun = Some(i);
                }
                if mv == Rite {
                    let r = p.tactics.rival(w, i);
                    r.morale = r.morale.saturating_sub(2);
                }
                hurt(p, w, s, i, rule.damage, &mut msg);
            }
            Guard => {
                response.guard = 4;
                p.tactics.stamina = (p.tactics.stamina + 3).min(MAX_STAMINA);
                p.tactics.fear = p.tactics.fear.saturating_sub(1);
                msg.push_str("Вы встали в защиту.");
            }
            Close => {
                p.tactics.rival(w, i).far = false;
                response.guard = 2;
                msg.push_str("Вы подошли вплотную.");
            }
            Retreat => {
                for &j in &p.tactics.active {
                    p.tactics.rivals.get_mut(&j).unwrap().far = true;
                }
                response.retreat = true;
                msg.push_str("Вы отошли на выстрел.");
            }
            Flee => {
                p.battle = None;
                p.tactics.end();
                msg.push_str("Вы вышли из боя. Раны остались.");
            }
            Appeal => finish(p, w, s, i, Outcome::Spared, &mut msg),
            Capture => finish(p, w, s, i, Outcome::Captured, &mut msg),
            Yield => finish(p, w, s, i, Outcome::Yielded, &mut msg),
            Bandage => {
                p.tactics.wounds &= p.tactics.wounds - 1;
                p.heal(m, s, 2 + i16::from(p.tactics.ranks[5]));
                msg.push_str("Вы перевязали рану.");
            }
        }
    }
    if p.battle.is_some() {
        reactions(p, w, s, response, &mut msg);
    }
    p.tactics.rival(w, i).previous = Some(mv);
    log_roll(s, &msg);
    msg
}
