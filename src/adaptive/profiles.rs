use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub scale: u32,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            scale: 100,
        }
    }
}
impl Frame {
    fn valid(self) -> bool {
        (-960..=960).contains(&self.x)
            && (-540..=540).contains(&self.y)
            && (25..=200).contains(&self.scale)
    }
    pub(super) fn transform(self, im: RgbaImage) -> RgbaImage {
        if self == Self::default() {
            return im;
        }
        let (w, h) = im.dimensions();
        let factor = i64::from(h / 1080);
        let (rw, rh) = (w * self.scale / 100, h * self.scale / 100);
        let dx = (i64::from(w) - i64::from(rw)) / 2 + i64::from(self.x) * factor;
        let dy = (i64::from(h) - i64::from(rh)) / 2 + i64::from(self.y) * factor;
        let mut out = RgbaImage::new(w, h);
        if self.scale == 100 {
            imageops::overlay(&mut out, &im, dx, dy);
        } else {
            let mut src = im;
            for p in src.pixels_mut() {
                let a = u16::from(p[3]);
                for c in &mut p.0[..3] {
                    *c = ((u16::from(*c) * a + 127) / 255) as u8;
                }
            }
            let mut scaled = imageops::resize(&src, rw, rh, imageops::FilterType::Triangle);
            for p in scaled.pixels_mut() {
                let a = u16::from(p[3]);
                if a != 0 {
                    for c in &mut p.0[..3] {
                        *c = ((u16::from(*c) * 255 + a / 2) / a).min(255) as u8;
                    }
                }
            }
            imageops::overlay(&mut out, &scaled, dx, dy);
        }
        out
    }
}

#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Profile {
    pub index: Index,
    frames: BTreeMap<String, Frame>,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Profiles {
    legacy: Index,
    profiles: Vec<Profile>,
    active: usize,
    variants: BTreeMap<String, Vec<Index>>,
    favorites: BTreeMap<String, BTreeSet<usize>>,
}
impl Default for Profiles {
    fn default() -> Self {
        Self {
            legacy: Index::new(),
            profiles: vec![Profile::default()],
            active: 0,
            variants: BTreeMap::new(),
            favorites: BTreeMap::new(),
        }
    }
}
pub(super) fn lock(dir: &Path) -> io::Result<fs::File> {
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("layers.lock"))?;
    lock.try_lock().map_err(|_| {
        io::Error::other(crate::i18n::text(
            "Library in use. Retry after the other operation.",
            "Biblioteca ocupada. Reintenta cuando finalice la otra operación.",
        ))
    })?;
    Ok(lock)
}
fn subset(index: &Index, id: &str) -> Index {
    names(id)
        .into_iter()
        .filter_map(|n| index.get(&n).map(|h| (n, h.clone())))
        .collect()
}
impl Profiles {
    pub fn current(&self) -> &Profile {
        &self.profiles[self.active]
    }
    pub fn frame(&self, id: &str) -> Frame {
        self.current().frames.get(id).copied().unwrap_or_default()
    }
    pub fn select_import(&mut self, id: &str, index: &Index) {
        let part = subset(index, id);
        if part.len() == names(id).len() {
            let group = self.variants.entry(id.into()).or_default();
            if !group.contains(&part) {
                group.push(part.clone());
            }
        }
        let p = &mut self.profiles[self.active];
        p.index.extend(part);
        p.frames.remove(id);
    }
    pub fn load(dir: &Path) -> io::Result<Self> {
        let legacy = load_index(dir)?;
        let bytes = match safe_read(&dir.join("collections-v1.json"), 4 * 1024 * 1024) {
            Ok(b) => b,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let mut v = Self {
                    legacy: legacy.clone(),
                    ..Self::default()
                };
                for (id, _) in SCENES {
                    v.select_import(id, &legacy);
                }
                return Ok(v);
            }
            Err(e) => return Err(e),
        };
        let v: Self = serde_json::from_slice(&bytes)?;
        if v.legacy != legacy {
            return Err(io::Error::other(crate::i18n::text(
                "Older editor changed this project. Reconcile the original index before continuing.",
                "Un editor anterior cambió este proyecto. Revisa el índice original antes de continuar.",
            )));
        }
        let allowed: Vec<_> = SCENES.iter().flat_map(|(id, _)| names(id)).collect();
        let valid = |idx: &Index| {
            idx.iter().all(|(k, h)| {
                allowed.contains(k) && h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())
            })
        };
        if v.active >= v.profiles.len()
            || v.profiles.len() > 32
            || v.profiles.iter().any(|p| {
                !valid(&p.index)
                    || p.frames
                        .iter()
                        .any(|(id, f)| !f.valid() || !SCENES.iter().any(|(s, _)| s == id))
            })
            || v.variants.iter().any(|(id, group)| {
                !SCENES.iter().any(|(s, _)| s == id)
                    || group.iter().any(|idx| {
                        !valid(idx) || idx.len() != names(id).len() || subset(idx, id) != *idx
                    })
            })
            || v.favorites.iter().any(|(id, set)| {
                set.iter()
                    .any(|&n| v.variants.get(id).is_none_or(|g| n >= g.len()))
            })
        {
            return Err(io::Error::other(crate::i18n::text(
                "Invalid collections file. Restore the original library.",
                "Archivo de colecciones no válido. Restaura la biblioteca original.",
            )));
        }
        Ok(v)
    }
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec(self)?;
        if bytes.len() > 4 * 1024 * 1024 {
            return Err(io::Error::other(crate::i18n::text(
                "Collection metadata exceeds 4 MiB.",
                "Los metadatos de la colección superan 4 MiB.",
            )));
        }
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(&bytes)?;
        tmp.as_file().sync_all()?;
        tmp.persist(dir.join("collections-v1.json"))?;
        Ok(())
    }
}

pub enum Action {
    Duplicate,
    Switch(usize),
    Choose(usize),
    Favorite(usize),
    Adjust(Frame),
}
impl Library {
    pub fn profile(&self) -> (usize, usize) {
        (self.profiles.active, self.profiles.profiles.len())
    }
    pub fn frame(&self, id: &str) -> Frame {
        self.profiles.frame(id)
    }
    pub fn variants(&self, id: &str) -> Vec<(bool, bool)> {
        let current = subset(&self.index, id);
        self.profiles
            .variants
            .get(id)
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(n, v)| {
                (
                    *v == current,
                    self.profiles
                        .favorites
                        .get(id)
                        .is_some_and(|set| set.contains(&n)),
                )
            })
            .collect()
    }
    pub fn change(&self, root: &Path, scene: usize, action: Action) -> io::Result<Self> {
        let &(id, _) = SCENES.get(scene).ok_or_else(|| {
            io::Error::other(crate::i18n::text(
                "Unknown destination",
                "Destino desconocido",
            ))
        })?;
        let dir = root.join("adaptive");
        fs::create_dir_all(&dir)?;
        let _pin = pin(&dir)?;
        let _guard = lock(&dir)?;
        if Profiles::load(&dir)? != self.profiles {
            return Err(io::Error::other(crate::i18n::text(
                "Library changed. Reopen Gallery.",
                "La biblioteca cambió. Vuelve a abrir Galería.",
            )));
        }
        let mut next = self.clone();
        let p = &mut next.profiles;
        match action {
            Action::Duplicate if p.profiles.len() < 32 => {
                p.profiles.push(p.current().clone());
                p.active = p.profiles.len() - 1;
            }
            Action::Switch(n) if n < p.profiles.len() => {
                p.active = n;
            }
            Action::Choose(n) => {
                let index = p
                    .variants
                    .get(id)
                    .and_then(|g| g.get(n))
                    .ok_or_else(|| {
                        io::Error::other(crate::i18n::text("Missing variant", "Falta la variante"))
                    })?
                    .clone();
                p.select_import(id, &index);
            }
            Action::Favorite(n) if n < self.variants(id).len() => {
                let fav = p.favorites.entry(id.into()).or_default();
                if !fav.remove(&n) {
                    fav.insert(n);
                }
            }
            Action::Adjust(frame)
                if frame.valid()
                    && !is_panel(id)
                    && id != "E01"
                    && self.scenes[scene].preview.is_some() =>
            {
                p.profiles[p.active].frames.insert(id.to_owned(), frame);
            }
            _ => {
                return Err(io::Error::other(crate::i18n::text(
                    "Unavailable collection action",
                    "Acción de colección no disponible",
                )));
            }
        }
        let switch = p.active != self.profiles.active;
        next.index = p.current().index.clone();
        if !switch && (self.frame(id) != next.frame(id) || next.index != self.index) {
            let mut images = next.images(root, id)?;
            let bg = images.remove(0);
            let anchor = if is_panel(id) {
                Some(panel_anchor(&bg).ok_or_else(|| {
                    io::Error::other(crate::i18n::text(
                        "Missing panel anchor",
                        "Falta el anclaje del panel",
                    ))
                })?)
            } else {
                None
            };
            let preview = if anchor.is_some() {
                preview(&bg, 512, 944)?
            } else {
                compose(bg, images.first())?
            };
            next.scenes[scene] = Scene {
                anchor,
                preview: Some(preview),
                status: "Ready".into(),
                detail: names(id).join(" + "),
            };
        }
        next.profiles.save(&dir)?;
        if switch {
            return open(root, None);
        }
        Ok(next)
    }
    pub(super) fn images(&self, root: &Path, id: &str) -> io::Result<Vec<RgbaImage>> {
        let dir = root.join("adaptive");
        let _pin = pin(&dir)?;
        names(id)
            .into_iter()
            .map(|name| {
                let hash = self.index.get(&name).ok_or_else(|| {
                    io::Error::other(crate::ui_format!("Missing {name}", "Falta {name}"))
                })?;
                let im = decode(&name, &original(&dir, hash)?)?;
                if name.ends_with("-Character.png") {
                    let fg = self.frame(id).transform(im);
                    if !fg.pixels().any(|p| p[3] > 0) {
                        return Err(io::Error::other(crate::i18n::text(
                            "Keep part of the subject inside the frame.",
                            "Mantén parte del personaje dentro del encuadre.",
                        )));
                    }
                    Ok(fg)
                } else {
                    Ok(im)
                }
            })
            .collect()
    }
}
