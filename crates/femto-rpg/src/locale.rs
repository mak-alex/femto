//! The simulation always runs against the author's original IDs and strings.
//! Only display data is translated. A module may supply two translations in
//! record 6. Keep eight bytes per key, read the requested sentences on demand,
//! and drop the file as soon as the current screen has been constructed.
use crate::{
    Adventure, Result, Role, View,
    package::{self, Package},
};
use std::{
    fs::{self, File, OpenOptions},
    io::{BufReader, Read, Seek, SeekFrom, Write},
    sync::Arc,
};

mod english;
mod kazakh;

#[derive(Debug, Clone, Default)]
pub(crate) struct Locale {
    language: Option<&'static str>,
    translated: bool,
    dictionary: Option<Arc<Dictionary>>,
}

#[derive(Debug)]
pub(crate) struct Dictionary {
    offset: u64,
    size: u32,
    entries: Vec<(u32, u32)>,
}

fn word(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

impl Dictionary {
    pub(crate) fn read(
        file: &mut File,
        offset: u64,
        size: u32,
        checksum: u32,
        preview: bool,
    ) -> Result<Self> {
        let mut file = BufReader::with_capacity(8192, file);
        const INVALID: &str = "Повреждён перевод игры";
        let mut crc = crc32fast::Hasher::new();
        let mut bytes = [0; 8];
        file.read_exact(&mut bytes[..4])?;
        crc.update(&bytes[..4]);
        let count = word(&bytes);
        if count > 16_384 || size < 4 + count * 11 {
            return Err(INVALID.into());
        }
        let mut entries = Vec::with_capacity(count as usize);
        for i in 0..count {
            file.read_exact(&mut bytes)?;
            crc.update(&bytes);
            let (key, start) = (word(&bytes), word(&bytes[4..]));
            if start >= size
                || i == 0 && start != 4 + count * 8
                || entries
                    .last()
                    .is_some_and(|&(prev, p)| key < prev || start <= p)
            {
                return Err(INVALID.into());
            }
            entries.push((key, start));
        }
        let dict = Self {
            offset,
            size,
            entries,
        };
        // The shelf only needs three fields. Defer reading the body and
        // checking its CRC to opening the adventure.
        if preview {
            return Ok(dict);
        }
        let mut buffer = Vec::new();
        for (i, &(key, _)) in dict.entries.iter().enumerate() {
            let n = dict.length(i);
            if !(3..=8192).contains(&n) {
                return Err(INVALID.into());
            }
            buffer.resize(n, 0);
            file.read_exact(&mut buffer)?;
            crc.update(&buffer);
            let (source, target) = std::str::from_utf8(&buffer)?
                .split_once('\0')
                .ok_or(INVALID)?;
            if !package::text(source, 1024)
                || !package::text(target, 512)
                || crc32fast::hash(source.as_bytes()) != key
            {
                return Err(INVALID.into());
            }
        }
        if crc.finalize() != checksum || count == 0 && size != 4 {
            return Err(INVALID.into());
        }
        Ok(dict)
    }

    fn length(&self, i: usize) -> usize {
        (self.entries.get(i + 1).map_or(self.size, |x| x.1) - self.entries[i].1) as usize
    }
}

pub(crate) struct Translator<'a> {
    language: Option<&'static str>,
    dictionary: Option<(&'a Dictionary, Package)>,
    buffer: Vec<u8>,
}

impl Translator<'_> {
    fn authored<'s>(&'s mut self, key: &str) -> Option<&'s str> {
        if let Some((dict, pkg)) = self.dictionary.as_mut() {
            let hash = crc32fast::hash(key.as_bytes());
            let start = dict.entries.partition_point(|&(h, _)| h < hash);
            for i in start..dict.entries.len() {
                let (candidate, pos) = dict.entries[i];
                if candidate != hash {
                    break;
                }
                let n = dict.length(i);
                if !(3..=8192).contains(&n) {
                    return None;
                }
                self.buffer.resize(n, 0);
                pkg.file
                    .seek(SeekFrom::Start(dict.offset + u64::from(pos)))
                    .ok()?;
                pkg.file.read_exact(&mut self.buffer).ok()?;
                if self.buffer.starts_with(key.as_bytes()) && self.buffer.get(key.len()) == Some(&0)
                {
                    let target = std::str::from_utf8(&self.buffer[key.len() + 1..]).ok()?;
                    return package::text(target, 512).then_some(target);
                }
            }
        }
        None
    }

    fn exact<'s>(&'s mut self, key: &str) -> Option<&'s str> {
        let language = self.language;
        self.authored(key).or_else(|| match language {
            Some("en") => english::phrase(key),
            Some("kk") => kazakh::phrase(key),
            _ => None,
        })
    }

    fn story(&mut self, text: &mut String) {
        if let Some(replacement) = self.authored(text) {
            text.replace_range(.., replacement);
        }
    }

    // Most fields are a single authored sentence. Composite labels and saved
    // combat logs interleave names, numbers and system messages. Match only
    // complete phrases on word boundaries, preserving punctuation and numbers.
    fn translate(&mut self, text: &mut String) {
        if text.is_empty() || (self.language.is_none() && self.dictionary.is_none()) {
            return;
        }
        if let Some(replacement) = self.exact(text) {
            text.replace_range(.., replacement);
            return;
        }
        let mut rest = text.as_str();
        let mut out = String::new();
        while !rest.is_empty() {
            let first = rest.chars().next().unwrap();
            if first.is_alphabetic() || first == '«' || first == '−' {
                let mut found = false;
                // System fragments and place names are short. Try full authored
                // text first, e.g. a story following a journal notification.
                let prefix = rest
                    .char_indices()
                    .nth(130)
                    .map_or(rest, |(i, _)| &rest[..i]);
                for end in (rest.len() <= 4096)
                    .then_some(rest.len())
                    .into_iter()
                    .chain(
                        prefix
                            .char_indices()
                            .rev()
                            .filter_map(|(i, c)| (i > 0 && !c.is_alphanumeric()).then_some(i)),
                    )
                {
                    if let Some(replacement) = self.exact(&rest[..end]) {
                        out.push_str(replacement);
                        rest = &rest[end..];
                        found = true;
                        break;
                    }
                }
                if found {
                    continue;
                }
                // No partial word substitutions in untranslated authored
                // prose. Leave the whole line in its original language.
                if self.language.is_some() && ('\u{0400}'..='\u{04ff}').contains(&first) {
                    return;
                }
            }
            let n = if first.is_alphabetic() {
                rest.find(|c: char| !c.is_alphabetic())
                    .unwrap_or(rest.len())
            } else {
                first.len_utf8()
            };
            out.push_str(&rest[..n]);
            rest = &rest[n..];
        }
        *text = out;
    }
    pub(crate) fn role(&mut self, role: &mut Role) {
        self.story(&mut role.label);
        self.story(&mut role.hint);
        self.story(&mut role.story);
    }
}

impl Adventure {
    /// Alternate text available in addition to the author's original.
    pub fn translation(&self) -> Option<&'static str> {
        self.languages.first().copied()
    }

    /// Alternate dictionaries are indexed separately. Only the selected
    /// dictionary is read from the card when starting or changing a game.
    pub fn translations(&self) -> &[&'static str] {
        &self.languages
    }

    /// Apply a language to this entry and future games started from it.
    /// Reconstruct shelf fields from the canonical package on every change.
    pub fn set_language(&mut self, language: &str) -> Result<()> {
        self.apply_language(language, false)
    }

    /// Only title, author and blurb. No dictionary is kept on the shelf.
    pub fn preview_language(&mut self, language: &str) -> Result<()> {
        self.apply_language(language, true)
    }

    fn apply_language(&mut self, language: &str, preview: bool) -> Result<()> {
        let system = match language {
            "ru" => None,
            "en" => Some("en"),
            "kk" => Some("kk"),
            _ => return Err("Неизвестный язык игры".into()),
        };
        if !self.languages.contains(&language)
            && self.locale.dictionary.is_none()
            && !self.locale.translated
        {
            self.locale.language = system;
            return Ok(());
        }
        let mut pkg = self.open()?;
        let meta = pkg.metadata()?;
        let dictionary = if self.languages.contains(&language) {
            Some(Arc::new(pkg.dictionary(language, preview)?))
        } else {
            None
        };
        drop(pkg);
        self.locale = Locale {
            translated: dictionary.is_some(),
            dictionary,
            language: system,
        };
        let mut tr = self.translator();
        let (mut title, mut blurb, mut author) = (meta.title, meta.blurb, meta.author);
        tr.story(&mut title);
        tr.story(&mut blurb);
        tr.story(&mut author);
        self.title = title;
        self.author = author;
        if preview {
            self.release_translation();
        }
        self.blurb = blurb;
        Ok(())
    }

    /// Release the index when this entry scrolls off the shelf.
    pub fn release_translation(&mut self) {
        self.locale.dictionary = None;
    }

    pub(crate) fn translator(&self) -> Translator<'_> {
        Translator {
            language: self.locale.language,
            dictionary: self
                .locale
                .dictionary
                .as_deref()
                .and_then(|dict| Some((dict, self.open().ok()?))),
            buffer: Vec::new(),
        }
    }

    pub(crate) fn translate_view(&self, view: &mut View) {
        if self.locale.language.is_none() && self.locale.dictionary.is_none() {
            return;
        }
        let mut tr = self.translator();
        tr.role(&mut view.role);
        tr.story(&mut view.name);
        for value in &mut view.skills {
            tr.story(value);
        }
        for (item, _) in &mut view.items {
            tr.story(item);
        }
        let story = view.ending
            || view
                .mud
                .as_ref()
                .is_none_or(|m| !m.detail && m.menu == crate::MudMenu::Room);
        if story {
            tr.story(&mut view.title);
            tr.story(&mut view.text);
        }
        if let Some(mud) = &mut view.mud {
            tr.story(&mut mud.room);
            for value in [
                &mut mud.objective,
                &mut mud.objective_text,
                &mut mud.weapon,
                &mut mud.armor,
            ]
            .into_iter()
            .flatten()
            {
                tr.story(value);
            }
            for value in &mut mud.nearby {
                tr.story(value);
            }
            if let Some(voice) = &mut mud.voice {
                tr.story(&mut voice.name);
                tr.story(&mut voice.text);
            }
            if let Some(battle) = &mut mud.battle {
                tr.story(&mut battle.name);
            }
        }
        let mut text = |value: &mut String| tr.translate(value);
        if !story {
            text(&mut view.title);
            text(&mut view.text);
        }
        text(&mut view.phase);
        for choice in &mut view.choices {
            text(&mut choice.label);
            text(&mut choice.hint);
        }
        if let Some(roll) = &mut view.roll {
            text(&mut roll.label);
            text(&mut roll.skill);
            text(&mut roll.text);
        }
        let Some(mud) = view.mud.as_mut() else {
            return;
        };
        for value in &mut mud.log {
            text(value);
        }
        mud.message = mud.log.first().cloned().unwrap_or_default();
        if let Some(battle) = &mut mud.battle {
            text(&mut battle.intent);
        }
        if let Some(tactics) = &mut mud.tactics {
            text(&mut tactics.condition);
            for value in tactics.skills.iter_mut().chain(&mut tactics.companions) {
                text(value);
            }
        }
    }

    /// Language is independent of the two alternating save slots and revision.
    pub fn preferred_language(&self) -> Option<&'static str> {
        if !package::id(&self.id) {
            return None;
        }
        #[cfg(not(target_os = "espidf"))]
        if self.saves.is_symlink() {
            return None;
        }
        let path = self.saves.join(format!("{}.lang", self.id));
        #[cfg(not(target_os = "espidf"))]
        if !path.symlink_metadata().ok()?.is_file() {
            return None;
        }
        let mut bytes = [0; 2];
        File::open(path).ok()?.read_exact(&mut bytes).ok()?;
        match &bytes {
            b"ru" => Some("ru"),
            b"en" => Some("en"),
            b"kk" => Some("kk"),
            _ => None,
        }
    }

    pub fn prefer_language(&self, code: Option<&str>) -> Result<()> {
        if !package::id(&self.id) || !matches!(code, None | Some("ru" | "en" | "kk")) {
            return Err("Невозможно сохранить язык игры".into());
        }
        #[cfg(not(target_os = "espidf"))]
        if self.saves.is_symlink() {
            return Err("Папка сохранений не может быть ссылкой".into());
        }
        fs::create_dir_all(&self.saves)?;
        let path = self.saves.join(format!("{}.lang", self.id));
        let tmp = path.with_extension("lang.tmp");
        if tmp.is_file() {
            fs::remove_file(&tmp)?;
        }
        let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(code.unwrap_or("--").as_bytes())?;
        file.sync_all()?;
        drop(file);
        #[cfg(target_os = "espidf")]
        if path.exists() {
            fs::remove_file(&path)?;
        }
        fs::rename(tmp, path)?;
        Ok(())
    }
}
