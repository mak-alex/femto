//! Stateless controller for the reader's local workshop. A browser owns its
//! draft. Each request resolves an opaque key against the current game shelf.
//! Never accept a filesystem path, a destination ID, uploaded code or saves.
use super::{Draft, copy_number, illustration};
use crate::{Adventure, Result, package, shelf};
use crc32fast::hash;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

pub const MAX_BODY: usize = 640 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Request {
    source_key: Option<String>,
    language: Option<String>,
    id: Option<String>,
    book: Option<Value>,
}

// Do this before serde allocates the tree. In particular, 640 KiB of tiny
// arrays or deeply nested objects must not exhaust PSRAM or the task stack.
fn budget(body: &[u8]) -> Result<()> {
    if body.len() > MAX_BODY {
        return Err("JSON > 640 KiB".into());
    }
    let (mut depth, mut nodes, mut quoted, mut escape) = (0, 0, false, false);
    for &c in body {
        if quoted {
            if escape {
                escape = false;
            } else if c == b'\\' {
                escape = true;
            } else if c == b'"' {
                quoted = false;
            }
            continue;
        }
        match c {
            b'"' => quoted = true,
            b'[' | b'{' => {
                depth += 1;
                nodes += 1;
            }
            b']' | b'}' => depth -= 1,
            b',' => nodes += 1,
            _ => continue,
        }
        if !(0..=20).contains(&depth) || nodes > 16_384 {
            return Err("JSON complexity".into());
        }
    }
    Ok(())
}

// This is a stale-selection check, not the HTTP access token. The module
// header includes the metadata CRC, which includes the world fingerprint.
fn key(a: &Adventure) -> String {
    let name = a.path.file_name().unwrap_or_default().as_encoded_bytes();
    format!("{:08x}{:08x}", hash(name), hash(&a.header))
}

fn resolve(root: &Path, selected: &str) -> Result<Adventure> {
    if selected.len() != 16 || !selected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("sourceKey".into());
    }
    let mut games = shelf(root, false)?
        .into_iter()
        .filter(|a| a.editable() && key(a) == selected);
    let a = games.next().ok_or("sourceKey")?;
    if games.next().is_some() {
        return Err("sourceKey".into());
    }
    Ok(a)
}

fn encode(reply: &impl Serialize) -> Result<Vec<u8>> {
    let bytes = serde_json::to_vec(reply)?;
    if bytes.len() > MAX_BODY {
        return Err("JSON > 640 KiB".into());
    }
    Ok(bytes)
}

fn project(draft: Draft) -> Result<Vec<u8>> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Project {
        source_key: Option<String>,
        art: BTreeMap<String, bool>,
        book: Value,
    }
    let art = draft
        .art_keys()?
        .into_iter()
        .map(|k| (k.to_owned(), true))
        .collect();
    let other = draft.alternate();
    let mut book = draft.data;
    if !draft.words.is_empty() {
        book["translations"] = json!({});
        book["translations"][draft.language] = Value::Object(
            draft
                .words
                .into_iter()
                .map(|(k, v)| (k, Value::String(v)))
                .collect(),
        );
    }
    if !draft.other.is_empty() {
        book["translations"][other] = Value::Object(
            draft
                .other
                .into_iter()
                .map(|(k, v)| (k, Value::String(v)))
                .collect(),
        );
    }
    encode(&Project {
        source_key: draft.source.as_ref().map(key),
        art,
        book,
    })
}

fn edit(source: Option<Adventure>, mut book: Value) -> Result<Draft> {
    if book["format"] != 3 || !book["world"].is_object() {
        return Err("FQST v3".into());
    }
    let (id, revision) = source
        .as_ref()
        .map_or(("story", 1), |a| (a.id.as_str(), a.revision));
    if book["id"] != id || book["revision"] != revision {
        return Err("sourceKey".into());
    }
    let meta = book.as_object_mut().ok_or("metadata")?;
    meta.remove("translation_review");
    let mut maps = BTreeMap::new();
    if let Some(dict) = meta.remove("translations") {
        let Value::Object(map) = dict else {
            return Err("translations".into());
        };
        if !(1..=2).contains(&map.len()) {
            return Err("translations".into());
        }
        for (code, pairs) in map {
            let mut words = BTreeMap::new();
            let language = match code.as_str() {
                "kk" => "kk",
                "en" => "en",
                "ru" => "ru",
                _ => return Err("translations".into()),
            };
            let Value::Object(pairs) = pairs else {
                return Err("translations".into());
            };
            for (k, v) in pairs {
                let Value::String(v) = v else {
                    return Err("translation".into());
                };
                words.insert(k, v);
            }
            maps.insert(language, words);
        }
    }
    Draft::from_maps(source, book, maps)
}

/// `list`, `open`, `new`, `check`, `publish` return UTF-8 JSON. `art` returns
/// one raw 432×164 1-bit bitmap. The caller authenticates the local session
/// and limits request length *before* reading its body.
pub fn handle(root: &Path, op: &str, body: &[u8]) -> Result<Vec<u8>> {
    budget(body)?;
    let req: Request = serde_json::from_slice(body)?;
    let source = || {
        req.source_key
            .as_deref()
            .map(|k| resolve(root, k))
            .transpose()
    };
    match op {
        "list" => {
            let entries = shelf(root, false)?;
            let games = entries
                .iter()
                .enumerate()
                .filter(|(_, a)| a.editable())
                .map(|(i, a)| {
                    json!({
                        "sourceKey":key(a),
                        "id":a.id,
                        "copy":copy_number(&entries,i),
                        "title":a.title,
                        "author":a.author,
                        "revision":a.revision,
                    })
                })
                .collect::<Vec<_>>();
            encode(&json!({"games":games}))
        }
        "new" => project(Draft::localized(req.language.as_deref().unwrap_or("ru"))),
        "open" => project(Draft::open(&source()?.ok_or("sourceKey")?)?),
        "art" => {
            let id = req.id.as_deref().filter(|id| package::id(id)).ok_or("id")?;
            let mut package = source()?.map(|a| a.open()).transpose()?;
            illustration(package.as_mut(), id)
        }
        "check" | "publish" => {
            // Drop the JSON tree before checking shelf capacity for publish.
            let trial = edit(source()?, req.book.ok_or("book")?)?.stage(root)?;
            let size = trial.path.metadata()?.len();
            if op == "publish" {
                let (id, copy) = trial.publish_info()?;
                encode(&json!({"ok":true,"size":size,"id":id,"copy":copy}))
            } else {
                encode(&json!({"ok":true,"size":size}))
            }
        }
        _ => Err("op".into()),
    }
}
