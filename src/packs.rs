//! Local unsigned artwork bundles, not authenticated installable packs.
use crate::{Artwork, TARGET, framing};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Cursor, Read, Write},
    path::{Path, PathBuf},
};
use zip::ZipArchive;

const LIMIT: u64 = 16 * 1024 * 1024;
const MANIFEST: &str = "local-art.json";
const SOURCE: &str = "Sources/background.png";
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'.'))
}
fn text(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= 100
        && s.chars()
            .all(|c| c.is_alphanumeric() || " -.,'’()".contains(c))
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    format: String,
    pack_id: String,
    version: String,
    pub character: String,
    asset_id: String,
    pub title: String,
    target_id: String,
    source: String,
    sha256: String,
}
impl Manifest {
    pub fn art(&self) -> Artwork {
        Artwork {
            pack_id: format!("unsigned:{}", self.pack_id),
            pack_version: self.version.clone(),
            asset_id: self.asset_id.clone(),
        }
    }
    pub fn label(&self) -> String {
        format!("{} · {}", self.character, self.title)
    }
}
pub fn is_bundle(art: &Artwork) -> bool {
    art.pack_id.starts_with("unsigned:")
}
fn key(art: &Artwork) -> String {
    hash(format!("{}\0{}", art.pack_id, art.pack_version).as_bytes())
}
pub fn library_path(folder: &Path) -> PathBuf {
    // Normal projects share a user library; every isolated validation profile stays separate.
    if folder.file_name().is_some_and(|p| p == "starter") {
        folder
            .parent()
            .and_then(Path::parent)
            .unwrap_or(folder)
            .join("local-art-library")
    } else {
        folder.join("local-art-library")
    }
}
fn bounded(path: &Path) -> io::Result<Vec<u8>> {
    let f = fs::File::open(path)?;
    let mut b = Vec::new();
    f.take(LIMIT + 65537).read_to_end(&mut b)?;
    if b.len() as u64 > LIMIT + 65536 {
        return Err(invalid(crate::i18n::text(
            "ZIP exceeds the 16 MiB artwork limit",
            "El ZIP supera el límite de 16 MiB por obra",
        )));
    }
    Ok(b)
}
fn parse(data: &[u8]) -> io::Result<(Manifest, Vec<u8>)> {
    // ZipArchive indexes names uniquely. Check the original directory count as well,
    // so a duplicate name cannot disappear during indexing. No ZIP64 or multi-disk.
    let e = data
        .len()
        .checked_sub(22)
        .and_then(|i| data.get(i..))
        .ok_or_else(|| invalid("Incomplete ZIP"))?;
    if &e[..12] != b"PK\x05\x06\x00\x00\x00\x00\x02\x00\x02\x00" || e[20..] != [0, 0] {
        return Err(invalid(crate::i18n::text(
            "Expected exactly two ZIP entries and no archive comment",
            "El ZIP debe contener dos entradas y ningún comentario",
        )));
    }
    let mut z = ZipArchive::new(Cursor::new(data))?;
    if z.len() != 2 || z.offset() != 0 {
        return Err(invalid(crate::i18n::text(
            "Unexpected ZIP structure",
            "Estructura de ZIP inesperada",
        )));
    }
    let mut read = |name: &str, limit: u64| -> io::Result<Vec<u8>> {
        let entry = z.by_name(name)?;
        if entry.name_raw() != name.as_bytes()
            || entry.enclosed_name().is_none()
            || entry.is_symlink()
            || entry.encrypted()
            || !entry.is_file()
            || entry
                .unix_mode()
                .is_some_and(|m| !matches!(m & 0o170000, 0 | 0o100000))
            || entry.size() > limit
            || !matches!(
                entry.compression(),
                zip::CompressionMethod::Stored | zip::CompressionMethod::Deflated
            )
        {
            return Err(invalid(crate::i18n::text(
                "Invalid ZIP entry type, compression or size",
                "Tipo, compresión o tamaño de entrada ZIP no válidos",
            )));
        }
        let size = entry.size();
        let mut b = Vec::new();
        entry.take(limit + 1).read_to_end(&mut b)?;
        if b.len() as u64 != size {
            return Err(invalid(crate::i18n::text(
                "Entry length mismatch",
                "La longitud de la entrada no coincide",
            )));
        }
        Ok(b)
    };
    let m: Manifest = serde_json::from_slice(&read(MANIFEST, 8192)?)?;
    if m.format != "azazel.local-art.v1"
        || m.target_id != TARGET
        || m.source != SOURCE
        || ![&m.pack_id, &m.version, &m.asset_id]
            .into_iter()
            .all(|i| identifier(i))
        || !text(&m.title)
        || !text(&m.character)
    {
        return Err(invalid(crate::i18n::text(
            "Not a supported local artwork bundle for the shared loading screen",
            "Paquete local no compatible con la pantalla de carga compartida",
        )));
    }
    let png = read(SOURCE, LIMIT)?;
    if hash(&png) != m.sha256 {
        return Err(invalid(crate::i18n::text(
            "PNG differs from the declared inventory",
            "El PNG no coincide con el inventario declarado",
        )));
    }
    Ok((m, png))
}
#[derive(Debug)]
pub struct Imported {
    pub manifest: Manifest,
    pub preview: Vec<u8>,
    pub duplicate: bool,
}
pub fn import(path: &Path, folder: &Path) -> io::Result<Imported> {
    let data = bounded(path)?;
    let (m, png) = parse(&data)?;
    let preview = framing::preview(&png)?;
    let root = library_path(folder);
    fs::create_dir_all(&root)?;
    let dest = root.join(format!("{}.zip", key(&m.art())));
    let mut tmp = tempfile::NamedTempFile::new_in(&root)?;
    tmp.write_all(&data)?;
    tmp.as_file().sync_all()?;
    let duplicate = match tmp.persist_noclobber(&dest) {
        Ok(_) => false,
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
            let (old, bytes) = parse(&bounded(&dest)?)?;
            if old != m || bytes != png {
                return Err(invalid(crate::i18n::text(
                    "This pack ID and version already exist with different contents. Nothing was replaced.",
                    "Este paquete y versión ya existen con contenido diferente. No se reemplazó nada.",
                )));
            }
            true
        }
        Err(e) => return Err(e.error),
    };
    Ok(Imported {
        manifest: m,
        preview,
        duplicate,
    })
}
pub fn list(folder: &Path) -> io::Result<Vec<Imported>> {
    let entries = match fs::read_dir(library_path(folder)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut result = Vec::new();
    for path in entries {
        let entry = path?;
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "zip") {
            continue;
        }
        if !entry.file_type()?.is_file() {
            return Err(invalid(crate::i18n::text(
                "Unexpected stored bundle type",
                "Tipo inesperado de paquete guardado",
            )));
        }
        let (m, png) = parse(&bounded(&path)?)?;
        if path.file_stem().and_then(|s| s.to_str()) != Some(key(&m.art()).as_str()) {
            return Err(invalid(crate::i18n::text(
                "Stored bundle identity mismatch",
                "El identificador del paquete guardado no coincide",
            )));
        }
        result.push(Imported {
            manifest: m,
            preview: framing::preview(&png)?,
            duplicate: false,
        });
    }
    result.sort_by_key(|i| i.manifest.label());
    Ok(result)
}
pub fn encode(art: &Artwork, folder: &Path, stage: &Path) -> io::Result<Vec<u8>> {
    let (m, png) = parse(&bounded(
        &library_path(folder).join(format!("{}.zip", key(art))),
    )?)?;
    if m.art() != *art {
        return Err(invalid(crate::i18n::text(
            "Pack artwork revision is missing",
            "Falta la revisión de la obra del paquete",
        )));
    }
    framing::encode_png(&png, framing::Frame::default(), stage)
}
