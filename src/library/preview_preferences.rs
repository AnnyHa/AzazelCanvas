use super::{pin, safe_read};
use std::{
    fs,
    io::{self, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const NAME: &str = "viewer-v2.json";
const LIMIT: u64 = 4096;

fn location(folder: &str) -> io::Result<PathBuf> {
    let parent = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("LOCALAPPDATA is unavailable"))?;
    let _guard = pin(&parent)?;
    Ok(parent.join(folder))
}

pub fn load() -> io::Result<Option<Vec<u8>>> {
    read(&location("AzazelCanvas-Preview53")?)
}

pub fn load_viewer() -> io::Result<Option<Vec<u8>>> {
    read(&location("AzazelCanvas")?)
}

pub fn save_viewer(previous: Option<&[u8]>, bytes: &[u8]) -> io::Result<()> {
    write(&location("AzazelCanvas")?, previous, bytes)
}

fn read(dir: &Path) -> io::Result<Option<Vec<u8>>> {
    let _guard = match pin(dir) {
        Ok(pin) => pin,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err),
    };
    match safe_read(&dir.join(NAME), LIMIT) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            // Keep RC16's strict schema intact for a possible installer rollback.
            match safe_read(&dir.join("viewer-v1.json"), LIMIT) {
                Ok(bytes) => Ok(Some(bytes)),
                Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(err) => Err(err),
            }
        }
        Err(err) => Err(err),
    }
}

pub fn save(previous: Option<&[u8]>, bytes: &[u8]) -> io::Result<()> {
    write(&location("AzazelCanvas-Preview53")?, previous, bytes)
}

fn write(dir: &Path, previous: Option<&[u8]>, bytes: &[u8]) -> io::Result<()> {
    if bytes.len() as u64 > LIMIT {
        return Err(io::Error::other("Preview settings exceed the size limit"));
    }
    let _parent = pin(dir
        .parent()
        .ok_or_else(|| io::Error::other("Invalid preview path"))?)?;
    match fs::create_dir(dir) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
        Err(err) => return Err(err),
    }
    let _dir = pin(dir)?;
    // A new, exclusive FILE_FLAG_DELETE_ON_CLOSE lock cannot follow an existing link.
    let _lock = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .share_mode(0)
        .custom_flags(0x04000000)
        .open(dir.join("viewer.lock"))?;
    if read(dir)?.as_deref() != previous {
        return Err(io::Error::other(
            crate::i18n::text(
                "Viewer settings changed in another window. Reopen Canvas.",
                "Los ajustes del visor cambiaron en otra ventana. Vuelve a abrir Canvas.",
            ),
        ));
    }
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    if previous.is_some() && dir.join(NAME).try_exists()? {
        temp.persist(dir.join(NAME))?;
    } else {
        temp.persist_noclobber(dir.join(NAME))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgrading_preserves_the_previous_viewer_profile() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let old = dir.join("viewer-v1.json");
        fs::write(&old, b"v1").unwrap();
        assert_eq!(read(dir).unwrap().unwrap(), b"v1");
        write(dir, Some(b"v1"), b"v2").unwrap();
        assert_eq!(fs::read(old).unwrap(), b"v1");
        assert_eq!(read(dir).unwrap().unwrap(), b"v2");
    }
    #[test]
    fn preview_never_replaces_a_concurrent_save_or_a_link() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("preview");
        assert_eq!(read(&dir).unwrap(), None);
        write(&dir, None, b"one").unwrap();
        write(&dir, Some(b"one"), b"two").unwrap();
        assert!(write(&dir, Some(b"one"), b"stale").is_err());
        let original = temp.path().join("original");
        fs::hard_link(dir.join(NAME), &original).unwrap();
        assert!(write(&dir, Some(b"two"), b"bad").is_err());
        assert_eq!(fs::read(original).unwrap(), b"two");
    }
}
