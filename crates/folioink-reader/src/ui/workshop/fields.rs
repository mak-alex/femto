//! Paths are JSON pointers into a validated project. Users edit labelled
//! fields and select links by title. References keep their original IDs.
use super::*;

pub(super) fn caption(value: &Value) -> &str {
    ["title", "name", "label", "text", "id"]
        .into_iter()
        .find_map(|k| value[k].as_str())
        .unwrap_or_default()
}
pub(super) fn title(language: Language, k: &str) -> &str {
    match k {
        "name" => language.tr3("Имя", "Name", "Есім"),
        "title" => language.tr3("Название", "Title", "Атауы"),
        "blurb" => language.tr3("Аннотация", "Blurb", "Аңдатпа"),
        "label" => language.tr3("Название", "Label", "Атауы"),
        "author" => language.tr3("Автор", "Author", "Автор"),
        "text" => language.tr3("Текст", "Text", "Мәтін"),
        "skills" => language.tr3("Навыки", "Skills", "Дағдылар"),
        "values" => language.tr3("Начальные навыки", "Starting skills", "Бастапқы дағдылар"),
        "story" => language.tr3("Биография", "Biography", "Өмірбаян"),
        "hint" => language.tr3("Подсказка", "Hint", "Кеңес"),
        "limit" => language.tr3("Предел угрозы", "Threat limit", "Қауіп шегі"),
        "locked" => language.tr3("Причина блокировки", "Lock message", "Бұғаттау себебі"),
        "actions" => language.tr3("Действия", "Actions", "Әрекеттер"),
        "success" => language.tr3("Успех", "Success", "Сәтті"),
        "failure" => language.tr3("Неудача", "Failure", "Сәтсіздік"),
        "variants" => language.tr3("Варианты описания", "Descriptions", "Сипаттама нұсқалары"),
        "hp" => language.tr3("Здоровье", "Health", "Денсаулық"),
        "gold" => language.tr3("Монеты", "Coins", "Тиын"),
        "attack" => language.tr3("Атака", "Attack", "Шабуыл"),
        "speed" => language.tr3("Скорость", "Speed", "Жылдамдық"),
        "power" => language.tr3("Сила", "Power", "Күш"),
        "price" => language.tr3("Цена", "Price", "Баға"),
        "xp" => language.tr3("Опыт", "XP", "Тәжірибе"),
        "dc" => language.tr3("Сложность", "Difficulty", "Қиындық"),
        "count" => language.tr3("Запас", "Stock", "Қор"),
        "heal" => language.tr3("Лечение", "Healing", "Ем"),
        "rest" => language.tr3("Разрешить отдых", "Allow rest", "Демалуға рұқсат"),
        "aggressive" => language.tr3("Нападает первым", "Attacks first", "Бірінші шабуылдайды"),
        "rep" => language.tr3("Молва", "Reputation", "Бедел"),
        "threat" => language.tr3("Угроза", "Threat", "Қауіп"),
        "at" => language.tr3("Час", "Hour", "Сағат"),
        "period" => language.tr3("Период", "Period", "Кезең"),
        "weapon" => language.tr3("Оружие", "Weapon", "Қару"),
        "armor" => language.tr3("Доспех", "Armour", "Сауыт"),
        "weight" => language.tr3("Вес события", "Event weight", "Оқиға салмағы"),
        "cooldown" => language.tr3("Перерыв", "Cooldown", "Үзіліс"),
        "goal" => language.tr3("Цель", "Goal", "Мақсат"),
        "nature" => language.tr3("Характер", "Nature", "Мінез"),
        "favour" => language.tr3("Услуга", "Favour", "Қызмет"),
        "trust" => language.tr3("Доверие", "Trust", "Сенім"),
        "objective" => language.tr3(
            "Показывать как цель",
            "Show as objective",
            "Мақсат ретінде көрсету",
        ),
        "from" => language.tr3("С часа", "From hour", "Басталу сағаты"),
        "through" => language.tr3("До часа", "Through hour", "Аяқталу сағаты"),
        "voice" => language.tr3("Внутренний голос", "Inner voice", "Ішкі дауыс"),
        "miss" => language.tr3("При неудаче", "On failure", "Сәтсіз болса"),
        _ => k,
    }
}

impl Studio {
    pub(super) fn rows(&self, language: Language, browser: bool) -> Vec<Row> {
        let t = |r, e, k| language.tr3(r, e, k);
        if matches!(self.page, Page::Start) {
            let mut rows = vec![Row::new(
                t("Новая кампания", "New campaign", "Жаңа науқан"),
                t(
                    "Два места, развязка и герой",
                    "Two places, an ending and a hero",
                    "Екі орын, шешім және кейіпкер",
                ),
                Icon::Add,
                Job::New,
            )];
            if browser {
                rows.push(Row::new(
                    t("В браузере", "In a browser", "Браузерде"),
                    t(
                        "Веб-мастерская по Wi-Fi",
                        "Web workshop over Wi-Fi",
                        "Wi-Fi арқылы веб-шеберхана",
                    ),
                    Icon::Wifi,
                    Job::Browser,
                ));
            }
            for (i, a) in self.sources.iter().enumerate() {
                let badge = copy_badge(&self.sources, i, language);
                rows.push(Row::new(
                    shelf_title(&a.title, badge.as_deref()),
                    badge.unwrap_or_else(|| {
                        t(
                            "Оригинал · изменить копию",
                            "Original · edit a copy",
                            "Түпнұсқа · көшірмені өңдеу",
                        )
                        .into()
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
                    t("Продолжить правки", "Keep editing", "Өңдеуді жалғастыру"),
                    t(
                        "Черновик ещё не сохранён",
                        "Draft not yet saved",
                        "Жоба әлі сақталмады",
                    ),
                    Icon::Edit,
                    Job::UndoExit,
                ),
                Row::new(
                    t(
                        "Отменить правки",
                        "Discard changes",
                        "Өзгерістерді болдырмау",
                    ),
                    t(
                        "Исходная игра сохранится",
                        "The original stays untouched",
                        "Бастапқы ойын сақталады",
                    ),
                    Icon::Trash,
                    Job::Discard,
                ),
            ];
        }
        let d = self.draft.as_ref().unwrap();
        if let Page::Pair(pair) = &self.page {
            return self.pair_rows(pair, language);
        }
        let w = &d.data["world"];
        let mut rows = Vec::new();
        let mut browse = |path: &str, r, e, k, icon| {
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
                t(r, e, k),
                note,
                icon,
                Job::Go(Page::Browse(path.into(), t(r, e, k).into())),
            ));
        };
        match &self.page {
            Page::Project => {
                browse("", "Об игре", "Campaign", "Ойын туралы", Icon::Book);
                browse(
                    "/world/rooms",
                    "Локации",
                    "Locations",
                    "Мекендер",
                    Icon::Map,
                );
                browse("/roles", "Герои", "Heroes", "Кейіпкерлер", Icon::Author);
                browse(
                    "/world/npcs",
                    "Жители",
                    "Residents",
                    "Тұрғындар",
                    Icon::Talk,
                );
                browse(
                    "/world/endings",
                    "Финалы",
                    "Endings",
                    "Соңғы көріністер",
                    Icon::Star,
                );
                browse("/world/items", "Предметы", "Items", "Заттар", Icon::Bag);
                browse(
                    "/world/enemies",
                    "Противники",
                    "Enemies",
                    "Қарсыластар",
                    Icon::Sword,
                );
                browse(
                    "/world/quests",
                    "Задания",
                    "Quests",
                    "Тапсырмалар",
                    Icon::Compass,
                );
                browse(
                    "/world/events",
                    "Хронология",
                    "Timeline",
                    "Хронология",
                    Icon::Clock,
                );
                browse(
                    "/world/living/rules",
                    "Правила мира",
                    "World rules",
                    "Әлем ережелері",
                    Icon::Genre,
                );
                browse(
                    "/world/living/notes",
                    "Дневник",
                    "Journal",
                    "Күнделік",
                    Icon::Edit,
                );
                browse(
                    "/world/tactics/companions",
                    "Спутники",
                    "Companions",
                    "Серіктер",
                    Icon::Boot,
                );
                browse(
                    "/world/living/people",
                    "Мотивы жителей",
                    "Motives",
                    "Тұрғындардың мақсаттары",
                    Icon::Talk,
                );
                rows.push(Row::new(
                    t("Язык перевода", "Target language", "Аударма тілі"),
                    format!(
                        "{} → {}",
                        self.text_language(true).native_name(),
                        d.alternate().to_uppercase()
                    ),
                    Icon::Talk,
                    Job::SwitchTranslation,
                ));
                rows.insert(
                    1,
                    Row::new(
                        t("Переводы", "Translations", "Аудармалар"),
                        self.progress(language),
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
                            t("Есть путь · убрать", "Linked · remove", "Жол бар · өшіру")
                        } else {
                            t("Добавить путь", "Link this place", "Жол қосу")
                        },
                        if active { Icon::Verify } else { Icon::Add },
                        Job::ToggleLink(path.clone(), dest["id"].as_str().unwrap().into()),
                    ));
                }
            }
            Page::Endings(path) => {
                rows.push(Row::new(
                    t("Продолжить игру", "Stay in game", "Ойынды жалғастыру"),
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
            Page::Browse(path, _) => self.fields(path, language, &mut rows),
            _ => unreachable!(),
        }
        rows.push(Row::new(
            t("Проверить", "Check", "Тексеру"),
            "",
            Icon::Verify,
            Job::Check,
        ));
        rows.push(Row::new(
            t("Играть", "Playtest", "Ойнау"),
            "",
            Icon::Compass,
            Job::Play,
        ));
        rows.push(Row::new(
            t("На полку", "Publish", "Сөреге"),
            "",
            Icon::Export,
            Job::Publish,
        ));
        rows.push(Row::new(
            format!(
                "{} · {}",
                t("Текст", "Text", "Мәтін"),
                self.text_language(self.translated).code().to_uppercase()
            ),
            "",
            Icon::Edit,
            Job::Mode,
        ));
        rows
    }

    fn fields(&self, path: &str, language: Language, rows: &mut Vec<Row>) {
        let t = |r, e, k| language.tr3(r, e, k);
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
                    t("Добавить оригинал", "Add original", "Түпнұсқа қосу").into(),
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
                        t("проверить", "review", "тексеру")
                    } else {
                        t("нет", "missing", "жоқ")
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
                        t("Да", "Yes", "Иә")
                    } else {
                        t("Нет", "No", "Жоқ")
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
                        t("Нет перевода", "Missing translation", "Аударма жоқ").to_owned()
                    }
                } else if let Some(exits) = value["exits"].as_array() {
                    format!(
                        "{} {}  ·  {} {}",
                        t("Переходы", "Exits", "Өткелдер"),
                        exits.len(),
                        t("Действия", "Actions", "Әрекеттер"),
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
                field(k, &v[k], title(language, k));
            }
            field(
                "world/limit",
                &v["world"]["limit"],
                title(language, "limit"),
            );
        } else if let Some(list) = v.as_array() {
            for (i, value) in list.iter().enumerate() {
                let name = if path.ends_with("/values") {
                    self.translated_text(d.data["skills"][i].as_str().unwrap())
                } else {
                    self.translated_text(caption(value))
                };
                let label = if name.is_empty() {
                    format!("{} {}", t("Запись", "Entry", "Жазба"), i + 1)
                } else {
                    name.into()
                };
                field(&i.to_string(), value, &label);
            }
            if path == "/world/endings" {
                rows.push(Row::new(
                    t("Новый финал", "Add ending", "Жаңа аяқталу"),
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
                    field(key, value, title(language, key));
                }
            }
            if room {
                field("rest", &json!(v["rest"] == true), title(language, "rest"));
            }
            if owner {
                if let Some(a) = v.get("actions") {
                    field("actions", a, title(language, "actions"));
                }
                rows.push(Row::new(
                    t("Новое действие", "Add action", "Жаңа әрекет"),
                    "",
                    Icon::Add,
                    Job::AddAction(path.into()),
                ));
            }
            if room {
                rows.push(Row::new(
                    t("Переходы", "Exits", "Өткелдер"),
                    t("Пути отсюда", "One-way exits", "Осы жерден шығатын жолдар"),
                    Icon::Map,
                    Job::Go(Page::Links(path.into())),
                ));
                rows.push(Row::new(
                    t("Новая локация", "Add location", "Жаңа орын"),
                    t("Путь туда и обратно", "Connect both ways", "Екі жаққа жол"),
                    Icon::Add,
                    Job::AddRoom(path.into()),
                ));
                rows.push(Row::new(
                    t("Новый житель", "Add resident", "Жаңа тұрғын"),
                    "",
                    Icon::Add,
                    Job::AddNpc(path.into()),
                ));
                rows.push(Row::new(
                    t("Начинать здесь", "Start here", "Осы жерден бастау"),
                    if d.data["start"] == v["id"] {
                        t("Выбрано", "Selected", "Таңдалды")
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
                    .map_or(
                        t("Продолжить игру", "Stay in game", "Ойынды жалғастыру"),
                        caption,
                    );
                rows.push(Row::new(
                    t("После действия", "After action", "Әрекеттен кейін"),
                    self.translated_text(target),
                    Icon::Star,
                    Job::Go(Page::Endings(format!("{path}/ending"))),
                ));
            }
        }
    }

    pub(super) fn add(&mut self, job: Job, language: Language) -> Option<Page> {
        let t = |r, e, k| language.tr3(r, e, k);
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
                    json!({"id":id,"title":t("Новое место","New place", "Жаңа мекен"),"text":t("Дорога уходит в лес.","The path leads into the woods.", "Жол орманға апарады."),"exits":[source]}),
                )
            }
            Job::AddNpc(p) => {
                let source = d.pointer(&p)?["id"].clone();
                if d["world"]["npcs"].is_null() {
                    d["world"]["npcs"] = json!([]);
                }
                (
                    "/world/npcs".into(),
                    json!({"id":id,"name":t("Странник","Wanderer", "Жиһанкез"),"text":t("Я ждал тебя.","I have been waiting for you.", "Сені күтіп едім."),"route":[source]}),
                )
            }
            Job::AddEnd => (
                "/world/endings".into(),
                json!({"id":id,"title":t("Новый финал","New ending", "Жаңа аяқталу"),"text":t("Брезжит рассвет.","Dawn breaks.", "Таң атып келеді.")}),
            ),
            Job::AddAction(p) => {
                let r = d.pointer_mut(&p)?;
                if r["actions"].is_null() {
                    r["actions"] = json!([]);
                }
                (
                    format!("{p}/actions"),
                    json!({"id":id,"label":t("Осмотреться","Look around", "Айналаны шолу"),"success":{"text":t("Здесь тихо.","It is quiet here.", "Мұнда тыныш."),"hp":0,"xp":0}}),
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
