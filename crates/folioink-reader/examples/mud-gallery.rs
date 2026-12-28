//! A deterministic walkthrough on a disposable card. Every frame comes from
//! ReaderUi, with no drawing or fabricated game state in the gallery.
use folioink_reader::{
    controller::Reader,
    document::Document,
    layout::{Font, Fonts},
    ui::{Language, ReaderUi},
};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

struct Demo {
    out: PathBuf,
    reader: Reader,
    ui: ReaderUi,
}

impl Demo {
    fn choose(&mut self, label: &str) -> Result<()> {
        if label == "←" {
            self.ui.edge_back(&mut self.reader)?;
            return Ok(());
        }
        loop {
            match self.ui.choose(&mut self.reader, label) {
                Ok(_) => return Ok(()),
                Err(e) => {
                    if self.ui.choose(&mut self.reader, "Дальше").is_err() {
                        return Err(e.into());
                    }
                }
            }
        }
    }

    fn shot(&mut self, name: &str, labels: &[&str]) -> Result<()> {
        for label in labels {
            self.choose(label)?;
        }
        for (w, h, prefix) in [(480, 800, ""), (800, 480, "wide-")] {
            self.reader.state.layout.width = w;
            self.reader.state.layout.height = h;
            let pixels = self.ui.render(&mut self.reader, 2)?;
            let path = self.out.join(format!("{prefix}{name}.png"));
            let mut writer = png::Encoder::new(File::create(path)?, w, h);
            writer.set_color(png::ColorType::Grayscale);
            writer.set_depth(png::BitDepth::Eight);
            writer.write_header()?.write_image_data(&pixels)?;
        }
        self.reader.state.layout.width = 480;
        self.reader.state.layout.height = 800;
        println!("{name}");
        Ok(())
    }
}

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = root.join("../../output/mud-gallery");
    fs::create_dir_all(&out)?;
    let card = tempfile::tempdir()?;
    let folder = card.path().join("games");
    fs::create_dir(&folder)?;
    let module = "Вий — Три ночи.fquest";
    fs::copy(
        root.join("../folioink-rpg/tests/fixtures").join(module),
        folder.join(module),
    )?;
    let reader = Reader::new(
        Document::open(root.join("../../tests/fixtures/russian.fb2.zip"))?,
        Fonts::new(Font::load(
            root.join("../../tests/fixtures/DejaVuSerif.ttf"),
        )?),
        Default::default(),
    )?;
    let mut ui = ReaderUi::default();
    ui.configure_library_scan(card.path().into(), 512)?;
    ui.configure_games(card.path().into());
    ui.set_language(Language::Russian);
    ui.open();
    let mut demo = Demo { out, reader, ui };
    demo.shot("shelf", &["Игры"])?;
    demo.shot("roles", &["Вий"])?;
    // Seed the save through the public engine so consecutive captures use
    // identical NPC routes, initiative and dice. Continue via the real menu.
    demo.ui.home(&mut demo.reader)?;
    let adventure = folioink_rpg::scan(card.path())?.pop().unwrap();
    adventure.start(1, 42)?;
    demo.shot("yard", &["Игры", "Вий", "Продолжить"])?;
    demo.shot("hero", &["Герой"])?;
    demo.shot("bag", &["Сумка"])?;
    demo.shot("item", &["Сабля"])?;
    demo.shot("oath", &["Мир", "Выслушать сотника"])?;
    demo.shot("details", &["Подробнее"])?;
    demo.shot("journal", &["←", "Журнал"])?;
    demo.shot("quest", &["Первая ночь"])?;
    demo.shot("map", &["Карта"])?;
    demo.shot("talk", &["Мир", "Пан сотник"])?;
    demo.shot("reply", &["Зачем она"])?;
    demo.shot("market", &["Карта", "Торговые ряды"])?;
    demo.shot("shop", &["Торговать"])?;
    demo.shot("buy", &["Свеча"])?;
    demo.shot(
        "garden",
        &["Карта", "Двор сотника", "Карта", "Сливовый сад"],
    )?;
    demo.shot("locked", &["Карта"])?;
    demo.shot("route", &["Торговые ряды"])?;
    demo.shot("friends", &["Журнал", "Знакомые"])?;
    demo.shot("schedule", &["Пан сотник"])?;
    demo.shot("hound", &["Мир", "Чёрный пёс"])?;
    demo.shot("initiative", &["Бросить инициативу"])?;
    demo.shot("battle", &["Продолжить"])?;
    demo.shot("counter", &["Защита"])?;
    demo.shot("roll", &["Быстрый удар"])?;
    demo.ui.home(&mut demo.reader)?;
    folioink_rpg::scan(card.path())?
        .pop()
        .unwrap()
        .start(0, 42)?;
    demo.shot(
        "church",
        &[
            "Игры",
            "Вий",
            "Продолжить",
            "Выслушать сотника",
            "Карта",
            "Старая церковь",
        ],
    )?;
    demo.shot("night", &["Ждать до сумерек"])?;
    demo.shot("vigil", &["Обвести гроб мелом"])?;
    demo.shot(
        "level",
        &[
            "Ждать до рассвета",
            "Ждать до сумерек",
            "Подставить плечо",
            "Герой",
        ],
    )?;
    demo.shot("raised", &["Слово"])?;
    demo.shot(
        "last-roll",
        &[
            "Мир",
            "Ждать до рассвета",
            "Ждать до сумерек",
            "Зажмуриться",
        ],
    )?;
    demo.shot("ending", &["Продолжить"])?;
    demo.shot("restart", &["Новая партия", "Конокрад"])?;
    println!("{}", demo.out.display());
    Ok(())
}
