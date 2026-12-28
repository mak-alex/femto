//! The same notes drive the short objective and the full notebook. The player
//! can always recover a lead, even after the six-line toast log has rolled off.
use super::*;
use menu::Page;

impl Tab {
    pub(in super::super) fn parent(self) -> Panel {
        let tab = match self {
            Tab::Notebook => return Panel::Main(Menu::Journal),
            Tab::Report(_) => Tab::News,
            Tab::Guild(_) => Tab::Guilds,
            Tab::Memory(i, _) => Tab::Person(i),
            _ => Tab::Notebook,
        };
        Panel::Living(tab)
    }
}

pub(in super::super) fn objective(p: &Progress, w: &World, s: &State) -> Option<(String, String)> {
    if s.ending {
        return None;
    }
    config(w)
        .notes
        .iter()
        .find(|n| n.objective && n.when.matches(p, w, Some(s)))
        .map(|n| (n.title.clone(), n.text.clone()))
}

fn words(r: &Rule, score: Option<u16>) -> Option<&str> {
    match (&r.voice, score) {
        (Some(v), Some(total)) if total < v.dc => v.miss.as_deref(),
        _ => Some(&r.text),
    }
}

pub(in super::super) fn voice(p: &Progress, w: &World, s: &State) -> Option<crate::VoiceView> {
    let c = w.living.as_ref()?;
    if s.ending {
        return None;
    }
    p.living
        .history
        .iter()
        .take_while(|n| n.turn == s.turn)
        .find_map(|n| {
            let rule = &c.rules[n.rule];
            let voice = rule.voice.as_ref()?;
            Some(crate::VoiceView {
                name: voice.name.clone(),
                score: n.score?,
                dc: voice.dc,
                text: words(rule, n.score)?.into(),
            })
        })
}

fn timestamp(t: u16) -> String {
    format!("День {} · {:02}:00", day(t), hour(t))
}
fn person_card(p: &Progress, w: &World, i: usize, page: &mut Page) {
    let c = config(w);
    let n = &w.npcs[i];
    let who = &c.people[&n.id];
    let a = &p.living.actors[&n.id];
    page.title = n.name.clone();
    page.text = format!(
        "{} · {}\nДоверие {:+} · {}",
        c.factions[&who.faction], who.nature, a.trust, who.goal
    );
    if a.helped {
        page.link(
            "Вы помогли",
            "Доброе дело помнят",
            "heart",
            Panel::Living(Tab::Guilds),
        );
    }
    for &index in &a.memories {
        let r = &c.rules[index];
        page.link(
            &r.title,
            &r.text,
            "talk",
            Panel::Living(Tab::Memory(i, index)),
        );
    }
    if page.choices.is_empty() {
        page.link(
            "Назад",
            "В записную книжку",
            "arrow",
            Panel::Living(Tab::Notebook),
        );
    }
}

pub(in super::super) fn amend(
    p: &Progress,
    w: &World,
    _m: &Metadata,
    s: &State,
    panel: Panel,
    page: &mut Page,
) {
    if s.ending {
        return;
    }
    let c = config(w);
    let mem = &p.living;
    let notebook = Panel::Living(Tab::Notebook);
    let mut book = |hint: &str| page.link("Записная книжка", hint, "book", notebook);
    match panel {
        Panel::Main(Menu::Room) => {
            let hint = objective(p, w, s).map(|x| x.0);
            if let Some(t) = hint {
                book(&t)
            }
        }
        Panel::Main(Menu::Journal) => {
            book("Зацепки, слухи и отношения");
            page.commands.rotate_right(1);
            page.choices.rotate_right(1);
        }
        Panel::Conversation(i) | Panel::Contact(i) => {
            let id = &w.npcs[i].id;
            if let Some(who) = c.people.get(id) {
                let a = &mem.actors[id];
                if matches!(panel, Panel::Conversation(_)) && !a.helped && who.favour.is_some() {
                    page.push(
                        "Помочь с делами",
                        "Час работы · доверие +1",
                        "heart",
                        Command::Living(Move::Favour(i)),
                        true,
                        None,
                    );
                }
                page.link(
                    "О человеке",
                    &format!("{} · доверие {:+}", c.factions[&who.faction], a.trust),
                    "book",
                    Panel::Living(Tab::Person(i)),
                );
            }
        }
        Panel::Living(tab) => {
            page.menu = Menu::Journal;
            match tab {
                Tab::Notebook => {
                    page.title = "Записная книжка".into();
                    page.text = objective(p, w, s).map_or_else(
                        || "Здесь остаются улики и услышанные разговоры.".into(),
                        |x| x.1,
                    );
                    page.link(
                        "Слухи и мысли",
                        "Что произошло без вас",
                        "talk",
                        Panel::Living(Tab::News),
                    );
                    page.link(
                        "Кто за меня",
                        "Отношения в округе",
                        "heart",
                        Panel::Living(Tab::Guilds),
                    );
                    for (i, n) in c
                        .notes
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| n.when.matches(p, w, Some(s)))
                    {
                        page.link(
                            &n.title,
                            &n.text,
                            if n.objective { "star" } else { "scroll" },
                            Panel::Living(Tab::Note(i)),
                        );
                    }
                    for (i, n) in w.npcs.iter().enumerate() {
                        if p.met.has(i)
                            && let Some(a) = mem.actors.get(&n.id)
                        {
                            page.link(
                                &n.name,
                                &format!("Доверие {:+}", a.trust),
                                "talk",
                                Panel::Living(Tab::Person(i)),
                            );
                        }
                    }
                }
                Tab::Guilds => {
                    page.title = "Кто за меня".into();
                    page.text="Добрая слава доходит до целого круга. Одни за неё откроют дверь, другие затворят.".into();
                    for (j, (id, name)) in c.factions.iter().enumerate() {
                        page.link(
                            name,
                            &format!("Отношение {:+}", mem.influence[id]),
                            "heart",
                            Panel::Living(Tab::Guild(j)),
                        );
                    }
                    page.link("В записную книжку", "Вернуться к уликам", "arrow", notebook);
                }
                Tab::Guild(j) => {
                    let (key, name) = c.factions.iter().nth(j).unwrap();
                    page.title = name.clone();
                    for (idx, person) in w.npcs.iter().enumerate() {
                        if p.met.has(idx)
                            && c.people.get(&person.id).is_some_and(|a| a.faction == *key)
                        {
                            page.link(
                                &person.name,
                                &format!("Доверие {:+}", mem.actors[&person.id].trust),
                                "talk",
                                Panel::Living(Tab::Person(idx)),
                            );
                        }
                    }
                    page.text = format!(
                        "Отношение {:+}. {}",
                        mem.influence[key],
                        if page.choices.is_empty() {
                            "Пока никто из своих не знает тебя в лицо."
                        } else {
                            "Эти люди помнят, чем ты им помог и где перебежал дорогу."
                        }
                    );
                }
                Tab::Note(i) => {
                    page.title = c.notes[i].title.clone();
                    page.text = c.notes[i].text.clone();
                }
                Tab::Person(i) => person_card(p, w, i, page),
                Tab::Memory(i, j) => {
                    page.title = c.rules[j].title.clone();
                    page.text = c.rules[j].text.clone();
                    page.link(
                        "Назад",
                        &w.npcs[i].name,
                        "arrow",
                        Panel::Living(Tab::Person(i)),
                    );
                }
                Tab::News => {
                    page.title = "Слухи и мысли".into();
                    page.text = mem.history.first().map_or_else(
                        || "Хома очинил перо. Всякий шорох теперь за разговор сойдёт.".into(),
                        |item| {
                            let rule = &c.rules[item.rule];
                            let body = words(rule, item.score).unwrap_or_default();
                            body.to_owned()
                        },
                    );
                    for (i, item) in mem.history.iter().enumerate() {
                        let r = &c.rules[item.rule];
                        let title = r
                            .voice
                            .as_ref()
                            .map_or(r.title.as_str(), |v| v.name.as_str());
                        let hint = match (&r.voice, item.score) {
                            (Some(v), Some(total)) => format!(
                                "{} · {total}/{} · {}",
                                timestamp(item.turn),
                                v.dc,
                                if total >= v.dc {
                                    "успех"
                                } else {
                                    "неудача"
                                }
                            ),
                            _ => timestamp(item.turn),
                        };
                        page.link(title, &hint, "talk", Panel::Living(Tab::Report(i)));
                    }
                }
                Tab::Report(i) => {
                    let item = mem.history[i];
                    let r = &c.rules[item.rule];
                    page.title = r.title.clone();
                    page.text = match (&r.voice, item.score) {
                        (Some(v), Some(score)) => {
                            let line = words(r, item.score).unwrap_or_default();
                            format!("{} · {score}/{}\n{line}", v.name, v.dc)
                        }
                        _ => r.text.clone(),
                    }
                }
            }
        }
        _ => (),
    }
}
