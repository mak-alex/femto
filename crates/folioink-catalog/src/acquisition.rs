//! OPDS acquisition links. A format declared in a feed only authorizes
//! staging a download; the caller still validates the file before publishing.
use crate::{Link, Publication};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookFormat {
    Epub,
    Fb2,
    Fb2Zip,
    Txt,
}

impl BookFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Epub => "epub",
            Self::Fb2 => "fb2",
            Self::Fb2Zip => "fb2.zip",
            Self::Txt => "txt",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Epub => "EPUB",
            Self::Fb2 => "FB2",
            Self::Fb2Zip => "FB2.ZIP",
            Self::Txt => "TXT",
        }
    }

    pub(crate) fn accept(self) -> &'static str {
        match self {
            Self::Epub => "application/epub+zip, application/octet-stream",
            // Some catalogs declare the book as FB2 but return a ZIP file
            // even without a .zip suffix. Staging checks the actual prefix
            // and validates the document before choosing a local extension.
            Self::Fb2 | Self::Fb2Zip => concat!(
                "application/x-fictionbook+xml, application/fb2+xml, application/x-fb2+xml, ",
                "application/fb2, application/x-fb2, application/xml, text/xml, ",
                "application/fb2+zip, application/x-fb2+zip, application/x-fictionbook+zip, ",
                "application/zip, application/x-zip-compressed, application/x-zip, application/octet-stream"
            ),
            Self::Txt => "text/plain, application/octet-stream",
        }
    }

    fn from_link(media: &str, source: &str) -> Option<Self> {
        let mime = media.split(';').next()?.trim();
        let path = source.split(['?', '#']).next()?;
        let ends_with = |suffix: &str| {
            path.get(path.len().saturating_sub(suffix.len())..)
                .is_some_and(|s| s.eq_ignore_ascii_case(suffix))
        };
        match mime.to_ascii_lowercase().as_str() {
            "application/epub+zip" => Some(Self::Epub),
            "application/fb2+zip" | "application/x-fb2+zip" | "application/x-fictionbook+zip" => {
                Some(Self::Fb2Zip)
            }
            "application/zip"
            | "application/x-zip-compressed"
            | "application/x-zip"
            | "application/octet-stream"
                if ends_with(".fb2.zip") || ends_with("/fb2") =>
            {
                Some(Self::Fb2Zip)
            }
            "application/x-fictionbook+xml"
            | "application/fb2+xml"
            | "application/x-fb2+xml"
            | "application/x-fb2"
            | "application/fb2" => Some(Self::Fb2),
            "text/plain" => Some(Self::Txt),
            _ => None,
        }
    }
}

fn acquisition_kind(rel: &str) -> Option<&str> {
    rel.strip_prefix("http://opds-spec.org/acquisition")
        .or_else(|| rel.strip_prefix("https://opds-spec.org/acquisition"))
}

impl Link {
    pub(crate) fn is_acquisition(&self) -> bool {
        self.relations
            .iter()
            .any(|r| r == "download" || acquisition_kind(r).is_some())
    }

    /// Only explicitly direct, unrestricted acquisition relations qualify.
    pub fn direct_book(&self) -> Option<(BookFormat, &str)> {
        if self.indirect
            || self.templated
            || !self.is_acquisition()
            || self.relations.iter().any(|r| {
                matches!(
                    r.as_str(),
                    "preview" | "sample" | "buy" | "borrow" | "subscribe"
                ) || acquisition_kind(r).is_some_and(|kind| !matches!(kind, "" | "/open-access"))
            })
        {
            return None;
        }
        let source = self.resolved.as_deref()?;
        let format = BookFormat::from_link(self.media_type.as_deref()?, source)?;
        Some((format, source))
    }

    pub fn direct_epub(&self) -> Option<&str> {
        let (format, source) = self.direct_book()?;
        (format == BookFormat::Epub).then_some(source)
    }
}

impl Publication {
    /// The first eligible link of each supported format in catalog order.
    pub fn downloads(&self) -> impl Iterator<Item = (BookFormat, &str)> {
        let mut seen = 0u8;
        self.links
            .iter()
            .filter_map(Link::direct_book)
            .filter(move |(format, _)| {
                let flag = 1 << (*format as u8);
                let first = seen & flag == 0;
                seen |= flag;
                first
            })
    }
}
