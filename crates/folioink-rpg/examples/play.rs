//! Replay desktop choices in a private library. Never write the user's saves.
use folioink_rpg::{Game, MudMenu, Result, scan};
use std::{env, fs, path::PathBuf};

fn options(game: &Game) {
    for (index, c) in game.view.choices.iter().enumerate() {
        let state = if c.enabled { "" } else { "× " };
        println!("  {}. {state}{}  {}", index + 1, c.label, c.hint);
    }
}

fn choose(game: &mut Game, input: &str) -> Result<()> {
    match input {
        ":room" => return game.mud_menu(MudMenu::Room),
        ":travel" => return game.mud_menu(MudMenu::Travel),
        ":talk" => return game.mud_menu(MudMenu::Talk),
        ":trade" => return game.mud_menu(MudMenu::Trade),
        ":journal" => return game.mud_menu(MudMenu::Journal),
        ":log" => {
            if let Some(world) = &game.view.mud {
                for line in world.log.iter().rev() {
                    println!("  · {line}");
                }
            }
            return Ok(());
        }
        ":map" => return game.mud_menu(MudMenu::Map),
        ":bag" => return game.mud_menu(MudMenu::Bag),
        ":back" => {
            game.mud_back()?;
            return Ok(());
        }
        ":1" => return game.raise(0),
        ":2" => return game.raise(1),
        ":3" => return game.raise(2),
        _ => {}
    }
    let index = if let Ok(n) = input.parse::<usize>() {
        n.checked_sub(1).ok_or("Choices start at 1")?
    } else {
        let mut matches = game
            .view
            .choices
            .iter()
            .enumerate()
            .filter(|(_, c)| c.label.starts_with(input));
        let (index, choice) = matches.next().ok_or("No matching choice")?;
        if choice.label != input && matches.next().is_some() {
            return Err("Ambiguous choice".into());
        }
        index
    };
    game.choose(index)
}

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let path = PathBuf::from(
        args.next()
            .ok_or("play <module.fquest | library> <role id | 1..3> <seed> [choice ...]")?,
    );
    let source = if path.is_dir() {
        path.join("games")
    } else {
        path
    };
    let tmp = tempfile::tempdir()?;
    let games = tmp.path().join("games");
    fs::create_dir(&games)?;
    if source.is_dir() {
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            if entry.file_type()?.is_file()
                && entry
                    .path()
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("fquest"))
            {
                fs::copy(entry.path(), games.join(entry.file_name()))?;
            }
        }
    } else {
        fs::copy(source, games.join("play.fquest"))?;
    }
    let modules = scan(tmp.path())?;
    let mut worlds = modules.iter().filter(|a| a.is_mud());
    let adventure = worlds.next().ok_or("No MUD campaign found")?;
    if worlds.next().is_some() {
        return Err("More than one campaign, pass a .fquest file".into());
    }
    let role = args.next().ok_or("Missing role")?;
    let i = adventure
        .roles()?
        .iter()
        .enumerate()
        .position(|(i, r)| r.id == role || (i + 1).to_string() == role)
        .ok_or("Unknown role")?;
    let seed = args.next().ok_or("Missing seed")?.parse()?;
    let mut game = adventure.start_if_empty(i, seed)?;
    println!(
        "{} · {} · seed {seed}",
        adventure.title, game.view.role.label
    );
    for input in args {
        if input == ":reload" {
            game = adventure.resume()?;
        } else if let Err(e) = choose(&mut game, &input) {
            options(&game);
            return Err(format!("{} > {input}: {e}", game.scene_id()).into());
        }
        if let Some(roll) = &game.view.roll {
            println!(
                "  {:?} + {} = {} / {} · {}",
                roll.dice, roll.bonus, roll.total, roll.dc, roll.text
            );
            game.advance()?;
        }
        let message = game.view.mud.as_ref().map_or("", |m| m.message.as_str());
        println!(
            "[{}] {} > {input} · {} ОЗ · {message}",
            game.view.turn,
            game.scene_id(),
            game.view.hp
        );
    }
    let v = &game.view;
    println!("{}\n{}", v.title, v.text);
    if let Some(m) = &v.mud {
        println!(
            "День {} · {:02}:00 · Угроза {}/{} · Молва {} · Монеты {} · Навыки {:?}",
            m.day, m.hour, m.threat, m.limit, m.reputation, v.gold, v.values
        );
        if let Some(voice) = &m.voice {
            println!(
                "{} · {}/{} · {}",
                voice.name, voice.score, voice.dc, voice.text
            );
        }
        if let Some(o) = &m.objective {
            println!("Цель · {o}");
            if let Some(body) = &m.objective_text {
                println!("{body}");
            }
        }
    }
    options(&game);
    Ok(())
}
