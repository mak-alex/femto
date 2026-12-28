//! Export a snapshot for INPX readers without copying or repacking any books.
//! Field conventions: https://github.com/shemanaev/DotOPDS/wiki/INPX-format
use crate::{
    Error, Result,
    state::{Library, LibraryEntry, replace_file},
};
use std::{
    fs::{self, File},
    io::{BufWriter, Read, Seek, SeekFrom, Write},
    path::{Component, Path},
    time::{SystemTime, UNIX_EPOCH},
};

const NAME: &str = "folioink.inpx";
const COMMENT: &[u8] = b"FolioInk catalog export v1";
const STRUCTURE: &[u8] =
    b"AUTHOR;GENRE;TITLE;SERIES;SERNO;FILE;SIZE;LIBID;DEL;EXT;DATE;LANG;FOLDER;\r\n";
const SEP: char = '\x04';

fn invalid(reason: &str) -> Error {
    Error::Document(format!("INPX: {reason}"))
}

/// Create or replace FolioInk's own `folioink.inpx`. Reject partial scans, stale
/// paths and other programs' files before publishing anything.
pub fn export(root: &Path, library: &Library) -> Result<()> {
    if library.truncated || library.entries.len() > 4096 {
        return Err(Error::Limit("incomplete library"));
    }
    let root = root.canonicalize()?;
    let path = root.join(NAME);
    check_target(&path)?;
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut temp = root.join(".folioink.inpx.tmp");
    let mut slot = 0;
    let file = loop {
        match options.open(&temp) {
            Ok(file) => break file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && slot < 16 => {
                slot += 1;
                temp = root.join(format!(".folioink.inpx.{slot}.tmp"));
            }
            Err(e) => return Err(e.into()),
        }
    };
    let result = (|| -> Result<()> {
        let mut out = BufWriter::with_capacity(8192, file);
        archive(&mut out, &root, library)?;
        out.flush()?;
        out.get_ref().sync_all()?;
        drop(out);
        check_target(&path)?;
        replace_file(&temp, &path)?;
        #[cfg(all(unix, not(target_os = "espidf")))]
        File::open(&root)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn check_target(path: &Path) -> Result<()> {
    let meta = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        result => result?,
    };
    // Our ZIP comment is outside the records consumed by INPX readers.
    let mut end = [0; 22 + COMMENT.len()];
    if meta.is_file() && meta.len() >= end.len() as u64 {
        let mut file = File::open(path)?;
        file.seek(SeekFrom::End(-(end.len() as i64)))?;
        file.read_exact(&mut end)?;
        if end.starts_with(b"PK\x05\x06\0\0\0\0\x04\0\x04\0")
            && end[20..22] == (COMMENT.len() as u16).to_le_bytes()
            && &end[22..] == COMMENT
        {
            return Ok(());
        }
    }
    Err(invalid("folioink.inpx belongs to another collection"))
}

// INPX uses colon-separated lists and comma-separated name parts. Display
// bylines have no structured surname field, so respect explicit "Last, First"
// order and otherwise treat the last word as a surname.
fn author(out: &mut String, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    let (last, given) = name.split_once(',').unwrap_or_else(|| {
        name.rsplit_once(' ')
            .map_or((name, ""), |(given, last)| (last, given))
    });
    let given = given.trim();
    let (first, middle) = given.split_once([',', ' ']).unwrap_or((given, ""));
    for (part, separator) in [(last, ','), (first, ','), (middle, ':')] {
        out.extend(part.trim().chars().map(|c| {
            if matches!(c, ',' | ':') || c.is_control() {
                ' '
            } else {
                c
            }
        }));
        out.push(separator);
    }
}

fn record(out: &mut String, root: &Path, entry: &LibraryEntry, id: usize) -> Result<()> {
    let path = &entry.path;
    if !crate::library_cache::safe_path(root, path) {
        return Err(invalid("outside library"));
    }
    // On Picco the INPX stays inside folioink, but records from both shelves
    // use card-relative names so consumers never have to resolve "..".
    let base = crate::state::card::mount(root).unwrap_or(root);
    let relative = path
        .strip_prefix(base)
        .map_err(|_| invalid("outside library"))?;
    if !relative
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
        || !relative
            .to_str()
            .is_some_and(|s| s.len() <= 1024 && !s.chars().any(|c| c.is_control() || c == '\\'))
        || !crate::document::is_book(path)
        || path.canonicalize()? != *path
    {
        return Err(invalid("unsafe book path"));
    }
    let file = fs::metadata(path)?;
    if !file.is_file() {
        return Err(invalid("book is not a regular file"));
    }
    let filename = relative
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| invalid("filename"))?;
    let folder = relative.parent().and_then(|p| p.to_str()).unwrap_or("");
    let (stem, ext) = filename
        .rsplit_once('.')
        .ok_or_else(|| invalid("extension"))?;
    let (stem, ext) = if ext.eq_ignore_ascii_case("zip") {
        // Preserve the physical name, including the compound extension.
        filename.split_at(stem.len() - ".fb2".len())
    } else {
        (stem, ext)
    };
    let m = &entry.metadata;
    if m.title.len() > 1024 || m.author.len() > 1024 || m.language.len() > 128 || !m.tags.valid() {
        return Err(Error::Limit("INPX metadata"));
    }
    out.clear();
    if m.tags.authors.is_empty() {
        author(out, &m.author);
    } else {
        for name in &m.tags.authors {
            author(out, name);
        }
    }
    out.push(SEP);
    for genre in &m.tags.genres {
        out.push_str(&genre.replace(':', " "));
        out.push(':');
    }
    out.push(SEP);
    let series = m.tags.series.first();
    // SERNO is numeric. Preserve the book's original label in the catalog.
    let number = series.and_then(|s| s.number.as_deref()).unwrap_or("");
    let converted;
    let number = if number.parse::<u32>().is_ok() {
        number
    } else if let Some(value) = crate::document::roman(number) {
        converted = value.to_string();
        &converted
    } else {
        ""
    };
    let size = file.len().to_string();
    let id = id.to_string();
    for value in [
        m.title.as_str(),
        series.map_or("", |s| s.name.as_str()),
        number,
        stem,
        &size,
        &id,
        "",
        ext.trim_start_matches('.'),
        "",
        &m.language,
        folder,
    ] {
        out.extend(value.chars().map(|c| if c.is_control() { ' ' } else { c }));
        out.push(SEP);
    }
    out.push_str("\r\n");
    Ok(())
}

/// Four stored ZIP members. Stream one record at a time, then patch the local
/// checksum and size. Only the fixed-size directory and one row stay in RAM.
fn archive(out: &mut BufWriter<File>, root: &Path, library: &Library) -> Result<()> {
    let mixed = library.entries.iter().any(|e| {
        e.path.extension().is_some_and(|ext| {
            ext.eq_ignore_ascii_case("txt")
                || ext.eq_ignore_ascii_case("epub")
                || ext.eq_ignore_ascii_case("opub")
        })
    });
    let collection = format!(
        "FolioInk\r\nfolioink\r\n{}\r\nFolioInk library\r\n",
        u8::from(mixed)
    );
    let version = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let version = format!("{version}\r\n");
    let mut directory = Vec::new();
    for (name, data) in [
        ("collection.info", Some(collection.as_bytes())),
        ("version.info", Some(version.as_bytes())),
        ("structure.info", Some(STRUCTURE)),
        ("folioink.inp", None),
    ] {
        let offset = out.stream_position()? as u32;
        let mut fields = [0; 26];
        fields[0..2].copy_from_slice(&20u16.to_le_bytes());
        fields[2..4].copy_from_slice(&0x0800u16.to_le_bytes()); // UTF-8
        fields[8..10].copy_from_slice(&33u16.to_le_bytes()); // DOS 1980-01-01
        fields[22..24].copy_from_slice(&(name.len() as u16).to_le_bytes());
        out.write_all(b"PK\x03\x04")?;
        out.write_all(&fields)?;
        out.write_all(name.as_bytes())?;
        let mut crc = crc32fast::Hasher::new();
        let mut size = 0u32;
        let mut append = |bytes: &[u8]| -> Result<()> {
            out.write_all(bytes)?;
            crc.update(bytes);
            size += bytes.len() as u32;
            Ok(())
        };
        if let Some(data) = data {
            append(data)?;
        } else {
            let mut row = String::new();
            for (i, entry) in library.entries.iter().enumerate() {
                record(&mut row, root, entry, i + 1)?;
                append(row.as_bytes())?;
            }
        }
        fields[10..14].copy_from_slice(&crc.finalize().to_le_bytes());
        fields[14..18].copy_from_slice(&size.to_le_bytes());
        fields[18..22].copy_from_slice(&size.to_le_bytes());
        let end = out.stream_position()?;
        out.seek(SeekFrom::Start(offset as u64 + 14))?;
        out.write_all(&fields[10..22])?;
        out.seek(SeekFrom::Start(end))?;
        directory.extend(b"PK\x01\x02");
        directory.extend(20u16.to_le_bytes());
        directory.extend(fields);
        directory.extend([0; 10]);
        directory.extend(offset.to_le_bytes());
        directory.extend(name.bytes());
    }
    let start = out.stream_position()? as u32;
    out.write_all(&directory)?;
    out.write_all(b"PK\x05\x06\0\0\0\0\x04\0\x04\0")?;
    out.write_all(&(directory.len() as u32).to_le_bytes())?;
    out.write_all(&start.to_le_bytes())?;
    out.write_all(&(COMMENT.len() as u16).to_le_bytes())?;
    out.write_all(COMMENT)?;
    Ok(())
}
