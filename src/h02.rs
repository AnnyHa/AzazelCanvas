use crate::{
    Artwork, Project, TARGET,
    framing::{Frame, encode_layer},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Cursor, Read},
    path::{Path, PathBuf},
};
use zip::ZipArchive;

pub const LIBRARY: &str = match option_env!("AZAZEL_H02_LIBRARY") {
    Some(path) => path,
    None => "",
};
const MANIFEST: &str = "WuWaUI-H02-manifiesto-v0.2.0.json";
const MANIFEST_HASH: &str = "3dd8f3c148fd8ccb78b5c099b6623c07a9a0e8f261ca8d0e283756010c664aa8";
const DDS: &str = "Fondos.dds";
const HEADER: usize = 148;
const LAYER: usize = 1920 * 1080;

#[derive(Clone, Deserialize)]
pub struct Entry {
    id: String,
    #[serde(rename = "titulo")]
    pub title: String,
    capa: usize,
    original: PathBuf,
    sha256_png: String,
    sha256_capa: String,
}

impl Entry {
    pub fn art(&self) -> Artwork {
        Artwork {
            pack_id: "Pack01-BlackShores".into(),
            asset_id: self.id.clone(),
            pack_version: "0.2.0".into(),
        }
    }
}

#[derive(Clone, Deserialize)]
pub struct Catalog {
    paquete: PathBuf,
    sha256_zip: String,
    #[serde(rename = "fondos")]
    pub entries: Vec<Entry>,
    #[serde(skip)]
    root: PathBuf,
}

fn checked(ok: bool, message: &str) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidData, message))
    }
}
fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

impl Catalog {
    pub fn open(root: &Path) -> io::Result<Self> {
        if root.as_os_str().is_empty() {
            return Err(io::Error::other(crate::i18n::text(
                "Set AZAZEL_H02_LIBRARY before building the H02 adapter.",
                "Configura AZAZEL_H02_LIBRARY antes de compilar el adaptador H02.",
            )));
        }
        let manifest = fs::read(root.join(MANIFEST))?;
        checked(
            digest(&manifest) == MANIFEST_HASH,
            crate::i18n::text(
                "Unrecognized H02 library revision",
                "Revisión desconocida de la biblioteca H02",
            ),
        )?;
        let mut catalog: Self = serde_json::from_slice(&manifest)?;
        catalog.root = root.to_owned();
        Ok(catalog)
    }

    pub fn png(&self, entry: &Entry) -> io::Result<Vec<u8>> {
        let bytes = fs::read(self.root.join(&entry.original))?;
        checked(
            digest(&bytes) == entry.sha256_png,
            crate::i18n::text(
                "Original PNG does not match the H02 manifest",
                "El PNG original no coincide con el manifiesto H02",
            ),
        )?;
        Ok(bytes)
    }

    pub fn supports(&self, order: &[Artwork]) -> bool {
        !order.is_empty()
            && order
                .iter()
                .all(|art| self.entries.iter().any(|entry| entry.art() == *art))
    }

    pub fn export(&self, order: &[Artwork], app_data: &Path) -> io::Result<PathBuf> {
        self.export_inner(order, None, app_data)
    }

    pub fn export_project(
        &self,
        project: &Project,
        folder: &Path,
        app_data: &Path,
    ) -> io::Result<PathBuf> {
        self.export_inner(project.order(TARGET), Some((project, folder)), app_data)
    }

    fn export_inner(
        &self,
        order: &[Artwork],
        local: Option<(&Project, &Path)>,
        app_data: &Path,
    ) -> io::Result<PathBuf> {
        checked(
            !order.is_empty()
                && order.iter().all(|art| {
                    self.entries.iter().any(|e| e.art() == *art)
                        || local.is_some_and(|(p, _)| p.local.iter().any(|w| w.art() == *art))
                        || local.is_some() && crate::packs::is_bundle(art)
                }),
            crate::i18n::text(
                "Select a verified H02 background or an imported PNG",
                "Elige un fondo H02 verificado o un PNG importado",
            ),
        )?;
        let source = fs::read(self.root.join(&self.paquete))?;
        checked(
            digest(&source) == self.sha256_zip,
            crate::i18n::text(
                "H02 source ZIP checksum mismatch",
                "La suma de verificación del ZIP H02 no coincide",
            ),
        )?;
        let mut zip = ZipArchive::new(Cursor::new(source))?;
        let mut read = |name: &str| -> io::Result<Vec<u8>> {
            let mut item = zip.by_name(&format!("WuWaUI-H02-Fondos/{name}"))?;
            let mut bytes = Vec::new();
            item.read_to_end(&mut bytes)?;
            Ok(bytes)
        };
        let dds = read(DDS)?;
        verify_header(&dds, 6)?;
        for entry in &self.entries {
            checked(
                digest(layer(&dds, entry.capa)) == entry.sha256_capa,
                crate::i18n::text(
                    "H02 layer checksum mismatch",
                    "La suma de verificación de la capa H02 no coincide",
                ),
            )?;
        }
        let root = app_data.join("AzazelCanvas").join("exports");
        let _guards = guard_export_root(app_data)?;
        let staging = tempfile::Builder::new()
            .prefix(".staging-")
            .tempdir_in(&root)?;
        let mut output = dds[..HEADER].to_vec();
        let count = order.len();
        let physical = count.max(2);
        output[140..144].copy_from_slice(&(physical as u32).to_le_bytes());
        let mut index = Vec::new();
        for (i, art) in order.iter().enumerate() {
            let (sha256, frame) = if let Some(entry) = self.entries.iter().find(|e| e.art() == *art)
            {
                output.extend_from_slice(layer(&dds, entry.capa));
                (entry.sha256_capa.clone(), None)
            } else if crate::packs::is_bundle(art) {
                let (_, folder) = local.ok_or_else(|| {
                    io::Error::other(crate::i18n::text(
                        "Missing local library",
                        "Falta la biblioteca local",
                    ))
                })?;
                let bytes = crate::packs::encode(art, folder, staging.path())?;
                output.extend_from_slice(&bytes);
                (digest(&bytes), None)
            } else {
                let (p, folder) = local.ok_or_else(|| {
                    io::Error::other(crate::i18n::text(
                        "Missing local project",
                        "Falta el proyecto local",
                    ))
                })?;
                let w = p.local.iter().find(|w| w.art() == *art).ok_or_else(|| {
                    io::Error::other(crate::i18n::text(
                        "Missing PNG revision",
                        "Falta la revisión del PNG",
                    ))
                })?;
                let layer = encode_layer(w, folder, staging.path())?;
                output.extend_from_slice(&layer);
                (digest(&layer), Some(w.frame))
            };
            index.push(IndexEntry {
                artwork: art.clone(),
                layer: i,
                sha256,
                frame,
            });
        }
        if count == 1 {
            output.extend_from_within(HEADER..);
        }
        let template = String::from_utf8(read("Playlist.ini")?).map_err(io::Error::other)?;
        let playlist = if count == 1 {
            let (body, _) = template.split_once("[KeyNext]").ok_or_else(|| {
                io::Error::other(crate::i18n::text(
                    "Missing selector section",
                    "Falta la sección de selección",
                ))
            })?;
            body.replace("x85 = $position", "x85 = 0")
                .replace("% 6", "% 1")
        } else {
            template
                .replace("% 6", &format!("% {count}"))
                .replace("$step = 5", &format!("$step = {}", count - 1))
        };
        let index = Index {
            target_id: crate::TARGET.into(),
            provider: "External: K.dog 4.1 detector and drawing shader (not included)".into(),
            entries: index,
        };
        let driver = read("DriverState.ini")?;
        let path = staging.path();
        fs::write(path.join(DDS), output)?;
        fs::write(path.join("Playlist.ini"), &playlist)?;
        fs::write(path.join("DriverState.ini"), &driver)?;
        fs::write(path.join("index.json"), serde_json::to_vec_pretty(&index)?)?;
        verify(path, &index, &playlist, &driver)?;
        let suffix = path.file_name().unwrap().to_string_lossy();
        let dest = root.join(format!("H02-{}", suffix.trim_start_matches(".staging-")));
        checked(
            !dest.try_exists()?,
            crate::i18n::text(
                "Export destination already exists",
                "El destino de exportación ya existe",
            ),
        )?;
        fs::rename(path, &dest)?;
        Ok(dest)
    }
}

// Keep the checked directory chain from being renamed while publishing on Windows.
pub(crate) fn guard_export_root(app_data: &Path) -> io::Result<Vec<fs::File>> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    let mut guards = Vec::new();
    let root = app_data.join("AzazelCanvas").join("exports");
    let chain: Vec<_> = root.ancestors().collect();
    checked(
        root.is_absolute(),
        crate::i18n::text(
            "Export root must be absolute",
            "Se requiere una ruta de exportación absoluta",
        ),
    )?;
    for path in chain.into_iter().rev() {
        if path
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("Mods"))
        {
            return Err(io::Error::other(crate::i18n::text(
                "Refusing to export under Mods",
                "No se permite exportar dentro de Mods",
            )));
        }
        if !path.try_exists()? && path.starts_with(app_data) && path != app_data {
            fs::create_dir(path)?;
        }
        let handle = fs::OpenOptions::new()
            .read(true)
            .share_mode(3)
            .custom_flags(0x02000000 | 0x00200000)
            .open(path)?;
        let meta = handle.metadata()?;
        checked(
            meta.is_dir() && meta.file_attributes() & 0x400 == 0,
            crate::i18n::text(
                "Export path cannot traverse a reparse point",
                "La ruta de exportación no puede contener redirecciones",
            ),
        )?;
        guards.push(handle);
    }
    Ok(guards)
}

fn layer(dds: &[u8], index: usize) -> &[u8] {
    &dds[HEADER + index * LAYER..HEADER + (index + 1) * LAYER]
}
pub(crate) fn verify_header(dds: &[u8], count: usize) -> io::Result<()> {
    checked(
        dds.len() == HEADER + LAYER * count && &dds[..4] == b"DDS " && &dds[84..88] == b"DX10",
        crate::i18n::text(
            "Unexpected H02 DDS size or format",
            "Tamaño o formato DDS de H02 inesperado",
        ),
    )?;
    for (offset, expected) in [
        (4, 124),
        (12, 1080),
        (16, 1920),
        (28, 1),
        (76, 32),
        (128, 99),
        (132, 3),
        (136, 0),
        (140, count as u32),
    ] {
        checked(
            dds[offset..offset + 4] == expected.to_le_bytes(),
            crate::i18n::text(
                "Invalid BC7 sRGB array header",
                "Encabezado de matriz BC7 sRGB no válido",
            ),
        )?;
    }
    Ok(())
}
#[derive(Serialize, Deserialize, PartialEq)]
struct IndexEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    frame: Option<Frame>,
    artwork: Artwork,
    layer: usize,
    sha256: String,
}
#[derive(Serialize, Deserialize, PartialEq)]
struct Index {
    target_id: String,
    provider: String,
    entries: Vec<IndexEntry>,
}

fn verify(dir: &Path, plan: &Index, playlist: &str, driver: &[u8]) -> io::Result<()> {
    let ini = fs::read_to_string(dir.join("Playlist.ini"))?;
    checked(
        ini == playlist && fs::read(dir.join("DriverState.ini"))? == driver,
        crate::i18n::text(
            "Exported selector or bridge differs from plan",
            "El selector o enlace exportado difiere del plan",
        ),
    )?;
    let resource = ini
        .split("[ResourcePlaylist]")
        .nth(1)
        .and_then(|s| s.lines().find_map(|s| s.strip_prefix("filename = ")))
        .map(str::trim);
    checked(
        resource == Some(DDS)
            && ini.contains("ps-t100 = ResourcePlaylist")
            && ini.contains("run = CommandListDraw"),
        crate::i18n::text(
            "Selector does not reference exported DDS",
            "El selector no apunta al DDS exportado",
        ),
    )?;
    let dds = fs::read(dir.join(DDS))?;
    let index: Index = serde_json::from_slice(&fs::read(dir.join("index.json"))?)?;
    checked(
        &index == plan,
        crate::i18n::text(
            "Exported index differs from selection",
            "El índice exportado difiere de la selección",
        ),
    )?;
    verify_header(&dds, index.entries.len().max(2))?;
    for e in index.entries {
        checked(
            digest(layer(&dds, e.layer)) == e.sha256,
            crate::i18n::text(
                "Exported layer order or content differs",
                "El orden o contenido de las capas exportadas difiere",
            ),
        )?;
    }
    if plan.entries.len() == 1 {
        checked(
            layer(&dds, 0) == layer(&dds, 1),
            crate::i18n::text(
                "Fixed image layers differ",
                "Las capas de imagen fija difieren",
            ),
        )?;
    }
    Ok(())
}
