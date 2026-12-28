"""Recurring activities and social interactions of the village, compiled as data."""
PERSONALITIES = {
    "lord": ("court", "Держится за старый чин", "Боится похоронить дочь без отпевания.", "Ты переставил сапоги у порога. «Она любила мои большие», — сказал сотник."),
    "groom": ("court", "Не умеет молчать", "Хочет вывести гнедую за ворота.", "Кобыла ткнулась губами тебе за пазуху. Овсий оставил вас вдвоём."),
    "smith": ("fair", "Вскипает с полуслова", "Хочет уплатить долг за железо.", "Ты ворочал железо, а Левко бил. Наконец и он стал попадать в такт."),
    "trader": ("fair", "Ничего не выбрасывает", "Копит на выкуп мужа.", "Вы разобрали свечные огарки. Из некоторых торчали сухие пчёлы."),
    "nurse": ("kin", "Помнит все роды в округе", "Не даст хоронить детей без имени.", "Собрали травы на завалинке. Горчит во рту, а в груди стало легче."),
    "boat": ("fair", "Считает людей по весу", "Хочет дождаться большой воды.", "Гребли молча. Данило дал тебе выжать рубаху в его шапку."),
    "clerk": ("church", "Заикается на именах", "Хотел бы дослужить без ревизии.", "Ты вынул жучка из книги. Дьяк аккуратно поставил на его месте точку."),
    "blind": ("kin", "Заканчивает чужие песни", "Ищет мальца, который будет его водить.", "Ты настроил струну на слух. «Эта фальшь послаще правды», — похвалил кобзарь."),
    "innkeeper": ("fair", "Всегда ставит лишнюю миску", "Старается прокормить постояльцев.", "Вы намыли пол дощечка за дощечкой. Под лавкой Катря нашла своё обручальное колечко."),
    "tinker": ("fair", "Долго торгуется", "Ему кто-то пообещал целый сундук серебра.", "Ты связал пучками ветхие ремни. Ясь перестал считать при тебе мелочь."),
    "mary": ("kin", "Смотрит на руки", "Всё ещё надеется вернуть жениха.", "Ты разматывал клубок, а Мария шила для жениха рубаху без ворота."),
}


def village(rooms, people, action):
    config = dict(
        people={k: dict(faction=g, nature=n, goal=goal, favour=task)
                for k, (g,n,goal,task) in PERSONALITIES.items()},
        factions={"church":"Приход", "fair":"Ярмарка", "kin":"Родня покойных", "court":"Люди сотника"},
        gates={
            "endorse":dict(influence=["kin",2]),
            "supplies":dict(influence=["fair",2]),
            "protection":dict(influence=["court",1]),
            "relay":dict(influence=["church",1]),
        },
        decks=[
            [{"flags":["raid"]},{"flags":["fire_risk"]},{"flags":["flood"]}],
            [{"flags":["spy"]},{"flags":["hunted"]},{"flags":["deserter"]}],
            [{"flags":["pilgrim"]},{"flags":["rebel"]},{"flags":["penitent"],"requires":["scripture"],"weight":2}],
        ],
        notes=[],
        rules=[],
    )
    rules=config["rules"]
    def add(on, title, line, **kwargs):
        rules.append(dict(on=on, title=title, text=line, **kwargs))

    def script(verb,title,text,**kwargs):
        add("success",title,text,action=verb,**kwargs)

    def new(place, *args, **kwargs):
        row=rooms.get(place) or people[place]
        row.setdefault("actions",[]).insert(0,action(*args,**kwargs))

    # Different allies, one choice. The initial invitation opens a lead rather
    # than silently adding a follower. Taking sides also changes social standing.
    new("church","recruit_nazar","Позвать Назарку",
        "Пономарь берёт с клироса тонкую книжку. «Я не громко пою, Хома, зато и во сне не перестаю».",
        "ally_acolyte","party",requires=["oath"],unless=["party"],hint="Спутник · пономарь, молитвы")
    new("inn","recruit_grits","Разделить хлеб с Грицем",
        "Сирота прячет половинку за щекой. «Куда пойдёшь, дядьку? Сперва я погляжу, нет ли там кого».",
        "ally_orphan","party",requires=["oath"],unless=["party"],hint="Спутник · разведчик",cost={"bread":1})
    new("yard","recruit_guard","Нанять Остапченко",
        "«И спать за тебя прикажешь?» Казак ухмыляется. Но, увидев в книге своё имя, проверяет заточку клинка.",
        "ally_guard","party",requires=["oath"],unless=["party"],cost={"gold":3},hint="Спутник · защитник за 3 монеты")
    script("recruit_nazar", "Хор поредел", "Дьяк осерчал, что ты увёл пономаря. Но за смелого хлопца прихожане теперь горой.",
           observer=["clerk",-1],standing=["church",1])
    script("recruit_guard","Око сотника","Сотник пожаловал Остапченко новый пояс за верную службу. Денег за работу по-прежнему не даёт.",
           observer=["lord",1],standing=["court",1])
    script("recruit_grits","Есть кому следить","Гапка двоим уже успела рассказать, что сирота теперь сыт и в деле.",
           observer=["nurse",2],standing=["kin",1])
    config["notes"].append(dict(title="На двоих",text="У крыльца бери казака за три монеты, в шинке накорми сироту или позови пономаря из церкви. Помни, место одно.",
                                when=dict(requires=["oath"],unless=["party"])))

    # Villagers keep memories of the hero. The associated circles can grant
    # material help even in a different district of the map.
    for key,title,line,observer,guild in [
        ("hand","Рука Левко","Железо больше не остывает у наковальни.",["smith",2],["fair",2]),
        ("tell","Чистосердечие","Казаки, ходившие за тобой, сложили плети у крыльца.",["lord",1],["court",1]),
        ("swear","Договор за дверью","Мария слыхала, как ты отрёкся от той ночи.",["mary",-2],["kin",-1]),
        ("all","Хлеб на погосте","Мальчишки отнесли краюшку бабке Гапке. Передали и от кого.",["nurse",2],["kin",2]),
        ("burn","Кто разжёг огонь","Дьяк запомнил лицо человека, сжёгшего исповедь.",["clerk",-2],["church",-2]),
        ("names","Третий крест","Швея перестала шить чужие имена на своей праздничной рубахе.",["mary",2],["kin",2]),
        ("steal","Чужая мошна","Старьёвщик слышал звон серебра. Теперь он хочет долю.",["tinker",-2],["church",-1]),
        ("tie","Как в мае","Мария купила на ярмарке две свадебные свечки.",["mary",3],["kin",1]),
        ("bargain","Проданная память","Данило всякий раз умолкает, когда мимо идёт панская прислуга.",["boat",-1],["court",-1]),
    ]:
        script(key,title,line,observer=observer,standing=guild)
    new("yard","protection","Взять грамоту у стражи",
        "Казаки поставили кресты вместо подписей. С этой бумагой тебе дадут ночлег и сменят караул.",
        "charter",requires=["oath"],hint="Люди сотника · отсрочка",threat=-4)
    new("study","relay","Доверить книгу приходу",
        "Дьяк читает листок. Перед ним зажигают ещё две свечи. «Теперь нас двое, Хома. Огонёк не потеряй».",
        "copy",requires=["sheet"],hint="Приход · страх отступит",gain={"wax":2},threat=-2)
    new("graves","endorse","Попросить родню о помощи",
        "Две матери подарили тебе по куску полотна. До сих пор у тебя не было чем перевязать раны.",
        "bandages",requires=["oath"],gain={"herb":2},hint="Родня покойных · аптечка")
    new("market","supplies","Попросить скидку на гвозди",
        "За дружбу с ярмаркой тебе дарят гвозди. Нет трёх одинаковых, и у каждого шляпка с крестом.",
        "credit",requires=["oath"],gain={"nails":1},hint="Ярмарка · помощь со второй ночью")
    new("stable","interrogate","Выслушать пленного",
        "Он шепчет в ухо лошади, где спрятал кошель. Она стучит копытом по доске.",
        "confiscated",requires=["prisoner"],gain={"gold":4},rep=-1)
    new("inn","break_truce","Принять угощение беглеца",
        "За другим столом сидит человек, которого ты отпустил. Молча подвигает к тебе миску и серебряную ложку.",
        "reconciled",requires=["spared"],hp=4,rep=1)
    # A changing relationship. Hiding evidence creates a debt which ripens
    # into a threat unless someone intervenes first.
    add("plan","Слуга ищет бумаги","Хозяин послал Овсия к церковным книгам. Чужое поручение ему не по нраву.",
        when=dict(after=5,requires=["spy","oath"],unless=["sheet"]),send=["groom","study"],flags=["spy_sent"])
    add("plan","Под жерновом","У повитухи в хате прячут мокрый лист. Овсий думал, никто не увидит, как он войдёт да выйдет.",
        when=dict(after=8,requires=["spy_sent"],unless=["sheet"]),send=["groom","stable"],flags=["moved"],threat=1)
    add("plan","Кобыла в мыле","Конюх бежал к кузнецу. На левой щеке у него дворянская печатка отпечаталась до мелочей.",
        when=dict(after=8,requires=["deserter"]), send=["groom","forge"], observer=["groom",1],flags=["hiding"])
    new("groom","shelter","Спрятать Овсия у нищих",
        "Из-под вороха лохмотьев торчат сапоги со шпорами. Пришлось выменять у нищих и онучи.",
        "saved_groom",requires=["hiding"],unless=["arrest"],rep=1)
    script("shelter","Нищие на страже","Овсий кланялся до самой земли. От людей сотника не жди благодарности.",
           send=["groom","graves"],observer=["groom",3],standing=["court",-2])
    add("plan","Звон шпор","Казаки увели конюха. Кобыла осталась сама у кузни, и никто не смеет её тронуть.",
        when=dict(after=34,requires=["hiding"],unless=["saved_groom"]),send=["groom",""],flags=["arrest"])
    add("plan","Туман над рекой","Река вздулась. Перевозчик теперь живёт в шинке, где продаёт последние фонари.",
        when=dict(after=13,requires=["flood"]),send=["boat","inn"],flags=["wet"],market=["lamp",2])
    add("plan","Бочка воды","Ночью крыша над шинком занялась. Сбегай к колодцу на торгу, пока не прогорела балка.",
        when=dict(after=13,requires=["fire_risk"]),flags=["fire_inn"],market=["bread",2])
    new("market","bucket","Принести воды к шинку",
        "Полведра расплескал, но балку сбил. На бровях до утра держалась белая сажа.","quenched",
        requires=["fire_inn"],unless=["ashes"],rep=2)
    script("bucket","Миска для спасителя","Катря поставила для тебя полную миску. Под ней монета на счастье.",
           observer=["innkeeper",3],standing=["fair",2],market=["bread",-2])
    add("plan","Угольки","Катря теперь кормит людей прямо под небом. Последний хлеб пригорел до самой корки.",
        when=dict(after=31,requires=["fire_inn"],unless=["quenched"]),flags=["ashes"],supply=["innkeeper","bread",-4],
        threat=2)
    add("plan","Казаки на торгу","Солдаты выгребли гвозди у кузнеца. Когда поедут со двора, прибьют саван к мосту.",
        when=dict(after=13,requires=["raid"]),flags=["levy"],supply=["smith","nails",-2],market=["nails",2])
    add("plan","С чужого двора","Старьёвщик занёс в шинок свёрток с маком. За второй стол платит торговка.",
        when=dict(after=27),transfer=["tinker","innkeeper","poppy"])
    add("plan","На ночлег","Ясь позвал швею к парому. Кому-то понадобилось зашить парус до рассвета.",
        send=["mary","ford"],when=dict(after=45,requires=["wet"]))
    # Decisions, not scheduled outcomes. Positive scores compete at the same
    # hour. The next round sees the actual state of stores and allegiances.
    def intent(actor, title, text, score, when, **effects):
        add("intent", title, text, intent=dict(actor=actor, **score), when=when, **effects)
    order=dict(after=9, requires=["oath"],unless=["smith_chose"])
    intent("smith","Левко прячет родню",
           "Левко замуровал задний вход в шинок. Там переждут обыск бабы с детьми. За работу взял хлеб. У стражи на него теперь зуб.",
           dict(priority=2,trust=4,loyalties={"kin":2,"fair":1,"court":-2}),order,
           flags=["smith_chose","protected"], standing=["court",-1],observer=["mary",2],
           supply=["innkeeper","bread",-2],market=["nails",1])
    intent("smith","Ключи для сотника",
           "Кузнец отдал страже связку ключей от погребов. Там ничего не нашли, зато Левко освободили от подати.",
           dict(priority=5,loyalties={"court":1}),order,
           flags=["smith_chose","obeyed"],standing=["court",1],observer=["mary",-1],
           supply=["smith","nails",1],market=["nails",-1])
    bread=dict(after=10,requires=["smith_chose"],unless=["mary_chose"])
    intent("mary","Мария несёт муку",
           "Мария распустила свадебную рубаху на мешки, занесла муку в шинок. Катря поставила хлеб и для бедняков.",
           dict(priority=1,shortage=["innkeeper","bread",5,3],trust=1,loyalties={"kin":2}),bread,
           flags=["mary_chose","flour"], standing=["kin",1],observer=["innkeeper",1],
           supply=["innkeeper","bread",3],market=["bread",-1])
    intent("mary","Люди с ключами",
           "Вместо того чтобы идти на торг, швея зашила ключи в подол. Завтра на площади станут искать вора.",
           dict(priority=5),bread,flags=["mary_chose","theft"],observer=["lord",-1],standing=["court",-1])
    stall=dict(after=11,requires=["mary_chose"],unless=["deal_made"])
    intent("tinker","Мак за гроши",
           "Ясь поставил за прилавок дочку, а сам подался в шинок. Катря выменяла у него мак за вчерашнюю лепёшку.",
           dict(priority=3,trust=1,loyalties={"fair":2,"kin":1}),stall,flags=["deal_made"],
           market=["poppy",-1],transfer=["tinker","innkeeper","poppy"])
    intent("tinker","Долг за свечи",
           "Старьёвщик выкупил огарки с паперти и втрое поднял цену. Одарке пришлось распустить последнюю косу воска.",
           dict(priority=4,shortage=["trader","wax",6,1]),stall,flags=["deal_made"],
           supply=["trader","wax",-2],market=["wax",1])
    new("mary","keys","Попросить связку ключей","«Пропадут, с тебя спрошу». Мария надрезала подол. Самый маленький ключ пахнет сливой.",
        "key",requires=["theft"],unless=["key"],rep=-1)
    new("inn","thanks","Поблагодарить Марию","В тёплой горбушке ты нашёл крошечный медный крест. За столом надо потесниться.",
        "fed",requires=["flour"],gain={"bread":1},hp=2)
    config["notes"] += [
        dict(title="Связка в подоле",text="Швея унесла панские ключи. Найди Марию, прежде чем ломать ставни панночки.",
             when=dict(requires=["theft"],unless=["key"])),
        dict(title="Угощение для бедных",text="Благодаря Марии в шинке у Катри есть свежий хлеб. Приходи отведать.",
             when=dict(requires=["flour"],unless=["fed"])),
    ]
    # Chance events have a quiet weight of 100 and a per-event cooldown.
    add("chance","Кошель на виду","Кто-то идёт следом и побрякивает медяками в ладони. Припрячь деньги или обмани его у крыльца.",
        weight=35,when=dict(min_gold=7,requires=["oath"]),flags=["pursuit"])
    new("yard","distract","Обмануть соглядатая",
        "Ты завернул черепок в тряпицу и выронил под крыльцом. Соглядатай счастлив и больше не ходит следом.",
        "lost_tail",requires=["pursuit"],unless=["paid_tail"],xp=1)
    add("chance","Плата за тишину","Соглядатай шепчет что-то за дверью. Хлеб в округе подорожал. О твоём кошеле знают все.",
        weight=20,when=dict(night=True,requires=["pursuit"],unless=["lost_tail"]),flags=["paid_tail"],market=["bread",1])
    add("chance","Сухая трава","У ног лежит свёрток с травой. У повитухи есть ещё настойка. Сегодня она просит за неё меньше.",
        weight=85,when=dict(low_hp=6),supply=["nurse","herb",1],market=["herb",-1])
    add("chance","Груз свечей","На ярмарку привезли свечи в ящиках из-под пороха. Фитили на удивление длинные.",
        weight=6,cooldown=18,limit=3,supply=["trader","wax",2],market=["wax",-1])
    add("chance","Новая цена","Нищие подобрали растоптанный хлеб. В шинке, говорят, снова пустеет закром.",
        weight=15,when=dict(min_threat=55),supply=["innkeeper","bread",-1],market=["bread",1],cooldown=24,limit=2)
    add("chance","Кто идёт по воде","На Днепре ночью пахнет сухой пылью. Пан сотник приказал перенести караул к парому.",
        weight=22,when=dict(night=True,requires=["hunted"]),send=["lord","ford"],flags=["curfew"])
    add("plan","У заставы","Сотник вернулся. Капли воды скатываются с его кафтана вверх, прямо под шапку.",
        when=dict(after=43,requires=["curfew"]),send=["lord","yard"])
    for key,title,text,requires,unless in [
        ("watch","Тень конюха","На кузне прячется конюх. Помоги ему до четырёх пополудни на второй день.",["hiding"],["saved_groom","arrest"]),
        ("water","Спасти шинок","Крыша занялась. На торговых рядах найди колодец до часу дня на второй день.",["fire_inn"],["quenched","ashes"]),
        ("pursuit","Чужая тень","За тобой следят. Вернись во двор и подбрось пустышку под крыльцо, пока тебя не выдали.",["pursuit"],["lost_tail","paid_tail"]),
        ("flood","Переправа","Большая вода унесла лодку, за фонарями теперь иди к Даниле в шинок.",["wet"],[]),
        ("ward","Долг приходу","Приход готов помочь с перепиской чёрного листка в дьячковской.",["sheet"],["copy"]),
    ]:
        cond=dict(requires=requires,unless=unless)
        if key=="ward": cond.update(influence=["church",1])
        config["notes"].append(dict(title=title,text=text,when=cond))
    # Passive voices. Once rolled on actual entry, rereading a clue cannot
    # advance the generator. Success opens a new way through the second vigil.
    add("voice","Знаки на лбу","Безмолвные губы сотника шевелятся. Он считает не деньги, а тебя и двух конвойных.",
        voice=dict(name="Подозрение",skill=1,dc=9,miss="Деньги как деньги. Сотник, наверно, сам боится считать ночью."),
        when=dict(requires=["oath"],room="yard"),flags=["noticed"])
    add("voice","Не все уснули","Твои пятки чувствуют удары из-под пола. Под левой доской зарыто железо.",
        voice=dict(name="Солдатская память",skill=0,dc=9),when=dict(room="church",requires=["first"]),flags=["iron"])
    new("church","dig_floor","Вытащить скобу из пола",
        "Длинная скоба рассыпалась у тебя в руках на три крепких гвоздя. Их хватит на гроб.",
        "excavated",requires=["iron"],unless=["second"],gain={"nails":1})
    add("voice","Внутренний клирос","Как просто было бы спеть панночке колыбельную, если бы кто сказал, как звала её мать.",
        voice=dict(name="Богословие",skill=2,dc=10),when=dict(room="tower",after=2),flags=["rite"])
    new("lord","press","Зачем нас трое?",
        "«Первые двое должны держать третьего». Он не дал тебе спросить, кто же должен держать первых двух.",
        "intimidated",requires=["noticed"],gain={"gold":1})
    # A stranger came on the eve of the burial. What he did to the church
    # changes who moves, which clue breaks the seal and what the village loses.
    for flag, condition, situation, errand, where, name, ending, reward, effect in [
        ("pilgrim","Странник с котомкой","Старик на паперти стерег свечу, пока не выгорели пальцы. Велел на торгу отыскать его ладанку.",
         "Торговые ряды. Поищи ладанку у лавки.", "market", "Смести сор под прилавком",
         "Ладанка пахнет мёдом. На обороте выцарапано имя Хомы, а внутри целая горсть гвоздей.", {"nails":1}, -2),
        ("rebel","Чужой мундир","У алтаря спал беглый казак. Наутро взломали ризницу, а в саду, говорят, зарыли серебро.",
         "Сливовый сад. Взгляни под корни.", "orchard", "Приподнять корень сливы",
         "Серебро взял ты. В ризницу отнёс разрезанный кисет с крестом, и по нему-то сторож опознал вора.", {"gold":5}, 2),
        ("penitent","Семь поклонов","В церкви человек бил поклоны прямо в камень. Дьяк мимо прошёл без единого слова. У ворот звякнул ключ.",
         "Двор сотника. Помоги кающемуся отворить ворота.", "yard", "Повернуть ключ в воротах",
         "За воротами сидел отец дьяка. «Разве я такому его учил?» Он показал тебе короткую молитву.", {"wax":2}, -4),
    ]:
        add("plan", condition, situation, when=dict(after=2,requires=[flag],room="church"),
            flags=["stranger"], observer=["clerk",-1 if flag=="rebel" else 1])
        config["notes"].append(dict(title=condition,text=errand,when=dict(requires=[flag,"stranger"],unless=["relic","gone"])))
        new(where, "relic_"+flag, name, ending,"relic",requires=[flag,"stranger"],unless=["gone"],gain=reward,
            threat=effect,hint="Дело незнакомца · до второй ночи",xp=1)
    add("plan","За порогом","Кто-то вымыл пол в церкви. До самой ограды земля сухая, а на ступеньках глубокие лужи.",
        when=dict(after=36,requires=["stranger"],unless=["relic"]),flags=["gone"],market=["wax",1])
    return config
