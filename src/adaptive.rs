use crate::{
    framing,
    h02::guard_export_root,
    installed::{pin, safe_read},
};
use image::{ImageFormat, RgbaImage, imageops};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Cursor, ErrorKind, Write},
    path::{Path, PathBuf},
};

pub const SCENES: [(&str, &str); 21] = [
    ("T01", "Terminal"),
    ("E01", "Team"),
    ("DBB", "Data Bank"),
    ("SYN", "Synthesis"),
    ("FOR", "Forte"),
    ("INV", "Supplies"),
    ("ST01", "Store"),
    ("P31", "Pioneer Podcast"),
    ("H01", "Loading 1"),
    ("H02", "Loading 2"),
    ("H03", "Loading 3"),
    ("H04", "Loading 4"),
    ("H05", "Loading 5"),
    ("H06", "Loading 6"),
    ("H06B", "Loading 6B"),
    ("A99", "Quests"),
    ("GB", "Guidebook"),
    ("O1", "Overview"),
    ("W1", "Weapon"),
    ("E3", "Echo"),
    ("C3a", "Resonance Chain"),
];
const MAX: u64 = 32 * 1024 * 1024;
type Index = BTreeMap<String, String>;
mod profiles;
use profiles::Profiles;
pub use profiles::{Action, Frame};
pub mod deployment;

pub fn is_panel(id: &str) -> bool {
    matches!(id, "O1" | "W1" | "E3" | "C3a")
}

pub fn names(id: &str) -> Vec<String> {
    if is_panel(id) {
        return vec![format!("{id}.png")];
    }
    let mut files = vec![format!("{id}-Background.png")];
    if id != "E01" {
        files.push(format!("{id}-Character.png"));
    }
    files
}

#[derive(Clone)]
pub struct Scene {
    pub anchor: Option<u32>,
    pub preview: Option<Vec<u8>>,
    pub status: String,
    pub detail: String,
}

#[derive(Clone)]
pub struct Library {
    index: Index,
    profiles: Profiles,
    pub scenes: Vec<Scene>,
    pub matched: usize,
}

fn load_index(dir: &Path) -> io::Result<Index> {
    let bytes = match safe_read(&dir.join("layers-v1.json"), 16384) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Index::new()),
        Err(e) => return Err(e),
    };
    let index: Index = serde_json::from_slice(&bytes)?;
    let allowed: Vec<_> = SCENES.iter().flat_map(|(id, _)| names(id)).collect();
    if index.iter().any(|(name, hash)| {
        !allowed.contains(name) || hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit())
    }) {
        return Err(io::Error::other(crate::i18n::text(
            "Invalid adaptive library. Restore layers-v1.json.",
            "Biblioteca adaptativa no válida. Restaura layers-v1.json.",
        )));
    }
    Ok(index)
}

fn original(dir: &Path, hash: &str) -> io::Result<Vec<u8>> {
    let bytes = safe_read(&dir.join(format!("{hash}.png")), MAX)?;
    if format!("{:x}", Sha256::digest(&bytes)) != hash {
        return Err(io::Error::other(crate::i18n::text(
            "Stored image changed. Import the original again.",
            "La imagen guardada cambió. Vuelve a importar el original.",
        )));
    }
    Ok(bytes)
}

fn decode(name: &str, bytes: &[u8]) -> io::Result<RgbaImage> {
    let panel = name.strip_suffix(".png").is_some_and(is_panel);
    let character = name.ends_with("-Character.png");
    let im = framing::decode_art(bytes)?;
    let size = (im.width(), im.height());
    let expected = if panel {
        (2048, 3776)
    } else if character {
        (1920, 1080)
    } else {
        (3840, 1080)
    };
    if size != expected && !(name == "GB-Character.png" && size == (3840, 2160)) {
        return Err(io::Error::other(crate::ui_format!(
            "Use a {} × {} PNG, not {} × {}.",
            "Usa un PNG de {} × {}, no de {} × {}.",
            expected.0,
            expected.1,
            im.width(),
            im.height()
        )));
    }
    let rgba = im.into_rgba8();
    if character || panel {
        if bytes.get(25) != Some(&6)
            || !rgba.pixels().any(|p| p[3] == 0)
            || !rgba.pixels().any(|p| p[3] > 0)
        {
            return Err(io::Error::other(crate::i18n::text(
                "Keep visible artwork and fully transparent space on an RGBA canvas.",
                "Mantén la obra visible y deja espacio completamente transparente en el lienzo RGBA.",
            )));
        }
    } else if rgba.pixels().any(|p| p[3] != 255) {
        return Err(io::Error::other(crate::i18n::text(
            "Fill the entire background. Transparent pixels remain.",
            "Rellena todo el fondo. Todavía hay píxeles transparentes.",
        )));
    }
    Ok(rgba)
}

fn store(dir: &Path, bytes: &[u8]) -> io::Result<String> {
    let hash = format!("{:x}", Sha256::digest(bytes));
    let path = dir.join(format!("{hash}.png"));
    if !path.try_exists()? {
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(bytes)?;
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(path)?;
    }
    original(dir, &hash)?;
    Ok(hash)
}

pub(crate) fn preview(im: &RgbaImage, w: u32, h: u32) -> io::Result<Vec<u8>> {
    let mut png = Cursor::new(Vec::new());
    imageops::thumbnail(im, w, h)
        .write_to(&mut png, ImageFormat::Png)
        .map_err(io::Error::other)?;
    Ok(png.into_inner())
}

fn compose(mut bg: RgbaImage, character: Option<&RgbaImage>) -> io::Result<Vec<u8>> {
    if let Some(layer) = character {
        if layer.height() == 2160 {
            let scaled = imageops::thumbnail(layer, 1920, 1080);
            imageops::overlay(&mut bg, &scaled, 960, 0);
        } else {
            imageops::overlay(&mut bg, layer, 960, 0);
        }
    }
    preview(&bg, 1280, 360)
}

fn panel_anchor(image: &RgbaImage) -> Option<u32> {
    image
        .as_raw()
        .chunks_exact(image.width() as usize * 4)
        .rposition(|row| row.chunks_exact(4).filter(|p| p[3] > 127).nth(12).is_some())
        .map(|y| y as u32 + 1)
}

pub fn open(root: &Path, folder: Option<&Path>) -> io::Result<Library> {
    open_selected(root, folder, None)
}

pub fn drop_paths(root: &Path, paths: &[PathBuf]) -> io::Result<Library> {
    if let [folder] = paths
        && folder.is_dir()
    {
        return open(root, Some(folder));
    }
    let parent = paths.first().and_then(|p| p.parent()).ok_or_else(|| {
        io::Error::other(crate::i18n::text(
            "Drop a folder or named PNG layers.",
            "Suelta una carpeta o capas PNG con los nombres indicados.",
        ))
    })?;
    let allowed: Vec<_> = SCENES.iter().flat_map(|(id, _)| names(id)).collect();
    let mut files = Vec::new();
    for path in paths {
        let name = allowed
            .iter()
            .find(|n| {
                path.file_name()
                    .is_some_and(|f| f.eq_ignore_ascii_case(n.as_str()))
            })
            .ok_or_else(|| {
                io::Error::other(crate::i18n::text("Drop only named background, character or vertical panel PNGs.", "Suelta solo los PNG de fondo, personaje o panel vertical con los nombres indicados."))
            })?;
        if path.parent() != Some(parent) || files.contains(name) {
            return Err(io::Error::other(crate::i18n::text(
                "Drop one set of unique files from the same folder.",
                "Suelta archivos de una misma carpeta, sin duplicados.",
            )));
        }
        files.push(name.clone());
    }
    open_selected(root, Some(parent), Some(&files))
}

fn open_selected(
    root: &Path,
    folder: Option<&Path>,
    files_only: Option<&[String]>,
) -> io::Result<Library> {
    let _input = folder.map(pin).transpose()?;
    let dir = root.join("adaptive");
    if folder.is_some() {
        fs::create_dir_all(&dir)?;
    }
    let _project = if dir.try_exists()? {
        Some(pin(&dir)?)
    } else {
        None
    };
    let _lock = folder.map(|_| profiles::lock(&dir)).transpose()?;
    let mut profiles = if _project.is_some() {
        Profiles::load(&dir)?
    } else {
        Profiles::default()
    };
    let before = profiles.current().index.clone();
    let mut index = before.clone();
    let mut scenes = Vec::new();
    let mut matched = 0;
    for (id, _) in SCENES {
        let files = names(id);
        let mut layers = Vec::new();
        let mut pending = Index::new();
        let mut incoming_bytes = Vec::new();
        let mut errors = Vec::new();
        let mut missing = Vec::new();
        for name in &files {
            let incoming = folder
                .filter(|_| files_only.is_none_or(|list| list.contains(name)))
                .map(|f| safe_read(&f.join(name), MAX));
            let result = match incoming {
                None => None,
                Some(Err(e)) if e.kind() == ErrorKind::NotFound => None,
                Some(other) => {
                    matched += 1;
                    Some(other.and_then(|bytes| {
                        let image = decode(name, &bytes)?;
                        pending.insert(name.clone(), format!("{:x}", Sha256::digest(&bytes)));
                        incoming_bytes.push(bytes);
                        Ok(image)
                    }))
                }
            };
            let result = result.or_else(|| {
                index
                    .get(name)
                    .map(|h| original(&dir, h).and_then(|b| decode(name, &b)))
            });
            match result {
                Some(Ok(image)) => layers.push(image),
                Some(Err(e)) => errors.push(format!("{name}: {e}")),
                None => missing.push(name.clone()),
            }
        }
        let complete_before = files.iter().all(|name| before.contains_key(name));
        if complete_before
            && pending.len() == 1
            && files.len() == 2
            && pending.iter().any(|(n, h)| before.get(n) != Some(h))
        {
            errors.push(
                crate::i18n::text(
                    "Include both layers to replace an existing pair.",
                    "Incluye ambas capas para sustituir un par existente.",
                )
                .into(),
            );
        }
        let anchor = if is_panel(id) && !layers.is_empty() {
            let bottom = panel_anchor(&layers[0]);
            if bottom.is_none() {
                errors.push(crate::ui_format!(
                    "{id}.png: No visible lower edge. Check the alpha channel.",
                    "{id}.png: no hay borde inferior visible. Revisa el canal alfa."
                ));
            }
            bottom
        } else {
            None
        };
        let scene = if !errors.is_empty() {
            Scene {
                anchor: None,
                preview: None,
                status: "Check files".into(),
                detail: crate::ui_format!(
                    "{} Previous files kept. Fix and reimport.",
                    "{} Se conservaron los archivos anteriores. Corrige y vuelve a importar.",
                    errors.join(" ")
                ),
            }
        } else {
            for bytes in incoming_bytes {
                store(&dir, &bytes)?;
            }
            let changed = pending.iter().any(|(n, h)| index.get(n) != Some(h));
            index.extend(pending);
            if changed {
                profiles.select_import(id, &index);
            }
            if missing.is_empty() {
                let mut layers = layers.into_iter();
                let bg = layers.next().ok_or_else(|| {
                    io::Error::other(crate::i18n::text("Missing background", "Falta el fondo"))
                })?;
                Scene {
                    anchor,
                    preview: Some(if anchor.is_some() {
                        preview(&bg, 512, 944)?
                    } else {
                        let fg = layers.next().map(|im| profiles.frame(id).transform(im));
                        compose(bg, fg.as_ref())?
                    }),
                    status: "Ready".into(),
                    detail: files.join(" + "),
                }
            } else {
                Scene {
                    anchor: None,
                    preview: None,
                    status: if missing.len() == files.len() {
                        "Empty"
                    } else {
                        "Incomplete"
                    }
                    .into(),
                    detail: format!("Add {}", missing.join(" and ")),
                }
            }
        };
        scenes.push(scene);
    }
    if index != before {
        profiles.save(&dir)?;
    }
    Ok(Library {
        index,
        profiles,
        scenes,
        matched,
    })
}

impl Library {
    pub fn ready(&self) -> usize {
        self.scenes
            .iter()
            .filter(|s| s.preview.is_some() && s.anchor.is_none())
            .count()
    }

    pub fn export(&self, root: &Path, app: &Path) -> io::Result<PathBuf> {
        self.export_kind(root, app, false)
    }
    pub fn export_kind(&self, root: &Path, app: &Path, panels: bool) -> io::Result<PathBuf> {
        if !self
            .scenes
            .iter()
            .any(|s| s.preview.is_some() && s.anchor.is_some() == panels)
        {
            return Err(io::Error::other(crate::i18n::text(
                "Import a complete scene first.",
                "Importa primero una escena completa.",
            )));
        }
        let dir = root.join("adaptive");
        let _project = pin(&dir)?;
        if Profiles::load(&dir)? != self.profiles {
            return Err(io::Error::other(crate::i18n::text(
                "Library changed. Reopen Adaptive backgrounds before exporting.",
                "La biblioteca cambió. Vuelve a abrir Galería antes de exportar.",
            )));
        }
        let _guards = guard_export_root(app)?;
        let parent = app.join("AzazelCanvas").join("exports");
        let tmp = tempfile::Builder::new()
            .prefix(".layers-")
            .tempdir_in(&parent)?;
        for ((id, _), scene) in SCENES.iter().zip(&self.scenes) {
            if is_panel(id) != panels || scene.preview.is_none() {
                continue;
            }
            for name in names(id) {
                let mut bytes = original(&dir, &self.index[&name])
                    .map_err(|e| io::Error::other(format!("{name}: {e}")))?;
                let frame = self.frame(id);
                if name.ends_with("-Character.png") && frame != Frame::default() {
                    let mut png = Cursor::new(Vec::new());
                    frame
                        .transform(decode(&name, &bytes)?)
                        .write_to(&mut png, ImageFormat::Png)
                        .map_err(io::Error::other)?;
                    bytes = png.into_inner();
                }
                let path = tmp.path().join(&name);
                fs::write(&path, &bytes)?;
                if fs::read(path)? != bytes {
                    return Err(io::Error::other(crate::ui_format!(
                        "Could not verify {name}",
                        "No se pudo verificar {name}"
                    )));
                }
            }
        }
        let suffix = tmp.path().file_name().unwrap().to_string_lossy();
        let dest = parent.join(format!(
            "{}-{}",
            if panels { "Panels" } else { "Adaptive" },
            suffix.trim_start_matches(".layers-")
        ));
        fs::rename(tmp.path(), &dest)?;
        Ok(dest)
    }
}
