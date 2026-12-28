//! Local World Builder protocol. One temporary library, one party. Only the
//! launcher can supply a path. Browser messages are enumerated game inputs.
use folioink_rpg::{Game, MudMenu, Result, scan};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Input {
    Check {
        seed: u32,
        walks: u32,
        language: Option<String>,
    },
    Start {
        seed: u32,
        role: usize,
        language: Option<String>,
    },
    Choose {
        index: usize,
    },
    Raise {
        index: usize,
    },
    Menu {
        key: String,
    },
    Back,
    Advance,
    Resume,
}

fn screen(g: &Game) -> Value {
    let v = &g.view;
    let m = v.mud.as_ref().expect("campaign");
    let choices: Vec<_> = v
        .choices
        .iter()
        .map(|c| {
            json!({
                "label":c.label,"hint":c.hint,"enabled":c.enabled,"chance":c.chance,"timed":c.timed,
            })
        })
        .collect();
    json!({
        "title":v.title,"text":v.text,"phase":v.phase,"scene":g.scene_id(),
        "hp":v.hp,"max":v.max_hp,"gold":v.gold,"roll":v.roll,"ending":v.ending,
        "battle":m.battle.as_ref().map(|b|&b.intent),"message":m.message,"room":m.room,
        "threat":m.threat,"limit":m.limit,"objective":m.objective_text,"choices":choices,
        "points":v.points,"skills":v.skills,"values":v.values,
        "voice":m.voice.as_ref().map(|voice| json!({"name":voice.name,"score":voice.score,"dc":voice.dc,"text":voice.text})),
        "condition":m.tactics.as_ref().map(|t|&t.condition),
        "party":m.tactics.as_ref().map(|t|&t.companions)
    })
}

fn main() -> Result<()> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("Нет временной библиотеки")?;
    let mut games = scan(std::path::Path::new(&path))?;
    let mut a = games.pop().ok_or("Пустая библиотека")?;
    let mut game: Option<Game> = None;
    for line in io::stdin().lock().lines() {
        let line = line?;
        let result = (|| -> Result<Value> {
            match serde_json::from_str::<Input>(&line)? {
                Input::Check {
                    seed,
                    walks,
                    language,
                } => {
                    a.set_language(language.as_deref().unwrap_or("ru"))?;
                    return Ok(serde_json::to_value(a.audit(seed, walks)?)?);
                }
                Input::Start {
                    seed,
                    role,
                    language,
                } => {
                    a.set_language(language.as_deref().unwrap_or("ru"))?;
                    game = Some(a.start(role, seed)?);
                }
                Input::Resume => game = Some(a.resume()?),
                command => {
                    let g = game.as_mut().ok_or("Сначала начните партию")?;
                    match command {
                        Input::Choose { index } => g.choose(index)?,
                        Input::Raise { index } => g.raise(index)?,
                        Input::Advance => g.advance()?,
                        Input::Back => {
                            g.mud_back()?;
                        }
                        Input::Menu { key } => g.mud_menu(match key.as_str() {
                            "room" => MudMenu::Room,
                            "map" => MudMenu::Map,
                            "bag" => MudMenu::Bag,
                            "journal" => MudMenu::Journal,
                            "travel" => MudMenu::Travel,
                            "trade" => MudMenu::Trade,
                            "talk" => MudMenu::Talk,
                            _ => return Err("Нет такого меню".into()),
                        })?,
                        _ => unreachable!(),
                    }
                }
            }
            Ok(screen(game.as_ref().unwrap()))
        })();
        println!(
            "{}",
            result.unwrap_or_else(|e| json!({"error":e.to_string()}))
        );
    }
    Ok(())
}
