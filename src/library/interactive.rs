//! Narrow write capability for the reviewed Core. Never derive a write path from JSON.
use super::{
    core_settings::{PROVIDERS, Settings},
    *,
};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek},
    os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Component, Prefix},
};
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_FLAG_DELETE_ON_CLOSE, FILE_FLAG_OPEN_REPARSE_POINT, FILE_GENERIC_READ,
    FILE_GENERIC_WRITE, FILE_SHARE_DELETE, FILE_SHARE_READ, GetDriveTypeW,
};

const RUNTIME: &str = "525FA2F167B25D6C91EC149E7F861CC8AFAFA46D669BE7B900EAD7CF45584F91";
const CANVAS: &str = "63D7BC2EFC6A6666F7F5ED292CA447D1858EB5CBDF7A07CE6E7DBE8C66589970";
const MANIFEST: &str = "azazel.runtime.json";
const INI: &str = "Canvas.ini";
const LIMIT: u64 = 1024;

fn conflict() -> io::Error {
    io::Error::other(tr(
        "Core, profile or backup changed or is unsupported. Refresh Library before retrying.",
        "Core, el perfil o el respaldo cambió o no es compatible. Actualiza la Biblioteca antes de reintentar.",
    ))
}

fn digest(bytes: &[u8]) -> String {
    format!("{:X}", Sha256::digest(bytes))
}

fn held(path: &Path, share: u32) -> io::Result<File> {
    let file = fs::OpenOptions::new()
        .read(true)
        .share_mode(share)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    installed::check_regular(&file)?;
    Ok(file)
}

// Keep the exact manifest and every declared program file immutable through the swap.
fn guard(root: &Path, dir: &Path) -> io::Result<Option<(Vec<File>, Inventory, u8)>> {
    let mut guards = validate(root).map_err(io::Error::other)?;
    guards.extend(pin(dir)?);
    guards.push(held(&dir.join(MANIFEST), FILE_SHARE_READ)?);
    let bytes = safe_read(&dir.join(MANIFEST), 256 * 1024)?;
    let version = match digest(&bytes).as_str() {
        RUNTIME => 2,
        CANVAS => 3,
        _ => return Ok(None),
    };
    let manifest: serde_json::Value =
        serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))?;
    if manifest["interactive"]
        != serde_json::json!({"schema":version,"settings":INI,"providers":PROVIDERS})
    {
        return Err(conflict());
    }
    for name in [
        "Core.ini",
        "Adaptive.hlsl",
        "Bank.hlsl",
        "Loading.hlsl",
        "Portrait.hlsl",
        "Vertical.hlsl",
    ] {
        guards.push(held(&dir.join(name), FILE_SHARE_READ)?);
    }
    for name in ["Azazel-Lucy", "Azazel-Shorekeeper"] {
        let folder = root.join(name);
        guards.extend(pin(&folder)?);
        guards.push(held(&folder.join("azazel.provider.json"), FILE_SHARE_READ)?);
    }
    let inv = runtime::read(root)?;
    if !inv.issues.is_empty() {
        return Err(conflict());
    }
    Ok(Some((guards, inv, version)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Baseline {
    id: [u32; 3],
    modified: u64,
    settings: Settings,
}

fn inspect(mut file: &File) -> io::Result<Baseline> {
    let (meta, id) = installed::check_regular(file)?;
    if meta.len() > LIMIT || meta.permissions().readonly() || id[1..] == [0, 0] {
        return Err(conflict());
    }
    let mut bytes = Vec::new();
    file.rewind()?;
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    Ok(Baseline {
        id,
        modified: meta.last_write_time(),
        settings: Settings::parse(&bytes).ok_or_else(conflict)?,
    })
}

pub struct Profile {
    root: PathBuf,
    data: PathBuf,
    preferences: Option<Preferences>,
    baseline: Baseline,
    previous: Option<Settings>,
}

impl Profile {
    pub fn open(
        root: &Path,
        data: &Path,
        inv: &Inventory,
        preferences: &Option<Preferences>,
    ) -> io::Result<Option<Self>> {
        let dir = root.join("Azazel-Core");
        let Some((_guards, verified, version)) = guard(root, &dir)? else {
            return Ok(None);
        };
        let volume = root.ancestors().last().ok_or_else(conflict)?;
        let drive: Vec<_> = volume.as_os_str().encode_wide().chain([0]).collect();
        if inv.core != verified.core || inv.packs.len() != verified.packs.len()
            || inv.packs.iter().zip(&verified.packs).any(|(a,b)| a.core != b.core)
            || !matches!(root.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
            // A mapped drive can also have a disk prefix. Only local fixed disks qualify.
            || unsafe { GetDriveTypeW(drive.as_ptr()) } != 3
            || root.components().any(|c| matches!(c, Component::Normal(n) if n.to_string_lossy().contains(':')))
            || preferences.as_ref().and_then(|p| p.folder.as_deref()).is_some_and(|p| p != root)
        {
            return Err(conflict());
        }
        let baseline = inspect(&held(&dir.join(INI), FILE_SHARE_READ)?)?;
        if baseline.settings.version != version {
            return Err(conflict());
        }
        let mut profile = Self {
            root: root.into(),
            data: data.into(),
            preferences: preferences.clone(),
            baseline,
            previous: None,
        };
        let backup = profile.backup_path(baseline.settings);
        if data.try_exists()? {
            let _data = pin(data)?;
            if entry_exists(&backup)? {
                let previous = read_backup(&backup)?;
                if previous.version != version {
                    return Err(conflict());
                }
                profile.previous = Some(previous);
            }
        }
        Ok(Some(profile))
    }

    pub fn settings(&self) -> Settings {
        self.baseline.settings
    }
    pub fn previous(&self) -> Option<Settings> {
        self.previous
    }

    fn backup_path(&self, after: Settings) -> PathBuf {
        let mut key = Sha256::new();
        key.update(if after.version == 3 { CANVAS } else { RUNTIME });
        key.update(self.root.as_os_str().as_encoded_bytes());
        key.update(after.encode());
        self.data.join(format!("Core-{:X}.bak", key.finalize()))
    }

    pub fn commit(&self, next: Settings) -> io::Result<Self> {
        if !next.valid() || next == self.settings() {
            return Err(conflict());
        }
        let dir = self.root.join("Azazel-Core");
        let wwmi = self.root.parent().ok_or_else(conflict)?;
        let Some((_guards, _, version)) = guard(&self.root, &dir)? else {
            return Err(conflict());
        };
        if version != self.settings().version || next.version != version {
            return Err(conflict());
        }
        let _lock = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .share_mode(0)
            .custom_flags(FILE_FLAG_DELETE_ON_CLOSE | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(wwmi.join(".azazel-canvas.lock"))?;
        let path = dir.join(INI);
        let target = held(&path, FILE_SHARE_READ | FILE_SHARE_DELETE)?;
        if inspect(&target)? != self.baseline || load(&self.data)? != self.preferences {
            return Err(conflict());
        }
        let parent = self.data.parent().ok_or_else(conflict)?;
        let _parent = pin(parent)?;
        let canonical = |p: &Path| -> io::Result<PathBuf> {
            Ok(fs::canonicalize(p)?.to_string_lossy().to_uppercase().into())
        };
        if canonical(parent)?.starts_with(canonical(&self.root)?) {
            return Err(conflict());
        }
        if !entry_exists(&self.data)? {
            fs::create_dir(&self.data)?;
        }
        let _data = pin(&self.data)?;
        if canonical(&self.data)?.starts_with(canonical(&self.root)?) {
            return Err(conflict());
        }
        let backup = self.backup_path(next);
        let before = self.settings().encode();
        let mut tmp = tempfile::NamedTempFile::new_in(&self.data)?;
        writeln!(tmp, "{}", digest(before.as_bytes()))?;
        tmp.write_all(before.as_bytes())?;
        tmp.as_file().sync_all()?;
        if entry_exists(&backup)? {
            read_backup(&backup)?;
        }
        tmp.persist(&backup)?;
        let _backup = held(&backup, FILE_SHARE_READ)?;
        if read_backup(&backup)? != self.settings() || load(&self.data)? != self.preferences {
            return Err(conflict());
        }
        let expected = swap(wwmi, &path, self.baseline, next)?;
        let baseline = verify(&path, expected).map_err(|error| {
            // Never undo someone else's replacement or an unrecognized edit.
            let recovery = (|| {
                let current = held(&path, FILE_SHARE_READ | FILE_SHARE_DELETE)?;
                let found = inspect(&current)?;
                if found.id != expected.id || found.settings != next {
                    return Err(conflict());
                }
                let restored = swap(wwmi, &path, found, self.settings())?;
                verify(&path, restored)
            })();
            match recovery {
                Ok(_) => io::Error::other(format!(
                    "{error} · {}",
                    tr("Original restored.", "Original restaurado.")
                )),
                Err(failure) => io::Error::other(format!(
                    "{error} · {}: {failure} · {}",
                    tr("Recovery not verified", "Recuperación sin verificar"),
                    backup.display()
                )),
            }
        })?;
        Ok(Self {
            root: self.root.clone(),
            data: self.data.clone(),
            preferences: self.preferences.clone(),
            baseline,
            previous: Some(self.settings()),
        })
    }
}

fn read_backup(path: &Path) -> io::Result<Settings> {
    let bytes = safe_read(path, LIMIT)?;
    let (hash, source) = bytes.split_at_checked(65).ok_or_else(conflict)?;
    if hash != format!("{}\n", digest(source)).as_bytes() {
        return Err(conflict());
    }
    Settings::parse(source).ok_or_else(conflict)
}

fn swap(wwmi: &Path, path: &Path, before: Baseline, next: Settings) -> io::Result<Baseline> {
    let tmp = tempfile::Builder::new()
        .prefix(".azazel-")
        .suffix(".tmp")
        .make_in(wwmi, |p| {
            fs::OpenOptions::new()
                .create_new(true)
                .read(true)
                .write(true)
                .access_mode(FILE_GENERIC_READ | FILE_GENERIC_WRITE | DELETE)
                .share_mode(FILE_SHARE_READ)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                .open(p)
        })?;
    let (handle, mut temp) = tmp.into_parts();
    let mut stage = handle;
    stage.write_all(next.encode().as_bytes())?;
    stage.sync_all()?;
    let expected = inspect(&stage)?;
    if expected.settings != next
        || expected.id[0] != before.id[0]
        || inspect(&held(path, FILE_SHARE_READ | FILE_SHARE_DELETE)?)? != before
    {
        return Err(conflict());
    }
    installed::rename_held(&stage, path)?;
    temp.disable_cleanup(true);
    Ok(expected)
}

fn verify(path: &Path, expected: Baseline) -> io::Result<Baseline> {
    // Windows finalizes the modification timestamp when the stage writer closes.
    let result = inspect(&held(path, FILE_SHARE_READ)?)?;
    if result.id != expected.id || result.settings != expected.settings {
        return Err(conflict());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_swap_refuses_stale_bytes_identity_and_hard_links() -> io::Result<()> {
        let wwmi = tempfile::tempdir()?;
        let dir = wwmi.path().join("Mods").join("Azazel-Core");
        fs::create_dir_all(&dir)?;
        let file = dir.join(INI);
        let first = Settings {
            version: 3,
            transparency: 0,
            enabled: 1,
            brightness: 100,
            contrast: 100,
            layers: 0,
            priority: 0,
            rotation: 0,
            autoplay: 1,
            start: 0,
            menus: [0; 9],
        };
        let next = Settings {
            brightness: 95,
            ..first
        };
        fs::write(&file, first.encode())?;
        let initial = inspect(&held(&file, FILE_SHARE_READ)?)?;
        fs::rename(&file, wwmi.path().join("old"))?;
        fs::write(&file, first.encode())?;
        assert!(swap(wwmi.path(), &file, initial, next).is_err());
        let baseline = inspect(&held(&file, FILE_SHARE_READ)?)?;
        fs::write(&file, next.encode())?;
        assert!(swap(wwmi.path(), &file, baseline, first).is_err());
        assert_eq!(fs::read(&file)?, next.encode().as_bytes());
        fs::hard_link(&file, wwmi.path().join("alias"))?;
        assert!(held(&file, FILE_SHARE_READ).is_err());
        fs::remove_file(wwmi.path().join("alias"))?;
        let current = held(&file, FILE_SHARE_READ | FILE_SHARE_DELETE)?;
        let restored = swap(wwmi.path(), &file, inspect(&current)?, first)?;
        assert_eq!(verify(&file, restored)?.settings, first);
        assert_eq!(fs::read_dir(&dir)?.count(), 1);
        Ok(())
    }

    #[test]
    fn malformed_or_modified_backups_never_supply_a_draft() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("synthetic.bak");
        fs::write(&path, b"short")?;
        assert!(read_backup(&path).is_err());
        fs::write(&path, format!("{}\n[Present]\n", digest(b"[Present]\n")))?;
        assert!(read_backup(&path).is_err());
        Ok(())
    }
}
