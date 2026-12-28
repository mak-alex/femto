//! Produce Picco-sized screenshots using the real reader and a disposable SD root.
use folioink_reader::{
    controller::Reader,
    document::Document,
    layout::{Font, Fonts},
    ui::{Language, ReaderUi},
};
use std::{
    fs::{self, File},
    path::Path,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = root.join("../../output/game-gallery");
    fs::create_dir_all(&out)?;
    let card = tempfile::tempdir()?;
    let games = card.path().join("games");
    fs::create_dir(&games)?;
    let mut reader = Reader::new(
        Document::open(root.join("../../tests/fixtures/russian.fb2.zip"))?,
        Fonts::new(Font::load(
            root.join("../../tests/fixtures/DejaVuSerif.ttf"),
        )?),
        Default::default(),
    )?;
    let mut ui = ReaderUi::default();
    ui.configure_library_scan(card.path().to_owned(), 512)?;
    ui.configure_games(card.path().to_owned());
    ui.set_language(Language::Russian);
    ui.set_catalog_available(true);
    ui.set_battery(Some(93));
    ui.set_sleep_available(true);
    ui.open();
    let mut snapshot = |name: &str, commands: &[&str]| -> Result<(), Box<dyn std::error::Error>> {
        for &command in commands {
            ui.choose(&mut reader, command)?;
        }
        let pixels = ui.render(&mut reader, 2)?;
        let mut encoder =
            png::Encoder::new(File::create(out.join(format!("{name}.png")))?, 480, 800);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&pixels)?;
        Ok(())
    };
    snapshot("home", &[])?;
    snapshot("empty", &["Игры"])?;
    snapshot("help", &["Как добавить"])?;
    fs::copy(
        root.join("../folioink-rpg/tests/fixtures/Вий.fquest"),
        games.join("Вий.fquest"),
    )?;
    snapshot("shelf", &["В книгу", "Игры"])?;
    snapshot("roles", &["Вий"])?;
    snapshot("viy", &["Философ"])?;
    snapshot("night-1", &["Очертить круг"])?;
    snapshot("day", &["Замкнуть круг"])?;
    snapshot("viy-night", &["Купить свечу"])?;
    snapshot("hero", &["Герой"])?;
    snapshot("bag", &["Вернуться", "Сумка"])?;
    snapshot("viy-circle", &["Вернуться", "Заслонить"])?;
    snapshot("saved", &["К играм", "Вий"])?;
    snapshot("roll", &["Продолжить", "Зажмуриться"])?;
    snapshot("end", &["Продолжить"])?;
    snapshot("confirm", &["Новая партия", "Певчий"])?;
    println!("{}", out.display());
    Ok(())
}
