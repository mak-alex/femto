use super::*;

impl Progress {
    pub(super) fn events(&mut self, w: &World, turn: u16) {
        for event in w.events.iter().filter(|e| e.at == turn) {
            self.threat = self.threat.saturating_add_signed(event.threat).min(w.limit);
            if let Some(key) = &event.flag {
                self.flags.set(w.flag(key));
            }
        }
    }

    /// Keep global news visible even on a tick with many local arrivals.
    pub(super) fn news(&mut self, w: &World, first: u16, last: u16) -> bool {
        let mut any = false;
        for event in w.events.iter().filter(|e| (first..=last).contains(&e.at)) {
            self.record(&event.text);
            any = true;
        }
        any
    }

    pub(super) fn price(&self, w: &World, i: usize) -> u16 {
        let base = w.items[i].price;
        if base == 0 {
            return 0;
        }
        let base = base + u16::from(self.threat * 4 >= w.limit * 3);
        let price = match self.reputation {
            2.. => base.saturating_sub(1).max(1),
            ..=-2 => base + 1,
            _ => base,
        };
        if w.living.is_some() {
            living::price(self, w, i, price)
        } else {
            price
        }
    }
    pub(super) fn unequip(&mut self, i: usize) {
        if self.weapon == Some(i) {
            self.weapon = None
        }
        if self.armor == Some(i) {
            self.armor = None
        }
    }
    pub(super) fn heal(&self, m: &Metadata, s: &mut State, how: i16) {
        let max = m.roles[s.role].hp + self.xp / 3;
        let hp = s.pools.get_mut("hp").unwrap();
        *hp = hp.saturating_add_signed(how).min(max);
    }
    pub(super) fn reward(&mut self, s: &mut State, points: u16) {
        let before = self.xp / 3;
        self.xp = self.xp.saturating_add(points);
        if s.pools["hp"] > 0 {
            *s.pools.get_mut("hp").unwrap() += self.xp / 3 - before;
        }
    }

    pub(super) fn change(&mut self, w: &World, s: &mut State, items: &Counts, add: bool) {
        for (id, &qty) in items {
            if id == "gold" {
                self.gold(s, qty, add);
            } else {
                let i = w.item(id);
                if add {
                    self.bag[i] = (self.bag[i] + qty as u8).min(99)
                } else {
                    self.bag[i] -= qty as u8;
                    if self.bag[i] == 0 {
                        self.unequip(i)
                    }
                }
            }
        }
    }
    pub(super) fn gold(&self, s: &mut State, n: u16, add: bool) {
        let gold = s.pools.get_mut("gold").unwrap();
        *gold = if add {
            (*gold + n).min(9999)
        } else {
            *gold - n
        };
    }

    pub(super) fn check(s: &mut State, m: &Metadata, label: &str, i: usize, dc: u8) -> bool {
        let dice = [d6(&mut s.seed), d6(&mut s.seed)];
        let bonus = s.values[i];
        let total = bonus + u16::from(dice[0] + dice[1]);
        let success = total >= dc.into();
        s.roll = Some(Roll {
            label: label.into(),
            skill: m.skills[i].clone(),
            dice,
            bonus,
            total,
            dc,
            success,
            text: String::new(),
        });
        success
    }

    fn script(&mut self, w: &World, m: &Metadata, s: &mut State, a: &Action) -> String {
        let ok = if let (Some(i), Some(dc)) = (a.skill, a.dc) {
            Self::check(s, m, &a.label, i, dc)
        } else {
            true
        };
        self.change(w, s, &a.cost, false);
        let fx = if ok {
            self.done.set(w.action(&a.id));
            if a.vigil {
                self.vigil = Some(day(s.turn));
            }
            &a.success
        } else {
            a.failure.as_ref().unwrap()
        };
        let index = w.action(&a.id);
        // A failed check can still convey useful information, but repeatedly
        // trying it cannot mint money, experience, health or extra time.
        let rewarded = ok || !self.attempted.has(index);
        self.attempted.set(index);
        if rewarded {
            self.change(w, s, &fx.gain, true);
        }
        for key in &fx.flags {
            self.flags.set(w.flag(key));
        }
        self.reputation =
            (self.reputation + if rewarded { fx.rep } else { fx.rep.min(0) }).clamp(-99, 99);
        self.heal(m, s, if rewarded { fx.hp } else { fx.hp.min(0) });
        if rewarded {
            self.reward(s, fx.xp);
        }
        self.threat = self
            .threat
            .saturating_add_signed(if rewarded {
                fx.threat
            } else {
                fx.threat.max(0)
            })
            .min(w.limit);
        if w.living.is_some() {
            living::script(self, w, s, &a.id, ok, rewarded);
        }
        if w.tactics.is_some() {
            combat::script(self, w, s, &a.id, ok);
        }
        if let Some(end) = &fx.ending {
            s.ending = true;
            s.scene = end.clone();
        }
        if let Some(roll) = &mut s.roll {
            roll.text = fx.text.clone();
        }
        fx.text.clone()
    }
    /// Resolve effects, run exactly one tick per hour, then choose a panel.
    /// Waiting is bounded to at most one day, stopping immediately on death.
    pub(super) fn act(
        &mut self,
        w: &World,
        m: &Metadata,
        s: &mut State,
        command: Command,
        pages: &Pages,
    ) -> Result<Panel> {
        let mut after = Panel::Main(Menu::Room);
        let mut elapsed = 1;
        let mut message = match command {
            Command::Open(_) => return Err("Это не ход".into()),
            Command::Travel(i) => {
                self.room = i;
                self.visited.set(i);
                s.scene = w.rooms[i].id.clone();
                format!("Переход · {}", w.rooms[i].title)
            }
            Command::Script(npc, i) => {
                if let Some(j) = npc {
                    self.met.set(j);
                    after = Panel::Conversation(j);
                }
                let a = pages
                    .actions(w, self.room, npc)
                    .get(i)
                    .ok_or("Нет такой команды")?;
                self.script(w, m, s, a)
            }
            Command::Wait(n) => {
                elapsed = n;
                String::new()
            }
            Command::Rest => {
                self.heal(m, s, 5);
                "Отдых · восстановлено до 5 ОЗ".into()
            }
            Command::Buy(j, i) => {
                let price = self.price(w, i);
                self.gold(s, price, false);
                self.set_stock(j, i, self.get_stock(j, i) - 1);
                self.bag[i] += 1;
                self.met.set(j);
                after = Panel::Shop(j, false);
                format!("Куплено · {} за {price} мон.", w.items[i].label)
            }
            Command::Sell(j, i) => {
                let price = (w.items[i].price / 2).max(1);
                self.gold(s, price, true);
                self.set_stock(j, i, self.get_stock(j, i) + 1);
                self.bag[i] -= 1;
                self.met.set(j);
                after = Panel::Shop(j, true);
                format!("Продано · {} за {price} мон.", w.items[i].label)
            }
            Command::Use(i) => {
                let item = &w.items[i];
                self.bag[i] -= 1;
                self.heal(m, s, item.heal as i16);
                let mut msg = format!("{} · лечение до {} ОЗ.", item.label, item.heal);
                if let Some(e) = self.battle {
                    self.answer(w, s, e, false, &mut msg)
                }
                msg
            }
            Command::Equip(i) => {
                let item = &w.items[i];
                let slot = if item.weapon > 0 {
                    &mut self.weapon
                } else {
                    &mut self.armor
                };
                *slot = if *slot == Some(i) { None } else { Some(i) };
                let msg = if slot.is_some() {
                    "Надето"
                } else {
                    "Снято"
                };
                after = Panel::Main(Menu::Bag);
                format!("{msg} · {}", item.label)
            }
            Command::Engage(i) => self.engage(w, m, s, i),
            Command::Combat(mv) => self.combat(w, m, s, mv),
            Command::Living(mv) => living::act(self, w, m, s, mv),
            Command::Tactics(order) => combat::act(self, w, m, s, order),
        };
        let previous = s.turn;
        for _ in 0..elapsed {
            s.turn = s.turn.checked_add(1).ok_or("Предел ходов")?;
            self.threat = (self.threat + 1).min(w.limit);
            self.events(w, s.turn);
            if !s.ending && s.pools["hp"] > 0 {
                if w.living.is_some() {
                    living::tick(self, w, m, s);
                }
                if w.tactics.is_some() {
                    combat::tick(
                        self,
                        w,
                        m,
                        s,
                        matches!(command, Command::Rest),
                        matches!(command, Command::Travel(_) | Command::Wait(_)),
                    );
                }
            }
            if s.pools["hp"] == 0 {
                s.scene = w.death.clone();
                s.ending = true
            }
            if !s.ending && self.threat >= w.limit {
                s.scene = w.timeout.clone();
                s.ending = true
            }
            if s.ending {
                self.battle = None;
                break;
            }
            // A patrol can interrupt even a long wait. It cannot interrupt
            // dialogue, replace another check or attack twice on re-entry.
            if self.battle.is_none()
                && s.roll.is_none()
                && matches!(command, Command::Travel(_) | Command::Wait(_))
                && let Some((i, _)) = w.enemies.iter().enumerate().find(|(i, e)| {
                    e.aggressive
                        && self.foes[*i].round == 0
                        && self.hostile(w, *i, s.turn)
                        && (matches!(command, Command::Travel(_))
                            || !self.hostile(w, *i, s.turn - 1))
                })
            {
                message = self.engage(w, m, s, i);
                if s.pools["hp"] == 0 {
                    s.scene = w.death.clone();
                    s.ending = true;
                    self.battle = None;
                }
                break;
            }
        }
        for (i, n) in w.npcs.iter().enumerate() {
            let was = self.present(w, i, previous);
            let now = self.present(w, i, s.turn);
            if was && !now {
                let key = self.npc_at(w, i, s.turn);
                if key.is_empty() {
                    self.record(format!("{} исчезает.", n.name));
                    continue;
                }
                let target = w.room(key);
                self.record(format!(
                    "{} уходит. Дальше по пути · {}",
                    n.name,
                    self.known_place(w, target)
                ));
            } else if !was && now {
                self.record(format!("Приходит {}.", n.name));
            }
        }
        let news = self.news(w, previous + 1, s.turn);
        let waiting = matches!(command, Command::Wait(_)) && s.roll.is_none();
        if !news || !waiting || s.ending {
            if waiting {
                message = format!("Прошло часов: {}", s.turn - previous);
            }
            if news {
                message = format!("Новости в дневнике. {message}");
                if let Some(r) = &mut s.roll {
                    r.text = short(&message, 180);
                }
            }
            self.record(message);
        }
        if s.ending || self.battle.is_some() {
            return Ok(self.default_panel());
        }
        if let Panel::Conversation(i) | Panel::Shop(i, _) = after
            && !self.present(w, i, s.turn)
        {
            after = self.default_panel();
        }
        Ok(after)
    }
}
