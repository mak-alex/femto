//! Reproducible desktop playthrough. Nothing is read from the user's card.
//! cargo +stable run -p folioink-reader --example v3-gallery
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
    reader: Reader,
    ui: ReaderUi,
    out: PathBuf,
}

impl Demo {
    fn capture(&mut self, name: &str, chain: &[&str]) -> Result<()> {
        for action in chain {
            if *action == "←" {
                self.ui.edge_back(&mut self.reader)?;
                continue;
            }
            loop {
                match self.ui.choose(&mut self.reader, action) {
                    Ok(_) => break,
                    Err(e) => {
                        if self.ui.choose(&mut self.reader, "Дальше").is_err() {
                            return Err(format!("Frame {name}: {action}: {e}").into());
                        }
                    }
                }
            }
        }
        for (w, h, prefix) in [(800, 480, "wide-"), (480, 800, "")] {
            self.reader.state.layout.width = w;
            self.reader.state.layout.height = h;
            let pixels = self.ui.render(&mut self.reader, 2)?;
            let file = File::create(self.out.join(format!("{prefix}{name}.png")))?;
            let mut png = png::Encoder::new(file, w, h);
            png.set_color(png::ColorType::Grayscale);
            png.set_depth(png::BitDepth::Eight);
            png.write_header()?.write_image_data(&pixels)?;
        }
        println!("{name}");
        Ok(())
    }
}

fn main() -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"));
    let card = tempfile::tempdir()?;
    let games = card.path().join("games");
    fs::create_dir(&games)?;
    let file = "Вий — Чёрная книга.fquest";
    fs::copy(
        base.join("../folioink-rpg/tests/fixtures").join(file),
        games.join(file),
    )?;
    let out = base.join("../../output/v3-gallery");
    fs::create_dir_all(&out)?;
    let reader = Reader::new(
        Document::open(base.join("../../tests/fixtures/russian.fb2.zip"))?,
        Fonts::new(Font::load(
            base.join("../../tests/fixtures/DejaVuSerif.ttf"),
        )?),
        Default::default(),
    )?;
    let mut ui = ReaderUi::default();
    ui.configure_library_scan(card.path().into(), 512)?;
    ui.configure_games(card.path().into());
    ui.set_language(Language::Russian);
    ui.open();
    let mut d = Demo { reader, ui, out };
    d.capture("shelf", &["Игры"])?;
    d.capture("roles", &["Вий"])?;
    d.ui.home(&mut d.reader)?;
    let story = folioink_rpg::scan(card.path())?.pop().unwrap();
    story.start(0, 1)?;
    d.capture("yard", &["Игры", "Вий", "Продолжить"])?;
    d.capture("oath", &["Выслушать"])?;
    d.capture("journal", &["Журнал"])?;
    d.capture("notebook", &["Записная книжка"])?;
    d.capture("rumours", &["Слухи и мысли"])?;
    d.capture("friends", &["Журнал", "Записная книжка", "Кто за меня"])?;
    d.capture("church", &["Карта", "Старая церковь"])?;
    d.capture("ally", &["Позвать Назарку"])?;
    d.capture("clue", &["Карта", "Погост", "Разрыть"])?;
    d.capture("party", &["Отряд и навыки"])?;
    d.capture("skills", &["Освоить навык"])?;
    d.capture("hero", &["Герой"])?;
    d.capture("night", &["Карта", "Старая церковь", "Ждать до сумерек"])?;
    d.capture("vigil", &["Обвести гроб мелом"])?;
    d.capture("level", &["Герой"])?;
    d.ui.home(&mut d.reader)?;
    story.start(1, 2)?;
    d.capture(
        "guard",
        &["Игры", "Вий", "Продолжить", "Выслушать", "Нанять"],
    )?;
    d.capture("initiative", &["Карта", "Конюшня", "Карта", "Камыши"])?;
    d.capture("fight", &["Продолжить"])?;
    d.capture("targets", &["Выбрать цель"])?;
    d.capture("target", &["Болотница"])?;
    d.capture("tactics", &["Тактика"])?;
    d.capture("roll", &["Тяжёлый удар"])?;
    d.capture("response", &["Продолжить"])?;
    // Keep time, seed and route constant. Only the choice at the forge changes.
    for (branch, decision, entry) in [
        ("help", &["Кузнец", "Помочь"][..], "Левко прячет родню"),
        ("wait", &["Ждать час"][..], "Ключи для сотника"),
    ] {
        d.ui.home(&mut d.reader)?;
        story.start(0, 1)?;
        let mut actions = vec![
            "Игры",
            "Вий",
            "Продолжить",
            "Выслушать",
            "Карта",
            "Торговые",
            "Карта",
            "Кузня",
        ];
        actions.extend(decision);
        actions.extend([
            "Карта",
            "Торговые",
            "Карта",
            "Двор сотника",
            "Карта",
            "Старая ц",
            "Ждать до с",
            "Журнал",
            "Записная книжка",
            "Слухи",
        ]);
        d.capture(&format!("village-{branch}"), &actions)?;
        d.capture(&format!("story-{branch}"), &[entry])?;
    }
    d.ui.home(&mut d.reader)?;
    story.start(0, 1)?;
    d.capture("language", &["Игры", "Вий", "Язык игры"])?;
    d.capture("en-resume", &["English"])?;
    d.capture("en-yard", &["Continue"])?;
    d.capture("en-oath", &["Hear the Captain"])?;
    d.capture("en-hero", &["Hero"])?;
    d.capture("en-notebook", &["Journal", "Notebook"])?;
    d.ui.home(&mut d.reader)?;
    story.start(1, 2)?;
    d.capture("en-shelf", &["Игры"])?;
    d.capture(
        "en-battle",
        &[
            "Viy",
            "Continue",
            "Hear",
            "Hire",
            "Map",
            "Stables",
            "Map",
            "Reed Beds",
            "Continue",
        ],
    )?;
    println!("{}", d.out.display());
    Ok(())
}
