//! Headless campaign sweep through the exact public UI actions and save API.
//! cargo run --release --example check_viy -p folioink-rpg -- 1000
//! Count is per role. An optional second argument overrides the FQST package.
//! Argument three skips that many initial seeds in the reproducible sequence.
use folioink_rpg::{Adventure, Game, MudMenu, Result, scan};
use std::{collections::BTreeMap, env, fs, path::PathBuf};

fn pick(g: &mut Game, prefix: &str) -> Result<()> {
    let mut choices = g
        .view
        .choices
        .iter()
        .enumerate()
        .filter(|(_, c)| c.enabled && c.label.starts_with(prefix));
    let i = choices.next().map(|(i, _)| i);
    if i.is_none() || choices.next().is_some() {
        return Err(format!(
            "Missing or ambiguous {prefix} on {} at {}: {:?}",
            g.scene_id(),
            g.view.turn,
            g.view.choices
        )
        .into());
    }
    g.choose(i.unwrap())
}
fn go(g: &mut Game, path: &[&str]) -> Result<()> {
    for &dest in path {
        g.mud_menu(MudMenu::Travel)?;
        pick(g, dest)?;
    }
    Ok(())
}
fn clue(g: &Game) -> String {
    g.view
        .mud
        .as_ref()
        .unwrap()
        .objective
        .clone()
        .unwrap_or_default()
}
fn reload(a: &Adventure, g: &mut Game) -> Result<()> {
    let before = &g.view;
    let after = a.resume()?;
    if g.scene_id() != after.scene_id()
        || before.turn != after.view.turn
        || before.roll != after.view.roll
        || before.hp != after.view.hp
        || clue(g) != clue(&after)
        || before.mud.as_ref().unwrap().log != after.view.mud.as_ref().unwrap().log
    {
        return Err("Resume changed world state".into());
    }
    *g = after;
    Ok(())
}

fn run(
    a: &Adventure,
    role: usize,
    seed: u32,
    mode: u32,
) -> Result<(&'static str, &'static str, &'static str, &'static str)> {
    let mut g = a.start(role, seed)?;
    pick(&mut g, "Выслушать")?;
    if mode % 4 == 0 {
        for _ in 1..8 {
            pick(&mut g, "Ждать час")?;
        }
    }
    let (out, search, back, origin): (&[&str], _, &[&str], _) = match clue(&g).as_str() {
        "Конюшня" => (
            &["Конюшня"],
            "Поднять войлок",
            &["Двор", "Старая ц"],
            "stable",
        ),
        "Дьячковская" => (
            &["Торговые", "Дьячковская"],
            "Ощупать корешок",
            &["Колоко", "Старая ц"],
            "study",
        ),
        "Погост" => (&["Старая ц", "Погост"], "Разрыть", &["Старая ц"], "graves"),
        "Полынь у притолоки" => (
            &["Старая ц", "Погост", "Хата"],
            "Заглянуть под",
            &["Погост", "Старая ц"],
            "moved",
        ),
        x => return Err(format!("No lead: {x}").into()),
    };
    go(&mut g, out)?;
    pick(&mut g, search)?;
    go(&mut g, back)?;
    if g.view.turn < 12 {
        pick(&mut g, "Ждать до с")?;
    }
    pick(&mut g, "Обвести")?;
    reload(a, &mut g)?;
    let (place, who) = match clue(&g).as_str() {
        "Кузня · Левко" => ("Кузня", "Кузнец"),
        "Торговые ряды · Одарка" => ("Торговые", "Одарка"),
        "Шинок · Катря" => ("Шинок", "Шинкарка"),
        x => return Err(format!("No witness: {x}").into()),
    };
    if mode % 4 == 2 {
        pick(&mut g, "Ждать до р")?;
    }
    let mut branch = "missing";
    if !clue(&g).starts_with("Погост") {
        go(&mut g, &["Двор", "Торговые"])?;
        let mut away = false;
        if place != "Торговые" && !clue(&g).starts_with("Погост") {
            go(&mut g, &[place])?;
            away = true;
        }
        if !clue(&g).starts_with("Погост") {
            pick(&mut g, who)?;
            if mode % 4 == 1 {
                pick(&mut g, "Помочь с делами")?;
                pick(&mut g, who)?;
                pick(&mut g, "Попросить об одолжении")?;
                branch = "trusted";
            } else {
                pick(&mut g, "Показать чёрный листок")?;
                reload(a, &mut g)?;
                branch = if g.view.roll.as_ref().unwrap().success {
                    "heard"
                } else {
                    "refused"
                };
                g.advance()?;
            }
        }
        if away {
            go(&mut g, &["Торговые"])?;
        }
        go(&mut g, &["Двор", "Старая ц"])?;
    }
    if clue(&g).starts_with("Погост") {
        go(&mut g, &["Погост"])?;
        pick(&mut g, "Приложить ухо")?;
        go(&mut g, &["Старая ц"])?;
    }
    if g.view.turn < 24 {
        pick(&mut g, "Ждать до р")?;
    }
    if g.view.turn < 36 {
        pick(&mut g, "Ждать до с")?;
    }
    pick(&mut g, "Подставить")?;
    let (dest, proof, back, answer, expected): (&[&str], _, &[&str], _, _) = match clue(&g).as_str()
    {
        "Проверить · Конюшня" => (
            &["Двор", "Конюшня"],
            "Проверить показания",
            &["Двор", "Старая ц"],
            "Назвать сотника",
            "expose_oathbound",
        ),
        "Проверить · Дьячковская" => (
            &["Колоко", "Дьячковская"],
            "Проверить показания",
            &["Колоко", "Старая ц"],
            "Назвать дьяка",
            "expose_scripture",
        ),
        "Проверить · Паром" => (
            &["Двор", "Торговые", "Шинок", "Паром"],
            "Проверить показания",
            &["Шинок", "Торговые", "Двор", "Старая ц"],
            "Назвать перевозчика",
            "expose_passage",
        ),
        x => return Err(format!("No corroboration: {x}").into()),
    };
    go(&mut g, dest)?;
    pick(&mut g, proof)?;
    go(&mut g, back)?;
    if g.view.turn < 48 {
        pick(&mut g, "Ждать до р")?;
    }
    if g.view.turn < 60 {
        pick(&mut g, "Ждать до с")?;
    }
    pick(&mut g, answer)?;
    reload(a, &mut g)?;
    if !g.view.ending || g.scene_id() != expected {
        return Err(format!("Unexpected end: {}", g.scene_id()).into());
    }
    Ok((origin, who, branch, expected))
}
fn main() -> Result<()> {
    let n = env::args()
        .nth(1)
        .unwrap_or_else(|| "100".into())
        .parse::<u32>()?;
    let module = env::args_os().nth(2).map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/Вий — Чёрная книга.fquest")
    });
    let skip = env::args()
        .nth(3)
        .unwrap_or_else(|| "0".into())
        .parse::<u32>()?;
    if n == 0 || n.checked_add(skip).is_none() {
        return Err("Invalid seed range".into());
    }
    let tmp = tempfile::tempdir()?;
    fs::create_dir(tmp.path().join("games"))?;
    fs::copy(module, tmp.path().join("games/test.fquest"))?;
    let a = scan(tmp.path())?.remove(0);
    let mut stats = BTreeMap::new();
    let mut seeds = BTreeMap::new();
    for role in 0..3 {
        for i in (skip + 1)..=(skip + n) {
            let seed = i.wrapping_mul(2_654_435_761);
            let (start, witness, branch, end) =
                run(&a, role, seed, i).map_err(|e| format!("role {role}, seed {seed}: {e}"))?;
            for item in [start, witness, branch, end] {
                *stats.entry(item).or_insert(0) += 1;
                seeds.entry(item).or_insert(seed);
            }
        }
        println!(
            "role {} · {n} solved, including saved roll / ending recovery",
            role + 1
        );
    }
    for (key, count) in stats {
        println!("{key}: {count} · sample seed {}", seeds[key]);
    }
    Ok(())
}
