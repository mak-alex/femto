//! Deterministic, offline frame capture through the same key events as the X4.
use folioink_x4::{FRAME_SIZE, Frame, Reader};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

struct Sample {
    lang: &'static str,
    books: [&'static str; 7],
    chapter: &'static str,
}

const SAMPLES: [Sample; 3] = [
    Sample {
        lang: "en",
        books: [
            "A lake beyond the hills",
            "Field notes on migrating birds",
            "Letters from a railway station",
            "Northern lights",
            "On the way to the old observatory",
            "The garden above the city",
            "Winter crossings",
        ],
        chapter: "The path to the lake\n\nWe left the village while the lamps were still lit. A narrow footpath ran between two rows of birch trees and up the hill. Beyond the last house, we could hear the water.\n\nMira took a folded map from her coat. There was a small blue circle at the edge of the paper, just where the path disappeared among the trees.\n\n“Is that our lake?” I asked.\n\nShe smiled and pointed to the slope. The sun was coming up, and the water below us had turned to gold.\n\n",
    },
    Sample {
        lang: "ru",
        books: [
            "Берег утреннего озера",
            "Дорога к старой обсерватории",
            "Зимние переправы",
            "Как перелётные птицы находят дорогу домой",
            "Письма со станции",
            "Сад над городом",
            "Северное сияние",
        ],
        chapter: "Тропа к озеру\n\nМы вышли из деревни, когда в окнах ещё горел свет. Узкая тропа вилась между берёз и поднималась в гору. За последним домом уже слышался плеск воды.\n\nМира достала из кармана сложенную карту. В самом углу, там, где тропа терялась среди деревьев, синел маленький кружок.\n\n— Это наше озеро? — спросил я.\n\nОна улыбнулась и показала вниз. Над лесом вставало солнце, и вода под нами стала золотой.\n\n",
    },
    Sample {
        lang: "kk",
        books: [
            "Арайлы таң",
            "Ауылдан келген хаттар",
            "Жыл құстары туған жеріне қалай оралады",
            "Көне бекет",
            "Қала үстіндегі бақ",
            "Қысқы сапар",
            "Өзен жағасындағы үй",
        ],
        chapter: "Көлге апарар соқпақ\n\nАуылдан шыққанда үйлердің шамы әлі жанып тұр еді. Қайың арасындағы жіңішке соқпақ төбеге қарай өрлей берді. Соңғы үйден ұзай бере судың сылдыры естілді.\n\nМира қалтасынан бүктелген картаны алды. Соқпақ қалың ағаштың арасына сіңіп кеткен тұста кішкентай көк шеңбер тұр екен.\n\n— Біздің көл осы ма? — деп сұрадым.\n\nОл жымиып, етекті нұсқады. Орманның ар жағынан күн көтеріліп, көл беті алтын түске боялыпты.\n\n",
    },
];

fn capture(out: &Path, lang: &str, name: &str, frame: &Frame) -> io::Result<()> {
    let mut file = fs::File::create(out.join(format!("{lang}-{name}.pbm")))?;
    file.write_all(b"P4\n480 800\n")?;
    // PBM represents black with one, the X4 frame represents white with one.
    file.write_all(&frame.map(|b| !b))
}

fn main() -> io::Result<()> {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/preview");
    fs::create_dir_all(&out)?;
    for (locale, sample) in SAMPLES.iter().enumerate() {
        let root = out.join(format!(".card-{}-{}", sample.lang, std::process::id()));
        fs::create_dir(&root)?;
        let books = root.join("books");
        fs::create_dir(&books)?;
        let mut r = Reader::new();
        r.set_root(root.to_str().unwrap());
        let mut f = [0; FRAME_SIZE];
        r.init(&mut f, false);
        for _ in 0..2 {
            r.key(&mut f, 4);
        }
        for _ in 0..locale {
            r.key(&mut f, 5);
        }
        for _ in 0..2 {
            r.key(&mut f, 3);
        }
        capture(&out, sample.lang, "missing-card", &f)?;
        r.init(&mut f, true);
        r.key(&mut f, 7);
        r.key(&mut f, 2);
        for _ in 0..locale {
            r.key(&mut f, 5);
        }
        r.key(&mut f, 6);
        capture(&out, sample.lang, "empty", &f)?;
        for i in 0..6 {
            fs::write(root.join(format!("Sample{i}.xtc")), b"")?;
        }
        r.init(&mut f, true);
        capture(&out, sample.lang, "xtc", &f)?;
        for (name, keys) in [
            ("empty-settings", &[4][..]),
            ("empty-refresh", &[3]),
            ("empty-language", &[4, 4]),
            ("empty-refresh-done", &[3, 3, 5]),
        ] {
            for &key in keys {
                r.key(&mut f, key);
            }
            capture(&out, sample.lang, name, &f)?;
        }
        fs::write(root.join("Sample.xtch"), b"")?;
        r.key(&mut f, 5);
        capture(&out, sample.lang, "unsupported", &f)?;
        // Fictional demo metadata belongs to these temporary files only.
        let names = [
            [
                "A. Lake",
                "E. Parker",
                "J. West",
                "L. Woods",
                "N. Martin",
                "R. Moore",
                "S. Dawn",
            ],
            [
                "Анна Озёрная",
                "Вера Северина",
                "Данил Ветров",
                "Елена Весна",
                "Иван Речкин",
                "Мира Зимняя",
                "Юрий Соснов",
            ],
            [
                "А. Таң",
                "Б. Жаз",
                "Д. Жол",
                "Е. Көл",
                "Ж. Тау",
                "К. Дала",
                "М. Аспан",
            ],
        ];
        for (name, title) in names[locale].iter().zip(sample.books) {
            fs::write(
                books.join(format!("{name} — {title}.txt")),
                sample.chapter.repeat(8),
            )?;
        }
        r.key(&mut f, 5);
        // Show genuine, different reading positions from this synthetic card.
        for key in [
            2, 5, 2, 2, 5, 4, 4, 6, 1, 5, 4, 6, 1, 5, 4, 4, 4, 6, 6, 1, 1, 1,
        ] {
            r.key(&mut f, key);
        }
        capture(&out, sample.lang, "home", &f)?;
        for (name, keys) in [
            ("sections", &[6][..]),
            ("game", &[5]),
            ("settings", &[6, 6, 7]),
            ("buttons", &[2, 2, 2, 2, 2, 5]),
            ("display", &[6, 2, 2, 5]),
            ("cover", &[6, 1, 1, 1, 1, 5, 6]),
            ("shelf", &[7, 2, 2, 5, 6]),
            ("library", &[7, 2, 2, 5, 6]),
        ] {
            for &key in keys {
                r.key(&mut f, key);
            }
            capture(&out, sample.lang, name, &f)?;
        }
        for key in [5, 5, 2, 2, 5] {
            r.key(&mut f, key);
        }
        capture(&out, sample.lang, "reading", &f)?;
        r.standby(&mut f, false);
        capture(&out, sample.lang, "sleep", &f)?;
        r.resume(&mut f);
        r.key(&mut f, 5);
        capture(&out, sample.lang, "menu", &f)?;
        for key in [5, 6, 2] {
            r.key(&mut f, key);
        }
        capture(&out, sample.lang, "large", &f)?;
        r.standby(&mut f, true);
        capture(&out, sample.lang, "off", &f)?;
        r.suspend();
        drop(r);
        fs::remove_dir_all(&root)?;
    }
    println!("Frames in {}", out.display());
    Ok(())
}
