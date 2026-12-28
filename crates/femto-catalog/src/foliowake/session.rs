//! The LAN reader sends text blocks, not a downloadable file. A worker
//! owns an entire open/read/close cycle so leaving the menu can't strand
//! a live session while the user reads an already received chapter.
use super::{parse_url, request, valid_id};
use crate::{Error, auth::BasicAuth, deadline::Limit, http};
use serde::{
    Deserialize, Deserializer,
    de::{IgnoredAny, SeqAccess, Visitor},
};
use std::{
    fmt,
    sync::{Arc, atomic::AtomicBool},
    time::{Duration, Instant},
};
use url::Url;

#[derive(Debug)]
pub struct ReaderPage {
    pub title: String,
    pub text: String,
    pub notes: Vec<ReaderNote>,
    pub next: Option<String>,
    pub prev: Option<String>,
}

/// UTF-8 byte offsets in ReaderPage.text. No URLs or server-side sessions
/// need to remain live for a reader to inspect a reference.
#[derive(Clone, Debug, Deserialize)]
pub struct ReaderNote {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

enum Action {
    Open(Option<u32>),
    Excerpt,
    Description,
}

fn target(source: &str) -> crate::Result<(Url, Action)> {
    let mut url = parse_url(source)?;
    let Some((id, action)) = url
        .path()
        .strip_prefix("/api/v1/books/")
        .and_then(|p| p.split_once('/'))
    else {
        return Err(Error::Url);
    };
    if !valid_id(id) || url.fragment().is_some() {
        return Err(Error::Url);
    }
    let action = match (action, url.query()) {
        ("open", None) => Action::Open(None),
        ("open", Some(query)) => {
            let number = query.strip_prefix("chapter=").ok_or(Error::Url)?;
            if !number.bytes().all(|c| c.is_ascii_digit()) {
                return Err(Error::Url);
            }
            Action::Open(Some(number.parse().map_err(|_| Error::Url)?))
        }
        ("excerpt", None) => Action::Excerpt,
        ("description", None) => {
            url.set_path(&format!("/api/v1/books/{id}"));
            Action::Description
        }
        _ => return Err(Error::Url),
    };
    url.set_query(None);
    Ok((url, action))
}

/// These routes are only used for a source explicitly marked as FolioWake.
pub fn reader_request(source: &str) -> bool {
    target(source).is_ok()
}

#[derive(Deserialize)]
struct Session {
    id: String,
    book_id: String,
    chapter_count: u32,
    #[serde(default)]
    position: Position,
}
#[derive(Deserialize, Default)]
struct Position {
    #[serde(default)]
    chapter: i32,
}
#[derive(Deserialize)]
struct Chapter {
    #[serde(default)]
    title: String,
    #[serde(deserialize_with = "plain_text")]
    blocks: String,
    #[serde(default, deserialize_with = "super::bounded::<_, _, 128>")]
    notes: Vec<ReaderNote>,
}

// Ignore HTML and resources. Project one paragraph at a time instead of
// allocating a Vec and keeping every intermediate String on the Picco.
fn plain_text<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    struct Paragraphs;
    impl<'de> Visitor<'de> for Paragraphs {
        type Value = String;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a list of FolioWake text blocks")
        }
        fn visit_unit<E: serde::de::Error>(self) -> Result<String, E> {
            Ok(String::new())
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut blocks: A) -> Result<String, A::Error> {
            #[derive(Deserialize)]
            struct Block {
                text: String,
            }
            let mut out = String::new();
            while let Some(block) = blocks.next_element::<Block>()? {
                let text = block.text.trim();
                if !text.is_empty() {
                    if !out.is_empty() {
                        out.push('\n');
                    }
                    out.push_str(text);
                }
            }
            Ok(out)
        }
    }
    d.deserialize_any(Paragraphs)
}

pub fn fetch_reader(
    transport: &mut impl http::Transport,
    source: &str,
    limit: Limit,
    cancelled: Arc<AtomicBool>,
    auth: Option<&BasicAuth>,
    language: impl Into<super::Language>,
) -> Result<ReaderPage, http::Error> {
    let language = language.into();
    let (url, action) = target(source)?;
    let mut page = ReaderPage {
        title: String::new(),
        text: String::new(),
        notes: Vec::new(),
        next: None,
        prev: None,
    };
    match action {
        Action::Excerpt => {
            #[derive(Deserialize)]
            struct Excerpt {
                text: String,
            }
            let data: Excerpt = request(transport, "GET", &url, limit, cancelled, auth, language)?;
            page.title = language.tr("Отрывок", "Excerpt", "Үзінді").into();
            page.text = data.text;
        }
        Action::Description => {
            #[derive(Deserialize)]
            struct Book {
                metadata: Metadata,
            }
            #[derive(Deserialize)]
            struct Metadata {
                title: String,
                #[serde(default)]
                description: String,
            }
            let data: Book = request(transport, "GET", &url, limit, cancelled, auth, language)?;
            page.title = data.metadata.title;
            page.text = data.metadata.description;
        }
        Action::Open(selected) => {
            let session: Session = request(
                transport,
                "POST",
                &url,
                limit,
                cancelled.clone(),
                auth,
                language,
            )?;
            if !valid_id(&session.id) {
                return Err(Error::Field("session id").into());
            }
            let count = session.chapter_count;
            let index = selected.unwrap_or_else(|| {
                u32::try_from(session.position.chapter)
                    .ok()
                    .filter(|i| *i < count)
                    .unwrap_or(0)
            });
            let mut close = url.clone();
            close.set_path(&format!("/api/v1/reader/{}", session.id));
            let chapter: Result<Chapter, http::Error> = if index < count
                && url.path() == format!("/api/v1/books/{}/open", session.book_id)
            {
                let mut chapter = close.clone();
                chapter.set_path(&format!("{}/chapters/{index}", close.path()));
                chapter.set_query(Some("view=text-notes"));
                request(transport, "GET", &chapter, limit, cancelled, auth, language)
            } else {
                Err(Error::Field("chapter").into())
            };
            // Cancellation after POST must not also cancel cleanup. A dead
            // network must not delay Back or sleep for a full request limit.
            let _ = request::<IgnoredAny>(
                transport,
                "DELETE",
                &close,
                Limit::Until(Instant::now() + Duration::from_secs(2)),
                Arc::new(AtomicBool::new(false)),
                auth,
                language,
            );
            let chapter = chapter?;
            let label = language.tr("Глава", "Chapter", "Тарау");
            page.title = if chapter.title.trim().is_empty() {
                format!("{label} {} / {count}", index + 1)
            } else {
                format!("{} / {count} · {}", index + 1, chapter.title.trim())
            };
            page.text = chapter.blocks;
            let mut previous = 0;
            let mut remaining = 32 * 1024;
            for note in chapter.notes {
                if note.start < previous
                    || note.end <= note.start
                    || note.end - note.start > 128
                    || !page
                        .text
                        .get(note.start..note.end)
                        .is_some_and(|s| !s.trim().is_empty() && !s.contains(['\r', '\n']))
                    || note.text.trim().is_empty()
                    || note.text.len() > remaining.min(8192)
                {
                    continue;
                }
                previous = note.end;
                remaining -= note.text.len();
                page.notes.push(note);
            }
            page.next = (index + 1 < count).then(|| format!("{url}?chapter={}", index + 1));
            page.prev = (index > 0).then(|| format!("{url}?chapter={}", index - 1));
        }
    }
    if page.text.trim().is_empty() {
        page.text = language
            .tr("Текст отсутствует", "No text available", "Мәтін жоқ")
            .into();
    }
    Ok(page)
}
