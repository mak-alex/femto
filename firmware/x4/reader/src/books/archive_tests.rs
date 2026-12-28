use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn put(header: &mut [u8], at: usize, value: u32) {
    header[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
pub(crate) fn fixture(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut result = Vec::new();
    let mut central = Vec::new();
    for (name, raw) in entries {
        let mut h = [0; 30];
        h[..4].copy_from_slice(b"PK\x03\x04");
        h[4] = 20;
        put(&mut h, 14, crc32(0, raw));
        put(&mut h, 18, raw.len() as u32);
        put(&mut h, 22, raw.len() as u32);
        put(&mut h, 26, name.len() as u32);
        let mut c = [0; 46];
        c[..4].copy_from_slice(b"PK\x01\x02");
        c[6..32].copy_from_slice(&h[4..]);
        put(&mut c, 42, result.len() as u32);
        result.extend(h);
        result.extend(name.as_bytes());
        result.extend(*raw);
        central.extend(c);
        central.extend(name.as_bytes());
    }
    let mut end = [0; 22];
    end[..4].copy_from_slice(b"PK\x05\x06");
    put(&mut end, 8, entries.len() as u32 * 65537);
    put(&mut end, 12, central.len() as u32);
    put(&mut end, 16, result.len() as u32);
    result.extend(central);
    result.extend(end);
    result
}

pub(crate) fn file(data: &[u8]) -> File {
    static ID: AtomicUsize = AtomicUsize::new(0);
    let name = std::env::temp_dir().join(format!(
        "folioink-archive-{}-{}",
        std::process::id(),
        ID.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&name, data).unwrap();
    let mut path = super::super::Path::root();
    path.len = 0;
    path.push(name.to_str().unwrap()).unwrap();
    let handle = File::open(&path, false).unwrap();
    std::fs::remove_file(name).unwrap();
    handle
}

#[test]
fn stored_seek_partial_and_crc() {
    assert_eq!(crc32(crc32(0, b"1234"), b"56789"), 0xcbf43926);
    let bytes = fixture(&[("a", b"ignored"), ("dir/Қ", b"chunked")]);
    let mut source = file(&bytes);
    let mut z = Archive::new(&mut source).unwrap();
    let entry = z.find("dir/Қ").unwrap();
    assert!(
        z.reader_at(entry.offset)
            .is_some_and(|(member, _)| member == entry)
    );
    let mut s = z.reader(entry).unwrap();
    let mut out = [0; 4];
    assert_eq!(s.read(&mut source, &mut out), Some(4));
    assert_eq!(&out, b"chun");
    assert_eq!(s.chunk(), b"ked");
    assert_eq!(s.read(&mut source, &mut out), Some(3));
    assert_eq!(s.read(&mut source, &mut out), Some(0));
    assert!(size_of::<Stream>() <= 80);
}

#[test]
fn scan_checks_names_across_sector_edges_and_skips_large_zip_comments() {
    let long = "a".repeat(NAME);
    let names: Vec<String> = (0..155).map(|n| format!("chapter-{n:03}.xml")).collect();
    let mut entries: Vec<(&str, &[u8])> = names.iter().map(|s| (s.as_str(), &b"x"[..])).collect();
    entries.insert(70, (&long, b"edge"));
    let mut bytes = fixture(&entries);
    let end = bytes.len() - 22;
    let base = word(&bytes, end + 16) as usize;
    let skip = 10_000u16;
    let first = base + CENTRAL_HEADER + names[0].len();
    put(&mut bytes, end + 12, (end - base) as u32 + u32::from(skip));
    bytes[base + 32..base + 34].copy_from_slice(&skip.to_le_bytes());
    bytes.splice(first..first, vec![0; skip as usize]);
    let mut source = file(&bytes);
    let mut zip = Archive::new(&mut source).unwrap();
    let mut i = 0;
    zip.for_each(|key, _| {
        assert_eq!(entries[i].0, key);
        i += 1;
        Some(())
    })
    .unwrap();
    assert_eq!(i, entries.len());
    let member = zip.find(&long).unwrap();
    let mut check = Vec::new();
    zip.stream(member, |s| {
        check.extend_from_slice(s);
        Some(())
    })
    .unwrap();
    assert_eq!(check, b"edge");
    // A malformed name in the last window must still invalidate a lookup
    // that matched in the first window.
    let last = bytes.len() - 23;
    bytes[last] = 0;
    assert!(
        Archive::new(&mut file(&bytes))
            .unwrap()
            .find(&names[0])
            .is_none()
    );
}

#[test]
fn reject_bad_headers_paths_and_crc() {
    let valid = fixture(&[("a", b"chapter")]);
    let parse = |data: &[u8]| -> Option<()> {
        let mut f = file(data);
        let mut z = Archive::new(&mut f)?;
        let m = z.find("a")?;
        z.stream(m, |_| Some(()))
    };
    assert!(parse(&valid).is_some());
    for at in [
        0,
        6,
        8,
        14,
        18,
        22,
        26,
        30,
        31,
        38,
        46,
        48,
        58,
        80,
        valid.len() - 10,
    ] {
        let mut broken = valid.clone();
        broken[at] ^= 1;
        assert!(parse(&broken).is_none(), "{at}");
    }
    for name in ["../b", "/x", "x\\y", "a", "b//c"] {
        assert!(parse(&fixture(&[("a", b"ok"), (name, b"bad")])).is_none());
    }
}

#[test]
fn compressed_wrap_and_resume() {
    // Raw DEFLATE with two stored blocks and an output window wrap.
    let raw: Vec<u8> = (0..70001).map(|n| n as u8).collect();
    let mut packed = Vec::new();
    for (i, block) in raw.chunks(40000).enumerate() {
        packed.push(i as u8);
        let len = block.len() as u16;
        packed.extend(len.to_le_bytes());
        packed.extend((!len).to_le_bytes());
        packed.extend(block);
    }
    let mut bytes = fixture(&[("a", &packed)]);
    let cd = 31 + packed.len();
    for at in [8, cd + 10] {
        bytes[at] = 8;
        put(&mut bytes, at + 6, crc32(0, &raw));
        put(&mut bytes, at + 14, raw.len() as u32);
    }
    let mut f = file(&bytes);
    let mut z = Archive::new(&mut f).unwrap();
    let m = z.find("a").unwrap();
    let mut stream = z.reader(m).unwrap();
    let mut output = Vec::new();
    loop {
        let chunk = stream.next(&mut f).unwrap();
        if chunk.is_empty() {
            break;
        }
        output.extend_from_slice(chunk);
        assert!(f.seek(0));
    }
    assert_eq!(output, raw);
    bytes[31] = 0x07;
    let mut f = file(&bytes);
    let mut z = Archive::new(&mut f).unwrap();
    assert!(z.stream(m, |_| Some(())).is_none());
}
