//! Round-trip generated modules through the public authoring and playing APIs.
//! These are intentionally not copies of the bundled campaign.
use folioink_rpg::{Game, MudMenu as Menu, Status, scan};
use serde_json::{Value, json};
use std::{fs, process::Command};
use tempfile::{TempDir, tempdir};

fn package(world: Value, start: &str) -> TempDir {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let source = root.join("book.json");
    let book = json!({
        "format":3, "revision":1,"id":"crossroads","title":"Перекрёстки","author":"Автор",
        "name":"Путник","blurb":"Вернуться до рассвета.","skills":["Сила","Шаг","Ум"],
        "items":{},"cover":"cover","start":start,
        "roles":[{"id":"scout","icon":"eye","label":"Разведчик","hint":"Знает дорогу",
            "story":"Пора домой.","hp":25,"gold":7,"values":[4,6,0]}],
        "world": world
    });
    fs::write(&source, serde_json::to_vec(&book).unwrap()).unwrap();
    fs::create_dir(root.join("art")).unwrap();
    let mut cover = b"P4\n432 164\n".to_vec();
    cover.extend([0; 432 * 164 / 8]);
    fs::write(root.join("art/cover.pbm"), cover).unwrap();
    let output = Command::new("python3")
        .args(["-B", "pack.py"])
        .arg(source)
        .arg(root.join("games/main.fquest"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    dir
}
fn choose(g: &mut Game, prefix: &str) {
    let i = g
        .view
        .choices
        .iter()
        .position(|c| c.label.starts_with(prefix) && c.enabled)
        .unwrap_or_else(|| panic!("Missing {prefix} in {:?}", g.view.choices));
    g.choose(i).unwrap();
}

#[test]
fn thousand_locations_and_ten_thousand_actions_in_one_campaign() {
    let series = |len: usize, f: fn(usize) -> Value| (0..len).map(f).collect::<Vec<_>>();
    let rooms = series(1000, |i| {
        json!({
            "id": format!("room{i:04}"), "title":format!("Двор {i}"), "text":"Здесь была башня.",
            "exits":[format!("room{:04}",(i+1)%1000)],
            "actions": (0..10).map(|n| json!({
                "id":format!("act{i:04}{n}"),"label":format!("Прочесть {n}"),
                "success":{"text":"На стене появилась метка.", "flags":[format!("f{:04}",(i*10+n).min(4095))]}
            })).collect::<Vec<_>>()
        })
    });
    let mut npcs = series(300, |i| {
        json!({
            "id":format!("npc{i}"),"name":format!("Дозорный {i}"),"text":"Далеко ещё?",
            "route":["room0015"]
        })
    });
    npcs[299]["route"] = json!(["room0999"]);
    npcs[299]["stock"] = json!({"it999":1});
    npcs[299]["actions"] = json!([{
        "id":"last_action","label":"Поздороваться","requires":["f4095"],
        "success":{"text":"Он кивнул в ответ.","flags":["noticed"]}
    }]);
    let items = series(1000, |i| {
        json!({
            "id":format!("it{i}"), "label":format!("Соль {i}"),"text":"Солёная","price":2
        })
    });
    let quests = series(500, |i| {
        json!({
            "id":format!("q{i}"),"title":format!("Найти {i}"),"text":"Совет дозорного.",
            "start":format!("f{i:04}"),"done":"noticed"
        })
    });
    let endings = series(100, |i| {
        json!({
            "id":format!("end{i}"), "title":format!("Исход {i}"), "text":"Снова дома."
        })
    });
    let dir = package(
        json!({"rooms":rooms,"items":items,"npcs":npcs,"quests":quests,
        "endings":endings,"limit":9000,"death":"end99","timeout":"end98"}),
        "room0999",
    );
    let root = dir.path();
    let a = scan(root).unwrap().remove(0);
    assert!(a.is_mud());
    assert_eq!(a.status, Status::Fresh);
    let mut g = a.start(0, 42).unwrap();
    choose(&mut g, "Прочесть 9");
    choose(&mut g, "Дозорный 299");
    choose(&mut g, "Поздороваться");
    choose(&mut g, "Торговать");
    choose(&mut g, "Соль 999");
    assert_eq!(g.view.gold, 5);
    let mut g = a.resume().unwrap();
    assert!(!g.view.choices.iter().any(|c| c.label == "Прочесть 9"));
    assert_eq!(g.view.items, [("Соль 999".into(), 1)]);
    choose(&mut g, "Торговать");
    assert!(
        g.view
            .choices
            .iter()
            .any(|c| c.label == "Соль 999" && !c.enabled)
    );
    g.mud_menu(Menu::Journal).unwrap();
    choose(&mut g, "Знакомые");
    choose(&mut g, "Дозорный 299");
    g.mud_menu(Menu::Travel).unwrap();
    choose(&mut g, "Двор 0");
    g.mud_menu(Menu::Map).unwrap();
    choose(&mut g, "Двор 999");
    assert!(g.view.text.contains("Здесь была башня"));
    assert_eq!(a.resume().unwrap().scene_id(), "room0000");
    let slots: Vec<_> = fs::read_dir(root.join(".saves"))
        .unwrap()
        .map(|e| e.unwrap().metadata().unwrap().len())
        .collect();
    eprintln!(
        "module {} bytes; save slots {slots:?}",
        fs::metadata(root.join("games/main.fquest")).unwrap().len()
    );
    assert_eq!(slots.len(), 2);
    assert!(slots.iter().all(|n| *n < 32768));
}

fn small() -> Value {
    json!({"rooms":[
        {"id":"a","title":"Лес","text":"Дорога.","exits":["b"]},
        {"id":"b","title":"Река","text":"Берег.","exits":["a"]}
    ], "npcs":[{"id":"a","name":"Проводник","text":"Привет.","route":["a"]}],
    "limit":24,"death":"end","timeout":"end","endings":[{"id":"end","title":"Время","text":"Домой."}]})
}

#[test]
fn unvisited_page_is_lazy_and_cannot_commit_a_bad_destination() {
    let dir = package(small(), "a");
    let file = dir.path().join("games/main.fquest");
    let pristine = fs::read(&file).unwrap();
    let word = |pos: usize| u32::from_le_bytes(pristine[pos..pos + 4].try_into().unwrap()) as usize;
    let table = 24 + word(12);
    for (kind, key) in [(4, b'b'), (5, b'a')] {
        let row = (table..table + word(20) * 48)
            .step_by(48)
            .find(|i| pristine[*i] == kind && pristine[*i + 4] == key)
            .unwrap();
        let offset = word(row + 36);
        let len = word(row + 40);
        let mut broken = pristine.clone();
        broken[offset + 11] ^= 1;
        // Even an internally checksummed page must match the version in the manifest.
        let crc = crc32fast::hash(&broken[offset..offset + len]);
        broken[row + 44..row + 48].copy_from_slice(&crc.to_le_bytes());
        fs::write(&file, broken).unwrap();
        let a = scan(dir.path()).unwrap().remove(0);
        // Full validation in the authoring tool finds the problem before
        // packaging. Normal play defers the same check until the first visit.
        assert!(a.audit(42, 0).is_err());
        let mut g = a.start(0, 101).unwrap();
        g.mud_menu(if kind == 4 { Menu::Travel } else { Menu::Talk })
            .unwrap();
        let old = g.view.title.clone();
        let error = g.choose(0).unwrap_err();
        assert!(error.to_string().contains("другой версии"));
        assert_eq!(g.view.title, old);
        assert_eq!(a.resume().unwrap().status(), Status::Playing(0));
        fs::write(&file, &pristine).unwrap();
        g.choose(0).unwrap();
        assert_eq!(
            g.view.title,
            if kind == 4 {
                "Река"
            } else {
                "Проводник"
            }
        );
    }
}

#[test]
fn stress_walks_are_reproducible_and_never_write_to_the_library() {
    let dir = package(small(), "a");
    let a = scan(dir.path()).unwrap().remove(0);
    let report = a.audit(17, 16).unwrap();
    assert_eq!(report, a.audit(17, 16).unwrap());
    assert_eq!(report.reached, 2);
    assert!(report.turns >= 16);
    assert!(!dir.path().join(".saves").exists());
    assert!(a.audit(17, 10001).is_err());
}
