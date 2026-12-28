//! Build the public buttons and their private commands together. The UI
//! cannot bypass inventory checks or invoke an option from a different room.
use super::*;

pub(super) struct Page {
    pub(super) title: String,
    pub(super) text: String,
    pub(super) menu: Menu,
    pub(super) choices: Vec<Choice>,
    pub(super) commands: Vec<Option<Command>>,
}
impl Page {
    pub(super) fn new(menu: Menu, title: &str, text: &str) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
            menu,
            choices: vec![],
            commands: vec![],
        }
    }
    pub(super) fn push(
        &mut self,
        label: &str,
        hint: &str,
        icon: &str,
        command: Command,
        enabled: bool,
        chance: Option<u8>,
    ) {
        self.choices.push(Choice {
            label: label.into(),
            hint: hint.into(),
            icon: icon.into(),
            enabled,
            chance,
            timed: !matches!(command, Command::Open(_)),
        });
        self.commands.push(enabled.then_some(command));
    }
    pub(super) fn link(&mut self, label: &str, hint: &str, icon: &str, panel: Panel) {
        self.push(label, hint, icon, Command::Open(panel), true, None);
    }
}

impl Progress {
    fn add_scripts(
        &self,
        page: &mut Page,
        w: &World,
        m: &Metadata,
        s: &State,
        npc: Option<usize>,
        actions: &[Action],
    ) {
        for (i, a) in actions.iter().enumerate() {
            if self.done.has(w.action(&a.id))
                || (w.living.is_some() && !living::available(self, w, &a.id))
                || a.role.as_ref().is_some_and(|id| *id != m.roles[s.role].id)
                || a.unless.iter().any(|f| self.has(w, f))
                || a.through.is_some_and(|t| s.turn > t)
            {
                continue;
            }
            let locked = a.requires.iter().any(|f| !self.has(w, f));
            if locked && a.locked.is_none() {
                continue;
            }
            let mut hint = a.hint.clone().unwrap_or_default();
            let chance = if let (Some(skill), Some(dc)) = (a.skill, a.dc) {
                hint = format!("{} +{} · Сложность {dc}", m.skills[skill], s.values[skill]);
                Some(percent(s.values[skill], dc))
            } else {
                None
            };
            let missing = a.need.iter().chain(&a.cost).find_map(|(id, n)| {
                let (count, name) = if id == "gold" {
                    (s.pools["gold"], "монет")
                } else {
                    let j = w.item(id);
                    (u16::from(self.bag[j]), w.items[j].label.as_str())
                };
                (count < *n).then(|| format!("Нужно: {name} ×{n}"))
            });
            let reason = if locked {
                a.locked.clone()
            } else if a.vigil && self.vigil == Some(day(s.turn)) {
                Some("Вернитесь следующей ночью".into())
            } else if (a.vigil || a.night == Some(true)) && !night(s.turn) {
                Some("Только ночью · 18–23 ч".into())
            } else if a.night == Some(false) && night(s.turn) {
                Some("Доступно днём".into())
            } else if let Some(t) = a.from
                && s.turn < t
            {
                Some(format!("Откроется на ходу {t}"))
            } else if let Some(rep) = a.rep
                && self.reputation < rep
            {
                Some(format!("Нужна молва {rep}"))
            } else {
                missing
            };
            let enabled = reason.is_none();
            page.push(
                &a.label,
                &reason.unwrap_or(hint),
                a.icon
                    .as_deref()
                    .unwrap_or(if npc.is_some() { "talk" } else { "eye" }),
                Command::Script(npc, i),
                enabled,
                if enabled { chance } else { None },
            );
        }
    }
    fn exit(&self, w: &World, p: &mut Page, i: usize) {
        let r = &w.rooms[i];
        let locked = !r.requires.iter().all(|f| self.has(w, f));
        let hint = if locked {
            r.locked.as_deref().unwrap_or("Путь закрыт")
        } else if !self.visited.has(i) {
            "Неизведанный путь"
        } else {
            "Перейти · 1 час"
        };
        p.push(&r.title, hint, "arrow", Command::Travel(i), !locked, None);
    }
    fn location(&self, w: &World, m: &Metadata, s: &State, pages: &Pages) -> Page {
        let room = &w.rooms[self.room];
        let mut page = Page::new(
            Menu::Room,
            &room.title,
            self.description(w, self.room, s.turn, pages),
        );
        self.add_scripts(&mut page, w, m, s, None, pages.actions(w, self.room, None));
        for (i, e) in w
            .enemies
            .iter()
            .enumerate()
            .filter(|(i, _)| self.hostile(w, *i, s.turn))
        {
            page.link(
                &e.name,
                &format!("Противник · {} ОЗ", self.foes[i].hp),
                "sword",
                Panel::Inspect(i),
            );
        }
        for (i, n) in w
            .npcs
            .iter()
            .enumerate()
            .filter(|(i, _)| self.present(w, *i, s.turn))
        {
            page.link(
                &n.name,
                if !self.met.has(i) {
                    "Заговорить"
                } else {
                    "Продолжить разговор"
                },
                "talk",
                Panel::Conversation(i),
            );
            if !n.stock.is_empty() {
                page.link("Торговать", &n.name, "coin", Panel::Shop(i, false));
            }
        }
        if !room.exits.is_empty() {
            let names = room
                .exits
                .iter()
                .map(|key| w.rooms[w.room(key)].title.as_str())
                .collect::<Vec<_>>()
                .join(" · ");
            page.link("Куда идти?", &names, "map", Panel::Main(Menu::Travel));
        }
        if room.rest {
            page.push(
                "Отдохнуть",
                "До +5 ОЗ · 1 час",
                "heart",
                Command::Rest,
                s.pools["hp"] < s.max_hp(m) || (w.tactics.is_some() && combat::needs_rest(self, w)),
                None,
            );
            let now = hour(s.turn);
            let (label, n) = if now >= 18 {
                ("Ждать до рассвета", 30 - now)
            } else if now < 6 {
                ("Ждать до рассвета", 6 - now)
            } else {
                ("Ждать до сумерек", 18 - now)
            };
            page.push(
                label,
                &format!("Пройдёт часов: {n}"),
                "clock",
                Command::Wait(n.into()),
                true,
                None,
            );
        }
        page.push(
            "Ждать час",
            "Посмотреть, что изменится",
            "clock",
            Command::Wait(1),
            true,
            None,
        );
        page
    }
    fn description<'a>(&self, w: &'a World, i: usize, turn: u16, pages: &'a Pages) -> &'a str {
        let (description, variants) = pages.description(w, i);
        variants
            .iter()
            .find(|v| {
                v.night.is_none_or(|n| n == night(turn))
                    && v.requires.iter().all(|f| self.has(w, f))
            })
            .map_or(description, |v| &v.text)
    }

    /// Traverse only directed exits the player knows
    /// and can currently use. A preview never performs a travel command.
    fn directions(&self, w: &World, target: usize) -> String {
        if target == self.room {
            return "Вы уже здесь.".into();
        }
        let mut parent = vec![usize::MAX; w.rooms.len()];
        let mut queue = vec![0; w.rooms.len()];
        let (mut start, mut end) = (0, 1);
        parent[self.room] = self.room;
        queue[0] = self.room;
        while start < end && parent[target] == usize::MAX {
            let here = queue[start];
            start += 1;
            for key in &w.rooms[here].exits {
                let next = w.room(key);
                if parent[next] != usize::MAX
                    || !self.visited.has(next)
                    || !w.rooms[next].requires.iter().all(|f| self.has(w, f))
                {
                    continue;
                }
                parent[next] = here;
                queue[end] = next;
                end += 1;
            }
        }
        if parent[target] == usize::MAX {
            return "Сюда нет открытого пути по известным местам.".into();
        }
        let mut steps = vec![];
        let mut cursor = target;
        while cursor != self.room {
            steps.push(w.rooms[cursor].title.as_str());
            cursor = parent[cursor];
        }
        steps.reverse();
        format!("Пешком {} ч · {}.", steps.len(), steps.join(" → "))
    }

    /// Look ahead one route cycle, coalescing consecutive stops and
    /// keeping unvisited locations anonymous. No simulation or RNG here.
    fn contact(&self, w: &World, i: usize, turn: u16) -> Page {
        let npc = &w.npcs[i];
        let position = |at| {
            let key = self.npc_at(w, i, at);
            (!key.is_empty()).then(|| w.room(key))
        };
        let Some(here) = position(turn) else {
            return Page::new(Menu::Journal, &npc.name, "Местонахождение неизвестно.");
        };
        let mut previous = self.known_place(w, here);
        let mut text = format!("Сейчас · {previous}.");
        let mut at = turn - turn % npc.period;
        let mut changes = 0;
        for _ in &npc.route {
            let Some(t) = at.checked_add(npc.period) else {
                break;
            };
            at = t;
            let Some(target) = position(at) else {
                break;
            };
            let place = self.known_place(w, target);
            if place == previous {
                continue;
            }
            previous = place;
            let when = match day(at) - day(turn) {
                0 => String::new(),
                1 => "Завтра ".into(),
                _ => format!("День {} · ", day(at)),
            };
            text.push_str(&format!("\n{when}{:02}:00 · {place}.", hour(at)));
            changes += 1;
            if changes == 2 {
                break;
            }
        }
        if changes == 0 {
            text = format!("Постоянно · {previous}.");
        }
        if self.visited.has(here) && here != self.room {
            text.push('\n');
            text.push_str(&self.directions(w, here));
        }
        Page::new(Menu::Journal, &npc.name, &text)
    }
    fn shop(&self, w: &World, s: &State, j: usize, selling: bool) -> Page {
        let mut page = Page::new(
            Menu::Trade,
            &w.npcs[j].name,
            if selling {
                "Торговец платит половину обычной цены."
            } else {
                "Запас ограничен. Цены зависят от молвы и угрозы."
            },
        );
        page.link(
            if selling {
                "Купить"
            } else {
                "Продать"
            },
            "Сменить прилавок",
            "coin",
            Panel::Shop(j, !selling),
        );
        for (i, item) in w.items.iter().enumerate() {
            let owned = self.bag[i];
            let stock = self.get_stock(j, i);
            if selling {
                if owned == 0 || item.price == 0 {
                    continue;
                }
                let price = (item.price / 2).max(1);
                let worn = self.weapon == Some(i) || self.armor == Some(i);
                let hint = if worn {
                    "Сначала снимите вещь".into()
                } else {
                    format!("Продать за {price} мон. · у вас {owned}")
                };
                page.push(
                    &item.label,
                    &hint,
                    "coin",
                    Command::Sell(j, i),
                    !worn && stock < 99 && s.pools["gold"] + price <= 9999,
                    None,
                );
            } else if (stock > 0 || w.npcs[j].stock.contains_key(&item.id)) && item.price > 0 {
                let price = self.price(w, i);
                let hint = if stock == 0 {
                    "Распродано".into()
                } else if s.pools["gold"] < price {
                    format!("{price} мон. · не хватает денег")
                } else {
                    format!("Купить за {price} мон. · есть {stock}")
                };
                page.push(
                    &item.label,
                    &hint,
                    "coin",
                    Command::Buy(j, i),
                    stock > 0 && owned < 99 && s.pools["gold"] >= price,
                    None,
                );
            }
        }
        page
    }
    fn bag(&self, w: &World, pick: Option<usize>, s: &State, m: &Metadata) -> Page {
        let mut p = Page::new(Menu::Bag, "Сумка", "Выберите вещь, чтобы рассмотреть её.");
        for (i, it) in w.items.iter().enumerate().filter(|(i, _)| self.bag[*i] > 0) {
            let worn = self.weapon == Some(i) || self.armor == Some(i);
            let icon = if it.heal > 0 {
                "vial"
            } else if it.weapon > 0 {
                "sword"
            } else if it.armor > 0 {
                "shield"
            } else {
                "bag"
            };
            if pick.is_none() {
                let hint = if worn {
                    "Надето".into()
                } else {
                    format!("В сумке · {}", self.bag[i])
                };
                p.link(&it.label, &hint, icon, Panel::Item(i));
            } else if pick == Some(i) {
                p.title = it.label.clone();
                p.text = it.text.clone();
                if it.heal > 0 {
                    p.push(
                        "Использовать",
                        &format!("Восстановить до {} ОЗ", it.heal),
                        icon,
                        Command::Use(i),
                        s.pools["hp"] < s.max_hp(m),
                        None,
                    );
                } else if it.weapon > 0 || it.armor > 0 {
                    let hint = if self.battle.is_some() {
                        "После боя".into()
                    } else if it.weapon > 0 {
                        format!("Урон +{}", it.weapon)
                    } else {
                        format!("Защита +{}", it.armor)
                    };
                    p.push(
                        if worn { "Снять" } else { "Надеть" },
                        &hint,
                        icon,
                        Command::Equip(i),
                        self.battle.is_none(),
                        None,
                    );
                }
                p.link(
                    "К вещам",
                    "Вернуться в сумку",
                    "bag",
                    Panel::Main(Menu::Bag),
                );
            }
        }
        if p.choices.is_empty() {
            p.text = "В сумке пусто.".into();
            p.link("Вернуться", "", "arrow", self.default_panel());
        }
        p
    }
    fn page(&self, w: &World, m: &Metadata, s: &State, panel: Panel, pages: &Pages) -> Page {
        if s.ending {
            let end = w.endings.iter().find(|e| e.id == s.scene).unwrap();
            return Page::new(Menu::Room, &end.title, &end.text);
        }
        let room = &w.rooms[self.room];
        let mut p = match panel {
            Panel::Main(Menu::Room) => self.location(w, m, s, pages),
            Panel::Living(_) | Panel::Tactics(_) => Page::new(Menu::Journal, "", ""),
            Panel::Main(menu @ (Menu::Travel | Menu::Map)) => {
                let mut p = Page::new(
                    menu,
                    if menu == Menu::Map {
                        "Карта"
                    } else {
                        "Куда идти?"
                    },
                    &format!("Вы здесь · {}. Каждый переход занимает час.", room.title),
                );
                for key in &room.exits {
                    self.exit(w, &mut p, w.room(key));
                }
                if menu == Menu::Map {
                    for (i, r) in w.rooms.iter().enumerate().filter(|(i, r)| {
                        self.visited.has(*i) && *i != self.room && !room.exits.contains(&r.id)
                    }) {
                        p.link(&r.title, "Посещено · показать путь", "eye", Panel::Place(i));
                    }
                }
                p
            }
            Panel::Place(i) => Page::new(
                Menu::Map,
                &w.rooms[i].title,
                &format!(
                    "{}\n{}",
                    self.directions(w, i),
                    self.description(w, i, s.turn, pages)
                ),
            ),
            Panel::Main(menu @ (Menu::Talk | Menu::Trade)) => {
                let mut p = Page::new(
                    menu,
                    if menu == Menu::Talk {
                        "Разговоры"
                    } else {
                        "Торговля"
                    },
                    &room.title,
                );
                for (i, n) in w
                    .npcs
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| self.present(w, *i, s.turn))
                {
                    if menu == Menu::Talk {
                        p.link(&n.name, "Заговорить", "talk", Panel::Conversation(i));
                    } else if !n.stock.is_empty() {
                        p.link(&n.name, "Торговать", "coin", Panel::Shop(i, false));
                    }
                }
                p
            }
            Panel::Conversation(i) => {
                let n = &w.npcs[i];
                let mut p = Page::new(Menu::Talk, &n.name, pages.npc_text(w, i));
                self.add_scripts(
                    &mut p,
                    w,
                    m,
                    s,
                    Some(i),
                    pages.actions(w, self.room, Some(i)),
                );
                if !n.stock.is_empty() {
                    p.link(
                        "Торговать",
                        "Купить или продать",
                        "coin",
                        Panel::Shop(i, false),
                    );
                }
                p
            }
            Panel::Shop(j, sell) => self.shop(w, s, j, sell),
            Panel::Main(Menu::Bag) => self.bag(w, None, s, m),
            Panel::Item(i) => self.bag(w, Some(i), s, m),
            Panel::Main(Menu::Journal) => {
                let mut p = Page::new(Menu::Journal, "Дневник", "Начатые и завершённые задания.");
                p.link("События", "Последние записи", "book", Panel::Log);
                for done in [false, true] {
                    for (i, q) in w
                        .quests
                        .iter()
                        .enumerate()
                        .filter(|(_, q)| self.has(w, &q.start) && self.has(w, &q.done) == done)
                    {
                        p.link(
                            &q.title,
                            if done {
                                "Выполнено"
                            } else {
                                "В работе"
                            },
                            "scroll",
                            Panel::Quest(i),
                        );
                    }
                }
                if self.met.words().iter().any(|&v| v != 0) {
                    p.link("Знакомые", "Где их найти", "talk", Panel::Contacts);
                }
                p
            }
            Panel::Contacts => {
                let mut p = Page::new(
                    Menu::Journal,
                    "Знакомые",
                    "Выберите имя, чтобы узнать распорядок и дорогу.",
                );
                for (i, n) in w.npcs.iter().enumerate().filter(|(i, _)| self.met.has(*i)) {
                    let key = self.npc_at(w, i, s.turn);
                    let hint = if key.is_empty() {
                        "Местонахождение неизвестно"
                    } else if key == w.rooms[self.room].id {
                        "Рядом с вами"
                    } else {
                        self.known_place(w, w.room(key))
                    };
                    p.link(&n.name, hint, "talk", Panel::Contact(i));
                }
                p
            }
            Panel::Contact(i) => self.contact(w, i, s.turn),
            Panel::Quest(i) => Page::new(Menu::Journal, &w.quests[i].title, &w.quests[i].text),
            Panel::Log => {
                let mut p = Page::new(Menu::Journal, "События", "Сначала самые свежие записи.");
                for (i, line) in self.log.iter().enumerate() {
                    p.link(line, "Прочитать", "book", Panel::Entry(i));
                }
                p
            }
            Panel::Entry(i) => Page::new(Menu::Journal, "Запись", &self.log[i]),
            Panel::Inspect(i) => {
                let e = &w.enemies[i];
                let f = &self.foes[i];
                let mut p = Page::new(Menu::Room, &e.name, &e.text);
                let first = f.round == 0;
                let hint = if first {
                    format!("Инициатива врага {} · {} ОЗ", f.initiative, f.hp)
                } else {
                    format!("У противника {} ОЗ", f.hp)
                };
                p.push(
                    if first {
                        "Бросить инициативу"
                    } else {
                        "Продолжить бой"
                    },
                    &hint,
                    "dice",
                    Command::Engage(i),
                    true,
                    first.then(|| percent(s.values[1], f.initiative)),
                );
                p.link("Отойти", "Без боя", "boots", self.default_panel());
                p
            }
            Panel::Main(Menu::Battle) if w.tactics.is_some() => combat::battle(self, w, m, s),
            Panel::Main(Menu::Battle) => {
                let i = self.battle.unwrap();
                let mut p = Page::new(Menu::Battle, &w.enemies[i].name, &w.enemies[i].text);
                for (mv, label, skill, dc, damage) in self.techniques(w, m, s, i) {
                    use combat::Move::*;
                    let spent = matches!(mv, Special) && self.foes[i].special;
                    let (icon, hint) = match mv {
                        Strike | Heavy => ("sword", format!("Урон {damage} · {}", m.skills[skill])),
                        Guard => ("shield", "Блок 4 · ответ на сильный удар".into()),
                        Special if spent => ("star", "Уже применено".into()),
                        Special => ("star", format!("Урон {damage} · оглушение")),
                        Flee => ("boots", "При ошибке враг ударит".into()),
                    };
                    p.push(
                        label,
                        &hint,
                        icon,
                        Command::Combat(mv),
                        !spent,
                        (dc != 0 && !spent).then(|| percent(s.values[skill], dc)),
                    );
                }
                p
            }
        };
        if w.living.is_some() {
            living::amend(self, w, m, s, panel, &mut p);
        }
        if w.tactics.is_some() {
            combat::amend(self, w, m, s, panel, &mut p);
        }
        if p.choices.is_empty() {
            p.link("Назад", "", "arrow", panel.parent(self.default_panel()));
        }
        p
    }
}

impl Runtime {
    pub(crate) fn view(&mut self, m: &Metadata, s: &State, art: Option<Vec<u8>>) -> Box<View> {
        let w = &self.world;
        let p = s.progress();
        let page = p.page(w, m, s, self.panel, &self.pages);
        let mut v = s.base(m, art);
        v.title = page.title;
        v.text = page.text;
        v.choices = page.choices;
        self.commands = page.commands;
        v.phase = format!("День {} · {:02}:00", day(s.turn), hour(s.turn));
        v.items = w
            .items
            .iter()
            .enumerate()
            .filter(|(i, _)| p.bag[*i] > 0)
            .map(|(i, it)| (it.label.clone(), p.bag[i].into()))
            .collect();
        let nearby = w
            .npcs
            .iter()
            .enumerate()
            .filter(|(i, _)| p.present(w, *i, s.turn))
            .map(|(_, n)| n.name.clone())
            .chain(
                w.enemies
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| p.hostile(w, *i, s.turn))
                    .map(|(_, e)| e.name.clone()),
            )
            .collect();
        let objective = w
            .quests
            .iter()
            .find(|q| p.has(w, &q.start) && !p.has(w, &q.done));
        v.mud = Some(Box::new(MudView {
            menu: page.menu,
            detail: !matches!(self.panel, Panel::Main(_)),
            room: w.rooms[p.room].title.clone(),
            day: day(s.turn),
            hour: hour(s.turn),
            threat: p.threat,
            limit: w.limit,
            reputation: p.reputation,
            weapon: p.weapon.map(|i| w.items[i].label.clone()),
            armor: p.armor.map(|i| w.items[i].label.clone()),
            message: p.log.first().cloned().unwrap_or_default(),
            nearby,
            objective: objective.map(|q| q.title.clone()),
            objective_text: objective.map(|q| q.text.clone()),
            battle: p
                .battle
                .map(|i| p.battle_view(w, combat::focus(self.panel, i))),
            tactics: w.tactics.as_ref().map(|_| combat::summary(p, w)),
            voice: living::voice(p, w, s),
            log: p.log.clone(),
        }));
        if w.living.is_some() {
            let mud = v.mud.as_mut().unwrap();
            if s.ending {
                mud.objective = None;
                mud.objective_text = None;
            } else if let Some((title, body)) = living::objective(p, w, s) {
                mud.objective = Some(title);
                mud.objective_text = Some(body);
            }
        }
        v
    }
}
