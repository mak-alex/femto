//! Paths are JSON pointers into a validated project. Users edit labelled
//! fields and select links by title. References keep their original IDs.
use super::*;

pub(super) fn caption(value: &Value) -> &str {
    ["title", "name", "label", "text", "id"]
        .into_iter()
        .find_map(|k| value[k].as_str())
        .unwrap_or_default()
}
pub(super) fn title(ru: bool, k: &str) -> &str {
    match k {
        "name" => local(ru, "Имя", "Name"),
        "title" => local(ru, "Название", "Title"),
        "blurb" => local(ru, "Аннотация", "Blurb"),
        "label" => local(ru, "Название", "Label"),
        "author" => local(ru, "Автор", "Author"),
        "text" => local(ru, "Текст", "Text"),
        "skills" => local(ru, "Навыки", "Skills"),
        "values" => local(ru, "Начальные навыки", "Starting skills"),
        "story" => local(ru, "Биография", "Biography"),
        "hint" => local(ru, "Подсказка", "Hint"),
        "limit" => local(ru, "Предел угрозы", "Threat limit"),
        "locked" => local(ru, "Причина блокировки", "Lock message"),
        "actions" => local(ru, "Действия", "Actions"),
        "success" => local(ru, "Успех", "Success"),
        "failure" => local(ru, "Неудача", "Failure"),
        "variants" => local(ru, "Варианты описания", "Descriptions"),
        "hp" => local(ru, "Здоровье", "Health"),
        "gold" => local(ru, "Монеты", "Coins"),
        "attack" => local(ru, "Атака", "Attack"),
        "speed" => local(ru, "Скорость", "Speed"),
        "power" => local(ru, "Сила", "Power"),
        "price" => local(ru, "Цена", "Price"),
        "xp" => local(ru, "Опыт", "XP"),
        "dc" => local(ru, "Сложность", "Difficulty"),
        "count" => local(ru, "Запас", "Stock"),
        "heal" => local(ru, "Лечение", "Healing"),
        "rest" => local(ru, "Разрешить отдых", "Allow rest"),
        "aggressive" => local(ru, "Нападает первым", "Attacks first"),
        "rep" => local(ru, "Молва", "Reputation"),
        "threat" => local(ru, "Угроза", "Threat"),
        "at" => local(ru, "Час", "Hour"),
        "period" => local(ru, "Период", "Period"),
        "weapon" => local(ru, "Оружие", "Weapon"),
        "armor" => local(ru, "Доспех", "Armour"),
        "weight" => local(ru, "Вес события", "Event weight"),
        "cooldown" => local(ru, "Перерыв", "Cooldown"),
        "goal" => local(ru, "Цель", "Goal"),
        "nature" => local(ru, "Характер", "Nature"),
        "favour" => local(ru, "Услуга", "Favour"),
        "trust" => local(ru, "Доверие", "Trust"),
        "objective" => local(ru, "Показывать как цель", "Show as objective"),
        "from" => local(ru, "С часа", "From hour"),
        "through" => local(ru, "До часа", "Through hour"),
        "voice" => local(ru, "Внутренний голос", "Inner voice"),
        "miss" => local(ru, "При неудаче", "On failure"),
        _ => k,
    }
}

impl Studio {
    pub(super) fn rows(&self, ru: bool, browser: bool) -> Vec<Row> {
        let t = |r, e| local(ru, r, e);
        if matches!(self.page, Page::Start) {
            let mut rows = vec![Row::new(
                t("Новая кампания", "New campaign"),
                t(
                    "Два места, развязка и герой",
                    "Two places, an ending and a hero",
                ),
                Icon::Add,
                Job::New,
            )];
            if browser {
                rows.push(Row::new(
                    t("В браузере", "In a browser"),
                    t("Веб-мастерская по Wi-Fi", "Web workshop over Wi-Fi"),
                    Icon::Wifi,
                    Job::Browser,
                ));
            }
            for (i, a) in self.sources.iter().enumerate() {
                let badge = copy_badge(&self.sources, i, ru);
                rows.push(Row::new(
                    shelf_title(&a.title, badge.as_deref()),
                    badge.unwrap_or_else(|| {
                        t("Оригинал · изменить копию", "Original · edit a copy").into()
                    }),
                    Icon::Book,
                    Job::Copy(i),
                ))
            }
            return rows;
        }
        if matches!(self.page, Page::Discard) {
            return vec![
                Row::new(
                    t("Продолжить правки", "Keep editing"),
                    t("Черновик ещё не сохранён", "Draft not yet saved"),
                    Icon::Edit,
                    Job::UndoExit,
                ),
                Row::new(
                    t("Отменить правки", "Discard changes"),
                    t("Исходная игра сохранится", "The original stays untouched"),
                    Icon::Trash,
                    Job::Discard,
                ),
            ];
        }
        let d = self.draft.as_ref().unwrap();
        if let Page::Pair(pair) = &self.page {
            return self.pair_rows(pair, ru);
        }
        let w = &d.data["world"];
        let mut rows = Vec::new();
        let mut browse = |path: &str, r, e, icon| {
            let Some(v) = d.data.pointer(path) else {
                return;
            };
            let note = v.as_array().map_or_else(
                || self.translated_text(caption(v)).to_string(),
                |a| {
                    format!(
                        "{} · {}",
                        a.len(),
                        a.first().map_or("", |x| self.translated_text(caption(x)))
                    )
                },
            );
            rows.push(Row::new(
                t(r, e),
                note,
                icon,
                Job::Go(Page::Browse(path.into(), t(r, e).into())),
            ));
        };
        match &self.page {
            Page::Project => {
                browse("", "Об игре", "Campaign", Icon::Book);
                browse("/world/rooms", "Локации", "Locations", Icon::Map);
                browse("/roles", "Герои", "Heroes", Icon::Author);
                browse("/world/npcs", "Жители", "Residents", Icon::Talk);
                browse("/world/endings", "Финалы", "Endings", Icon::Star);
                browse("/world/items", "Предметы", "Items", Icon::Bag);
                browse("/world/enemies", "Противники", "Enemies", Icon::Sword);
                browse("/world/quests", "Задания", "Quests", Icon::Compass);
                browse("/world/events", "Хронология", "Timeline", Icon::Clock);
                browse(
                    "/world/living/rules",
                    "Правила мира",
                    "World rules",
                    Icon::Genre,
                );
                browse("/world/living/notes", "Дневник", "Journal", Icon::Edit);
                browse(
                    "/world/tactics/companions",
                    "Спутники",
                    "Companions",
                    Icon::Boot,
                );
                browse(
                    "/world/living/people",
                    "Мотивы жителей",
                    "Motives",
                    Icon::Talk,
                );
                rows.insert(
                    1,
                    Row::new(
                        t("Переводы", "Translations"),
                        self.progress(ru),
                        Icon::Talk,
                        Job::Pair(None),
                    ),
                );
            }
            Page::Links(path) => {
                let source = d.data.pointer(path).unwrap();
                for dest in w["rooms"].as_array().unwrap() {
                    if dest["id"] == source["id"] {
                        continue;
                    }
                    let active = source["exits"].as_array().unwrap().contains(&dest["id"]);
                    rows.push(Row::new(
                        self.translated_text(caption(dest)),
                        if active {
                            t("Есть путь · убрать", "Linked · remove")
                        } else {
                            t("Добавить путь", "Link this place")
                        },
                        if active { Icon::Verify } else { Icon::Add },
                        Job::ToggleLink(path.clone(), dest["id"].as_str().unwrap().into()),
                    ));
                }
            }
            Page::Endings(path) => {
                rows.push(Row::new(
                    t("Продолжить игру", "Stay in game"),
                    "",
                    Icon::Back,
                    Job::Set(path.clone(), Value::Null),
                ));
                for end in w["endings"].as_array().unwrap() {
                    rows.push(Row::new(
                        self.translated_text(caption(end)),
                        self.translated_text(end["text"].as_str().unwrap()),
                        Icon::Star,
                        Job::Set(path.clone(), end["id"].clone()),
                    ));
                }
            }
            Page::Browse(path, _) => self.fields(path, ru, &mut rows),
            _ => unreachable!(),
        }
        rows.push(Row::new(
            t("Проверить", "Check"),
            "",
            Icon::Verify,
            Job::Check,
        ));
        rows.push(Row::new(
            t("Играть", "Playtest"),
            "",
            Icon::Compass,
            Job::Play,
        ));
        rows.push(Row::new(
            t("На полку", "Publish"),
            "",
            Icon::Export,
            Job::Publish,
        ));
        rows.push(Row::new(
            format!(
                "{} · {}",
                t("Текст", "Text"),
                self.text_language(self.translated).code().to_uppercase()
            ),
            "",
            Icon::Edit,
            Job::Mode,
        ));
        rows
    }

    fn fields(&self, path: &str, ru: bool, rows: &mut Vec<Row>) {
        let t = |r, e| local(ru, r, e);
        let d = self.draft.as_ref().unwrap();
        let v = d.data.pointer(path).unwrap();
        let room = path.starts_with("/world/rooms/") && v["exits"].is_array();
        let owner = room || (path.starts_with("/world/npcs/") && v["route"].is_array());
        let mut field = |key: &str, value: &Value, label: &str| {
            let p = format!("{path}/{key}");
            let mut name = label.to_string();
            let mut icon = Icon::Edit;
            let (hint, job) = if value.as_str().is_some_and(|s| s.trim().is_empty()) {
                (
                    t("Добавить оригинал", "Add original").into(),
                    Job::Field(Field {
                        limit: translations::limit(&p),
                        path: p,
                        translate: false,
                    }),
                )
            } else if let Some(s) = value.as_str() {
                let dest = d.language.to_uppercase();
                let hint = if let Some(translated) = d.words.get(s) {
                    name.push_str(&format!(
                        "  ·  {} + {}",
                        self.text_language(false).code().to_uppercase(),
                        dest
                    ));
                    if self.translated {
                        translated.as_str()
                    } else {
                        s
                    }
                } else {
                    let status = if self.catalog.review.contains_key(s) {
                        t("проверить", "review")
                    } else {
                        t("нет", "missing")
                    };
                    name.push_str(&format!("  ·  {status} {dest}"));
                    s
                };
                (hint.into(), Job::Pair(Some(p)))
            } else if value.is_number() {
                (
                    value.to_string(),
                    Job::Field(Field {
                        path: p,
                        limit: 0,
                        translate: false,
                    }),
                )
            } else if let Some(b) = value.as_bool() {
                (
                    if b {
                        t("Да", "Yes")
                    } else {
                        t("Нет", "No")
                    }
                    .into(),
                    Job::Set(p, json!(!b)),
                )
            } else if value.is_array() || value.is_object() {
                icon = Icon::Folder;
                let h = if v.is_array() && self.translated {
                    let original = caption(value);
                    if original.is_empty() || d.words.contains_key(original) {
                        original.to_owned()
                    } else {
                        t("Нет перевода", "Missing translation").to_owned()
                    }
                } else if let Some(exits) = value["exits"].as_array() {
                    format!(
                        "{} {}  ·  {} {}",
                        t("Переходы", "Exits"),
                        exits.len(),
                        t("Действия", "Actions"),
                        value["actions"].as_array().map_or(0, Vec::len)
                    )
                } else if v.is_array() {
                    ["hint", "text", "story"]
                        .into_iter()
                        .find_map(|k| value[k].as_str())
                        .filter(|s| *s != name)
                        .or_else(|| value["success"]["text"].as_str())
                        .unwrap_or("")
                        .into()
                } else {
                    value.as_array().map_or_else(
                        || self.translated_text(caption(value)).to_owned(),
                        |a| a.len().to_string(),
                    )
                };
                (h, Job::Go(Page::Browse(p, name.clone())))
            } else {
                return;
            };
            rows.push(Row::new(name, hint, icon, job));
        };
        if path.is_empty() {
            for k in ["title", "author", "blurb", "name", "skills"] {
                field(k, &v[k], title(ru, k));
            }
            field("world/limit", &v["world"]["limit"], title(ru, "limit"));
        } else if let Some(list) = v.as_array() {
            for (i, value) in list.iter().enumerate() {
                let name = if path.ends_with("/values") {
                    self.translated_text(d.data["skills"][i].as_str().unwrap())
                } else {
                    self.translated_text(caption(value))
                };
                let label = if name.is_empty() {
                    format!("{} {}", t("Запись", "Entry"), i + 1)
                } else {
                    name.into()
                };
                field(&i.to_string(), value, &label);
            }
            if path == "/world/endings" {
                rows.push(Row::new(
                    t("Новый финал", "Add ending"),
                    "",
                    Icon::Add,
                    Job::AddEnd,
                ));
            }
        } else if path == "/world/living/people" {
            for (key, person) in v.as_object().unwrap() {
                let name = d.data["world"]["npcs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|n| n["id"] == *key)
                    .map_or(key.as_str(), caption);
                field(key, person, self.translated_text(name));
            }
        } else {
            for key in [
                "title",
                "name",
                "label",
                "text",
                "story",
                "hint",
                "success",
                "failure",
                "locked",
                "variants",
                "values",
                "hp",
                "gold",
                "attack",
                "speed",
                "power",
                "dc",
                "xp",
                "rep",
                "threat",
                "at",
                "from",
                "through",
                "count",
                "price",
                "heal",
                "armor",
                "weapon",
                "aggressive",
                "period",
                "weight",
                "limit",
                "cooldown",
                "nature",
                "goal",
                "favour",
                "trust",
                "objective",
                "voice",
                "miss",
            ] {
                if let Some(value) = v.get(key) {
                    field(key, value, title(ru, key));
                }
            }
            if room {
                field("rest", &json!(v["rest"] == true), title(ru, "rest"));
            }
            if owner {
                if let Some(a) = v.get("actions") {
                    field("actions", a, title(ru, "actions"));
                }
                rows.push(Row::new(
                    t("Новое действие", "Add action"),
                    "",
                    Icon::Add,
                    Job::AddAction(path.into()),
                ));
            }
            if room {
                rows.push(Row::new(
                    t("Переходы", "Exits"),
                    t("Пути отсюда", "One-way exits"),
                    Icon::Map,
                    Job::Go(Page::Links(path.into())),
                ));
                rows.push(Row::new(
                    t("Новая локация", "Add location"),
                    t("Путь туда и обратно", "Connect both ways"),
                    Icon::Add,
                    Job::AddRoom(path.into()),
                ));
                rows.push(Row::new(
                    t("Новый житель", "Add resident"),
                    "",
                    Icon::Add,
                    Job::AddNpc(path.into()),
                ));
                rows.push(Row::new(
                    t("Начинать здесь", "Start here"),
                    if d.data["start"] == v["id"] {
                        t("Выбрано", "Selected")
                    } else {
                        ""
                    },
                    Icon::Compass,
                    Job::Set("/start".into(), v["id"].clone()),
                ));
            }
            if path.ends_with("/success") || path.ends_with("/failure") {
                let target = d.data["world"]["endings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|e| e["id"] == v["ending"])
                    .map_or(t("Продолжить игру", "Stay in game"), caption);
                rows.push(Row::new(
                    t("После действия", "After action"),
                    self.translated_text(target),
                    Icon::Star,
                    Job::Go(Page::Endings(format!("{path}/ending"))),
                ));
            }
        }
    }

    pub(super) fn add(&mut self, job: Job, ru: bool) -> Option<Page> {
        let t = |r, e| local(ru, r, e);
        let draft = self.draft.as_mut()?;
        let d = &mut draft.data;
        let mut ids = std::collections::HashSet::new();
        let w = &d["world"];
        for key in ["rooms", "endings", "npcs"] {
            for v in w[key].as_array().into_iter().flatten() {
                ids.insert(v["id"].as_str()?);
                for a in v["actions"].as_array().into_iter().flatten() {
                    ids.insert(a["id"].as_str()?);
                }
            }
        }
        let id = (1..=ids.len() + 1)
            .map(|n| format!("entry_{n}"))
            .find(|id| !ids.contains(id.as_str()))?;
        let (path, new) = match job {
            Job::AddRoom(p) => {
                let r = d.pointer_mut(&p)?;
                let source = r["id"].clone();
                let exits = r["exits"].as_array_mut()?;
                if exits.len() >= 12 {
                    return None;
                }
                exits.push(json!(id));
                (
                    "/world/rooms".into(),
                    json!({"id":id,"title":t("Новое место","New place"),"text":t("Дорога уходит в лес.","The path leads into the woods."),"exits":[source]}),
                )
            }
            Job::AddNpc(p) => {
                let source = d.pointer(&p)?["id"].clone();
                if d["world"]["npcs"].is_null() {
                    d["world"]["npcs"] = json!([]);
                }
                (
                    "/world/npcs".into(),
                    json!({"id":id,"name":t("Странник","Wanderer"),"text":t("Я ждал тебя.","I have been waiting for you."),"route":[source]}),
                )
            }
            Job::AddEnd => (
                "/world/endings".into(),
                json!({"id":id,"title":t("Новый финал","New ending"),"text":t("Брезжит рассвет.","Dawn breaks.")}),
            ),
            Job::AddAction(p) => {
                let r = d.pointer_mut(&p)?;
                if r["actions"].is_null() {
                    r["actions"] = json!([]);
                }
                (
                    format!("{p}/actions"),
                    json!({"id":id,"label":t("Осмотреться","Look around"),"success":{"text":t("Здесь тихо.","It is quiet here."),"hp":0,"xp":0}}),
                )
            }
            _ => return None,
        };
        let list = d.pointer_mut(&path)?.as_array_mut()?;
        let label = caption(&new).to_owned();
        list.push(new);
        self.translated = false;
        self.dirty = true;
        Some(Page::Browse(format!("{path}/{}", list.len() - 1), label))
    }
}
