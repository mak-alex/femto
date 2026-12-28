//! The removable source list contains public URLs only. Bind each private
//! credential and its TLS trust to one canonical URL, outside that list.
use super::pairing::Profile;
use std::io;
use zeroize::Zeroizing;

#[derive(Default)]
pub(super) struct Profiles {
    #[cfg(not(target_os = "espidf"))]
    directory: Option<std::path::PathBuf>,
}

fn key(source: &str) -> io::Result<String> {
    // NVS keys are at most 15 bytes. The profile also stores the complete
    // address, which must match exactly before the token may be used.
    let digest = folioink_reader::hashing::digest(source.as_bytes())?;
    let mut key = String::from("fw-");
    for byte in &digest[..6] {
        use std::fmt::Write;
        write!(key, "{byte:02x}").unwrap();
    }
    Ok(key)
}

impl Profiles {
    fn stored(&self, source: &str) -> io::Result<Option<Profile>> {
        let Some(bytes) = self.read(&key(source)?)? else {
            return Ok(None);
        };
        let profile: Profile =
            serde_json::from_slice(&bytes).map_err(|_| io::ErrorKind::InvalidData)?;
        if profile.source != source {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Some(profile))
    }

    pub(super) fn load(&self, source: &str) -> io::Result<Option<Profile>> {
        let profile = self.stored(source)?;
        if profile.as_ref().is_some_and(|p| p.auth().is_err()) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(profile)
    }

    pub(super) fn save(&self, profile: &Profile) -> io::Result<()> {
        if profile.auth().is_err() || self.load(&profile.source)?.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let bytes = Zeroizing::new(serde_json::to_vec(profile)?);
        if bytes.len() > 4000 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.write(&key(&profile.source)?, &bytes)
    }

    pub(super) fn forget(&self, source: &str) -> io::Result<()> {
        if self.stored(source)?.is_some() {
            self.remove(&key(source)?)?;
        }
        Ok(())
    }
}

#[cfg(target_os = "espidf")]
impl Profiles {
    fn read(&self, key: &str) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
        crate::nvs::get(key).map_err(io::Error::other)
    }
    fn write(&self, key: &str, data: &[u8]) -> io::Result<()> {
        crate::nvs::set(key, data).map_err(io::Error::other)
    }
    fn remove(&self, key: &str) -> io::Result<()> {
        crate::nvs::remove(key).map_err(io::Error::other)
    }
}

#[cfg(not(target_os = "espidf"))]
mod desktop {
    use super::*;
    use std::{
        fs::{self, DirBuilder, OpenOptions},
        io::{Read, Write},
        os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        path::Path,
    };

    impl Profiles {
        pub(crate) fn set_state_path(&mut self, state: &Path) {
            let mut path = state.as_os_str().to_owned();
            path.push(".foliowake");
            self.directory = Some(path.into());
        }

        fn folder(&self, create: bool) -> io::Result<&Path> {
            let dir = self.directory.as_deref().ok_or(io::ErrorKind::NotFound)?;
            if create
                && let Err(e) = DirBuilder::new().mode(0o700).create(dir)
                && e.kind() != io::ErrorKind::AlreadyExists
            {
                return Err(e);
            }
            let info = dir.symlink_metadata()?;
            // SAFETY: geteuid has no preconditions.
            if !info.is_dir()
                || info.mode() & 0o777 != 0o700
                || info.uid() != unsafe { libc::geteuid() }
            {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok(dir)
        }

        pub(super) fn read(&self, key: &str) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
            let result = self.folder(false).and_then(|dir| {
                OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                    .open(dir.join(key))
            });
            let file = match result {
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
                other => other?,
            };
            let info = file.metadata()?;
            // SAFETY: geteuid has no preconditions.
            if !info.is_file()
                || info.mode() & 0o777 != 0o600
                || info.uid() != unsafe { libc::geteuid() }
            {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            let mut bytes = Zeroizing::new(Vec::new());
            file.take(4001).read_to_end(&mut bytes)?;
            if bytes.len() > 4000 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            Ok(Some(bytes))
        }

        pub(super) fn write(&self, key: &str, data: &[u8]) -> io::Result<()> {
            let dir = self.folder(true)?;
            let mut temp = tempfile::NamedTempFile::new_in(dir)?;
            temp.write_all(data)?;
            temp.as_file().sync_all()?;
            temp.persist_noclobber(dir.join(key))?;
            Ok(())
        }
        pub(super) fn remove(&self, key: &str) -> io::Result<()> {
            fs::remove_file(self.folder(false)?.join(key))
        }
    }
}
