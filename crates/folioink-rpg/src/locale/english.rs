//! Engine messages and fragments used around numeric fields, item names and
//! opponents. Adventure-specific words belong to the module, not the firmware.
pub(super) fn phrase(text: &str) -> Option<&'static str> {
    Some(match text {
        "День" => "Day",
        "Сложность" => "Target",
        "Сила" => "Strength",
        "Сноровка" => "Dexterity",
        "Слово" => "Eloquence",
        "Нужно:" => "Need",
        "монет" => "coins",
        "мон." => "coins",
        "за" => "for",
        "ОЗ" => "HP",
        "Вернитесь следующей ночью" => "Return tomorrow night",
        "Только ночью · 18–23 ч" => "Night only · 18:00–23:00",
        "Доступно днём" => "Daylight only",
        "Откроется на ходу" => "Available on turn",
        "Нужна молва" => "Reputation needed",
        "Путь закрыт" => "Path blocked",
        "Неизведанный путь" => "Unexplored path",
        "Неизведанное место" => "Unknown location",
        "Перейти · 1 час" => "Travel · 1 hour",
        "Противник" => "Enemy",
        "Заговорить" => "Talk",
        "Продолжить разговор" => "Continue talking",
        "Торговать" => "Trade",
        "Куда идти?" => "Where to?",
        "Отдохнуть" => "Rest",
        "До +5 ОЗ · 1 час" => "Up to +5 HP · 1 hour",
        "Ждать до рассвета" => "Wait until dawn",
        "Ждать до сумерек" => "Wait until dusk",
        "Пройдёт часов:" => "Hours to wait",
        "Прошло часов:" => "Hours elapsed",
        "Ждать час" => "Wait an hour",
        "Посмотреть, что изменится" => "See what changes",
        "Вы уже здесь." => "You are here.",
        "Сюда нет открытого пути по известным местам." => {
            "No route through familiar places is open."
        }
        "Пешком" => "Walk",
        "ч" => "h",
        "Местонахождение неизвестно." => "Whereabouts unknown.",
        "Местонахождение неизвестно" => "Whereabouts unknown",
        "Сейчас" => "Now",
        "Завтра" => "Tomorrow",
        "Постоянно" => "Always",
        "Рядом с вами" => "Here with you",
        "Торговец платит половину обычной цены." => {
            "The merchant pays half the usual price."
        }
        "Запас ограничен. Цены зависят от молвы и угрозы." => {
            "Limited stock. Prices depend on reputation and threat."
        }
        "Купить" => "Buy",
        "Продать" => "Sell",
        "Сменить прилавок" => "Switch counters",
        "Сначала снимите вещь" => "Unequip first",
        "Продать за" => "Sell for",
        "у вас" => "owned",
        "не хватает денег" => "not enough coins",
        "Распродано" => "Sold out",
        "Купить за" => "Buy for",
        "есть" => "stock",
        "Торговля" => "Trade",
        "Купить или продать" => "Buy or sell",
        "В сумке" => "In bag",
        "Надето" => "Equipped",
        "Надеть" => "Equip",
        "Снять" => "Unequip",
        "Снято" => "Unequipped",
        "К вещам" => "Items",
        "Вернуться в сумку" => "Back to bag",
        "Урон" => "Damage",
        "Защита" => "Armor",
        "Использовать" => "Use",
        "Восстановить до" => "Restore up to",
        "Сумка" => "Bag",
        "В сумке пусто." => "Your bag is empty.",
        "Выберите вещь, чтобы рассмотреть её." => {
            "Choose an item to examine it."
        }
        "Карта" => "Map",
        "Вы здесь" => "You are here",
        "Каждый переход занимает час." => "Each journey takes an hour.",
        "Посещено · показать путь" => "Visited · show route",
        "Разговоры" => "Conversations",
        "Дневник" => "Journal",
        "Начатые и завершённые задания." => {
            "Active and completed quests."
        }
        "События" => "Events",
        "Последние записи" => "Latest entries",
        "Выполнено" => "Completed",
        "В работе" => "In progress",
        "Знакомые" => "Acquaintances",
        "Где их найти" => "Where to find them",
        "Выберите имя, чтобы узнать распорядок и дорогу." => {
            "Select a name for their schedule and directions."
        }
        "Сначала самые свежие записи." => "Latest entries first.",
        "Прочитать" => "Read",
        "Запись" => "Entry",
        "Бросить инициативу" => "Roll initiative",
        "Продолжить бой" => "Resume combat",
        "Отойти" => "Step away",
        "Без боя" => "Avoid combat",
        "У противника" => "Enemy has",
        "Блок 4 · ответ на сильный удар" => "Block 4 · counter heavy blows",
        "Уже применено" => "Already used",
        "оглушение" => "stun",
        "При ошибке враг ударит" => "Enemy strikes if you fail",
        "Назад" => "Back",
        "Записная книжка" => "Notebook",
        "Доверие" => "Trust",
        "доверие" => "trust",
        "Вы помогли" => "You helped",
        "Доброе дело помнят" => "Your kindness is remembered",
        "В записную книжку" => "Notebook",
        "Зацепки, слухи и отношения" => "Clues, rumours, relations",
        "Помочь с делами" => "Lend a hand",
        "Час работы · доверие +1" => "1 hour · trust +1",
        "О человеке" => "About them",
        "Здесь остаются улики и услышанные разговоры." => {
            "Your clues and conversations are recorded here."
        }
        "Слухи и мысли" => "Rumours and thoughts",
        "Что произошло без вас" => "While you were away",
        "Кто за меня" => "Who’s on my side?",
        "Отношения в округе" => "Local relations",
        "Добрая слава доходит до целого круга. Одни за неё откроют дверь, другие затворят." => {
            "Word spreads through a faction. Your reputation opens some doors and closes others."
        }
        "Отношение" => "Standing",
        "Вернуться к уликам" => "Back to clues",
        "Пока никто из своих не знает тебя в лицо." => {
            "No one here knows your face yet."
        }
        "Эти люди помнят, чем ты им помог и где перебежал дорогу." => {
            "They remember the times you helped and the times you crossed them."
        }
        "Хома очинил перо. Всякий шорох теперь за разговор сойдёт." => {
            "Khoma sharpened his quill. Even a rustle passes for conversation now."
        }
        "успех" => "success",
        "неудача" => "failure",
        "Быстрый удар" => "Quick strike",
        "Тяжёлый удар" => "Heavy strike",
        "Защита и контрудар" => "Guard and counter",
        "Обряд изгнания" => "Exorcism",
        "Двойной удар" => "Double strike",
        "Удар из тени" => "Shadow strike",
        "Сокрушение" => "Crushing blow",
        "Отступить" => "Retreat",
        "Противник переводит дух." => "The enemy catches their breath.",
        "спасла броня." => "armor saved you.",
        "удар отражён." => "blow deflected.",
        "броня сняла" => "armor blocked",
        "Инициатива врага" => "Enemy initiative",
        "Вы быстрее, выбирайте приём." => "You act first. Choose a move.",
        "Первый ход за ним." => "The enemy acts first.",
        "Инициатива" => "Initiative",
        "Вы прикрылись." => "You guard.",
        "Вы отошли. Противник сохранит свои раны." => {
            "You withdraw. The enemy keeps their wounds."
        }
        "Противник отбил удар." => "The enemy parries.",
        "враг теряет" => "enemy loses",
        "Враг оглушён, ответного удара нет." => {
            "Enemy stunned. No counter."
        }
        "Ответный удар" => "Counter",
        "Победа!" => "Victory!",
        "опыта" => "XP",
        "Переводит дух" => "Recovering",
        "Удар" => "Strike",
        "Размах" => "Swing",
        "Стойка" => "Stance",
        "урон" => "damage",
        "защита" => "block",
        "Переход" => "Travel",
        "Отдых · восстановлено до 5 ОЗ" => "Rest · restored up to 5 HP",
        "Куплено" => "Bought",
        "Продано" => "Sold",
        "лечение до" => "heals up to",
        "исчезает." => "disappears.",
        "уходит. Дальше по пути" => "leaves. Next stop",
        "Приходит" => "Arrival ·",
        "Новости в дневнике." => "Journal updated.",
        "Силы" => "Stamina",
        "Страх" => "Fear",
        "Рана" => "Wound",
        "рука" => "arm",
        "нога" => "leg",
        "голова" => "head",
        "Фехтование" => "Fencing",
        "Стрельба" => "Archery",
        "Тайнопись" => "Occult script",
        "Проницательность" => "Insight",
        "Стойкость" => "Resolve",
        "Знахарство" => "Healing",
        "Высота · легче целиться" => "High ground · easier aim",
        "На открытом месте" => "Open ground",
        "Укрытие · обстрел −2" => "Cover · ranged damage −2",
        "Темнота · стрелять труднее" => "Dark · harder to aim",
        "Топь · трудно отойти" => "Bog · retreat is harder",
        "Оглушение" => "Stunned",
        "Отчаяние" => "Despair",
        "Сближение" => "Closing in",
        "Обстрел" => "Volley",
        "Опустил руки" => "Guard down",
        "Обходит щит" => "Bypassing shield",
        "Пробивает блок" => "Breaking guard",
        "Выпад" => "Lunge",
        "Финт" => "Feint",
        "Заклятие" => "Spell",
        "дух" => "morale",
        "Дух" => "Morale",
        "прикрывает" => "guards",
        "стреляет" => "shoots",
        "усмиряет" => "calms",
        "ранен · нужен отдых" => "wounded · needs rest",
        "Сблизиться" => "Close in",
        "блок 2" => "block 2",
        "Подойти под защитой · блок 2" => "Close in under guard · block 2",
        "Сломить дух" => "Break morale",
        "Сдаться" => "Surrender",
        "Предложить мир" => "Offer peace",
        "Взять в плен" => "Take prisoner",
        "Перевязка" => "Bandage",
        "Разорвать дистанцию" => "Open the distance",
        "Прицельный выстрел" => "Aimed shot",
        "Удержать рубеж" => "Hold the line",
        "Приём уже использован" => "Move already used",
        "Сначала сблизьтесь" => "Move closer first",
        "Мало сил · выберите защиту" => "Low stamina · guard first",
        "Враг уже рядом" => "Already in melee",
        "Враги уже в отдалении" => "Enemies already distant",
        "Серьёзных ран нет" => "No serious wounds",
        "Снизьте дух врага до 1" => "Lower enemy morale to 1",
        "Нужно сбить дух до 2 или ОЗ вполовину" => {
            "Reduce morale to 2 or halve HP"
        }
        "Этого врага не взять живым" => "Cannot take this foe alive",
        "Враг не принимает сдачу" => "The enemy refuses surrender",
        "Враги запомнят свои раны" => "Enemies keep their wounds",
        "Молва +1 · без добычи" => "Reputation +1 · no loot",
        "Живой пленник · опыт" => "Live captive · gain XP",
        "Отдать до 5 монет и уйти из боя" => "Pay up to 5 coins to leave",
        "Блок 4 · +3 силы · страх −1" => "Block 4 · +3 stamina · fear −1",
        "Снять одну рану и восстановить ОЗ" => {
            "Heal a wound and restore HP"
        }
        "к силам" => "stamina",
        "Освоить навык" => "Learn skill",
        "ступень" => "rank",
        "Смертельная рана." => "Fatal wound.",
        "Ранена нога." => "Leg wound.",
        "Ранена рука." => "Arm wound.",
        "Оглушение." => "Stunned.",
        "Ответ −2." => "Counter −2.",
        "Спутник ранен." => "Companion wounded.",
        "без урона." => "no damage.",
        "вы" => "you",
        "медлит." => "hesitates.",
        "наносит" => "deals",
        "подходит." => "closes in.",
        "поёт." => "sings.",
        "просит пощады." => "begs for mercy.",
        "в плену." => "captured.",
        "отступает." => "withdraws.",
        "Молва" => "Reputation",
        "Бой продолжается." => "Combat continues.",
        "Ваш ход." => "Your turn.",
        "Вы сдались. Отдали" => "You surrender and pay",
        "Вы встали в защиту." => "You take cover.",
        "Вы вышли из боя. Раны остались." => "You escape. Wounds remain.",
        "Вы отошли на выстрел." => "You step back to bow range.",
        "Вы перевязали рану." => "You dress a wound.",
        "Вы подошли вплотную." => "You close in.",
        "Неудача." => "Failure.",
        "Врагов" => "Enemies",
        "Спутников" => "Companions",
        "Порядок хода" => "Turn order",
        "Выбор цели не тратит ход." => "Changing target costs no time.",
        "Враг готов" | "враг готов" => "enemy ready",
        "Иниц." => "Init.",
        "Вы" => "You",
        "Выбрать цель" => "Select target",
        "Расстановка" => "Positions",
        "Проверьте спутников, местность и поведение противников" => {
            "Inspect allies, terrain and enemies"
        }
        "Приёмы · переговоры · отступление" => {
            "Moves · parley · retreat"
        }
        "После боя" => "After combat",
        "К месту действия" => "Back to scene",
        "К отряду" => "Back to party",
        "Тактика" => "Tactics",
        "Участники и инициатива" => "Combatants and initiative",
        "Отряд и навыки" => "Party and skills",
        "Навыки" => "Skills",
        "Очков" => "Points",
        "за 3 опыта" => "per 3 XP",
        "Вернуться" => "Return",
        "Доступно очков" => "Available points",
        "Каждые 3 опыта дают одно очко навыка сверх обычного роста героя. Занятие длится час." => {
            "Every 3 XP grants one extra skill point. Training takes one hour."
        }
        "−1 к сложности выстрела и +1 к урону" => {
            "−1 target and +1 damage with bows"
        }
        "−1 к сложности обряда и +1 к урону" => {
            "−1 target and +1 damage for rites"
        }
        "−1 к сложности ударов вблизи" => "−1 target for melee attacks",
        "Замечать ложь, убеждать противника" => {
            "Spot lies and persuade foes"
        }
        "Устоять перед ужасом, удержать дух" => {
            "Resist fear and maintain morale"
        }
        "Перевязка и помощь раненым спутникам" => {
            "Bandage and aid wounded companions"
        }
        "Посмотреть состояние" => "Check condition",
        "Отдых залечивает раны отряда. Ходьба и ожидание возвращают силы." => {
            "Rest heals your party. Walking and waiting restore stamina."
        }
        "Пока вы один. Помогайте встречным, чтобы найти спутников." => {
            "You travel alone. Help people to find companions."
        }
        "Далеко" => "Far",
        "Рядом" => "Close",
        "Явных слабостей нет" => "No obvious weakness",
        "Боится обряда" => "Weak to rites",
        "Боится стали" => "Weak to steel",
        "Боится стрел" => "Weak to arrows",
        _ => return None,
    })
}
