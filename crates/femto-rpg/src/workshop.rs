//! On-reader FQST 3 authoring. A trial and its saves live outside the game
//! shelf. A published copy always has a new module ID, even after a reboot.
use crate::{Adventure, Result, SHELF_LIMIT, package, save, shelf};
use crc32fast::hash;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub mod web;

const MAX_PACKAGE: u32 = 1024 * 1024;
const MAX_DATA: usize = 208 * 1024;
const MAX_WORDS: usize = 384 * 1024;
const ART_SIZE: usize = 432 * 164 / 8;
const SECTIONS: [(u8, &str); 2] = [(4, "rooms"), (5, "npcs")];

fn illustration(source: Option<&mut package::Package>, key: &str) -> Result<Vec<u8>> {
    match source {
        Some(p) => p.image(key),
        None if key == "pier" => {
            let bitmap = include_bytes!("../examples/viy-mud/art/pier.pbm");
            Ok(bitmap[bitmap.len() - ART_SIZE..].to_vec())
        }
        None => Err("art".into()),
    }
}

/// Text keys are literal strings in the source, never player-facing row numbers.
pub struct Draft {
    source: Option<Adventure>,
    pub data: Value,
    pub language: &'static str,
    pub words: BTreeMap<String, String>,
    original: &'static str,
    other: BTreeMap<String, String>,
}

impl Adventure {
    pub fn editable(&self) -> bool {
        self.header[4] == 3 && self.status != crate::Status::Invalid
    }
}

/// Number published copies consistently across the shelf and both editors,
/// regardless of the current sort order or translated title.
pub fn copy_number(entries: &[Adventure], index: usize) -> Option<usize> {
    let is_copy = |a: &Adventure| {
        a.editable()
            && a.id.strip_prefix("draft_").is_some_and(|suffix| {
                suffix.len() == 16 && suffix.bytes().all(|b| b.is_ascii_hexdigit())
            })
    };
    let entry = entries.get(index)?;
    is_copy(entry).then(|| {
        entries
            .iter()
            .filter(|a| is_copy(a) && a.id <= entry.id)
            .count()
    })
}

impl Draft {
    pub fn new(ru: bool) -> Self {
        Self::localized(if ru { "ru" } else { "en" })
    }

    pub fn localized(code: &str) -> Self {
        let original = match code {
            "kk" => "kk",
            "en" => "en",
            _ => "ru",
        };
        let t = |r, e, k| match original {
            "kk" => k,
            "en" => e,
            _ => r,
        };
        let data = json!({
            "id":"story","source_language":original,"format":3,"revision":1,"title":t("Ночная переправа","Night Crossing","Түнгі өткел"),
            "author":t("Автор","Author","Автор"),
            "blurb":t("Кто позовёт паромщика до рассвета?","Who will call the ferryman before dawn?","Таң атқанша паромшыны кім шақырады?"),
            "name":t("Мира","Mira","Мира"),"cover":"pier","start":"bank","items":{},
            "skills":[t("Сила","Strength","Күш"),t("Сноровка","Dexterity","Ептілік"),t("Слово","Eloquence","Шешендік")],
            "roles":[{"id":"guest","icon":"eye","hp":12,"gold":5,"values":[2,2,2],
                "label":t("Путница","Traveller","Жолаушы"),"hint":t("Начать у реки","Start by the river","Өзеннен бастау"),
                "story":t("За рекой тебя ждут.","Someone waits across the river.","Арғы бетте сені күтіп отыр.")}],
            "world":{
                "limit":24,"death":"late","timeout":"late",
                "rooms":[
                    {"id":"bank","title":t("Берег","Riverbank","Жаға"),"art":"pier","exits":["pier"],"rest":true,
                    "text":t("Тропа ведёт к причалу. Паром отойдёт с первым лучом.","A path leads to the pier. The ferry leaves at dawn.","Соқпақ айлаққа апарады. Паром таң ата кетеді.")},
                    {"id":"pier","title":t("Причал","Pier","Айлақ"),"exits":["bank"],
                    "text":t("В тумане звенит колокольчик.","A little bell rings in the mist.","Тұманда қоңырау сыңғырлайды."),
                    "actions":[{"id":"ring","label":t("Позвать паромщика","Call the ferryman","Паромшыны шақыру"),
                    "success":{"text":t("Из тумана выплывает лодка.","A boat slips out of the mist.","Тұманнан қайық шықты."),"ending":"crossed"}}]}
                ],
                "endings":[
                    {"id":"crossed","title":t("Дома","Home","Үйде"),"text":t("На берегу зажгли огни.","Lights shine across the river.","Жағада от жағылды.")},
                    {"id":"late","title":t("Опоздание","Too late","Кешігу"),"text":t("У причала пусто.","The pier is deserted.","Айлақта ешкім жоқ.")}
                ]
            }
        });
        Self {
            data,
            source: None,
            original,
            language: if original == "en" { "ru" } else { "en" },
            other: BTreeMap::new(),
            words: BTreeMap::new(),
        }
    }

    /// Rehydrate only the JSON. Keep pictures on the card until packaging.
    pub fn open(a: &Adventure) -> Result<Self> {
        if !a.editable() {
            return Err("FQST v3".into());
        }
        let mut p = a.open()?;
        if u32::from_le_bytes(p.header[8..12].try_into()?) > MAX_PACKAGE {
            return Err("FQST > 1 MiB".into());
        }
        p.editor_limits(MAX_DATA as u64, MAX_WORDS as u64)?;
        a.verify_workshop()?;
        let mut data: Value = serde_json::from_slice(&p.metadata_bytes()?)?;
        let crc = data
            .as_object_mut()
            .unwrap()
            .remove("world_crc")
            .and_then(|v| v.as_u64())
            .ok_or("world_crc")?;
        let manifest = p.world(crc as u32)?;
        let mut n = manifest.len();
        if n > MAX_DATA {
            return Err("JSON > 208 KiB".into());
        }
        let mut world: Value = serde_json::from_slice(&manifest)?;
        drop(manifest);
        for (kind, key) in SECTIONS {
            for entry in world
                .get_mut(key)
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                let id = entry["id"].as_str().ok_or("id")?;
                let crc = entry["page"]["crc"].as_u64().ok_or("crc")?;
                let raw = p.page(kind == 5, id, crc as u32)?;
                n += raw.len();
                if n > MAX_DATA {
                    return Err("JSON > 208 KiB".into());
                }
                let page: serde_json::Map<String, Value> = serde_json::from_slice(&raw)?;
                let fields = entry.as_object_mut().ok_or("page")?;
                fields.remove("page");
                fields.extend(page);
            }
        }
        data["world"] = world;
        let mut maps = BTreeMap::new();
        for code in p.translations.keys().copied().collect::<Vec<_>>() {
            maps.insert(code, decode_words(&p.fetch(6, code)?)?);
        }
        Self::from_maps(Some(a.clone()), data, maps)
    }

    fn from_maps(
        source: Option<Adventure>,
        data: Value,
        mut maps: BTreeMap<&'static str, BTreeMap<String, String>>,
    ) -> Result<Self> {
        let title = data["title"].as_str().unwrap_or_default();
        let likely = if title.chars().any(|c| "ӘәҒғҚқҢңӨөҰұҮүҺһІі".contains(c)) {
            "kk"
        } else if title.chars().any(|c| matches!(c, 'А'..='я' | 'Ё' | 'ё')) {
            "ru"
        } else {
            "en"
        };
        let original = match data["source_language"].as_str() {
            Some("en") => "en",
            Some("ru") => "ru",
            Some("kk") => "kk",
            Some(_) => return Err("source_language".into()),
            None => [likely, "ru", "en", "kk"]
                .into_iter()
                .find(|l| !maps.contains_key(l))
                .ok_or("translations")?,
        };
        if maps.contains_key(original) {
            return Err("translations".into());
        }
        let (language, words) = maps
            .pop_first()
            .unwrap_or_else(|| (if original == "en" { "ru" } else { "en" }, BTreeMap::new()));
        Ok(Self {
            source,
            data,
            language,
            words,
            original,
            other: maps.pop_first().map_or_else(BTreeMap::new, |(_, m)| m),
        })
    }

    pub fn original(&self) -> &'static str {
        self.original
    }
    pub fn alternate(&self) -> &'static str {
        ["en", "ru", "kk"]
            .into_iter()
            .find(|l| *l != self.original && *l != self.language)
            .unwrap()
    }
    pub fn switch_translation(&mut self) {
        self.language = self.alternate();
        std::mem::swap(&mut self.other, &mut self.words);
    }
    pub fn other_words(&self) -> &BTreeMap<String, String> {
        &self.other
    }

    /// Create an isolated trial. Both validation and play use the exact bytes
    /// to be exported and the same parser as a normal shelf adventure.
    pub fn stage(&self, root: &Path) -> Result<Trial> {
        let games = root.join("games");
        #[cfg(all(unix, not(target_os = "espidf")))]
        if games.is_symlink() {
            return Err("games".into());
        }
        fs::create_dir_all(&games)?;
        let occupied = shelf(root, false)?;
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        for i in 0..=SHELF_LIMIT {
            let family = if self.source.is_some() {
                "draft"
            } else {
                "world"
            };
            let id = format!("{family}_{:016x}", nonce.wrapping_add(i as u64));
            if occupied.iter().any(|x| x.id == id)
                || games.join(format!("{id}.fquest")).try_exists()?
            {
                continue;
            }
            let dir = games.join(format!(".{id}"));
            match fs::create_dir(&dir) {
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                x => x?,
            };
            let mut trial = Trial {
                path: dir.join("trial.tmp"),
                adventure: None,
            };
            let mut out = File::create_new(&trial.path)?;
            self.pack(&id, &mut out)?;
            out.sync_all()?;
            drop(out);
            let a = Adventure::read(&trial.path, &dir, true)?;
            a.verify_workshop()?;
            if a.status != crate::Status::Fresh {
                continue;
            }
            trial.adventure = Some(a);
            return Ok(trial);
        }
        Err("FQST ID".into())
    }

    fn art_keys(&self) -> Result<BTreeSet<&str>> {
        let mut keys = BTreeSet::from([self.data["cover"].as_str().ok_or("cover")?]);
        for field in ["rooms", "endings"] {
            keys.extend(
                self.data["world"][field]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|entry| entry["art"].as_str()),
            );
        }
        Ok(keys)
    }

    fn pack(&self, id: &str, out: &mut File) -> Result<()> {
        let mut meta = serde_json::Map::new();
        for (k, v) in self.data.as_object().ok_or("metadata")? {
            if k != "world" {
                meta.insert(k.clone(), v.clone());
            }
        }
        meta.insert("id".into(), json!(id));
        meta.insert("revision".into(), json!(1));
        let w = &self.data["world"];
        let mut directory = BTreeMap::new();
        let mut records: BTreeMap<(u8, String), Vec<u8>> = BTreeMap::new();
        for (k, v) in w.as_object().ok_or("world")? {
            let Some((kind, _)) = SECTIONS.iter().find(|(_, s)| k == s) else {
                continue;
            };
            let mut rows = Vec::new();
            for entry in v.as_array().ok_or("table")? {
                let mut row = entry.clone();
                let mut page = json!({});
                for field in ["text", "variants", "actions"] {
                    if let Some(val) = row.as_object_mut().ok_or("page")?.remove(field) {
                        page[field] = val;
                    }
                }
                let bytes = serde_json::to_vec(&page)?;
                let actions = page["actions"].as_array().into_iter().flatten();
                let ids: Vec<_> = actions.clone().map(|a| &a["id"]).collect();
                let flags: BTreeSet<_> = actions
                    .flat_map(|a| ["success", "failure"].map(|f| &a[f]["flags"]))
                    .filter_map(Value::as_array)
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                row["page"] = json!({"crc":hash(&bytes),"actions":ids,"flags":flags});
                records.insert((*kind, row["id"].as_str().ok_or("id")?.into()), bytes);
                rows.push(row);
            }
            directory.insert(k.as_str(), Value::Array(rows));
        }
        // Borrow large tables such as living.rules directly from the draft.
        let world = serde_json::to_vec(
            &w.as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k, directory.get(k.as_str()).unwrap_or(v)))
                .collect::<BTreeMap<_, _>>(),
        )?;
        drop(directory);
        meta.insert("world_crc".into(), json!(hash(&world)));
        records.insert((3, "world".into()), world);
        if records.values().map(Vec::len).sum::<usize>() > MAX_DATA {
            return Err("JSON > 208 KiB".into());
        }
        // Image records are fixed length. Reserve the directory, then stream
        // one bitmap at a time and backfill its checksum in the same pass.
        let art = self.art_keys()?;
        let art_bytes = art.len() * ART_SIZE;
        for key in art {
            records.insert((2, key.into()), Vec::new());
        }
        if !self.words.is_empty() {
            records.insert((6, self.language.into()), encode_words(&self.words)?);
        }
        if !self.other.is_empty() {
            records.insert((6, self.alternate().into()), encode_words(&self.other)?);
        }
        let metadata = serde_json::to_vec(&meta)?;
        let mut offset = 24 + metadata.len() + 48 * records.len();
        let len = offset + art_bytes + records.values().map(Vec::len).sum::<usize>();
        if len > MAX_PACKAGE as usize {
            return Err("FQST > 1 MiB".into());
        }
        out.write_all(b"FQST\x03\0\x03\0")?;
        for word in [
            len as u32,
            metadata.len() as u32,
            hash(&metadata),
            records.len() as u32,
        ] {
            out.write_all(&word.to_le_bytes())?;
        }
        out.write_all(&metadata)?;
        let table = 24 + metadata.len();
        let mut directory = Vec::with_capacity(48 * records.len());
        out.seek(SeekFrom::Start(offset as u64))?;
        let mut source = self.source.as_ref().map(Adventure::open).transpose()?;
        for ((kind, key), mut raw) in records {
            if !package::id(&key) {
                return Err("id".into());
            }
            if kind == 2 {
                raw = illustration(source.as_mut(), &key)?;
            }
            let mut row = [0u8; 48];
            row[0] = kind;
            row[4..4 + key.len()].copy_from_slice(key.as_bytes());
            row[36..40].copy_from_slice(&(offset as u32).to_le_bytes());
            row[40..44].copy_from_slice(&(raw.len() as u32).to_le_bytes());
            row[44..48].copy_from_slice(&hash(&raw).to_le_bytes());
            directory.extend_from_slice(&row);
            out.write_all(&raw)?;
            offset += raw.len();
        }
        out.seek(SeekFrom::Start(table as u64))?;
        out.write_all(&directory)?;
        Ok(())
    }
}

pub struct Trial {
    path: PathBuf,
    adventure: Option<Adventure>,
}
impl Trial {
    pub fn adventure(&self) -> &Adventure {
        self.adventure.as_ref().unwrap()
    }
    pub fn publish(self) -> Result<String> {
        self.publish_info().map(|(id, _)| id)
    }
    fn publish_info(self) -> Result<(String, Option<usize>)> {
        let a = self.adventure();
        let games = self.path.parent().and_then(Path::parent).ok_or("games")?;
        let mut entries = shelf(games.parent().ok_or("root")?, false)?;
        if entries.len() >= SHELF_LIMIT {
            return Err("128".into());
        }
        if entries.iter().any(|e| e.id == a.id) {
            return Err("FQST ID".into());
        }
        entries.push(a.clone());
        let number = copy_number(&entries, entries.len() - 1);
        let target = games.join(format!("{}.fquest", a.id));
        // FatFs refuses destination replacement. Unix rename would clobber
        // existing files, so prefer link and use exclusive creation on FAT.
        #[cfg(target_os = "espidf")]
        fs::rename(&self.path, &target)?;
        #[cfg(not(target_os = "espidf"))]
        if fs::hard_link(&self.path, &target).is_err() {
            let mut src = File::open(&self.path)?;
            let mut dest = File::create_new(&target)?;
            if let Err(e) = std::io::copy(&mut src, &mut dest).and_then(|_| dest.sync_all()) {
                drop(dest);
                let _ = fs::remove_file(&target);
                return Err(e.into());
            }
        }
        Ok((a.id.clone(), number))
    }
}
impl Drop for Trial {
    fn drop(&mut self) {
        if let Some(a) = &self.adventure {
            for i in 0..2 {
                let _ = fs::remove_file(save::slot(a, i));
            }
            for suffix in ["lang", "lang.tmp"] {
                let _ = fs::remove_file(a.saves.join(format!("{}.{}", a.id, suffix)));
            }
        }
        let _ = fs::remove_file(&self.path);
        if let Some(dir) = self.path.parent() {
            let _ = fs::remove_dir(dir);
        }
    }
}

fn decode_words(data: &[u8]) -> Result<BTreeMap<String, String>> {
    let u32_at = |i: usize| -> Result<usize> {
        Ok(u32::from_le_bytes(data.get(i..i + 4).ok_or("index")?.try_into()?) as usize)
    };
    let count = u32_at(0)?;
    if data.len() > MAX_WORDS || count > 16384 {
        return Err("translations".into());
    }
    let mut map = BTreeMap::new();
    let mut start = 4 + count * 8;
    for i in 0..count {
        let at = 4 + i * 8;
        if start != u32_at(at + 4)? {
            return Err("offset".into());
        }
        let end = if i + 1 < count {
            u32_at(at + 12)?
        } else {
            data.len()
        };
        let raw = std::str::from_utf8(data.get(start..end).ok_or("translation")?)?;
        let (src, dst) = raw.split_once('\0').ok_or("translation")?;
        if hash(src.as_bytes()) as usize != u32_at(at)? {
            return Err("crc".into());
        }
        if !package::text(src, 1024)
            || !package::text(dst, 512)
            || map.insert(src.to_string(), dst.to_string()).is_some()
        {
            return Err("translation".into());
        }
        start = end;
    }
    if start != data.len() {
        return Err("translation".into());
    }
    Ok(map)
}
fn encode_words(words: &BTreeMap<String, String>) -> Result<Vec<u8>> {
    if words.len() > 16384 {
        return Err("translations".into());
    }
    let mut pairs: Vec<_> = words
        .iter()
        .map(|(a, b)| (hash(a.as_bytes()), a, b))
        .collect();
    pairs.sort_unstable();
    let mut data = vec![0u8; 4 + pairs.len() * 8];
    data[0..4].copy_from_slice(&(pairs.len() as u32).to_le_bytes());
    for (i, (crc, a, b)) in pairs.into_iter().enumerate() {
        let offset = data.len();
        if !package::text(a, 1024)
            || !package::text(b, 512)
            || offset + a.len() + b.len() + 1 > MAX_WORDS
        {
            return Err("translation".into());
        }
        data[4 + i * 8..8 + i * 8].copy_from_slice(&crc.to_le_bytes());
        data[8 + i * 8..12 + i * 8].copy_from_slice(&(offset as u32).to_le_bytes());
        data.extend_from_slice(a.as_bytes());
        data.push(0);
        data.extend_from_slice(b.as_bytes());
    }
    Ok(data)
}
