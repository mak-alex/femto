//! FQST v1, v2 and v3. The shelf reads just the header and metadata. Scene and image
//! records have independent checksums and are located by binary search.
use crate::{Result, Role};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

const HEADER: usize = 24;
const ENTRY: usize = 48;
const ART_BYTES: u64 = 432 * 164 / 8;
const WORLD_LIMIT: u64 = 96 * 1024;
const MANIFEST_LIMIT: u64 = 4 * 1024 * 1024;
const PAGE_LIMIT: u64 = 256 * 1024;
pub(crate) type Counts = BTreeMap<String, u16>;

#[derive(Debug, Deserialize)]
pub(crate) struct Item {
    pub label: String,
    pub count: u16,
}
#[derive(Debug, Deserialize)]
pub(crate) struct Metadata {
    pub format: u32,
    pub world_crc: Option<u32>,
    pub revision: u32,
    pub id: String,
    pub title: String,
    pub author: String,
    pub blurb: String,
    pub start: String,
    pub cover: String,
    pub name: String,
    pub skills: [String; 3],
    pub roles: Vec<Role>,
    pub items: BTreeMap<String, Item>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Action {
    pub label: String,
    pub icon: String,
    #[serde(default)]
    pub hint: String,
    pub to: String,
    pub skill: Option<usize>,
    pub dc: Option<u8>,
    pub fail: Option<String>,
    pub success: Option<String>,
    pub failure: Option<String>,
    #[serde(default)]
    pub need: Counts,
    #[serde(default)]
    pub cost: Counts,
    #[serde(default)]
    pub gain: Counts,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Scene {
    pub id: String,
    pub title: String,
    pub phase: String,
    pub text: String,
    pub art: Option<String>,
    #[serde(default)]
    pub choices: Vec<Action>,
    #[serde(default)]
    pub ending: bool,
}

pub(crate) struct Package {
    pub(crate) file: File,
    pub header: [u8; HEADER],
    pub save_key: u32,
    pub translations: BTreeMap<&'static str, (u64, u64, u32)>,
    table: u64,
    count: u64,
    size: u64,
}
fn word(bytes: &[u8], at: usize) -> u64 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()).into()
}
fn valid_id(id: &[u8]) -> bool {
    (1..=32).contains(&id.len())
        && id
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
}
pub(crate) fn id(s: &str) -> bool {
    valid_id(s.as_bytes())
}
pub(crate) fn text(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control)
}
fn checked(file: &mut File, n: u64, crc: u64) -> Result<Vec<u8>> {
    let mut data = vec![0; n as usize];
    file.read_exact(&mut data)?;
    if u64::from(crc32fast::hash(&data)) != crc {
        return Err("Неверная контрольная сумма модуля".into());
    }
    Ok(data)
}
impl Metadata {
    fn valid(&self) -> bool {
        ((self.format == 1 && self.world_crc.is_none())
            || (matches!(self.format, 2 | 3) && self.world_crc.is_some() && self.items.is_empty()))
            && self.revision > 0
            && id(&self.id)
            && id(&self.start)
            && id(&self.cover)
            && text(&self.title, 25)
            && text(&self.author, 30)
            && text(&self.blurb, 92)
            && text(&self.name, 15)
            && self.skills.iter().all(|x| text(x, 12))
            && (1..=3).contains(&self.roles.len())
            && self.roles.iter().enumerate().all(|(i, r)| {
                id(&r.id)
                    && id(&r.icon)
                    && !self.roles[..i].iter().any(|q| q.id == r.id)
                    && text(&r.label, 20)
                    && text(&r.hint, 32)
                    && text(&r.story, 125)
                    && (1..=99).contains(&r.hp)
                    && r.gold <= 99
                    && r.values.iter().all(|v| *v <= 6)
            })
            && self.items.len() <= 3
            && self.items.iter().all(|(k, v)| {
                id(k) && !matches!(k.as_str(), "hp" | "gold") && v.count <= 99 && text(&v.label, 10)
            })
    }
}
impl Action {
    fn valid(&self, meta: &Metadata) -> bool {
        let check = match (
            self.skill,
            self.dc,
            &self.fail,
            &self.success,
            &self.failure,
        ) {
            (None, None, None, None, None) => true,
            (Some(0..=2), Some(2..=18), Some(f), Some(y), Some(n)) => {
                id(f) && text(y, 125) && text(n, 125)
            }
            _ => false,
        };
        check
            && text(&self.label, 27)
            && id(&self.icon)
            && id(&self.to)
            && (self.hint.is_empty() || text(&self.hint, 32))
            && [&self.need, &self.cost, &self.gain]
                .into_iter()
                .flatten()
                .all(|(k, n)| {
                    (matches!(k.as_str(), "hp" | "gold") || meta.items.contains_key(k))
                        && (1..=99).contains(n)
                })
    }
}

impl Package {
    pub fn open(path: &Path) -> Result<Self> {
        #[cfg(all(unix, not(target_os = "espidf")))]
        if path.is_symlink() || path.parent().is_some_and(Path::is_symlink) {
            return Err("Файл модуля или папка игр заменены ссылкой".into());
        }
        let mut file = File::open(path)?;
        // fstat has the size. Seeking to EOF could walk a long FAT chain
        // every time the shelf is opened or an action is committed.
        let size = file.metadata()?.len();
        let mut h = [0; HEADER];
        file.read_exact(&mut h)?;
        if &h[..4] != b"FQST" {
            return Err("Неверная сигнатура FQST".into());
        }
        if !matches!(h[4..8], [1, 0, 1, 0] | [2, 0, 2, 0] | [3, 0, 3, 0]) {
            return Err("Неподдерживаемая версия модуля или движка".into());
        }
        let n = word(&h, 12);
        let table = HEADER as u64 + n;
        let count = word(&h, 20);
        if size != word(&h, 8)
            || !(1..=4096).contains(&n)
            || !(1..=65536).contains(&count)
            || table + count * (ENTRY as u64 + 1) > size
        {
            return Err("Некорректный размер модуля, описания или таблицы".into());
        }
        // Strip the contiguous, sorted dictionary suffix from the logical
        // gameplay header. A translation update must never invalidate saves.
        let mut gameplay = h;
        let mut translations = BTreeMap::new();
        if h[4] == 3 {
            let mut row = [0; ENTRY];
            let mut end = size;
            for i in (0..count).rev() {
                file.seek(SeekFrom::Start(table + i * ENTRY as u64))?;
                file.read_exact(&mut row)?;
                if row[0] != 6 {
                    break;
                }
                let start = word(&row, 36);
                let len = word(&row, 40);
                let code = match &row[4..6] {
                    b"en" => "en",
                    b"ru" => "ru",
                    b"kk" => "kk",
                    _ => return Err("Неизвестный язык перевода".into()),
                };
                if i == 0
                    || translations.len() >= 2
                    || translations
                        .first_key_value()
                        .is_some_and(|(&next, _)| next <= code)
                    || start < table + count * ENTRY as u64
                    || start + len != end
                    || !(4..=MANIFEST_LIMIT).contains(&len)
                    || row[1..4] != [0; 3]
                    || row[6..36] != [0; 30]
                {
                    return Err("Некорректная таблица перевода".into());
                }
                translations.insert(code, (start, len, word(&row, 44) as u32));
                end = start;
                let original_size = start - (count - i) * ENTRY as u64;
                gameplay[8..12].copy_from_slice(&(original_size as u32).to_le_bytes());
                gameplay[20..24].copy_from_slice(&(i as u32).to_le_bytes());
            }
        }
        Ok(Self {
            file,
            header: h,
            translations,
            save_key: crc32fast::hash(&gameplay),
            table,
            count,
            size,
        })
    }

    pub(crate) fn metadata_bytes(&mut self) -> Result<Vec<u8>> {
        self.file.seek(SeekFrom::Start(HEADER as u64))?;
        checked(
            &mut self.file,
            self.table - HEADER as u64,
            word(&self.header, 16),
        )
    }

    /// Bound the eager editor before deserializing any pages or dictionary.
    /// Normal play remains indexed and can use much larger modules.
    pub(crate) fn editor_limits(&mut self, data: u64, words: u64) -> Result<()> {
        self.file.seek(SeekFrom::Start(self.table))?;
        let mut used = 0;
        let mut row = [0; ENTRY];
        for _ in 0..self.count {
            self.file.read_exact(&mut row)?;
            let n = word(&row, 40);
            match row[0] {
                3..=5 => used += n,
                6 if n > words => return Err("translations".into()),
                _ => {}
            }
            if used > data {
                return Err("JSON > 208 KiB".into());
            }
        }
        Ok(())
    }

    pub fn metadata(&mut self) -> Result<Metadata> {
        let bytes = self.metadata_bytes()?;
        let meta: Metadata = serde_json::from_slice(&bytes)?;
        if meta.format != u32::from(self.header[4]) || !meta.valid() {
            return Err("Некорректное описание модуля".into());
        }
        Ok(meta)
    }
    pub fn scene(&mut self, key: &str, meta: &Metadata) -> Result<Scene> {
        let scene: Scene = serde_json::from_slice(&self.fetch(1, key)?)?;
        if scene.id != key
            || !text(&scene.title, 25)
            || !text(&scene.phase, 14)
            || !text(&scene.text, 125)
            || scene.art.as_deref().is_some_and(|k| !id(k))
            || scene.ending != scene.choices.is_empty()
            || scene.choices.len() > 4
            || scene.choices.iter().any(|c| !c.valid(meta))
            || (!scene.ending
                && !scene
                    .choices
                    .iter()
                    .any(|c| c.cost.is_empty() && c.need.is_empty()))
        {
            return Err("Некорректные данные сцены".into());
        }
        Ok(scene)
    }
    pub fn image(&mut self, key: &str) -> Result<Vec<u8>> {
        self.fetch(2, key)
    }
    pub fn world(&mut self, expected: u32) -> Result<Vec<u8>> {
        let bytes = self.fetch(3, "world")?;
        if crc32fast::hash(&bytes) != expected {
            return Err("Описание мира не совпадает с модулем".into());
        }
        Ok(bytes)
    }
    pub fn page(&mut self, npc: bool, name: &str, expected: u32) -> Result<Vec<u8>> {
        let data = self.fetch(if npc { 5 } else { 4 }, name)?;
        if crc32fast::hash(&data) != expected {
            return Err(format!("Страница {name} из другой версии мира").into());
        }
        Ok(data)
    }
    pub(crate) fn dictionary(
        &mut self,
        language: &str,
        preview: bool,
    ) -> Result<crate::locale::Dictionary> {
        let (offset, size, crc) = *self
            .translations
            .get(language)
            .ok_or("В модуле нет перевода")?;
        self.file.seek(SeekFrom::Start(offset))?;
        crate::locale::Dictionary::read(&mut self.file, offset, size as u32, crc, preview)
    }
    pub(crate) fn fetch(&mut self, kind: u8, name: &str) -> Result<Vec<u8>> {
        if !valid_id(name.as_bytes()) {
            return Err("неверный идентификатор записи".into());
        }
        let (mut lo, mut hi) = (0, self.count);
        let (mut floor, mut ceiling) = (self.table + self.count * ENTRY as u64, self.size);
        // Both keys and payloads of the remaining search interval are ordered.
        let (mut lower, mut upper) = ([0u8; 36], [255u8; 36]);
        let mut row = [0; ENTRY];
        while lo < hi {
            let mid = (lo + hi) / 2;
            self.file
                .seek(SeekFrom::Start(self.table + mid * ENTRY as u64))?;
            self.file.read_exact(&mut row)?;
            let key = &row[4..36];
            let k = key.iter().position(|c| *c == 0).unwrap_or(key.len());
            let (start, n) = (word(&row, 36), word(&row, 40));
            let end = start + n;
            if row[..36] <= lower[..]
                || row[..36] >= upper[..]
                || row[1..4] != [0; 3]
                || !valid_id(&key[..k])
                || key[k..].iter().any(|c| *c != 0)
                || !matches!(
                    (self.header[4], row[0], n),
                    (1, 1, 1..=16384)
                        | (_, 2, ART_BYTES)
                        | (2, 3, 1..=WORLD_LIMIT)
                        | (3, 3, 1..=MANIFEST_LIMIT)
                        | (3, 4 | 5, 1..=PAGE_LIMIT)
                        | (3, 6, 4..=MANIFEST_LIMIT)
                )
                || start < floor
                || end > ceiling
                || (mid == lo && start != floor)
                || (mid + 1 == hi && end != ceiling)
            {
                return Err(format!("повреждена запись {mid} в таблице").into());
            }
            use std::cmp::Ordering::*;
            match (row[0], &key[..k]).cmp(&(kind, name.as_bytes())) {
                Less => {
                    lower.copy_from_slice(&row[..36]);
                    lo = mid + 1;
                    floor = end;
                }
                Greater => {
                    upper.copy_from_slice(&row[..36]);
                    hi = mid;
                    ceiling = start;
                }
                Equal => {
                    self.file.seek(SeekFrom::Start(start))?;
                    let data = checked(&mut self.file, n, word(&row, 44))?;
                    return Ok(data);
                }
            }
        }
        Err(format!("запись {name} не найдена").into())
    }
}
