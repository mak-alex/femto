use super::*;
use crate::package::{id, text};

pub(in super::super) fn validate(
    w: &World,
    _m: &Metadata,
    flags: &mut BTreeSet<String>,
) -> Result<()> {
    let c = config(w);
    let who = |k: &String| c.people.contains_key(k);
    let room = |k: &String| w.rooms.iter().any(|r| *k == r.id);
    let goods = |k: &String| w.items.iter().any(|it| *k == it.id && it.price > 0);
    let faction = |k: &String| c.factions.contains_key(k);
    let action = |k: &String| w.actions.contains(k);
    let amount = |n: &i8| (-RANGE..=RANGE).contains(n);
    if c.decks.len() > 256
        || c.rules.len() > 2048
        || c.notes.len() > 2048
        || c.factions.len() > 128
        || !c.factions.iter().all(|(k, v)| id(k) && text(v, 28))
        || !c.people.iter().all(|(k, v)| {
            w.npcs.iter().any(|n| n.id == *k)
                && faction(&v.faction)
                && text(&v.nature, 40)
                && text(&v.goal, 80)
                && amount(&v.trust)
                && v.favour.as_deref().is_none_or(|s| text(s, 150))
        })
    {
        return Err("Проверьте жителей и фракции".into());
    }
    // Requiring an unconditional card in each deck makes an empty selection
    // impossible, even after extending a scenario with additional branches.
    let mut dealt = BTreeSet::new();
    for d in &c.decks {
        if d.len() > 256
            || !d.iter().any(|card| card.requires.is_empty())
            || d.iter().any(|card| {
                card.weight == 0
                    || card.flags.is_empty()
                    || card.requires.iter().any(|f| !dealt.contains(f))
            })
        {
            return Err("Проверьте последовательность карт мира".into());
        }
        dealt.extend(d.iter().flat_map(|card| card.flags.iter().cloned()));
    }
    flags.extend(dealt);
    flags.extend(c.rules.iter().flat_map(|r| r.flags.iter().cloned()));
    let condition = |g: &Condition| {
        g.requires
            .iter()
            .chain(&g.unless)
            .all(|f| flags.contains(f))
            && g.room.as_ref().is_none_or(room)
            && g.with.as_ref().is_none_or(who)
            && g.trust.as_ref().is_none_or(|(k, v)| who(k) && amount(v))
            && g.influence
                .as_ref()
                .is_none_or(|(k, v)| faction(k) && amount(v))
            && g.before.unwrap_or(u16::MAX) > g.after.unwrap_or(0)
    };
    if !flags.iter().all(|k| id(k))
        || !c
            .pacify
            .iter()
            .all(|(enemy, f)| w.enemies.iter().any(|e| e.id == *enemy) && flags.contains(f))
        || !c.gates.iter().all(|(k, g)| {
            action(k)
                && condition(g)
                && g.with.is_none()
                && g.before.is_none()
                && g.after.is_none()
                && g.night.is_none()
                && g.min_gold.is_none()
                && g.low_hp.is_none()
        })
        || !c
            .notes
            .iter()
            .all(|n| text(&n.title, 28) && text(&n.text, 150) && condition(&n.when))
    {
        return Err("Проверьте подсказки и условия поступков".into());
    }
    for r in &c.rules {
        let script = matches!(r.on, Trigger::Success | Trigger::Failure);
        if !condition(&r.when)
            || !text(&r.title, 28)
            || !text(&r.text, 150)
            || r.limit == 0
            || r.cooldown == 0
            || r.weight == 0
            || (r.on == Trigger::Intent) != r.intent.is_some()
            || r.intent.as_ref().is_some_and(|goal| {
                !who(&goal.actor)
                    || !amount(&goal.trust)
                    || !goal
                        .loyalties
                        .iter()
                        .all(|(name, weight)| faction(name) && amount(weight))
                    || goal
                        .shortage
                        .as_ref()
                        .is_some_and(|(source, item, n, weight)| {
                            !who(source) || !goods(item) || !(1..=99).contains(n) || !amount(weight)
                        })
            })
            || (r.on == Trigger::Voice) != r.voice.is_some()
            || r.voice.as_ref().is_some_and(|v| {
                v.skill > 2
                    || !(2..=24).contains(&v.dc)
                    || !text(&v.name, 24)
                    || v.miss.as_deref().is_some_and(|s| !text(s, 150))
            })
            || script != r.action.is_some()
            || r.action.as_ref().is_some_and(|k| !action(k))
            || !(-99..=99).contains(&r.threat)
            || r.observer
                .as_ref()
                .is_some_and(|(k, v)| !who(k) || !amount(v))
            || r.standing
                .as_ref()
                .is_some_and(|(k, v)| !faction(k) || !amount(v))
            || r.send
                .as_ref()
                .is_some_and(|(k, d)| !who(k) || (!d.is_empty() && !room(d)))
            || r.market
                .as_ref()
                .is_some_and(|(k, v)| !goods(k) || !amount(v))
            || r.supply
                .as_ref()
                .is_some_and(|(k, item, qty)| !who(k) || !goods(item) || !(-99..=99).contains(qty))
            || r.transfer.as_ref().is_some_and(|(a, b, item)| {
                !who(a) || !who(b) || a == b || !goods(item) || r.supply.is_some()
            })
        {
            return Err(format!("Проверьте событие «{}»", r.title).into());
        }
    }
    Ok(())
}

pub(in super::super) fn valid(p: &Progress, w: &World, s: &State) -> bool {
    let m = &p.living;
    let c = config(w);
    let addr = |x: &i8| (-RANGE..=RANGE).contains(x);
    m.deals.len() == c.decks.len()
        && m.deals.iter().zip(&c.decks).all(|(&i, d)| {
            d.get(i)
                .is_some_and(|card| card.flags.iter().chain(&card.requires).all(|f| p.has(w, f)))
        })
        && m.actors.len() == c.people.len()
        && c.people.keys().eq(m.actors.keys())
        && m.influence.len() == c.factions.len()
        && c.factions.keys().eq(m.influence.keys())
        && m.influence.values().all(addr)
        && m.prices
            .iter()
            .all(|(k, v)| addr(v) && w.items.iter().any(|it| it.id == *k && it.price > 0))
        && m.actors.iter().all(|(id, a)| {
            addr(&a.trust)
                && a.at
                    .as_ref()
                    .is_none_or(|k| k.is_empty() || w.rooms.iter().any(|r| *k == r.id))
                && a.memories.len() <= REMEMBER
                && a.memories.iter().all(|&i| {
                    c.rules
                        .get(i)
                        .and_then(|r| r.observer.as_ref())
                        .is_some_and(|(k, _)| k == id)
                })
        })
        && m.fired.iter().all(|(&i, &(t, n))| {
            t <= s.turn && c.rules.get(i).is_some_and(|r| (1..=r.limit).contains(&n))
        })
        && m.history.len() <= REPORTS
        && m.history.iter().all(|a| {
            a.turn <= s.turn
                && m.fired.contains_key(&a.rule)
                && c.rules
                    .get(a.rule)
                    .is_some_and(|r| r.voice.is_some() == a.score.is_some())
        })
}
