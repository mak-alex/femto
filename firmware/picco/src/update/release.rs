//! Picco OTA channel. Restrict every connection here so that the common
//! HTTP client's redirect handling remains independent of firmware policy.
use folioink_catalog::{deadline::Limit, http};
use std::{
    io::{self, Write},
    sync::{Arc, atomic::AtomicBool},
};

const RELEASES: &str = "https://github.com/mak-alex/folioink/releases/";
// GitHub uses the repository's numeric ID in signed release asset URLs.
const ASSETS: &str =
    "https://release-assets.githubusercontent.com/github-production-release-asset/1514703273/";
const IMAGE: &str = "folioink-picco.bin";
const SLOT_BYTES: u64 = 0xE7_0000;
pub(super) const VERSION_PREFIX: &str = "folioink-";

struct Channel<'a, T>(&'a mut T);

impl<T: http::Transport> http::Transport for Channel<'_, T> {
    fn connect(
        &mut self,
        url: &http::Url,
        wait: Limit,
        cancelled: Arc<AtomicBool>,
    ) -> io::Result<Box<dyn http::Stream>> {
        // These prefixes include the scheme, entire authority and a trailing
        // slash. The HTTP client has already parsed and normalized the URL.
        if !url.as_str().starts_with(RELEASES) && !url.as_str().starts_with(ASSETS) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Unexpected firmware redirect",
            ));
        }
        self.0.connect(url, wait, cancelled)
    }
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.strip_prefix(VERSION_PREFIX)?.split('.');
    let mut result = [0; 3];
    for n in &mut result {
        let part = parts.next()?;
        if !part.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        *n = part.parse().ok()?;
    }
    parts.next().is_none().then_some(result)
}

#[derive(Clone, serde::Deserialize)]
pub(super) struct Manifest {
    pub(super) version: String,
    pub(super) bytes: u64,
    pub(super) sha256: String,
    image: String,
    chip: String,
}

pub(super) fn check(transport: &mut impl http::Transport) -> Result<Manifest, String> {
    let mut bytes = Vec::new();
    http::download_file(
        &mut Channel(transport),
        &format!("{RELEASES}latest/download/folioink-picco.json"),
        Limit::SILENCE,
        Arc::new(AtomicBool::new(false)),
        4096,
        0,
        &mut bytes,
    )
    .map_err(|e| e.to_string())?;
    let manifest: Manifest =
        serde_json::from_slice(&bytes).map_err(|_| "Release manifest is not valid")?;
    if numbers(&manifest.version).is_none()
        || manifest.image != IMAGE
        || manifest.chip != "esp32s3"
        || !(1..=SLOT_BYTES).contains(&manifest.bytes)
        || manifest.sha256.len() != 64
        || !manifest.sha256.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err("Release manifest is not valid".into());
    }
    Ok(manifest)
}

impl Manifest {
    pub(super) fn newer_than(&self, running: &str) -> bool {
        numbers(&self.version)
            .zip(numbers(running))
            .is_some_and(|(available, current)| available > current)
    }

    pub(super) fn fetch_image(
        &self,
        transport: &mut impl http::Transport,
        offset: u64,
        output: &mut impl Write,
    ) -> Result<(), http::Error> {
        // A second release may appear while the user considers an update or
        // while the connection is down. Resume against the checked tag.
        let version = &self.version[VERSION_PREFIX.len()..];
        http::download_file(
            &mut Channel(transport),
            &format!("{RELEASES}download/v{version}/{IMAGE}"),
            Limit::SILENCE,
            Arc::new(AtomicBool::new(false)),
            self.bytes.saturating_sub(offset) as usize,
            offset,
            output,
        )
        .map(|_| ())
    }
}
