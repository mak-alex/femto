//! The preview used by the e-ink menus is also the plan used to resolve
//! the selected order. No independent UI estimates or extra rolls.
use super::*;

pub(super) struct Technique {
    pub label: &'static str,
    pub icon: &'static str,
    pub hint: String,
    pub cost: u8,
    pub damage: u16,
    pub skill: usize,
    pub dc: u8,
    pub locked: Option<&'static str>,
}

impl Technique {
    fn new(label: &'static str, icon: &'static str, hint: &str, cost: u8) -> Self {
        Self {
            label,
            icon,
            hint: hint.into(),
            cost,
            damage: 0,
            skill: 0,
            dc: 0,
            locked: None,
        }
    }
    fn test(mut self, skill: usize, dc: i16) -> Self {
        self.skill = skill;
        self.dc = dc.clamp(2, 24) as u8;
        self
    }
    fn hit(mut self, damage: u16) -> Self {
        self.damage = damage;
        self.hint = format!("Урон {damage} · {}", self.hint);
        self
    }
}

pub(super) fn plan(
    p: &Progress,
    w: &World,
    m: &Metadata,
    s: &State,
    i: usize,
    mv: Attack,
) -> Technique {
    use Attack::*;
    let t = &p.tactics;
    let rival = &t.rivals[&i];
    let card = w.opponent(i);
    let foe = &w.enemies[i];
    let terrain = w.terrain(p.room);
    let base = 3 + p.weapon.map_or(0, |slot| w.items[slot].weapon);
    let weakness = |v| if card.weak == v { 3u16 } else { 0 };
    let block = forecast(p, w, i).block;
    let steel = base + weakness(Weak::Steel);
    let dc = i16::from(foe.dc);
    let tired = i16::from(t.fear >= 4);
    let melee = dc + 2 * i16::from(t.wounds & ARM != 0) + tired - i16::from(t.ranks[0]);
    let leg = 2 * i16::from(t.wounds & LEG != 0) + 2 * i16::from(terrain == Terrain::Swamp);
    // Repeating the same trick lets the opponent anticipate it.
    let read = rival.previous == Some(mv) && rival.morale > 0;
    let mut r = match mv {
        Strike => Technique::new("Быстрый удар", "sword", "Сила", 1)
            .test(0, melee)
            .hit(steel.saturating_sub(block)),
        Heavy => Technique::new("Тяжёлый удар", "sword", "Пробивает блок", 3)
            .test(0, melee + 2)
            .hit(steel + 3),
        Guard => Technique::new(
            "Защита и контрудар",
            "shield",
            "Блок 4 · +3 силы · страх −1",
            0,
        ),
        Special => {
            let skill = m.roles[s.role]
                .values
                .iter()
                .enumerate()
                .max_by_key(|(_, n)| **n)
                .unwrap()
                .0;
            let label = ["Сокрушение", "Удар из тени", "Заклятие"][skill];
            Technique::new(label, "star", "Оглушение", 2)
                .test(skill, dc + 1 + tired - i16::from(t.ranks[skill]))
                .hit(base + 2)
        }
        Shot => {
            let modifier = match terrain {
                Terrain::Dark => 2,
                Terrain::Heights => -2,
                _ => 0,
            };
            Technique::new("Прицельный выстрел", "arrow", "Сноровка", 2)
                .test(
                    1,
                    dc + modifier + 2 * i16::from(!rival.far) + tired - i16::from(t.ranks[1]),
                )
                .hit(3 + u16::from(rival.far) + weakness(Weak::Shot) + u16::from(t.ranks[1]))
        }
        Close => Technique::new("Сблизиться", "boots", "Подойти под защитой · блок 2", 0),
        Retreat => {
            Technique::new("Разорвать дистанцию", "boots", "Удержать рубеж", 1).test(1, 7 + leg)
        }
        Flee => Technique::new("Отступить", "boots", "Враги запомнят свои раны", 0)
            .test(1, 6 + i16::from(foe.speed) + leg - 2 * i16::from(rival.far)),
        Rite => Technique::new("Обряд изгнания", "moon", "Сломить дух", 2)
            .test(
                2,
                dc + 1 + i16::from(t.wounds & HEAD != 0) + tired - i16::from(t.ranks[2]),
            )
            .hit(2 + weakness(Weak::Rite) + u16::from(t.ranks[2])),
        Appeal => Technique::new("Предложить мир", "talk", "Молва +1 · без добычи", 0).test(
            2,
            6 + i16::from(rival.morale) - i16::from(t.ranks[3]) - i16::from(p.reputation >= 2),
        ),
        Capture => Technique::new("Взять в плен", "shield", "Живой пленник · опыт", 1)
            .test(1, 6 + i16::from(rival.morale) + leg),
        Yield => Technique::new("Сдаться", "coin", "Отдать до 5 монет и уйти из боя", 0),
        Bandage => Technique::new("Перевязка", "heart", "Снять одну рану и восстановить ОЗ", 1),
    };
    r.locked = match mv {
        Strike | Heavy if rival.far => Some("Сначала сблизьтесь"),
        Special if p.foes[i].special => Some("Приём уже использован"),
        Close if !rival.far => Some("Враг уже рядом"),
        Retreat if t.active.iter().all(|j| t.rivals[j].far) => Some("Враги уже в отдалении"),
        Appeal if !card.negotiate && rival.morale > 1 => Some("Снизьте дух врага до 1"),
        Capture if !card.negotiate => Some("Этого врага не взять живым"),
        Capture if rival.far => Some("Сначала сблизьтесь"),
        Capture if rival.morale > 2 && 2 * p.foes[i].hp > foe.hp => {
            Some("Нужно сбить дух до 2 или ОЗ вполовину")
        }
        Yield if !card.negotiate => Some("Враг не принимает сдачу"),
        Bandage if t.wounds == 0 => Some("Серьёзных ран нет"),
        _ if t.stamina < r.cost => Some("Мало сил · выберите защиту"),
        _ => None,
    };
    if read && r.dc > 0 {
        r.dc = (r.dc + 2).min(24);
        r.hint.push_str(" · враг готов");
    }
    if r.cost > 0 {
        r.hint.push_str(&format!(" · −{} к силам", r.cost));
    }
    r
}
