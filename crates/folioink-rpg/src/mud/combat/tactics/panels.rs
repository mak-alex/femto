use super::*;
use menu::Page;

impl Terrain {
    fn label(self) -> &'static str {
        match self {
            Self::Open => "На открытом месте",
            Self::Cover => "Укрытие · обстрел −2",
            Self::Dark => "Темнота · стрелять труднее",
            Self::Heights => "Высота · легче целиться",
            Self::Swamp => "Топь · трудно отойти",
        }
    }
}

impl Weak {
    fn label(self) -> &'static str {
        match self {
            Self::None => "Явных слабостей нет",
            Self::Shot => "Боится стрел",
            Self::Rite => "Боится обряда",
            Self::Steel => "Боится стали",
        }
    }
}

impl Progress {
    pub(super) fn support(&self, w: &World) -> Vec<usize> {
        w.rules()
            .companions
            .iter()
            .enumerate()
            .filter(|(_, c)| self.has(w, &c.after))
            .map(|(i, _)| i)
            .collect()
    }
    pub(super) fn standing(&self, w: &World) -> Vec<usize> {
        self.support(w)
            .into_iter()
            .filter(|&j| self.tactics.allies[j].hp > 0)
            .collect()
    }

    fn party(&self, w: &World) -> Page {
        let mut rows = vec![self.tactics.condition()];
        let rules = w.rules();
        for j in self.support(w) {
            let c = &rules.companions[j];
            let ally = &self.tactics.allies[j];
            let role = if ally.hp == 0 {
                "ранен · нужен отдых"
            } else {
                match c.job {
                    Job::Cantor => "усмиряет",
                    Job::Guard => "прикрывает",
                    Job::Scout => "стреляет",
                }
            };
            rows.push(format!("{} · {}/{} ОЗ · {role}", c.name, ally.hp, c.hp));
        }
        if rows.len() == 1 {
            rows.push("Пока вы один. Помогайте встречным, чтобы найти спутников.".into());
        }
        rows.push("Отдых залечивает раны отряда. Ходьба и ожидание возвращают силы.".into());
        let mut page = Page::new(Menu::Journal, "Отряд и навыки", &rows.join("\n"));
        let free = self.tactics.free(self.xp);
        page.link(
            "Освоить навык",
            &format!("Очков · {free}  /  +1 за 3 опыта"),
            "star",
            Panel::Tactics(Tab::Arts),
        );
        page.link(
            "Вернуться",
            "К месту действия",
            "arrow",
            self.default_panel(),
        );
        page
    }

    fn arts(&self) -> Page {
        let free = self.tactics.free(self.xp);
        let mut page = Page::new(
            Menu::Journal,
            "Навыки",
            &format!(
                "Доступно очков · {free}. Каждые 3 опыта дают одно очко навыка сверх обычного роста героя. Занятие длится час."
            ),
        );
        for (i, (name, effect)) in ARTS.iter().enumerate() {
            let level = self.tactics.ranks[i];
            page.push(
                &format!("{name} · {level}/2"),
                effect,
                "star",
                Command::Tactics(Order::Train(i)),
                free > 0 && level < 2,
                None,
            );
        }
        page.link(
            "К отряду",
            "Посмотреть состояние",
            "arrow",
            Panel::Tactics(Tab::Party),
        );
        page
    }

    fn targets(&self, w: &World) -> Page {
        let t = &self.tactics;
        let mut order = vec![(t.initiative, "Вы")];
        for &j in &t.active {
            order.push((u16::from(self.foes[j].initiative), &w.enemies[j].name));
        }
        for j in self.standing(w) {
            order.push((
                u16::from(t.allies[j].initiative),
                &w.rules().companions[j].name,
            ));
        }
        order.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
        let lines = order
            .iter()
            .map(|(ini, name)| format!("Иниц. {ini} · {name}"))
            .collect::<Vec<_>>();
        let mut page = Page::new(
            Menu::Journal,
            "Выбрать цель",
            &format!(
                "Порядок хода\n{}\nВыбор цели не тратит ход.",
                lines.join("\n")
            ),
        );
        for &i in &t.active {
            let intent = forecast(self, w, i);
            page.link(
                &w.enemies[i].name,
                &format!(
                    "{} ОЗ · {} · {}",
                    self.foes[i].hp, intent.label, intent.damage
                ),
                "sword",
                Panel::Tactics(Tab::Target(i)),
            );
        }
        page
    }

    fn fighting(&self, w: &World, m: &Metadata, s: &State, i: usize, more: bool) -> Page {
        use Attack::*;
        let t = &self.tactics;
        let far = t.rivals[&i].far;
        let gap = if far { "Далеко" } else { "Рядом" };
        let weakness = w.opponent(i).weak.label();
        let mut page = Page::new(
            Menu::Battle,
            &w.enemies[i].name,
            &format!(
                "{} · {gap}\n{weakness} · {}",
                t.condition(),
                w.terrain(self.room).label()
            ),
        );
        let push = |page: &mut Page, mv: Attack| {
            let r = moves::plan(self, w, m, s, i, mv);
            let chance = (r.locked.is_none() && r.dc > 0).then(|| percent(s.values[r.skill], r.dc));
            page.push(
                r.label,
                r.locked.unwrap_or(&r.hint),
                r.icon,
                Command::Tactics(Order::Fight(i, mv)),
                r.locked.is_none(),
                chance,
            );
        };
        // Four buttons fit a reader page. Guard and the manoeuvre menu are
        // always available, even when all attacks are out of reach.
        if !more {
            push(&mut page, if far { Shot } else { Strike });
            if t.active.len() > 1 {
                page.link(
                    "Выбрать цель",
                    &format!("Врагов · {}  /  Порядок хода", t.active.len()),
                    "eye",
                    Panel::Tactics(Tab::Targets),
                );
            } else {
                push(
                    &mut page,
                    if self.foes[i].special {
                        if far { Rite } else { Heavy }
                    } else {
                        Special
                    },
                );
            }
            push(&mut page, Guard);
            page.link(
                "Тактика",
                "Приёмы · переговоры · отступление",
                "sword",
                Panel::Tactics(Tab::Tactics(i)),
            );
        } else {
            for mv in [
                if far { Close } else { Retreat },
                Rite,
                if far { Special } else { Heavy },
                Flee,
            ] {
                push(&mut page, mv);
            }
            if !far {
                push(&mut page, Shot);
                push(&mut page, Special);
            }
            push(&mut page, Appeal);
            if w.opponent(i).negotiate {
                push(&mut page, Capture);
                push(&mut page, Yield);
            }
            if t.wounds != 0 {
                push(&mut page, Bandage);
            }
            page.link(
                "Расстановка",
                "Участники и инициатива",
                "eye",
                Panel::Tactics(Tab::Targets),
            );
        }
        page
    }
}

pub(in super::super::super) fn amend(
    p: &Progress,
    w: &World,
    m: &Metadata,
    s: &State,
    panel: Panel,
    page: &mut Page,
) {
    if s.ending {
        return;
    }
    match panel {
        Panel::Main(Menu::Room) => {
            let hint = format!(
                "Спутников · {}  /  Навыки · +{}",
                p.standing(w).len(),
                p.tactics.free(p.xp)
            );
            page.link(
                "Отряд и навыки",
                &hint,
                "shield",
                Panel::Tactics(Tab::Party),
            );
        }
        Panel::Tactics(tab) => {
            *page = match tab {
                Tab::Party => p.party(w),
                Tab::Arts => p.arts(),
                Tab::Targets => p.targets(w),
                Tab::Target(i) => p.fighting(w, m, s, i, false),
                Tab::Tactics(i) => p.fighting(w, m, s, i, true),
            }
        }
        Panel::Inspect(i) => {
            let info = w.opponent(i);
            let count = (0..w.enemies.len())
                .filter(|&j| p.hostile(w, j, s.turn))
                .take(MAX_FOES)
                .count();
            page.text = format!(
                "{}\n{} · Врагов {count} · {}",
                page.text,
                info.weak.label(),
                w.terrain(p.room).label()
            );
        }
        _ => {}
    }
}

pub(in super::super::super) fn battle(p: &Progress, w: &World, m: &Metadata, s: &State) -> Page {
    p.fighting(w, m, s, p.battle.unwrap(), false)
}
