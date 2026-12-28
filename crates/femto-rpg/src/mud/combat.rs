//! Initiative and the next telegraphed attack belong to the individual enemy.
//! Leaving a panel, taking medicine or fleeing never rerolls the encounter.
use super::*;
mod tactics;
pub(super) use tactics::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Move {
    Strike,
    Heavy,
    Guard,
    Special,
    Flee,
}

struct Intent {
    label: &'static str,
    damage: u16,
    block: u16,
}
impl Progress {
    fn intent(&self, w: &World, i: usize) -> Intent {
        let e = &w.enemies[i];
        let (label, damage, block) = match (e.style, self.foes[i].phase) {
            (Style::Brute, 0) => ("Размах", e.attack + 3, 0),
            (Style::Quick, 0) => ("Двойной удар", e.attack + 2, 0),
            (Style::Guard, 0) => ("Стойка", e.attack, 3),
            (Style::Guard, 1) => ("Выпад", e.attack + 1, 0),
            (_, 1) => ("Удар", e.attack, 0),
            (Style::Quick, _) => ("Финт", 1, 1),
            (_, _) => ("Переводит дух", 0, 0),
        };
        Intent {
            label,
            damage,
            block,
        }
    }
    pub(super) fn battle_view(&self, w: &World, i: usize) -> BattleView {
        if w.tactics.is_some() {
            return tactics::view(self, w, i);
        }
        let e = &w.enemies[i];
        let f = &self.foes[i];
        let intent = self.intent(w, i);
        let block = if intent.block > 0 {
            format!(" · защита {}", intent.block)
        } else {
            String::new()
        };
        BattleView {
            name: e.name.clone(),
            hp: f.hp,
            max_hp: e.hp,
            damage: intent.damage,
            block: intent.block,
            round: f.round,
            intent: format!("{} · урон {}{block}", intent.label, intent.damage),
        }
    }
    pub(super) fn engage(&mut self, w: &World, m: &Metadata, s: &mut State, i: usize) -> String {
        if w.tactics.is_some() {
            return tactics::engage(self, w, m, s, i);
        }
        self.battle = Some(i);
        if self.foes[i].round > 0 {
            return "Бой продолжается. Ваш ход.".into();
        }

        let dc = self.foes[i].initiative;
        let first = Self::check(s, m, "Инициатива", 1, dc);
        let mut msg = if first {
            format!("Инициатива врага {dc}. Вы быстрее, выбирайте приём.")
        } else {
            format!("Инициатива врага {dc}. Первый ход за ним.")
        };
        if !first {
            self.answer(w, s, i, false, &mut msg);
        }
        self.foes[i].round = 1;
        s.roll.as_mut().unwrap().text = msg.clone();
        msg
    }

    /// An enemy only answers once, and only while alive. The next intent is
    /// visible before committing to an attack, a block, a potion or escape.
    pub(super) fn answer(
        &mut self,
        w: &World,
        s: &mut State,
        i: usize,
        guard: bool,
        msg: &mut String,
    ) {
        if w.tactics.is_some() {
            tactics::pass(self, w, s, msg);
            return;
        }
        let intent = self.intent(w, i);
        let armor = self.armor.map_or(0, |j| w.items[j].armor);
        let f = &mut self.foes[i];
        let damage = intent
            .damage
            .saturating_sub(armor + if guard { 4 } else { 0 });
        let hp = s.pools.get_mut("hp").unwrap();
        *hp = hp.saturating_sub(damage);
        let label = intent.label;
        if intent.damage == 0 {
            msg.push_str(" Противник переводит дух.");
        } else if damage == 0 {
            if armor >= intent.damage {
                msg.push_str(&format!(" {label} · спасла броня."));
            } else {
                msg.push_str(&format!(" {label} · удар отражён."));
            }
        } else if armor > 0 {
            msg.push_str(&format!(" {label} · −{damage} ОЗ (броня сняла {armor})."));
        } else {
            msg.push_str(&format!(" {label} · −{damage} ОЗ."));
        }
        if guard && intent.damage >= 3 {
            f.hp = f.hp.saturating_sub(2);
            msg.push_str(" Ответный удар · −2.");
        }
        f.phase = (f.phase + 1) % 3;
        f.round = f.round.saturating_add(1);
    }
    pub(super) fn techniques(
        &self,
        w: &World,
        m: &Metadata,
        s: &State,
        i: usize,
    ) -> [(Move, &'static str, usize, u8, u16); 5] {
        let e = &w.enemies[i];
        let base = 3 + self.weapon.map_or(0, |j| w.items[j].weapon);
        let style = m.roles[s.role]
            .values
            .iter()
            .enumerate()
            .max_by_key(|(_, v)| **v)
            .unwrap()
            .0;
        let special = ["Сокрушение", "Удар из тени", "Заклятие"][style];
        let blocked = self.intent(w, i).block;
        [
            (
                Move::Strike,
                "Быстрый удар",
                0,
                e.dc,
                base.saturating_sub(blocked),
            ),
            (Move::Heavy, "Тяжёлый удар", 0, e.dc + 2, base + 3),
            (Move::Guard, "Защита и контрудар", 0, 0, 0),
            (Move::Special, special, style, e.dc + 1, base + 2),
            (Move::Flee, "Отступить", 1, 6 + e.speed, 0),
        ]
    }
    pub(super) fn combat(&mut self, w: &World, m: &Metadata, s: &mut State, mv: Move) -> String {
        let i = self.battle.unwrap();
        let e = &w.enemies[i];
        let (_, label, skill, dc, damage) = self
            .techniques(w, m, s, i)
            .into_iter()
            .find(|(key, ..)| *key == mv)
            .expect("published combat move");
        let guard = matches!(mv, Move::Guard);
        let special = matches!(mv, Move::Special);
        if special {
            self.foes[i].special = true;
        }
        let ok = guard || Self::check(s, m, label, skill, dc);
        let mut msg = if !ok {
            "Неудача.".to_string()
        } else if matches!(mv, Move::Flee) {
            self.battle = None;
            "Вы отошли. Противник сохранит свои раны.".into()
        } else if guard {
            "Вы прикрылись.".into()
        } else if damage == 0 {
            "Противник отбил удар.".into()
        } else {
            self.foes[i].hp = self.foes[i].hp.saturating_sub(damage);
            format!("{label} · враг теряет {damage} ОЗ.")
        };
        if self.battle.is_some() && self.foes[i].hp > 0 {
            if special && ok {
                self.foes[i].round = self.foes[i].round.saturating_add(1);
                msg.push_str(" Враг оглушён, ответного удара нет.");
            } else {
                self.answer(w, s, i, guard, &mut msg);
            }
        }
        if s.pools["hp"] == 0 {
            self.battle = None;
            msg.push_str(" Смертельная рана.");
        } else if self.foes[i].hp == 0 {
            self.battle = None;
            self.reward(s, e.xp);
            self.gold(s, e.gold, true);
            self.change(w, s, &e.loot, true);
            if let Some(key) = &e.flag {
                self.flags.set(w.flag(key));
            }
            msg.push_str(&format!(" Победа! +{} опыта, +{} мон.", e.xp, e.gold));
            for (k, n) in &e.loot {
                msg.push_str(&format!(" {} ×{n}.", w.items[w.item(k)].label));
            }
        }
        if let Some(r) = &mut s.roll {
            r.text = short(&msg, 180);
        }
        msg
    }
}
