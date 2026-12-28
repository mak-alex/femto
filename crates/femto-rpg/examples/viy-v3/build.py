"""Build 'Viy: The Black Book'. All runtime rules are FQST data, no Python in-game."""
import argparse
import json
import shutil
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from village import village

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "viy-mud"
FILENAME = "Вий — Чёрная книга"
# Secret, suspect, patron's opening, evidence, testimony, correct ending,
# destination to collect the final corroboration, and its contents.
MYSTERIES = [
    ("oathbound", "сотника",
     "Во дворе стоят три колыбели. В каждой вместо ребёнка лежит сабля. Сотник велит закопать их прежде, чем приедет какая-то женщина.",
     "Красная печать с тремя утками. Под ней обет отдать за жизнь в походе первого ребёнка, что родится в доме.",
     "«В ту ночь с войска вернулся один. Ещё в пыли стоял у люльки и вымаливал у Господа мальчика. А родилась Соломия».",
     "На заре с сотника сняли пояс. В нём тихонько заплакал младенец. Панночку обмывали во второй раз, и никто уже её не боялся.",
     "stable", "На изнанке седла подкова из колыбельных гвоздей. Рядом имя владельца. Ты вписываешь его под обетом."),
    ("scripture", "дьяка",
     "На крыльце панской усадьбы босой мальчик читает азбуку справа налево. Всем тут дают грамоту, если только не умеешь забывать.",
     "У букв длинные хвосты, как у церковных мышей. Имена выскоблены и вписаны наново, в обратном порядке. На полях счёт за помин.",
     "«Я через щёлочку видел, как он обмакивал перо в лампаду. Поутру в церкви за одного покойника три раза взяли деньги».",
     "Из чернильницы Фомы выбираются на свет люди. Им тесно в дверях. Ты всю ночь держишь створку, пока не выходит последний.",
     "study", "Перо дьяка раздвоено у самого конца. Одной стороной крестит, другой зачёркивает. Рука одна."),
    ("passage", "перевозчика",
     "С перил во дворе свисают мокрые сети. Телега вся в ракушках, хотя до реки целая верста. Из-под ворот всё прибывает вода.",
     "Посреди листка прорезь для монеты. Ниже ряд зарубок. По две на каждого покойника. Туда и обратно.",
     "«Не прошёл он по воде, как клялся. Я держал фонарь, пока он отталкивал лодку. На дне люди лежали, руками за борта держались».",
     "Паромщик молча забирает у тебя весло. Уходит последний паром, и на том берегу долго ещё белеют рубахи.",
     "ford", "Под причалом закопано весло Данилы. На нём тот же счёт, что на листке, а в рукояти зажат девичий пятак."),
]
CACHES = [
    ("stable", "Конюшня", "кобыла кашляет бумагой", "Поднять войлок", "Из седла на сено высыпались сухие лепестки и клочок бумаги."),
    ("study", "Дьячковская", "червь точит переплёт", "Ощупать корешок", "Между кожей и деревом нашлось местечко для чужой исповеди."),
    ("graves", "Погост", "петух поёт под землёй", "Разрыть свежий холмик", "Хоронили тут шкатулку. Приоткрылась крохотная крышечка, а внутри бумажный саван."),
]
WITNESSES = [
    ("smith", "Левко", "Кузня", "Внизу листка чёрный отпечаток большого пальца. От него пахнет горном."),
    ("trader", "Одарка", "Торговые ряды", "В уголок завёрнуто зёрнышко ладана. Такими Одарка сдачу даёт."),
    ("innkeeper", "Катря", "Шинок", "На полях пятно от кружки и цифра семь. В шинке у Катри проставляют такой счёт."),
]


def action(key, label, text, *flags, **extra):
    fx = {"text": text, "flags": list(flags)}
    for k in ("gain", "xp", "rep", "hp", "threat", "ending"):
        if k in extra:
            fx[k] = extra.pop(k)
    return dict(id=key, label=label, success=fx, **extra)


def note(title, text, *requires, objective=False, unless=()):
    return dict(title=title, text=text, objective=objective, when=dict(requires=list(requires), unless=list(unless)))


def campaign():
    book = json.loads((BASE / "Вий — Три ночи.json").read_text(encoding="utf8"))
    book.update(format=3, revision=1, id="viy-black-book", title="Вий. Чёрная книга",
                blurb="Три ночи у гроба. Ветер листает чёрную книгу. На этот раз ты сам решишь, чьё имя читать.")
    w = book["world"]
    rooms = {r["id"]: r for r in w["rooms"]}
    people = {r["id"]: r for r in w["npcs"]}
    scripts = {a["id"]: a for row in w["rooms"] + w["npcs"] for a in row.get("actions", [])}
    w["tactics"] = json.loads((HERE / "tactics.json").read_text(encoding="utf8"))
    c = w["living"] = village(rooms, people, action)
    decks, rules, notes = c["decks"], c["rules"], c["notes"]
    decks[:0] = [
        [dict(flags=[t[0]]) for t in MYSTERIES],
        [dict(flags=["cache_" + t[0]]) for t in CACHES],
        [dict(flags=["saw_" + t[0]]) for t in WITNESSES],
    ]
    leads = [note("Спросить о панночке", "Во дворе сотника выслушай хозяина. За каждым его словом следи, а за руками вдвое.", objective=True, unless=["oath"])]
    journal = []
    scripts["oath"]["success"]["text"] = "«Три ночи, философ. С шести вечера до полуночи». Вместе с тремя монетами ты получаешь чёрную книгу. Первый лист вырван."
    w["events"][0]["text"] = "У ворот тебя ждёт сотник. Внизу, в записной книжке, остаются твои догадки."
    for loc, title, sign, label, find in CACHES:
        flag = "cache_" + loc
        rooms["yard"]["variants"].insert(0, dict(requires=[flag, "oath"],
            text=f"Под ногтями у тебя чернила. На ладони проступило мелко, будто писал муравей, «{title}». А следом — {sign}."))
        rooms[loc].setdefault("actions", []).insert(0, action("find_" + loc, label,
            find + " В книжке появилась запись.", "sheet", requires=["oath", flag],
            unless=["sheet", "moved"], hint="Вырванный лист · чёрная книга", xp=1))
        leads.append(note(title, f"Сыщи место, где {sign}. Туда унесли листок из чёрной книги. На месте выбери «{label}».",
                          "oath", flag, objective=True, unless=["sheet", "moved"]))
    # A real theft. The original search action disappears, and there is a
    # permanent note pointing to a physically different stop.
    leads.append(note("Полынь у притолоки", "Вор принёс листок к повитухе. В хате загляни под жернов. Из церкви иди через погост.",
                      "moved", objective=True, unless=["sheet"]))
    rooms["hut"]["actions"].insert(0, action("recover", "Заглянуть под жернов",
        "В темноте что-то укусило за палец. Ты выдернул листок, а следом потащился длинный чёрный волос.",
        "sheet", requires=["moved"], unless=["sheet"], xp=1))
    # No more waiting three nights in an empty room. The second vigil needs
    # a deposition. It can also be recovered from the dead or a missing witness.
    for key in ("chalk", "latin"):
        scripts[key]["requires"].append("sheet")
        scripts[key]["locked"] = "Сыщи листок · Записная книжка"
    for key in ("nail", "brace", "dodge", "poppy"):
        scripts[key]["requires"].append("deposition")
    leads.append(note("Первая ночь", "С 18 до полуночи обведи гроб мелом в старой церкви. Можно рискнуть и прочесть латынь.",
                      "sheet", objective=True, unless=["first"]))
    for idx, (actor, name, title, clue) in enumerate(WITNESSES):
        flag = "saw_" + actor
        dest = people[actor]["route"][0]
        journal.append(note("Чей след на листке", clue, "sheet", flag))
        leads.append(note(f"{title} · {name}", f"{clue} Покажи листок или помоги свидетелю с делами.",
                          "first",flag, objective=True, unless=["deposition","fled","refused"]))
        r = people[actor]["actions"]
        # An action on one NPC, independently authored by concerns. Favour
        # transforms a dangerous interrogation into reliable testimony.
        reliable = "listen_" + actor
        c["gates"][reliable] = dict(trust=[actor,1])
        r[:0] = [
            action(reliable, "Попросить об одолжении", "Вы садитесь плечом к плечу. Рассказ короткий, а свечка успела вся выгореть. Прочти показания в книжке.",
                   "deposition", requires=[flag, "first"], unless=["deposition","refused"], xp=1, hint="Вам доверяют · без риска"),
            action("interview_" + actor, "Показать чёрный листок", "«Только запиши как есть». Человек говорит, а по листку сама бежит строка. Загляни в книжку.",
                   "deposition", requires=[flag,"first"], unless=["deposition","refused"], xp=2, skill=(2,1,0)[idx], dc=10,
                   failure=dict(text="Дверь задвинули на засов. Под порогом болтается чей-то медный крестик. На погосте отыщется такой же.",flags=["refused"])),
        ]
        rules.append(dict(on="failure", action="interview_"+actor, observer=[actor,-2], title="Сорванный разговор",
                          text=f"{name} теперь переходит на другую сторону улицы при виде тебя."))
        rules.append(dict(on="chance", weight=6, when=dict(after=21,requires=[flag,"first"],unless=["deposition","fled","refused"]),
                          title="Пустой дом", text=f"{name}. На двери нацарапано одно имя. Дальше ведут следы на погост.",
                          flags=["fled"],send=[actor,""]))
        rules.append(dict(on="voice",title="Тёплый след",voice=dict(name="Чутьё",skill=1,dc=10),
                          when=dict(room=dest,requires=["first",flag],unless=["deposition","fled","refused"]), observer=[actor,1],
                          text=f"{name}. Не спеши с расспросами. Ты взял человека за руку, а он впервые за сутки уснул."))
    for f in ("fled","refused"):
        leads.append(note("Погост · крестик", "На погосте ищи медный крестик. Земля бережёт даже те слова, которых живые не посмели сказать.",
                          f, objective=True, unless=["deposition"]))
        rooms["graves"]["actions"].insert(0, action("echo_"+f, "Приложить ухо к кресту",
            "Земля говорит чужим голосом. Чтобы расслышать, пришлось набить рот глиной. Запись осталась в книжке.",
            "deposition", requires=[f], unless=["deposition"], threat=2, xp=1))
    leads.append(note("Вторая ночь", "После шести вечера удержи гроб. Найди гвозди у кузнеца или подставь плечо, потеряв четыре очка здоровья.",
                      "deposition", objective=True, unless=["second"]))
    verdicts = []
    for case, whom, opening, evidence, deposition, ending, proof_site, proof in MYSTERIES:
        rooms["yard"]["variants"].append(dict(requires=[case],text=opening))
        journal += [note("Клочок бумаги", evidence, "sheet",case),note("Показания",deposition,"deposition",case)]
        title=rooms[proof_site]["title"]
        leads.append(note(f"Проверить · {title}", f"{title}. Проверь показания. Прочти запись в книжке и назови виновного на третьей страже в церкви.",
                          "second",case,objective=True,unless=["checked"]))
        rooms[proof_site].setdefault("actions",[]).insert(0, action("test_"+case,"Проверить показания",proof,
            "checked",requires=["deposition",case],xp=2))
        journal.append(note("Последняя улика",proof,"checked",case))
        for suspect, name, *_ in MYSTERIES:
            verdicts.append(action("say_"+case+"_"+suspect,"Назвать "+name, "«Читай, философ!» Ты выговариваешь имя по слогам.", "finished",
                                  requires=["second",case], vigil=True, ending="expose_"+case if case==suspect else "scapegoat",
                                  hint="Третья ночь · назови виновного"))
        w["endings"].append(dict(id="expose_"+case,title="Свидетельство",text=ending,art="church"))
    w["endings"].append(dict(id="scapegoat", title="Чужая вина", art="vigil",
        text="Слово сказано. Под окном уже вяжут невинного. «Ещё разок», — просит Вий. Ты повторяешь имя и с ужасом узнаёшь свой голос у него во рту."))
    leads.append(note("Суд у гроба","С 18 до полуночи в старой церкви назови того, кто вписал панночку в чёрную книгу. Или заверши службу иначе.","second",objective=True))
    notes[:0]=leads+journal
    rooms["church"]["actions"][:0]=verdicts
    # No second clapper after a peaceful resolution or substitution.
    scripts["sneak"]["success"]["flags"]=["stolen_tongue"]
    scripts["tie"]["unless"].append("stolen_tongue")
    c["pacify"]={"rattle":"forgiven"}
    # Specific states precede both the mysterious opening and the usual clue.
    rooms["yard"]["variants"][:0] = [
        dict(requires=["second"], text="Всё село проснулось и смотрит на дорогу к церкви. Кого поведут судить? Из-за ворот тянет горячим хлебом."),
        dict(requires=["first"], text="Ночью за гробом тянулась тень. Она дотянулась до крыльца. В доме теперь на одну ступеньку больше."),
        dict(requires=["sheet"], text="Теперь ты ходишь, придерживая за пазухой бумажку, а она тёплая, будто запелёнутый воробей."),
        dict(requires=["moved"], text="На пыли под воротами — следы. Сторож говорит, конюх ходил к повитухе, да всё прятал руку за пазуху."),
    ]
    w["quests"][:3] = [
        dict(id="missing_sheet", title="Лист из чёрной книги", text="Погляди на ладонь во дворе и открой записную книжку. Найди лист до первой стражи. Если опоздал, ищи след вора.",start="oath",done="sheet"),
        dict(id="night_one", title="Первая ночь",text="С листком в руке обведи гроб мелом или прочти молитву по-латыни. Стража начинается в шесть вечера.",start="sheet",done="first"),
        dict(id="testify", title="Свидетель",text="Проверь зацепку в записной книжке. Покажи листок свидетелю или помоги ему с делами. Пропавших ищи на погосте.",start="first",done="deposition"),
        dict(id="flying", title="Летучий гроб", text="Удержи гроб на второй страже. Можно найти гвозди, пустить в ход мак или подставить плечо.",start="deposition",done="second"),
        dict(id="night_three",title="Суд у гроба",text="Сопоставь листок с показаниями. На третьей страже тебя спросят, кто вписал панночку в чёрную книгу.",start="second",done="finished"),
    ]
    book["translations"] = {lang: json.loads((HERE / f"{lang}.json").read_text(encoding="utf8")) for lang in ("en","kk")}
    return book


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination",type=Path)
    parser.add_argument("--json",type=Path,help="also save the expanded source and art for the world editor")
    args=parser.parse_args()
    if args.destination.suffix.lower() != ".fquest" or (args.json and args.json.suffix.lower() != ".json"):
        parser.error("Use .fquest for the package, .json for the source")
    with TemporaryDirectory() as tmp:
        src=args.json or Path(tmp)/"world.json"
        src.parent.mkdir(parents=True, exist_ok=True)
        src.write_text(json.dumps(campaign(),ensure_ascii=False,indent=2)+"\n",encoding="utf8")
        shutil.copytree(BASE/"art",src.parent/"art",dirs_exist_ok=True)
        subprocess.run([sys.executable,HERE.parents[1]/"pack.py",src,args.destination],check=True)


if __name__=="__main__":
    main()
