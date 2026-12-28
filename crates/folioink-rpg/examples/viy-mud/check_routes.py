"""Replay every ending through the public game API, including final save recovery.

Run from the repo after cargo build --locked -p folioink-rpg --example play.
All paths deliberately use the same seed. Route names reveal spoilers.
"""
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CAMPAIGN = HERE / "Вий — Три ночи.json"
PACKAGE = HERE.parents[1] / "tests" / "fixtures" / CAMPAIGN.with_suffix(".fquest").name
PLAY = Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/examples/play").resolve()
ENDINGS = {row["id"] for row in json.loads(CAMPAIGN.read_text(encoding="utf-8"))["world"]["endings"]}


def route(ending, role, actions):
    run = subprocess.run(
        [PLAY, PACKAGE, role, "1", *actions, ":reload"],
        text=True, encoding="utf-8", capture_output=True, timeout=30,
    )
    if run.returncode or f"] {ending} > :reload " not in run.stdout:
        raise SystemExit(f"{ending} failed\n{run.stdout}\n{run.stderr}")
    ENDINGS.remove(ending)
    print(f"{role:7}  {ending}")


def go(*rooms):
    return [arg for room in rooms for arg in (":travel", room)]


start = ["Выслушать"]
church = go("Старая ц")
dawn = ["Ждать до р"]
dusk = ["Ждать до с"]
night = dawn + dusk
first = dusk + ["Обвести"]
second = night + ["Подставить"]
all_nights = first + second + night
basic = start + church + all_nights
route("blessed", "bursak", basic + ["Зажмуриться"])
route("gaze", "guard", basic + ["Взглянуть"])
route("late", "guard", start + church + dusk + night * 3 + dawn)
route("grave", "bursak", start + church + go("Погост", "Склеп") +
      ["Пан из", "Бросить"] + ["Быстрый"] * 3)

horse = (start + go("Конюш", "Шинок", "Паром") + ["Пошарить"] +
         go("Шинок", "Конюш") + ["Подковать"] + go("Двор") + church)
route("flight", "rider", horse + first + go("Двор") + ["Выйти"])
route("ride", "rider", horse + all_nights + ["Оседлать"])

# Trading for a candle puts us at the church at exactly 18:00.
mirror = (start + go("Торгов") + ["Одарка", "Чем спас", ":room", "Торговать", "Свеча"] +
          go("Двор", "Слив") + ["Подцепить"] + go("Горница") + ["Взять зерк"] +
          go("Слив", "Двор") + church)
route("reflection", "rider", mirror + ["Обвести"] + second + night + ["Повернуть"])

# Spend the first skill point on strength before trying to stop the mill.
names = (start + go("Торгов", "Дьячк") + ["Открыть при", "Узнать рук"] + go("Колоко") +
         church + first + go("Погост") + ["Соскоблить"] + go("Хата") + ["Заглянуть"] +
         go("Старая м") + [":1", "Заклинить", "Нырнуть"] +
         go("Хата", "Погост", "Старая ц", "Колоко", "Дьячк") + ["Вписать"])
two_nights = church + dusk + ["Подставить"] + night
private = names + go("Колоко") + two_nights
route("alone", "bursak", private + ["Подписать"])
route("child_end", "bursak", private + ["Запустить"])
route("truth_end", "bursak", names + go("Торгов", "Двор") + ["Пан сот", "Ваши люди"] +
      two_nights + ["Прочесть"])
route("reader", "bursak", names + ["Вынуть фигурки", "Слева · прачка",
      "В середине · мальчик", "Переписать"] + go("Колоко") + two_nights + ["Перестать"])

bribe = (start + ["Пан сот", "Зачем", "Я ей и"] + church + first + go("Погост", "Склеп") +
         ["Отступить", "Поджечь"] + go("Погост", "Старая ц", "Двор") + ["Пан сот", "Где вторая"])
route("money", "bursak", bribe + church + second + night + ["Дочитать"])

chant = (start + go("Торгов", "Дьячк") + ["Дьяк", "Научи"] + go("Колоко") + church + first +
         go("Погост") + ["Раздать хлеб"] + go("Хата") + dawn + ["Повитуха", "Как звала"])
route("lull", "bursak", chant + go("Погост") + two_nights + ["Спеть"])

confess = start + ["Пан сот", "Зачем", "Это я"]
bell = (confess + go("Слив", "Горница") + ["Надеть"] + go("Слив", "Двор") + church + first +
        go("Колоко", "Дьячк", "Кузня") + ["Кузнец", "Перековать"] + go("Дьячк", "Колоко") +
        ["Подвесить"])
route("ring_end", "bursak", bell + church + second + night + ["Ударить в"])
blind = (confess + church + first + go("Погост") + ["Раздать хлеб"] +
         ["Ждать час"] * 10 + ["Кобзарь", "Кто вынул", "Раскрыть"])
route("light", "bursak", blind + two_nights + ["Раскрыть"])

fight = (start + go("Конюш", "Камыш") + ["Болотница", "Бросить", "Сокрушение", "Быстрый"] +
         go("Конюш", "Двор") + church + first + go("Двор", "Торгов", "Кузня") + ["Кузнец", "Сковать"])
route("soldier", "guard", fight + go("Торгов", "Двор") + church + second + night + ["Секирой"])

if ENDINGS:
    raise SystemExit(f"Missing routes for {sorted(ENDINGS)}")
