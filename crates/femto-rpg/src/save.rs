//! Two alternating slots. Only the inactive file can be modified during a
//! commit, including when the player replaces a finished game.
use crate::{Adventure, Result, game::State, package::Metadata};
use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::PathBuf,
};

const MAGIC: &[u8; 4] = b"FQS1";
fn limit(a: &Adventure) -> usize {
    match a.header[4] {
        3 => 512 * 1024,
        2 => 12 * 1024,
        _ => 4096,
    }
}

pub(crate) fn slot(a: &Adventure, n: u64) -> PathBuf {
    a.saves.join(format!(
        "{}.{}.{:08x}.{}.sav",
        a.id,
        a.revision,
        a.save_key,
        n % 2
    ))
}

fn load_latest(a: &Adventure, meta: &Metadata, allow_restart: bool) -> Result<Option<Box<State>>> {
    if a.id != meta.id || a.revision != meta.revision {
        return Err("Модуль не соответствует сохранению".into());
    }
    #[cfg(all(unix, not(target_os = "espidf")))]
    if a.saves.is_symlink() {
        return Err("Папка сохранений не может быть ссылкой".into());
    }
    let mut invalid = false;
    let mut best: Option<Box<State>> = None;
    for n in 0..2 {
        let path = slot(a, n);
        #[cfg(all(unix, not(target_os = "espidf")))]
        if path.is_symlink() {
            return Err("Сохранение не может быть ссылкой".into());
        }
        let f = match File::open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        let mut data = Vec::new();
        f.take(limit(a) as u64 + 1).read_to_end(&mut data)?;
        let s = decode(&data, limit(a))
            .filter(|s| s.generation > 0 && s.generation % 2 == n && s.valid(a, meta));
        if let Some(s) = s {
            if best
                .as_ref()
                .is_none_or(|old| old.generation < s.generation)
            {
                best = Some(s);
            }
        } else {
            invalid = true;
        }
    }
    if invalid && best.is_none() && !allow_restart {
        return Err("Сохранение повреждено или относится к другой версии игры".into());
    }
    Ok(best)
}

fn decode(data: &[u8], limit: usize) -> Option<Box<State>> {
    if !(9..=limit).contains(&data.len()) || !data.starts_with(MAGIC) {
        return None;
    }
    let (body, tail) = data.split_at(data.len() - 4);
    if crc32fast::hash(body).to_le_bytes() != tail {
        return None;
    }
    serde_json::from_slice(&body[4..]).ok()
}

pub(crate) fn load(a: &Adventure, meta: &Metadata) -> Result<Option<Box<State>>> {
    load_latest(a, meta, false)
}

pub(crate) fn commit(
    a: &Adventure,
    meta: &Metadata,
    next: &mut State,
    restart: bool,
) -> Result<()> {
    if !next.valid(a, meta) {
        return Err("Некорректное сохранение игры".into());
    }
    let generation = load_latest(a, meta, restart)?.map_or(0, |s| s.generation);
    if !restart && generation != next.generation {
        return Err("Партия изменилась. Откройте её заново".into());
    }
    next.generation = generation.checked_add(1).ok_or("Превышен предел записей")?;
    let mut data = MAGIC.to_vec();
    serde_json::to_writer(&mut data, &*next)?;
    data.extend(crc32fast::hash(&data).to_le_bytes());
    if data.len() > limit(a) {
        return Err("Слишком большое сохранение".into());
    }
    fs::create_dir_all(&a.saves)?;
    #[cfg(all(unix, not(target_os = "espidf")))]
    if !a.saves.symlink_metadata()?.is_dir() {
        return Err("Некорректная папка сохранений".into());
    }
    let path = slot(a, next.generation);
    // A first save without explicit restart must create its slot exclusively,
    // even if another process started after the generation check.
    if (restart || generation > 0)
        && let Err(e) = fs::remove_file(&path)
        && e.kind() != ErrorKind::NotFound
    {
        return Err(e.into());
    }
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(&data)?;
    file.sync_all()?;
    drop(file);
    #[cfg(all(unix, not(target_os = "espidf")))]
    File::open(&a.saves)?.sync_all()?;
    Ok(())
}
