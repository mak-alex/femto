"""Replay each ending using only player controls and reload the final save.

Contains spoilers. Run from the repository after building the play example.
"""
import subprocess
import sys
from pathlib import Path

from build import FILENAME, campaign

HERE = Path(__file__).resolve().parent
PLAY = Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/examples/play").resolve()
PACKAGE = (Path(sys.argv[2]) if len(sys.argv) > 2 else
           HERE.parents[1] / "tests" / "fixtures" / (FILENAME + ".fquest"))
ENDINGS = {row["id"] for row in campaign()["world"]["endings"]}


def route(ending, role, actions, seed=1):
    run = subprocess.run(
        [PLAY, PACKAGE, role, str(seed), *actions, ":reload"],
        text=True, encoding="utf-8", capture_output=True, timeout=30,
    )
    if run.returncode or f"] {ending} > :reload " not in run.stdout:
        last = [line for line in run.stdout.splitlines() if line.startswith("[")][-1:]
        print(f"{ending} · {run.stderr.strip()} · {last}", file=sys.stderr)
        return
    ENDINGS.remove(ending)
    print(f"{role:7}  {ending}")


def go(*rooms):
    return [arg for room in rooms for arg in (":travel", room)]


start = ["Выслушать"]
church = go("Старая ц")
dawn = ["Ждать до р"]
dusk = ["Ждать до с"]
night = dawn + dusk
sheet = church + go("Погост") + ["Разрыть"] + church
first = dusk + ["Обвести"]
smith = go("Двор", "Торгов", "Кузня") + ["Кузнец", "Помочь с", "Кузнец", "Попросить об"]
home = go("Торгов", "Двор", "Старая ц")
testimony = smith + home
second = ["Подставить"]
last = night + second + night
basic = start + sheet + first + testimony + last
route("expose_oathbound", "guard", basic + ["Назвать сотника"], 42)
route("expose_passage", "bursak", basic + ["Назвать перевозчика"], 11)
route("expose_scripture", "rider", basic + ["Назвать дьяка"])
route("scapegoat", "guard", basic + ["Назвать сотника"])
route("blessed", "bursak", basic + ["Зажмуриться"])
route("gaze", "guard", basic + ["Взглянуть"])
route("late", "guard", start + church + dusk + night * 3 + dawn)
route("grave", "bursak", start + church + go("Погост", "Склеп") +
      ["Пан из", "Бросить"] + ["Быстрый"] * 3)

horse = (start + go("Конюш", "Шинок", "Паром") + ["Пошарить"] +
         go("Шинок", "Конюш") + ["Подковать"] + go("Двор") + sheet + ["Обвести"])
route("flight", "rider", horse + go("Двор") + ["Выйти"])
route("ride", "rider", horse + testimony + last + ["Оседлать"])

mirror = (start + go("Торгов") + ["Одарка", "Чем спас", ":room", "Торговать", "Свеча"] +
          go("Двор", "Слив") + ["Подцепить"] + go("Горница") + ["Взять зерк"] +
          go("Слив", "Двор") + sheet)
route("reflection", "rider", mirror + ["Обвести"] + testimony + dusk + second + night + ["Повернуть"])

names = (start + go("Торгов", "Дьячк") + ["Открыть при", "Узнать рук"] + go("Колоко") +
         sheet + first + testimony + go("Погост") + ["Соскоблить"] + go("Хата") + ["Заглянуть за"] +
         go("Старая м") + [":1", "Заклинить", "Нырнуть"] +
         go("Хата", "Погост", "Старая ц", "Колоко", "Дьячк") + ["Вписать"])
two_nights = church + dusk + second + night
private = names + go("Колоко") + church + second + night
route("alone", "bursak", private + ["Подписать"])
route("child_end", "bursak", private + ["Запустить"])
route("truth_end", "bursak", names + go("Торгов", "Шинок", "Паром") + ["Пан сот", "Ваши люди"] + go("Шинок", "Торгов", "Двор")+ church + night + second + night + ["Прочесть"])
route("reader", "bursak", names + ["Вынуть фигурки", "Слева · прачка",
      "В середине · мальчик", "Переписать"] + go("Колоко") + church + second + night + ["Перестать"])

bribe = (start + ["Пан сот", "Зачем она", "Я ей и"] + sheet + first + testimony + go("Погост", "Склеп") +
         ["Поджечь"] + go("Погост", "Старая ц", "Двор", "Торгов", "Шинок", "Паром") + ["Пан сот", "Где вторая"] + go("Шинок", "Торгов", "Двор"))
route("money", "bursak", bribe + church + dusk + second + night + ["Дочитать"])

chant = (start + go("Торгов", "Дьячк") + ["Дьяк", "Научи"] + go("Колоко") + sheet + first + testimony +
         go("Погост") + ["Раздать хлеб"] + go("Хата") + ["Повитуха", "Как звала"])
route("lull", "bursak", chant + go("Погост") + two_nights + ["Спеть"])

confess = start + ["Пан сот", "Зачем она", "Это я"]
bell = (confess + go("Слив", "Горница") + ["Надеть"] + go("Слив", "Двор") + sheet + ["Обвести"] +
        smith + ["Перековать"] + go("Дьячк", "Колоко") + ["Подвесить"])
route("ring_end", "bursak", bell + church + last + ["Ударить в"])
blind = (confess + sheet + first + testimony + go("Погост") + ["Раздать хлеб"] +
         ["Ждать час","Ждать час","Кобзарь", "Кто вынул", "Раскрыть"])
route("light", "bursak", blind + two_nights + ["Раскрыть"])

fight = (start + sheet + first + testimony + go("Двор", "Конюш", "Камыш") +
         ["Болотница", "Бросить", "Сокрушение", "Быстрый"] +
         go("Конюш", "Двор", "Торгов", "Кузня") + ["Кузнец", "Сковать"])
route("soldier", "guard", fight + home + dusk + second + night + ["Секирой"])

if ENDINGS:
    raise SystemExit(f"Missing routes for {sorted(ENDINGS)}")
