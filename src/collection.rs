use crate::{
    atlas::{self, Selection, Surface},
    installed,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, fs, io, path::Path};

pub const DIR: &str = "AzazelCollection";
pub const AUTHORED: &str = "authored-collection.json";
const MANIFEST: &str = "catalog.json";
const LIMIT: u64 = 32 * 1024 * 1024;
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub schema: u8,
    pub character: String,
    pub groups: Vec<Group>,
}
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub destination: String,
    pub favorite: String,
    pub variants: Vec<Variant>,
}
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub sha256: String,
    pub title: String,
}
impl Group {
    pub fn surface(&self) -> Option<Surface> {
        [
            Surface::Overview,
            Surface::WeaponPanel,
            Surface::EchoPanel,
            Surface::Chain,
            Surface::ForteScreen,
            Surface::Supplies,
        ]
        .into_iter()
        .find(|s| s.id() == self.destination)
    }
    pub fn favorite_title(&self) -> &str {
        self.variants
            .iter()
            .find(|v| v.sha256 == self.favorite)
            .map_or("", |v| &v.title)
    }
}
fn invalid() -> io::Error {
    io::Error::other(crate::i18n::text(
        "Invalid Shorekeeper collection catalog",
        "Catálogo de colección de Shorekeeper no válido",
    ))
}
fn parse(bytes: &[u8]) -> io::Result<Catalog> {
    let c: Catalog = serde_json::from_slice(bytes)?;
    let mut groups = HashSet::new();
    if c.schema != 1 || c.character != "shorekeeper" || c.groups.is_empty() || c.groups.len() > 6 {
        return Err(invalid());
    }
    for g in &c.groups {
        let mut hashes = HashSet::new();
        if g.surface().is_none()
            || !groups.insert(&g.destination)
            || g.variants.is_empty()
            || g.variants.len() > 32
        {
            return Err(invalid());
        }
        for v in &g.variants {
            if v.sha256.len() != 64
                || !v
                    .sha256
                    .bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
                || !hashes.insert(&v.sha256)
                || v.title.trim().is_empty()
                || v.title.len() > 160
                || v.title.chars().any(char::is_control)
            {
                return Err(invalid());
            }
        }
        if !hashes.contains(&g.favorite) {
            return Err(invalid());
        }
    }
    Ok(c)
}
pub fn read_catalog(pack: &Path) -> io::Result<Option<Catalog>> {
    let d = pack.join(DIR);
    let _guard = match installed::pin(&d) {
        Ok(v) => v,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    parse(&installed::safe_read(&d.join(MANIFEST), 64 * 1024)?).map(Some)
}
fn checked(bytes: &[u8], v: &Variant) -> io::Result<()> {
    if format!("{:x}", Sha256::digest(bytes)) != v.sha256 {
        return Err(io::Error::other(crate::i18n::text(
            "Collection PNG checksum mismatch",
            "La suma de verificación del PNG de la colección no coincide",
        )));
    }
    crate::framing::decode_art(bytes)?;
    Ok(())
}
pub fn import_group(
    project: &Path,
    pack: &Path,
    s: Surface,
    expected: &Catalog,
    initialize: bool,
) -> io::Result<Vec<Selection>> {
    let _guards = installed::pin(&pack.join(DIR))?;
    let marker = installed::safe_read(&pack.join(installed::MARKER), 64)?;
    if !installed::is_shorekeeper(&marker) || read_catalog(pack)?.as_ref() != Some(expected) {
        return Err(io::Error::other(crate::i18n::text(
            "Pack changed; refresh its collection",
            "El paquete cambió. Actualiza la colección",
        )));
    }
    let g = expected
        .groups
        .iter()
        .find(|g| g.surface() == Some(s))
        .ok_or_else(invalid)?;
    let old = atlas::load(project, s)?;
    let mut blobs = Vec::new();
    let mut size = 0;
    for v in &g.variants {
        let b = installed::safe_read(&pack.join(DIR).join(format!("{}.png", v.sha256)), LIMIT)?;
        size += b.len();
        if size > 128 * 1024 * 1024 {
            return Err(io::Error::other(crate::i18n::text(
                "Collection exceeds 128 MiB per destination",
                "La colección supera 128 MiB por destino",
            )));
        }
        checked(&b, v)?;
        blobs.push(b);
    }
    let mut favorite = None;
    for (v, b) in g.variants.iter().zip(blobs) {
        let p = atlas::import_png(project, s, &old, &v.title, &b)?;
        if v.sha256 == g.favorite {
            favorite = Some(p)
        }
    }
    if initialize && old.source.is_none() && !atlas::has_saved_choice(project, s)? {
        atlas::save(project, s, &old, &favorite.ok_or_else(invalid)?)?;
    }
    atlas::variants(project, s)
}
pub(crate) fn include_authored(
    project: &Path,
    pack: &Path,
    surfaces: &[Surface],
) -> io::Result<Vec<String>> {
    let path = project.join(AUTHORED);
    let raw = match installed::safe_read(&path, 64 * 1024) {
        Ok(v) => v,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    let mut c = parse(&raw)?;
    c.groups
        .retain(|g| g.surface().is_some_and(|s| surfaces.contains(&s)));
    if c.groups.is_empty() {
        return Ok(vec![]);
    }
    let d = pack.join(DIR);
    fs::create_dir(&d)?;
    let mut names = vec![format!("{DIR}/{MANIFEST}")];
    let mut seen = HashSet::new();
    for g in &c.groups {
        let s = g.surface().ok_or_else(invalid)?;
        let lib = project
            .join("atlas-16x9")
            .join(s.image_library().id())
            .join("originals");
        let _guards = installed::pin(&lib)?;
        let mut size = 0;
        for v in &g.variants {
            let file = format!("{}.png", v.sha256);
            let b = installed::safe_read(&lib.join(&file), LIMIT)?;
            size += b.len();
            if size > 128 * 1024 * 1024 {
                return Err(invalid());
            }
            checked(&b, v)?;
            if seen.insert(file.clone()) {
                fs::write(d.join(&file), b)?;
                names.push(format!("{DIR}/{file}"))
            }
        }
    }
    fs::write(d.join(MANIFEST), serde_json::to_vec_pretty(&c)?)?;
    Ok(names)
}
