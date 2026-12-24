use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Read},
    os::windows::{ffi::OsStrExt, fs::{MetadataExt, OpenOptionsExt}, io::AsRawHandle},
    path::{Component, Path, PathBuf},
};

pub const MARKER: &str = "azazel.pack";
pub const CHARACTER: &[u8] = b"shorekeeper\nversion=1.0\n";
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PackVersion(pub u32, pub u32);
impl std::fmt::Display for PackVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.0, self.1)
    }
}
pub(crate) fn is_shorekeeper(bytes: &[u8]) -> bool {
    parse_marker(bytes).is_some()
}
pub(crate) fn parse_marker(bytes: &[u8]) -> Option<Option<PackVersion>> {
    let mut lines = std::str::from_utf8(bytes.trim_ascii()).ok()?.lines();
    if lines.next()? != "shorekeeper" {
        return None;
    }
    let Some(line) = lines.next() else {
        return Some(None);
    };
    let (a, b) = line.strip_prefix("version=")?.split_once('.')?;
    if lines.next().is_some()
        || ![a, b]
            .iter()
            .all(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    Some(Some(PackVersion(a.parse().ok()?, b.parse().ok()?)))
}
const DESTINATIONS: &[(&str, &str)] = &[
    ("Overview-panel.dds", "Overview"),
    ("Weapon-panel.dds", "Weapon panel"),
    ("Chain-panel.dds", "Resonance Chain"),
    ("ECO-panel.dds", "Echo"),
    ("ECO.dds", "Echo"),
    ("FOR-screen-test.dds", "Forte"),
    ("FOR.dds", "Forte (legacy strip)"),
    ("FIC.dds", "Weapon"),
    ("P01.dds", "Team portrait"),
    ("INV.dds", "Supplies"),
    ("E01.dds", "Team background"),
    ("Fondos.dds", "Loading backgrounds"),
    ("T01-array.dds", "Terminal"),
];

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preference {
    pub folder: Option<PathBuf>,
}

pub fn load(settings: &Path) -> io::Result<Option<Preference>> {
    match fs::read(settings) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
pub fn store(settings: &Path, pref: &Preference) -> io::Result<()> {
    let parent = settings.parent().ok_or_else(|| {
        io::Error::other(crate::i18n::text(
            "Missing settings directory",
            "Falta la carpeta de ajustes",
        ))
    })?;
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(&mut tmp, pref)?;
    tmp.as_file().sync_all()?;
    tmp.persist(settings)?;
    Ok(())
}

// Pin each inspected directory against rename/replacement and open reparse points as
// objects, not as their targets. Marker and DDS probes never enumerate a pack tree.
fn handle(path: &Path, content: bool) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(if content { 0x80000000 } else { 0x80 })
        .share_mode(3)
        .custom_flags(0x02000000 | 0x00200000)
        .open(path)
}
fn plain(meta: &fs::Metadata) -> bool {
    meta.file_attributes() & 0x400 == 0
}
pub(crate) fn pin(root: &Path) -> io::Result<Vec<File>> {
    if !root.is_absolute() || root.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(io::Error::other(crate::i18n::text(
            "Select an absolute folder without parent traversal",
            "Elige una ruta absoluta sin referencias a carpetas superiores",
        )));
    }
    let mut guards = Vec::new();
    for path in root.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let file = handle(path, false)?;
        let m = file.metadata()?;
        if !plain(&m) || !m.is_dir() {
            return Err(io::Error::other(crate::i18n::text(
                "Folder unavailable or redirected",
                "Carpeta no disponible o redirigida",
            )));
        }
        guards.push(file);
    }
    Ok(guards)
}
pub fn suggestion(candidate: Option<PathBuf>) -> Option<PathBuf> {
    candidate.filter(|p| {
        p.file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("Mods"))
            && pin(p).is_ok()
    })
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pack {
    pub collection: Result<Option<crate::collection::Catalog>, String>,
    pub version: Option<PackVersion>,
    pub folder: PathBuf,
    pub destinations: Vec<&'static str>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inventory {
    pub packs: Vec<Pack>,
    pub adaptive: Vec<usize>,
    pub podcast: bool,
    pub unreadable: usize,
}
fn podcast_installed(path: &Path) -> io::Result<bool> {
    let dir = handle(path, false)?;
    let meta = dir.metadata()?;
    if !plain(&meta) || !meta.is_dir() {
        return Ok(false);
    }
    let bytes = safe_read(&path.join("Podcast.ini"), 256 * 1024)?;
    let text = std::str::from_utf8(&bytes).map_err(io::Error::other)?;
    let mut section = "";
    let mut resource = false;
    let mut filter = false;
    let mut binding = false;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.split(';').next().unwrap_or_default().trim();
        if line.starts_with('[') {
            section = line;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if section.eq_ignore_ascii_case("[ResourceP31]") && key.eq_ignore_ascii_case("filename") {
            resource = value.eq_ignore_ascii_case("P31.dds");
        } else if section.eq_ignore_ascii_case("[FilterP3140c0c0c060400020]")
            && key.eq_ignore_ascii_case("match_dhash")
        {
            filter = value.eq_ignore_ascii_case("40c0c0c060400020");
        } else if section.eq_ignore_ascii_case("[CommandListGeneral]")
            && key.eq_ignore_ascii_case("ps-t[FilterP3140c0c0c060400020]")
        {
            binding = value.eq_ignore_ascii_case("ref ResourceP31");
        }
    }
    if !(resource && filter && binding) {
        return Ok(false);
    }
    let dds = handle(&path.join("P31.dds"), false)?.metadata()?;
    Ok(plain(&dds) && dds.is_file() && dds.len() > 0)
}
fn inspect(path: &Path) -> io::Result<Option<Pack>> {
    let dir = handle(path, false)?;
    let m = dir.metadata()?;
    if !plain(&m) || !m.is_dir() {
        return Ok(None);
    }
    let marker = match handle(&path.join(MARKER), true) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let m = marker.metadata()?;
    if !plain(&m) || !m.is_file() || m.len() > 64 {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    marker.take(65).read_to_end(&mut bytes)?;
    let Some(version) = parse_marker(&bytes) else {
        return Ok(None);
    };
    let mut destinations = Vec::new();
    for &(filename, name) in DESTINATIONS {
        if (filename == "FOR.dds" && destinations.contains(&"Forte"))
            || (filename == "ECO.dds" && destinations.contains(&"Echo"))
        {
            continue;
        }
        match handle(&path.join(filename), false) {
            Ok(f) => {
                let m = f.metadata()?;
                if plain(&m) && m.is_file() {
                    destinations.push(name)
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(Some(Pack {
        collection: crate::collection::read_catalog(path).map_err(|e| e.to_string()),
        version,
        folder: path.to_owned(),
        destinations,
    }))
}
pub(crate) fn regular(path: &Path) -> io::Result<(File, fs::Metadata)> {
    let f = handle(path, true)?;
    let (m, _) = check_regular(&f)?;
    Ok((f, m))
}
pub(crate) fn check_regular(f: &File) -> io::Result<(fs::Metadata, [u32; 3])> {
    use windows_sys::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle};
    let m = f.metadata()?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if !plain(&m) || !m.is_file() || info.nNumberOfLinks != 1 {
        return Err(io::Error::other(crate::i18n::text(
            "Invalid or oversized collection file",
            "Archivo de colección no válido o demasiado grande",
        )));
    }
    Ok((m, [info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow]))
}

#[cfg(feature = "desktop")]
pub(crate) fn rename_held(file: &File, path: &Path) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::{FILE_RENAME_INFO, FileRenameInfoEx, SetFileInformationByHandle};
    let name: Vec<u16> = path.as_os_str().encode_wide().collect();
    let name_bytes = std::mem::size_of_val(name.as_slice());
    let size = std::mem::size_of::<FILE_RENAME_INFO>() + name_bytes;
    let size = u32::try_from(size).map_err(io::Error::other)?;
    let mut storage = vec![0usize; (size as usize).div_ceil(std::mem::size_of::<usize>())];
    let info = storage.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    // REPLACE_IF_EXISTS | POSIX_SEMANTICS permits an open destination with
    // FILE_SHARE_DELETE. The aligned allocation includes the variable UTF-16 tail.
    let ok = unsafe {
        (*info).Anonymous.Flags = 1 | 2;
        (*info).FileNameLength = name_bytes as u32;
        std::ptr::copy_nonoverlapping(
            name.as_ptr(),
            std::ptr::addr_of_mut!((*info).FileName).cast::<u16>(),
            name.len(),
        );
        SetFileInformationByHandle(file.as_raw_handle(), FileRenameInfoEx, info.cast(), size)
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
pub(crate) fn safe_read(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let (f, m) = regular(path)?;
    if m.len() > limit {
        return Err(io::Error::other("Collection file exceeded its limit"));
    }
    let mut b = Vec::new();
    f.take(limit + 1).read_to_end(&mut b)?;
    if b.len() as u64 > limit {
        return Err(io::Error::other(crate::i18n::text(
            "Collection file exceeded its limit",
            "El archivo de colección supera el límite",
        )));
    }
    Ok(b)
}
pub fn scan(root: &Path) -> io::Result<Inventory> {
    let _guards = pin(root)?;
    let mut inv = Inventory::default();
    for (i, (id, _)) in crate::adaptive::SCENES.iter().enumerate() {
        let path = root.join(crate::adaptive::deployment::texture(id));
        let Some(parent) = path.parent() else {
            continue;
        };
        let _guards = match pin(parent) {
            Ok(guards) => guards,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(_) => {
                inv.unreadable += 1;
                continue;
            }
        };
        match handle(&path, false).and_then(|f| f.metadata()) {
            Ok(m) if plain(&m) && m.is_file() && m.len() > 148 => inv.adaptive.push(i),
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(_) => inv.unreadable += 1,
        }
    }
    for entry in fs::read_dir(root)? {
        let result = entry.and_then(|e| {
            if e.file_name().eq_ignore_ascii_case("Azazel-Podcast-P31") {
                match podcast_installed(&e.path()) {
                    Ok(found) => inv.podcast = found,
                    Err(err) if err.kind() == ErrorKind::NotFound => {}
                    Err(err) => return Err(err),
                }
                if inv.podcast {
                    return Ok(None);
                }
            }
            if e.file_type()?.is_dir() {
                inspect(&e.path())
            } else {
                Ok(None)
            }
        });
        match result {
            Ok(Some(pack)) => inv.packs.push(pack),
            Ok(None) => {}
            Err(_) => inv.unreadable += 1,
        }
    }
    inv.packs.sort_by(|a, b| {
        b.version
            .cmp(&a.version)
            .then_with(|| a.folder.cmp(&b.folder))
    });
    Ok(inv)
}
