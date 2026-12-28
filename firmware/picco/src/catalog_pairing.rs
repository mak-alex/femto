//! Foliowake device pairing. The first HTTP exchange only discovers a
//! public CA. The UI must confirm its fingerprint before calling connect.
//! The device token never leaves the authenticated HTTPS connection.
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use folioink_catalog::{
    Error,
    auth::BasicAuth,
    deadline::{Budget, Limit},
    foliowake,
    http::{self, Stream, Transport, Url},
};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Write},
    net::{Ipv4Addr, SocketAddr},
    sync::{Arc, atomic::AtomicBool},
};
use zeroize::Zeroizing;

const NAME: &str = "folioink.foliowake.local";
const INVALID: Error = Error::Field("Foliowake device credentials");
const MAX_CA: usize = 4096;

#[derive(Clone)]
pub struct Manifest {
    pub source: String,
    pub address: String,
    pub ca: String,
    pub sha256: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub source: String,
    pub address: String,
    pub ca: String,
    pub sha256: String,
    pub token: Zeroizing<String>,
}

fn local(source: &str, scheme: &str) -> Result<(Url, Ipv4Addr), Error> {
    let url = Url::parse(source).map_err(|_| Error::Url)?;
    if url.scheme() != scheme || foliowake::normalize(source)? != source {
        return Err(Error::Url);
    }
    let ip = url
        .host_str()
        .and_then(|s| s.parse::<Ipv4Addr>().ok())
        .filter(Ipv4Addr::is_private)
        .ok_or(Error::Url)?;
    Ok((url, ip))
}

struct Pinned {
    origin: Url,
    socket: SocketAddr,
    der: Vec<u8>,
}
impl Pinned {
    fn new(source: &str, address: &str, ca: &str, sha256: &str) -> Result<Self, http::Error> {
        let (_, guest) = local(source, "http")?;
        let (origin, server) = local(address, "https")?;
        if guest != server || ca.len() > MAX_CA * 2 || sha256.len() != 64 {
            return Err(INVALID.into());
        }
        let der = STANDARD.decode(ca).map_err(|_| INVALID)?;
        // A single DER certificate, never a PEM bundle. The platform TLS
        // verifier parses the certificate and authenticates the server.
        if !(260..=MAX_CA).contains(&der.len())
            || der[..2] != [0x30, 0x82]
            || usize::from(u16::from_be_bytes([der[2], der[3]])) + 4 != der.len()
        {
            return Err(INVALID.into());
        }
        let digest = folioink_reader::hashing::digest(der.as_slice())?;
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        if !sha256.eq_ignore_ascii_case(&hex) {
            return Err(INVALID.into());
        }
        let socket = SocketAddr::from((server, origin.port_or_known_default().ok_or(Error::Url)?));
        Ok(Self {
            origin,
            socket,
            der,
        })
    }
}
impl Transport for Pinned {
    fn connect(
        &mut self,
        url: &Url,
        limit: Limit,
        cancelled: Arc<AtomicBool>,
    ) -> io::Result<Box<dyn Stream>> {
        if self.origin.origin() != url.origin()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || !url.path().starts_with("/api/v1/")
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        #[cfg(target_os = "espidf")]
        {
            Ok(Box::new(crate::network::connect_paired(
                url,
                self.socket,
                NAME,
                &self.der,
                limit,
                cancelled,
            )?))
        }
        #[cfg(all(unix, not(target_os = "espidf")))]
        {
            use folioink_microlink::{
                derp::DeadlineIo, host_tls::TlsConnector, relay::Certificate,
            };
            use std::time::{Duration, Instant};
            let timeout = limit
                .wait()
                .saturating_duration_since(Instant::now())
                .min(Duration::from_secs(30));
            if timeout.is_zero() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let mut stream = TlsConnector::with_der_root(&self.der, timeout)?.connect(
                self.socket,
                NAME,
                &Certificate::Name(NAME.to_owned()),
                cancelled,
            )?;
            if let Limit::Until(deadline) = limit {
                stream.set_deadline(deadline);
            }
            Ok(Box::new(stream))
        }
    }
}

impl Profile {
    fn pinned(&self) -> Result<Pinned, http::Error> {
        let mut decoded = Zeroizing::new([0u8; 32]);
        if self.token.len() != 43
            || URL_SAFE_NO_PAD.decode_slice(self.token.as_bytes(), decoded.as_mut()) != Ok(32)
        {
            return Err(INVALID.into());
        }
        Pinned::new(&self.source, &self.address, &self.ca, &self.sha256)
    }
    pub fn auth(&self) -> Result<BasicAuth, http::Error> {
        self.pinned()?;
        Ok(BasicAuth::foliowake(&self.address, &self.token)?)
    }
    pub fn transport(&self) -> Result<Box<dyn Transport>, http::Error> {
        Ok(Box::new(self.pinned()?))
    }
}

fn reply<T: serde::de::DeserializeOwned>(
    stream: impl Stream,
    limit: Limit,
    cancelled: &AtomicBool,
) -> Result<T, http::Error> {
    let (status, bytes) = http::read_json_response(stream, 16 * 1024, limit, cancelled)?;
    if !matches!(status, 200 | 201) {
        return Err(http::Error::Status(status));
    }
    let bytes = Zeroizing::new(bytes);
    serde_json::from_slice(&bytes).map_err(|_| INVALID.into())
}

/// Only fetch the public fingerprint over the numeric private LAN address.
/// Do not use redirects, cookies, credentials or server-provided host names.
pub fn manifest(
    transport: &mut impl Transport,
    source: &str,
    limit: Limit,
    cancelled: Arc<AtomicBool>,
) -> Result<Manifest, http::Error> {
    #[derive(Deserialize)]
    struct Discovery {
        port: u16,
        ca: String,
        sha256: String,
    }
    let (mut url, ip) = local(source, "http")?;
    let port = url.port_or_known_default().ok_or(Error::Url)?;
    url.set_path("/api/v1/folioink");
    let budget = Budget::new(limit, cancelled.clone());
    budget.check()?;
    let mut stream = transport.connect(&url, limit, cancelled.clone())?;
    budget.check()?;
    let locale = transport
        .language()
        .unwrap_or(http::Language::English)
        .code();
    write!(
        stream,
        "GET /api/v1/folioink HTTP/1.1\r\nHost: {ip}:{port}\r\nUser-Agent: folioink\r\nAccept: application/json\r\nAccept-Language: {locale}\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n"
    )?;
    stream.flush()?;
    let info: Discovery = reply(stream, limit, &cancelled)?;
    let mut secure = url;
    secure.set_path("/");
    secure.set_scheme("https").map_err(|_| Error::Url)?;
    secure.set_port(Some(info.port)).map_err(|_| Error::Url)?;
    Pinned::new(source, secure.as_str(), &info.ca, &info.sha256)?;
    Ok(Manifest {
        source: source.to_owned(),
        address: secure.into(),
        ca: info.ca,
        sha256: info.sha256.to_ascii_lowercase(),
    })
}

fn random_token() -> io::Result<Zeroizing<String>> {
    let mut bytes = Zeroizing::new([0u8; 32]);
    #[cfg(target_os = "espidf")]
    // This operation runs with Wi-Fi active. The array is writable for 32 bytes.
    unsafe {
        esp_idf_svc::sys::esp_fill_random(bytes.as_mut_ptr().cast(), bytes.len());
    }
    #[cfg(all(unix, not(target_os = "espidf")))]
    std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom")?, bytes.as_mut())?;
    Ok(Zeroizing::new(URL_SAFE_NO_PAD.encode(bytes.as_slice())))
}

/// Called only after local fingerprint confirmation; even the registration
/// request itself must use the pinned TLS transport and signed DNS name.
pub fn connect(
    manifest: &Manifest,
    limit: Limit,
    cancelled: Arc<AtomicBool>,
    language: http::Language,
) -> Result<Profile, http::Error> {
    let mut transport = Pinned::new(
        &manifest.source,
        &manifest.address,
        &manifest.ca,
        &manifest.sha256,
    )?;
    let budget = Budget::new(limit, cancelled.clone());
    budget.check()?;
    let mut url = transport.origin.clone();
    url.set_path("/api/v1/auth/device-connect");
    let mut stream = transport.connect(&url, limit, cancelled.clone())?;
    budget.check()?;
    let token = random_token()?;
    let body = Zeroizing::new(format!(r#"{{"token":"{}"}}"#, token.as_str()));
    let locale = language.code();
    write!(
        stream,
        "POST /api/v1/auth/device-connect HTTP/1.1\r\nHost: {}\r\nUser-Agent: folioink\r\nX-LibreShelf-Client: folioink\r\nAccept: application/json\r\nAccept-Language: {locale}\r\nAccept-Encoding: identity\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        transport.socket,
        body.len()
    )?;
    stream.write_all(body.as_bytes())?;
    stream.flush()?;
    verify(manifest, token, reply(stream, limit, &cancelled)?)
}

#[derive(Deserialize)]
struct Registration {
    token: Zeroizing<String>,
    profile: Device,
}
#[derive(Deserialize)]
struct Device {
    id: String,
    device: bool,
}
fn verify(
    manifest: &Manifest,
    token: Zeroizing<String>,
    result: Registration,
) -> Result<Profile, http::Error> {
    if token != result.token
        || !result.profile.device
        || result.profile.id.len() != 32
        || !result.profile.id.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(INVALID.into());
    }
    Ok(Profile {
        source: manifest.source.clone(),
        address: manifest.address.clone(),
        ca: manifest.ca.clone(),
        sha256: manifest.sha256.clone(),
        token,
    })
}

#[cfg(test)]
#[test]
fn registration_requires_the_echoed_token_and_device_profile() {
    let profile = test_profile("http://10.0.0.2:17410/", "https://10.0.0.2:17411/");
    let manifest = Manifest {
        source: profile.source,
        address: profile.address,
        ca: profile.ca,
        sha256: profile.sha256,
    };
    let attempt = |same_token, device, id: &str| {
        let result = Registration {
            token: if same_token {
                profile.token.clone()
            } else {
                Zeroizing::new(URL_SAFE_NO_PAD.encode([0x22u8; 32]))
            },
            profile: Device {
                device,
                id: id.to_owned(),
            },
        };
        verify(&manifest, profile.token.clone(), result)
    };
    let id = "0123456789abcdef0123456789abcdef";
    assert!(attempt(true, true, id).is_ok());
    assert!(attempt(false, true, id).is_err());
    assert!(attempt(true, false, id).is_err());
    assert!(attempt(true, true, &id[1..]).is_err());
    assert!(attempt(true, true, &"x".repeat(32)).is_err());
}

#[cfg(test)]
pub fn test_profile(source: &str, address: &str) -> Profile {
    // A public test CA only. The corresponding private key was discarded.
    Profile {
        source:source.into(),
        address:address.into(),
        ca:"MIIBhzCCAS2gAwIBAgIUPSgnq8gOf3xaye4BUMec9k1cIyQwCgYIKoZIzj0EAwIwGTEXMBUGA1UEAwwORm9saW93YWtlLXRlc3QwHhcNMjYxMjI4MDY0MDE5WhcNNDYxMjIzMDY0MDE5WjAZMRcwFQYDVQQDDA5Gb2xpb3dha2UtdGVzdDBZMBMGByqGSM49AgEGCCqGSM49AwEHA0IABMVbIdh4H6m02Cab2oqwtbtgPHFX0qNp4EpZj7z23DQ4PzlnA53MFHWSfm4UoDUHkGdshsZSGou5OC/1Z4V71VSjUzBRMB0GA1UdDgQWBBQBPlULjIAN4NewhaPilGmp70gi4zAfBgNVHSMEGDAWgBQBPlULjIAN4NewhaPilGmp70gi4zAPBgNVHRMBAf8EBTADAQH/MAoGCCqGSM49BAMCA0gAMEUCIQCQkLBs7DnoV2IfdY2pxsOtuFqHfTd/Sq56cbO/U4UkGgIgdyxi7CabyaKoV+G/1zEX7SGKX65NM2Ey3omy/32/v80=".into(),
        sha256:"d79be064b46b6f043df34b21cd64c3f4970702fa6941bf480f285494b7c9f2d0".into(),
        token:Zeroizing::new(URL_SAFE_NO_PAD.encode([0x11u8;32])),
    }
}
