//! Each line has the same identity in all three languages. Changing the
//! reader language never changes a branch or the saved action index.
use super::{Choice, GRAVE, Game, MILL, Panel, ResultText, Scene, WELL};
pub(super) type Text = [&'static str; 3];

impl Game {
    pub(super) fn title(&self) -> Text {
        use Scene::*;
        match self.panel {
            Panel::Cover => ["The Third Toll", "Третий звон", "Үшінші қоңырау"],
            Panel::Guide => ["How to play", "Как играть", "Ойын ережесі"],
            Panel::Confirm => ["Start again?", "Начать заново?", "Қайта бастау"],
            Panel::Play => match self.scene {
                Unopened | Yard => ["The village", "Деревня", "Ауыл"],
                Mill => ["The mill", "Мельница", "Диірмен"],
                Well => ["The well", "Колодец", "Құдық"],
                Grave => ["The grave", "Могила", "Қабір"],
                Chapel => ["The chapel", "Часовня", "Шағын шіркеу"],
                Shade => ["The shadow", "Тень", "Көлеңке"],
                Viy => ["Viy stirs", "Вий встаёт", "Вий оянды"],
                Tower => ["Bell tower", "Колокольня", "Қоңырау мұнарасы"],
                Dawn => ["Dawn", "Рассвет", "Таң"],
                Freed => ["Two voices", "Два голоса", "Қос дауыс"],
                Keeper => ["The keeper", "Звонарь", "Шырақшы"],
                Lost => ["The gaze", "Взгляд", "Вийдің көзі"],
                Fled => ["The road", "Дорога", "Жол"],
            },
        }
    }

    pub(super) fn passage(&self) -> Text {
        use Scene::*;
        match self.panel {
            Panel::Cover => [
                "Two bells have sounded under the earth. At the third, Viy will open his eyes. Can you make the village bell ring first?",
                "Дважды ударил колокол под землёй. С третьим звоном Вий откроет глаза. Успеете ли вы раньше ударить в деревенский колокол?",
                "Жер астынан екі рет қоңырау соғылды. Үшінші ретте Вий көзін ашады. Ауыл қоңырауын одан бұрын соғып үлгересіз бе?",
            ],
            Panel::Guide => [
                "Search the village, then enter the chapel. A roll of 3 or more lands a blow. A miss costs one life, two for a lunge. Back pauses the story.",
                "Обыщите деревню и идите в часовню. Удар проходит при броске от 3. Промах отнимает одну жизнь, при выпаде две. Назад ставит игру на паузу.",
                "Ауылды аралап, шіркеуге барыңыз. Текшеде 3 не одан көп түссе, соққы тиеді. Мүлт кетсеңіз бір, қатты ұрсаңыз екі жан кетеді. Артқа ойынды тоқтатады.",
            ],
            Panel::Confirm => [
                "Starting a new story will replace your current journey and all the items you carry.",
                "Новая игра заменит нынешнее путешествие. Все найденные вещи останутся в старой истории.",
                "Жаңа ойын бастасаңыз, осы сапарыңыз бен жинаған заттарыңыз өшеді.",
            ],
            Panel::Play => match self.scene {
                Unopened | Yard => [
                    "You are the bell ringer. The tower door is inside the chapel. A lamp still burns in the mill. Someone is singing down the well.",
                    "Вы звонарь. Дверь на колокольню внутри часовни. На мельнице ещё горит свет. Из колодца доносится женское пение.",
                    "Сіз қоңырау соғасыз. Мұнараға шіркеу арқылы кіресіз. Диірменде әлі шам жанып тұр. Құдықтан әйелдің әні естіледі.",
                ],
                Mill if self.flags & MILL != 0 => [
                    "The mill wheel has stopped. The miller is gone. A fine dusting of flour marks her steps across the river.",
                    "Колесо встало. Мельничиха ушла. На воде белеют следы её босых ног, припорошённых мукой.",
                    "Диірмен тоқтапты. Диірменші әйел кетіп қалған. Судың бетінде ұн жұққан жалаң аяқтың ізі ағарады.",
                ],
                Mill => [
                    "“My sister sang that song,” says the miller. “Time for one question. Ask her name or take salt to burn a shadow.”",
                    "«Эту песню пела моя сестра, — шепчет мельничиха. — Времени в обрез. Сказать её имя или дать соли против нечисти?»",
                    "«Бұл әнді сіңлім айтушы еді, — дейді диірменші. — Уақыт аз. Атын айтайын ба, әлде жынға қарсы тұз берейін бе?»",
                ],
                Well if self.flags & WELL != 0 => [
                    "The water lies still. Only your own face looks up at you.",
                    "Вода успокоилась. В глубине осталось только ваше отражение.",
                    "Су тынған. Түбінен өз бейнеңіз ғана көрінеді.",
                ],
                Well => [
                    "A silver mirror glints in the bucket. It can turn a gaze against its owner. The rope is frayed. On a 1 or 2, you fall and lose one life.",
                    "В ведре блестит зеркальце. Оно обратит взгляд врага против него. Верёвка гнилая. На 1 или 2 сорвётесь и потеряете одну жизнь.",
                    "Шелекте күміс айна жатыр. Ол жаудың көзін өзіне бұрады. Арқан шіріген. 1 не 2 түссе, құлап, бір жаныңызды жоғалтасыз.",
                ],
                Grave if self.flags & GRAVE != 0 => [
                    "Only a pale outline remains on the stone. The grass around it is warm.",
                    "На камне остался светлый контур. Вокруг тёплая трава.",
                    "Таста ақшыл із ғана қалды. Маңындағы шөп жылы екен.",
                ],
                Grave => [
                    "A stick of white chalk rests on a nameless stone. A circle drawn with it will stop the first blow against you.",
                    "На безымянной плите лежит белый мел. Очерченный им круг защитит вас от первого удара.",
                    "Аты жазылмаған тастың үстінде ақ бор жатыр. Онымен сызған шеңбер алғашқы соққыдан қорғайды.",
                ],
                Chapel => [
                    "A woman in white points up the stairs. “Ring for the living. Remember the dead.” Her shadow stays behind to bar your way.",
                    "Девушка в белом указывает на лестницу. «Звони по живым. Помни мёртвых». Её тень остаётся у ступеней и преграждает путь.",
                    "Ақ киімді қыз баспалдақты нұсқады. «Тірілер үшін қоңырау соқ. Өлгендерді ұмытпа». Оның көлеңкесі жолыңызды бөгеді.",
                ],
                Shade => [
                    "The shadow draws a sickle. A bell rope hangs just beyond its reach. Drive it off before the floor gives way.",
                    "Тень заносит серп. За её плечом качается верёвка колокола. Пробейтесь к ней, пока под ногами не провалился пол.",
                    "Көлеңке орағын көтерді. Артында қоңыраудың арқаны тербеледі. Еден опырылмай тұрғанда жол ашыңыз.",
                ],
                Viy => [
                    "The shadow splits. Viy rises through the boards. “Lift my eyelids!” Fingers of earth climb his face. Strike before he sees you.",
                    "Тень распалась. Из-под досок встаёт Вий. «Поднимите мне веки!» По его лицу ползут земляные пальцы. Бейте, пока он не прозрел.",
                    "Көлеңке ыдырап, еденнен Вий көтерілді. «Қабағымды көтеріңдер!» Бетімен топырақ саусақтар өрмелеп келеді. Сізді көрмей тұрғанда ұрыңыз.",
                ],
                Tower => [
                    "The boards close over Viy. The girl holds out the bell rope. “One toll for the village. Who will ring for me?”",
                    "Доски сомкнулись над Вием. Девушка протягивает верёвку. «Один удар за деревню. А кто позвонит по мне?»",
                    "Вийдің үстінен еден жабылды. Қыз арқанды созды. «Бір рет ауыл үшін соқ. Ал мен үшін кім соғады?»",
                ],
                Dawn => [
                    "You ring. The village wakes. Every spring a voice sings from the well, still waiting to hear its name.",
                    "Вы ударили в колокол. Деревня проснулась. Каждую весну из колодца слышна песня. Кто-то всё ещё ждёт своего имени.",
                    "Қоңырау соқтыңыз. Ауыл оянды. Әр көктемде құдықтан ән естіледі. Біреу әлі өз атын күтеді.",
                ],
                Freed => [
                    "“Maria!” Her name rings with the bell. Two sisters walk home over the water, singing together. The well goes quiet.",
                    "«Мария!» Имя звучит вместе с колоколом. По воде идут домой две сестры. Теперь они поют вместе. Колодец стих.",
                    "«Мария!» Қоңыраумен бірге қыздың аты жаңғырды. Апалы-сіңлілі екеуі су бетімен әндетіп үйге қайтты. Құдық тынды.",
                ],
                Keeper => [
                    "You take her place. The girl runs to the mill. When the earth stirs each night, a lone bell answers from your tower.",
                    "Вы заняли её место. Девушка бежит к мельнице. Каждую ночь, когда шевелится земля, с вашей башни ей отвечает колокол.",
                    "Қыздың орнына қалдыңыз. Ол диірменге жүгірді. Әр түн сайын жер қозғалғанда мұнараңыздан қоңырау үні естіледі.",
                ],
                Lost => [
                    "The bell rope slips from your hands. An eye opens in the floor. From now on your shadow walks alone.",
                    "Верёвка выскользнула из рук. В полу открылся глаз. С этой ночи ваша тень ходит одна.",
                    "Арқан қолыңыздан сусып кетті. Еденнен бір көз ашылды. Енді көлеңкеңіз жалғыз жүреді.",
                ],
                Fled => [
                    "You cross the bridge as the third toll sounds. The village vanishes. In every town you visit, one door leads back to that chapel.",
                    "За мостом вас нагнал третий звон. Деревня исчезла. С тех пор в каждом городе одна дверь ведёт в ту часовню.",
                    "Көпірден өткенде үшінші қоңырау соғылды. Ауыл жоғалды. Содан бері әр қаладағы бір есік сол шіркеуге апарады.",
                ],
            },
        }
    }
}

impl Choice {
    pub(super) fn label(self) -> Text {
        use Choice::*;
        match self {
            Continue => ["Continue", "Продолжить", "Жалғастыру"],
            Start => ["New game", "Новая игра", "Жаңа ойын"],
            Guide => ["How to play", "Как играть", "Ойын ережесі"],
            Exit => ["Exit game", "Выйти из игры", "Ойыннан шығу"],
            Cancel => ["Keep this story", "Оставить эту игру", "Осы ойынды сақтау"],
            Replace => ["Start over", "Начать заново", "Қайта бастау"],
            Back => ["Back", "Назад", "Артқа"],
            Mill => ["Visit the miller", "Зайти на мельницу", "Диірменге бару"],
            Well => ["Look in the well", "Заглянуть в колодец", "Құдыққа қарау"],
            Grave => ["Read the headstone", "Осмотреть могилу", "Қабірді қарау"],
            Chapel => ["Enter the chapel", "Войти в часовню", "Шіркеуге кіру"],
            Flee => ["Flee across the bridge", "Бежать за мост", "Көпірден қашу"],
            Ask => [
                "Ask her sister’s name",
                "Спросить имя сестры",
                "Сіңлісінің атын сұрау",
            ],
            Salt => ["Take the salt", "Взять соль", "Тұзды алу"],
            Mirror => [
                "Pull up the bucket · 3+",
                "Достать ведро · 3+",
                "Шелекті тарту · 3+",
            ],
            Chalk => ["Take the chalk", "Взять мел", "Борды алу"],
            Return => ["Back to the village", "Вернуться в деревню", "Ауылға қайту"],
            Fight => ["Face the shadow", "Сразиться с тенью", "Көлеңкемен шайқасу"],
            Strike => [
                "Strike · 3+ / 2 damage",
                "Удар · 3+ / урон 2",
                "Соққы · 3+ / зақым 2",
            ],
            Lunge => [
                "Lunge · 5+ / 4 damage",
                "Выпад · 5+ / урон 4",
                "Қатты соққы · 5+ / зақым 4",
            ],
            Throw => [
                "Scatter salt · 3 damage",
                "Бросить соль · урон 3",
                "Тұз шашу · зақым 3",
            ],
            Reflect => [
                "Use mirror · 3 damage",
                "Зеркальце · урон 3",
                "Айна · зақым 3",
            ],
            Toll => ["Ring the bell", "Ударить в колокол", "Қоңырау соғу"],
            CallName => [
                "Call Maria and ring",
                "Позвать Марию и ударить",
                "Марияны шақырып соғу",
            ],
            Bargain => ["Take her place", "Занять её место", "Оның орнына қалу"],
            Cover => ["Back to the title", "К обложке", "Мұқабаға қайту"],
        }
    }
}

impl ResultText {
    pub(super) fn label(self) -> Text {
        use ResultText::*;
        match self {
            Quiet => ["", "", ""],
            Learned => [
                "“Maria. Call her at the bell.”",
                "«Мария. Позови её у колокола»",
                "«Мария. Мұнарада атын ата»",
            ],
            FoundSalt => [
                "Salt for a single blow",
                "Соли хватит на удар",
                "Тұз бір соққыға жетеді",
            ],
            FoundMirror => [
                "You caught the mirror",
                "Вы достали зеркальце",
                "Айнаны алдыңыз",
            ],
            FoundChalk => [
                "Chalk will block one hit",
                "Мел защитит от удара",
                "Бор бір соққыдан қорғайды",
            ],
            Hurt => [
                "The rope broke · -1 life",
                "Верёвка лопнула · -1 жизнь",
                "Арқан үзілді · -1 жан",
            ],
            Strike => ["Hit · 2 damage", "Удар · урон 2", "Соққы · зақым 2"],
            Heavy => [
                "Lunge · 4 damage",
                "Выпад · урон 4",
                "Қатты соққы · зақым 4",
            ],
            Salt => [
                "Salt burns · 3 damage",
                "Соль жжёт · урон 3",
                "Тұз күйдірді · зақым 3",
            ],
            Reflection => [
                "Reflected · 3 damage",
                "Отражение · урон 3",
                "Шағылыс · зақым 3",
            ],
            Blocked => [
                "The chalk circle held",
                "Меловой круг защитил",
                "Бор шеңбері қорғады",
            ],
            Wounded => ["Miss · -1 life", "Промах · -1 жизнь", "Мүлт кетті · -1 жан"],
            Stagger => ["Miss · -2 life", "Промах · -2 жизни", "Мүлт кетті · -2 жан"],
        }
    }
}
