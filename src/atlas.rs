pub use crate::area::Area;
use crate::{framing, h02::guard_export_root};
use image::{
    DynamicImage, ImageFormat, Rgba, RgbaImage,
    imageops::{self, FilterType},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Cursor, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Surface {
    Overview,
    WeaponPanel,
    Chain,
    Echo,
    EchoPanel,
    Forte,
    ForteScreen,
    Weapon,
    Supplies,
    Store,
    Podcast,
}
pub const ALL: [Surface; 4] = [
    Surface::EchoPanel,
    Surface::ForteScreen,
    Surface::Weapon,
    Surface::Supplies,
];
impl Surface {
    pub fn standalone(self) -> bool {
        matches!(self, Self::Store | Self::Podcast)
    }
    pub(crate) fn image_library(self) -> Self {
        match self {
            Self::EchoPanel => Self::Echo,
            Self::WeaponPanel => Self::Weapon,
            _ => self,
        }
    }
    pub fn shared(self) -> bool {
        matches!(
            self,
            Self::Overview | Self::WeaponPanel | Self::EchoPanel | Self::Chain
        )
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Overview => "Overview-panel",
            Self::WeaponPanel => "Weapon-panel",
            Self::Chain => "Chain-panel",
            Self::Echo => "ECO",
            Self::EchoPanel => "ECO-panel",
            Self::Forte => "FOR",
            Self::ForteScreen => "FOR-screen-test",
            Self::Weapon => "FIC",
            Self::Supplies => "INV",
            Self::Store => "ST01",
            Self::Podcast => "P31",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::WeaponPanel => "Weapon panel",
            Self::Chain => "Resonance Chain",
            Self::Echo | Self::EchoPanel => "Echo",
            Self::Forte => "Forte (legacy strip)",
            Self::ForteScreen => "Forte",
            Self::Weapon => "Weapon",
            Self::Supplies => "Supplies",
            Self::Store => "Store",
            Self::Podcast => "Podcast Tasks",
        }
    }
    pub fn size(self) -> (u32, u32) {
        match self {
            Self::Overview | Self::WeaponPanel | Self::Chain => (1920, 1080),
            Self::Echo => (2040, 1440),
            Self::EchoPanel => (1920, 1080),
            Self::Forte => (3024, 912),
            Self::ForteScreen => (1920, 1080),
            Self::Weapon => (644, 392),
            Self::Supplies | Self::Store | Self::Podcast => (1920, 1080),
        }
    }
    pub fn format(self) -> u32 {
        match self {
            Self::Overview | Self::WeaponPanel | Self::Chain => 99,
            Self::Echo => 87,
            Self::Supplies | Self::ForteScreen | Self::EchoPanel => 99,
            _ => 91,
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Self::Overview | Self::WeaponPanel | Self::Chain => crate::i18n::text(
                "Uses the shared Shorekeeper panel and external Terminal provider.",
                "Usa el panel compartido de Shorekeeper y el proveedor externo de Terminal.",
            ),
            Self::Echo => crate::i18n::text(
                "Transparent areas reveal the original character layer.",
                "Las zonas transparentes dejan ver el personaje original.",
            ),
            Self::EchoPanel => crate::i18n::text(
                "Place the artwork on the full screen. Outside the area stays transparent.",
                "Coloca la obra sobre la pantalla completa. El exterior del área permanece transparente.",
            ),
            Self::Forte => crate::i18n::text(
                "Keep the subject in the central 80%. Adjust the top fade in Settings.",
                "Mantén el personaje en el 80 % central. Ajusta el degradado superior en Ajustes.",
            ),
            Self::ForteScreen => crate::i18n::text(
                "Full 16:9 background. Requires the external Terminal drawing provider.",
                "Fondo completo 16:9. Requiere el proveedor externo de Terminal.",
            ),
            Self::Weapon => crate::i18n::text(
                "The complete illustration fits the weapon header. Leave room for its labels.",
                "La ilustración completa cabe en el encabezado del arma. Deja espacio para las etiquetas.",
            ),
            Self::Supplies | Self::Store => crate::i18n::text(
                "Start with normal 16:9 art. The horizontal compensation is applied once.",
                "Usa una obra 16:9 sin modificar. La compensación horizontal se aplica una sola vez.",
            ),
            Self::Podcast => crate::i18n::text(
                "Pioneer Podcast and Podcast Tasks share one full 16:9 background.",
                "Pioneer Podcast y sus tareas comparten un fondo 16:9 completo.",
            ),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
    pub opacity: u8,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub top_fade: u8,
    pub zoom: u16,
    pub x: u8,
    pub y: u8,
}
fn is_zero(v: &u8) -> bool {
    *v == 0
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            area: None,
            opacity: 100,
            top_fade: 0,
            zoom: 100,
            x: 50,
            y: 50,
        }
    }
}
impl Settings {
    pub fn recommended(s: Surface) -> Self {
        Self {
            area: s.shared().then_some(Area::ECHO),
            opacity: match s {
                Surface::Overview | Surface::Chain | Surface::Store | Surface::Podcast => 100,
                Surface::WeaponPanel => 90,
                Surface::Echo | Surface::EchoPanel => 85,
                Surface::Forte | Surface::ForteScreen | Surface::Weapon => 90,
                Surface::Supplies => 80,
            },
            top_fade: if s == Surface::Forte { 18 } else { 0 },
            ..Self::default()
        }
    }
    fn valid(&self) -> bool {
        self.opacity <= 100 && (100..=200).contains(&self.zoom) && self.x <= 100 && self.y <= 100
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    version: u8,
    surface: String,
    pub source: Option<String>,
    pub title: String,
    pub settings: Settings,
}
impl Selection {
    pub fn factory(s: Surface) -> Self {
        Self {
            version: 2,
            surface: s.id().into(),
            source: None,
            title: if matches!(s, Surface::Echo | Surface::EchoPanel) {
                "The quiet observatory".into()
            } else if s.shared() || s.standalone() {
                "Choose artwork".into()
            } else if s == Surface::Forte {
                "Forte study".into()
            } else {
                format!("{} study", s.name())
            },
            settings: Settings::recommended(s),
        }
    }
    fn validate(&self, s: Surface) -> io::Result<()> {
        if !matches!(self.version, 1 | 2)
            || self.surface != s.id()
            || !self.settings.valid()
            || match self.settings.area {
                Some(a) => !s.shared() || !a.valid(),
                None => s.shared(),
            }
            || self.settings.top_fade > 100
            || ((self.version == 1 || s != Surface::Forte) && self.settings.top_fade != 0)
            || self.source.as_ref().is_some_and(|h| {
                h.len() != 64
                    || !h
                        .bytes()
                        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            })
        {
            return Err(io::Error::other(crate::i18n::text(
                "Invalid atlas selection",
                "Selección de Atlas no válida",
            )));
        }
        Ok(())
    }
    pub fn legacy_painted_forte(&self) -> bool {
        self.version == 1 && self.surface == Surface::Forte.id() && self.source.is_none()
    }
    pub fn set_top_fade(&mut self, height: u8) {
        self.version = 2;
        self.settings.top_fade = height;
    }
    pub fn restore(&mut self, s: Surface) {
        let area = self.settings.area;
        self.version = 2;
        self.settings = Settings::recommended(s);
        self.settings.area = area;
    }
}
fn dir(root: &Path, s: Surface) -> PathBuf {
    root.join("atlas-16x9").join(s.id())
}
pub fn load(root: &Path, s: Surface) -> io::Result<Selection> {
    if s.shared() {
        return shared_state(root)?.choice(root, s);
    }
    legacy_load(root, s)
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PanelLayout {
    area: Area,
    #[serde(default)]
    pub individual: bool,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    overrides: std::collections::BTreeMap<String, Area>,
}
impl Default for PanelLayout {
    fn default() -> Self {
        Self {
            area: Area::ECHO,
            individual: false,
            overrides: Default::default(),
        }
    }
}
impl PanelLayout {
    pub fn effective(&self, s: Surface) -> Area {
        if self.individual {
            self.overrides.get(s.id()).copied().unwrap_or(self.area)
        } else {
            self.area
        }
    }
    pub fn set(&mut self, s: Surface, a: Area) {
        if self.effective(s) != a {
            if self.individual {
                self.overrides.insert(s.id().into(), a);
            } else {
                self.area = a
            }
        }
    }
    pub fn reset(&mut self, s: Surface) {
        if self.individual {
            self.overrides.remove(s.id());
        } else {
            self.area = Area::ECHO
        }
    }
    fn valid(&self) -> bool {
        self.area.valid()
            && self.overrides.iter().all(|(k, a)| {
                a.valid()
                    && [
                        Surface::EchoPanel,
                        Surface::Overview,
                        Surface::WeaponPanel,
                        Surface::Chain,
                    ]
                    .iter()
                    .any(|s| s.id() == k)
            })
    }
}
pub fn load_layout(root: &Path) -> io::Result<PanelLayout> {
    Ok(shared_state(root)?.layout)
}
#[derive(Serialize, Deserialize)]
struct SharedState {
    #[serde(flatten)]
    layout: PanelLayout,
    choices: std::collections::BTreeMap<String, Selection>,
}
impl SharedState {
    fn choice(&self, root: &Path, s: Surface) -> io::Result<Selection> {
        let mut p = if let Some(v) = self.choices.get(s.id()) {
            v.clone()
        } else {
            legacy_load(root, s)?
        };
        p.settings.area = Some(self.layout.effective(s));
        p.validate(s)?;
        Ok(p)
    }
}
fn shared_state(root: &Path) -> io::Result<SharedState> {
    match fs::read(root.join("atlas-16x9").join("shorekeeper-panels.json")) {
        Ok(bytes) => {
            let g: SharedState = serde_json::from_slice(&bytes)?;
            if !g.layout.valid() {
                return Err(io::Error::other(crate::i18n::text(
                    "Invalid shared panel geometry",
                    "Dimensiones del panel compartido no válidas",
                )));
            }
            Ok(g)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(SharedState {
            layout: PanelLayout {
                area: legacy_load(root, Surface::EchoPanel)?
                    .settings
                    .area
                    .unwrap(),
                ..Default::default()
            },
            choices: Default::default(),
        }),
        Err(e) => Err(e),
    }
}
fn legacy_load(root: &Path, s: Surface) -> io::Result<Selection> {
    match fs::read(dir(root, s).join("selection.json")) {
        Ok(b) => {
            let p: Selection = serde_json::from_slice(&b)?;
            p.validate(s)?;
            Ok(p)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound && s == Surface::EchoPanel => {
            let mut p = load(root, Surface::Echo)?;
            p.surface = s.id().into();
            p.version = 2;
            p.settings.area = Some(Area::ECHO);
            Ok(p)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Selection::factory(s)),
        Err(e) => Err(e),
    }
}
pub fn save(root: &Path, s: Surface, old: &Selection, new: &Selection) -> io::Result<()> {
    persist(root, s, old, new, None)
}
pub fn save_with_layout(
    root: &Path,
    s: Surface,
    old: &Selection,
    new: &Selection,
    expected: &PanelLayout,
    draft: &PanelLayout,
) -> io::Result<()> {
    persist(root, s, old, new, Some((expected, draft)))
}
fn persist(
    root: &Path,
    s: Surface,
    old: &Selection,
    new: &Selection,
    layout: Option<(&PanelLayout, &PanelLayout)>,
) -> io::Result<()> {
    new.validate(s)?;
    let d = if s.shared() {
        root.join("atlas-16x9")
    } else {
        dir(root, s)
    };
    fs::create_dir_all(&d)?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(d.join("selection.lock"))?;
    lock.try_lock().map_err(io::Error::other)?;
    if &load(root, s)? != old {
        return Err(io::Error::other(crate::i18n::text(
            "This destination changed in another window; reopen it before saving.",
            "El destino cambió en otra ventana. Vuelve a abrirlo antes de guardar.",
        )));
    }
    let mut tmp = tempfile::NamedTempFile::new_in(&d)?;
    let filename = if s.shared() {
        let mut group = shared_state(root)?;
        if let Some((expected, draft)) = layout {
            if group.layout != *expected {
                return Err(io::Error::other(crate::i18n::text(
                    "Panel layout changed in another window. Reopen before saving.",
                    "La distribución del panel cambió en otra ventana. Vuelve a abrirlo antes de guardar.",
                )));
            }
            if !draft.valid() || new.settings.area != Some(draft.effective(s)) {
                return Err(io::Error::other(crate::i18n::text(
                    "Invalid panel layout snapshot",
                    "Configuración del panel no válida",
                )));
            }
            group.layout = draft.clone();
        } else {
            group.layout.set(s, new.settings.area.unwrap());
        }
        let mut artwork = new.clone();
        artwork.settings.area = None;
        group.choices.insert(s.id().into(), artwork);
        serde_json::to_writer_pretty(&mut tmp, &group)?;
        "shorekeeper-panels.json"
    } else {
        serde_json::to_writer_pretty(&mut tmp, new)?;
        "selection.json"
    };
    tmp.as_file().sync_all()?;
    tmp.persist(d.join(filename))?;
    Ok(())
}
fn bounded(path: &Path) -> io::Result<Vec<u8>> {
    let mut b = Vec::new();
    fs::File::open(path)?
        .take(32 * 1024 * 1024 + 1)
        .read_to_end(&mut b)?;
    if b.len() > 32 * 1024 * 1024 {
        return Err(io::Error::other(crate::i18n::text(
            "PNG exceeds 32 MiB",
            "El PNG supera 32 MiB",
        )));
    }
    Ok(b)
}
pub fn import(root: &Path, s: Surface, old: &Selection, path: &Path) -> io::Result<Selection> {
    let b = bounded(path)?;
    import_png(
        root,
        s,
        old,
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .as_ref(),
        &b,
    )
}
pub(crate) fn import_png(
    root: &Path,
    s: Surface,
    old: &Selection,
    title: &str,
    b: &[u8],
) -> io::Result<Selection> {
    if s != s.image_library() {
        let mut p = import_png(
            root,
            s.image_library(),
            &Selection::factory(s.image_library()),
            title,
            b,
        )?;
        p.surface = s.id().into();
        p.settings = old.settings.clone();
        if p.source != old.source {
            p.settings.opacity = Settings::recommended(s).opacity;
        }
        return Ok(p);
    }
    let decoded = framing::decode_art(b)?;
    if (s == Surface::ForteScreen || s.standalone())
        && u64::from(decoded.width()) * 9 != u64::from(decoded.height()) * 16
    {
        return Err(io::Error::other(crate::ui_format!(
            "Choose a 16:9 PNG for the full-screen {} background",
            "Elige un PNG 16:9 para el fondo de pantalla completa de {}",
            s.name()
        )));
    }
    let h = format!("{:x}", Sha256::digest(b));
    let d = dir(root, s).join("originals");
    fs::create_dir_all(&d)?;
    let dest = d.join(format!("{h}.png"));
    let mut tmp = tempfile::NamedTempFile::new_in(&d)?;
    tmp.write_all(b)?;
    tmp.as_file().sync_all()?;
    if let Err(e) = tmp.persist_noclobber(&dest)
        && (e.error.kind() != io::ErrorKind::AlreadyExists || bounded(&dest)? != b)
    {
        return Err(e.error);
    }
    let mut p = old.clone();
    if p.source.as_ref() != Some(&h) {
        let preset = Settings::recommended(s);
        p.version = 2;
        p.settings.opacity = preset.opacity;
        p.settings.top_fade = preset.top_fade;
    }
    p.source = Some(h);
    p.title = title.into();
    let library = dir(root, s).join("variants");
    fs::create_dir_all(&library)?;
    let mut entry = tempfile::NamedTempFile::new_in(&library)?;
    // Variants retain their identity and title; selecting one uses the destination's framing.
    let mut variant = Selection::factory(s);
    variant.source = p.source.clone();
    variant.title = p.title.clone();
    serde_json::to_writer(&mut entry, &variant)?;
    entry.as_file().sync_all()?;
    if let Err(e) =
        entry.persist_noclobber(library.join(format!("{}.json", p.source.as_deref().unwrap())))
        && e.error.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(e.error);
    }
    Ok(p)
}
pub(crate) fn has_saved_choice(root: &Path, s: Surface) -> io::Result<bool> {
    if dir(root, s).join("selection.json").try_exists()? {
        return Ok(true);
    }
    if s.shared() {
        return Ok(shared_state(root)?.choices.contains_key(s.id()));
    }
    Ok(false)
}
pub fn variants(root: &Path, s: Surface) -> io::Result<Vec<Selection>> {
    if s != s.image_library() {
        return Ok(variants(root, s.image_library())?
            .into_iter()
            .map(|mut p| {
                p.surface = s.id().into();
                p.version = 2;
                p.settings.area = Some(Area::ECHO);
                p
            })
            .collect());
    }
    let dir = dir(root, s).join("variants");
    let mut choices = Vec::new();
    match fs::read_dir(dir) {
        Ok(entries) => {
            for item in entries {
                let item = item?;
                let path = item.path();
                if !item.file_type()?.is_file() || path.extension().is_none_or(|x| x != "json") {
                    continue;
                }
                let choice: Selection = serde_json::from_slice(&fs::read(&path)?)?;
                choice.validate(s)?;
                if choice.source.is_none()
                    || choice.source.as_deref() != path.file_stem().and_then(|x| x.to_str())
                {
                    return Err(io::Error::other(crate::i18n::text(
                        "Invalid local variant identity",
                        "Identificador de variante local no válido",
                    )));
                }
                choices.push(choice);
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    choices.sort_by(|a, b| (&a.title, &a.source).cmp(&(&b.title, &b.source)));
    Ok(choices)
}
fn factory_art(s: Surface, legacy_painted: bool) -> RgbaImage {
    let (w, h) = s.size();
    let (w, h) = (w / 4, h / 4);
    let palette = match s {
        Surface::Overview | Surface::WeaponPanel | Surface::Chain => return RgbaImage::new(1, 1),
        Surface::Echo | Surface::EchoPanel => [88, 192, 166],
        Surface::Forte | Surface::ForteScreen => [224, 153, 95],
        Surface::Weapon => [137, 166, 218],
        Surface::Supplies | Surface::Store | Surface::Podcast => [218, 184, 99],
    };
    RgbaImage::from_fn(w, h, |x, y| {
        let dx = x as i32 - (w / 2) as i32;
        let dy = y as i32 - (h * 2 / 5) as i32;
        let r = (w.min(h) / 5) as i32;
        let mut pixel = if dx * dx + dy * dy < r * r {
            Rgba([palette[0], palette[1], palette[2], 224])
        } else if y as i32 > h as i32 * 3 / 5 + (dx.abs() / 5) {
            Rgba([palette[0] / 2, palette[1] / 2, palette[2] / 2, 156])
        } else {
            Rgba([palette[0] / 3, palette[1] / 3, palette[2] / 3, 48])
        };
        if legacy_painted {
            pixel[3] = (f64::from(pixel[3]) * (y as f64 / (h as f64 * 0.18)).min(1.)).round() as u8;
        }
        pixel
    })
}
pub fn source(root: &Path, s: Surface, p: &Selection) -> io::Result<RgbaImage> {
    p.validate(s)?;
    if let Some(h) = &p.source {
        let b = bounded(
            &dir(root, s.image_library())
                .join("originals")
                .join(format!("{h}.png")),
        )?;
        if format!("{:x}", Sha256::digest(&b)) != *h {
            return Err(io::Error::other(crate::i18n::text(
                "Stored PNG hash mismatch",
                "La huella del PNG guardado no coincide",
            )));
        }
        Ok(framing::decode_art(&b)?.into_rgba8())
    } else {
        if matches!(s, Surface::Echo | Surface::EchoPanel) && p.title == "The quiet observatory" {
            Ok(image::load_from_memory(include_bytes!(
                "..\\fixtures\\echo\\The quiet observatory.png"
            ))
            .map_err(io::Error::other)?
            .into_rgba8())
        } else {
            Ok(factory_art(s, p.legacy_painted_forte()))
        }
    }
}

pub fn compose(s: Surface, p: &Selection, im: &RgbaImage) -> io::Result<RgbaImage> {
    if matches!(s, Surface::ForteScreen | Surface::Podcast)
        && im.dimensions() == s.size()
        && p.settings.zoom == 100
    {
        p.validate(s)?;
        let mut raster = im.clone();
        for pixel in raster.pixels_mut() {
            pixel[3] = ((u32::from(pixel[3]) * u32::from(p.settings.opacity) + 50) / 100) as u8;
        }
        return Ok(raster);
    }
    sample(s, p, im, im.dimensions(), s.size(), true)
}
pub fn placement(s: Surface, set: &Settings, (sw, sh): (u32, u32)) -> (f64, f64, f64, f64) {
    let (w, h) = s.size();
    let a = set.area.unwrap_or(Area {
        x: 0,
        y: 0,
        w: w as i32,
        h: h as i32,
    });
    let (w, h) = (a.w, a.h);
    let (sx, sy) = (w as f64 / sw as f64, h as f64 / sh as f64);
    let scale = (if set.area.is_some() {
        sx.max(sy)
    } else {
        sx.min(sy)
    }) * set.zoom as f64
        / 100.;
    let rw = (sw as f64 * scale).round().max(1.);
    let rh = (sh as f64 * scale).round().max(1.);
    (
        a.x as f64 + ((w as f64 - rw) * set.x as f64 / 100.).round(),
        a.y as f64 + ((h as f64 - rh) * set.y as f64 / 100.).round(),
        rw,
        rh,
    )
}
fn sample(
    s: Surface,
    p: &Selection,
    im: &RgbaImage,
    (sw, sh): (u32, u32),
    (ow, oh): (u32, u32),
    exporting: bool,
) -> io::Result<RgbaImage> {
    p.validate(s)?;
    let (w, h) = s.size();
    let set = &p.settings;
    let (left, top, rw, rh) = placement(s, set, (sw, sh));
    let squeeze = s == Surface::Supplies || (exporting && s == Surface::Store);
    let (f, pad) = if squeeze { (0.8, 192.) } else { (1., 0.) };
    Ok(RgbaImage::from_fn(ow, oh, |x, y| {
        let x = (x as f64 + 0.5) * w as f64 / ow as f64;
        let y = (y as f64 + 0.5) * h as f64 / oh as f64;
        if set.area.is_some_and(|a| {
            x < f64::from(a.x)
                || y < f64::from(a.y)
                || x >= f64::from(a.x + a.w)
                || y >= f64::from(a.y + a.h)
        }) {
            return Rgba([0; 4]);
        }
        let u = ((x - pad) / f - left) / rw;
        let v = (y - top) / rh;
        if !(0.0..1.).contains(&u)
            || !(0.0..1.).contains(&v)
            || (squeeze && !(192.0..1728.).contains(&x))
        {
            return Rgba([0, 0, 0, 0]);
        }
        let sx = (u * im.width() as f64 - 0.5).clamp(0., (im.width() - 1) as f64);
        let sy = (v * im.height() as f64 - 0.5).clamp(0., (im.height() - 1) as f64);
        let (ix, iy) = (sx as u32, sy as u32);
        let (tx, ty) = (sx - ix as f64, sy - iy as f64);
        let mut rgb = [0.; 3];
        let mut a = 0.;
        for (xx, yy, k) in [
            (ix, iy, (1. - tx) * (1. - ty)),
            ((ix + 1).min(im.width() - 1), iy, tx * (1. - ty)),
            (ix, (iy + 1).min(im.height() - 1), (1. - tx) * ty),
            (
                (ix + 1).min(im.width() - 1),
                (iy + 1).min(im.height() - 1),
                tx * ty,
            ),
        ] {
            let px = im.get_pixel(xx, yy);
            let weight = px[3] as f64 * k;
            a += weight;
            for i in 0..3 {
                rgb[i] += px[i] as f64 * weight;
            }
        }
        if a == 0. {
            Rgba([0, 0, 0, 0])
        } else {
            Rgba([
                (rgb[0] / a).round() as u8,
                (rgb[1] / a).round() as u8,
                (rgb[2] / a).round() as u8,
                (a * set.opacity as f64 / 100.
                    * if set.top_fade == 0 {
                        1.
                    } else {
                        (y / (h as f64 * set.top_fade as f64 / 100.)).min(1.)
                    })
                .round() as u8,
            ])
        }
    }))
}
pub struct PreviewSource {
    pixels: RgbaImage,
    original: (u32, u32),
}
impl PreviewSource {
    pub fn raw_preview(&self) -> io::Result<Vec<u8>> {
        let mut b = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(self.pixels.clone())
            .write_to(&mut b, ImageFormat::Png)
            .map_err(io::Error::other)?;
        Ok(b.into_inner())
    }
    pub fn dimensions(&self) -> (u32, u32) {
        self.original
    }
    pub fn load(root: &Path, s: Surface, p: &Selection) -> io::Result<Self> {
        let img = source(root, s, p)?;
        let original = img.dimensions();
        let max = original.0.max(original.1);
        let pixels = if max > 1024 {
            imageops::resize(
                &img,
                (original.0 * 1024 / max).max(1),
                (original.1 * 1024 / max).max(1),
                FilterType::Nearest,
            )
        } else {
            img
        };
        Ok(Self { pixels, original })
    }
    pub fn render(&self, s: Surface, p: &Selection) -> io::Result<Vec<u8>> {
        let (w, h) = s.size();
        let mut b = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(sample(
            s,
            p,
            &self.pixels,
            self.original,
            (w.min(800), h * w.min(800) / w),
            false,
        )?)
        .write_to(&mut b, ImageFormat::Png)
        .map_err(io::Error::other)?;
        Ok(b.into_inner())
    }
}
fn dds(s: Surface, raster: RgbaImage, stage: &Path) -> io::Result<Vec<u8>> {
    let (w, h) = s.size();
    let array = s.shared() || s == Surface::ForteScreen;
    let bc = s == Surface::Supplies || array;
    let payload = if array {
        framing::encode_forte(DynamicImage::ImageRgba8(raster), stage)?
    } else if bc {
        framing::encode_raster(DynamicImage::ImageRgba8(raster), stage, false)?
    } else {
        let mut bytes = raster.into_raw();
        for p in bytes.as_chunks_mut::<4>().0 {
            p.swap(0, 2)
        }
        bytes
    };
    Ok(dx10_bytes((w, h), s.format(), bc, array, payload))
}
pub(crate) fn dx10_bytes(
    (w, h): (u32, u32),
    format: u32,
    bc: bool,
    array: bool,
    payload: Vec<u8>,
) -> Vec<u8> {
    let mut b = vec![0; 148];
    b[..4].copy_from_slice(b"DDS ");
    b[84..88].copy_from_slice(b"DX10");
    for (i, v) in [
        (4, 124u32),
        (8, if bc { 0xa1007 } else { 0x2100f }),
        (12, h),
        (16, w),
        (20, if bc { w * h } else { w * 4 }),
        (24, 1),
        (28, 1),
        (76, 32),
        (80, 4),
        (108, if array { 0x1008 } else { 0x1000 }),
        (128, format),
        (132, 3),
        (140, if array { 2 } else { 1 }),
        (144, 1),
    ] {
        b[i..i + 4].copy_from_slice(&v.to_le_bytes());
    }
    if array {
        b.extend_from_slice(&payload);
    }
    b.extend(payload);
    b
}
fn ini(surfaces: &[Surface]) -> String {
    let scope = surfaces
        .iter()
        .map(|s| {
            if *s == Surface::Chain {
                "CHAIN"
            } else if *s == Surface::Overview {
                "OVR"
            } else if *s == Surface::WeaponPanel {
                "WPN"
            } else if *s == Surface::EchoPanel {
                "ECO"
            } else if *s == Surface::ForteScreen {
                "FOR"
            } else {
                s.id()
            }
        })
        .collect::<Vec<_>>()
        .join("");
    let mut i = format!("namespace = AzazelCanvas{scope}\n\n[Constants]\n");
    let chain = surfaces.contains(&Surface::Chain);
    if chain {
        i.push_str("global $chainDrawn = 0\n");
    }
    let shore = surfaces.iter().any(|s| *s != Surface::Supplies);
    let bag = surfaces.contains(&Surface::Supplies);
    let mut signals = Vec::new();
    if shore {
        signals.push(("shore", vec!["0266ab77"]));
    }
    if bag {
        signals.push(("bag", vec!["187dd863", "95190fae"]));
        signals.push((
            "guide",
            vec!["967a8c36", "6fe16bb9", "245d4585", "299145db"],
        ));
    }
    for (k, _) in &signals {
        i += &format!("global ${k} = 0\nglobal ${k}Seen = 0\n");
    }
    i += "\n[Present]\n";
    if chain {
        i.push_str("post $chainDrawn = 0\n");
    }
    for (k, _) in &signals {
        i += &format!("${k} = ${k}Seen\npost ${k}Seen = 0\n");
    }
    for (k, hashes) in signals {
        for (n, hash) in hashes.iter().enumerate() {
            i += &format!(
                "\n[TextureOverrideSignal{k}{n}]\nhash = {hash}\n${k}Seen = 1\n${k} = 1\n"
            );
        }
    }
    for (n, hash) in [
        "8d3294d3baea069d",
        "409aa7c153800294",
        "9f7278e6ba0283e8",
        "a871010e6667ca6b",
        "db4d2a05d9c9e136",
        "eb70972eaeb1be26",
        "cd692d4a5025bd5f",
    ]
    .iter()
    .enumerate()
    {
        i += &format!(
            "\n[ShaderOverrideDispatch{n}]\nhash = {hash}\nallow_duplicate_hash = true\nif $\\WWMIv1\\enable_mods == 1\n    checktextureoverride = ps-t0\n{}endif\n",
            if chain {
                "    run = CommandListChain\n"
            } else {
                ""
            }
        );
    }
    for s in surfaces {
        let (hashes, cond): (&[&str], &str) = match s {
            Surface::Overview | Surface::WeaponPanel => {
                let (name, hash, handling) = if *s == Surface::Overview {
                    ("Overview", "1313de75", "")
                } else {
                    ("Weapon", "a0cb7f44", "    handling = skip\n")
                };
                i += &format!(
                    "\n[TextureOverrideArea{name}]\nhash = {hash}\nmatch_priority = 123\nif $shore == 1 && $\\WWMIv1\\enable_mods == 1\n{handling}    run = CommandListArea{name}\nendif\n\n[CommandListArea{name}]\nx85 = 0\nps-t100 = ResourceArea{name}\nvs-t100 = ResourceArea{name}\nrun = CustomShader\\Terminal\\DrawPortrait\n\n[ResourceArea{name}]\nfilename = {}.dds\n",
                    s.id()
                );
                continue;
            }
            Surface::Chain => {
                i.push_str("\n[FilterChain]\nmatch_dhash = 1e34306020404040\nmatch_confidence = 1.0\n\n[ResourceChainWitness]\nfilename = Chain-witness.dds\n\n[ResourceChainPanel]\nfilename = Chain-panel.dds\n");
                for n in 0..8 {
                    i += &format!("\n[ResourceChainSlot{n}]\n")
                }
                i.push_str("\n[CommandListChain]\nif $shore == 1 && $chainDrawn == 0\n    local $hit = 0\n    SnapshotInitialTextures\n");
                for n in 0..8 {
                    i += &format!("    ResourceChainSlot{n} = ref ps-t{n}\n")
                }
                i.push_str("    ps-t[FilterChain] = ref ResourceChainWitness\n");
                for n in 0..8 {
                    i += &format!(
                        "    if @ResourceChainWitness != 0 && @ps-t{n} == @ResourceChainWitness\n        $hit = 1\n        ps-t{n} = ref ResourceChainSlot{n}\n    endif\n"
                    )
                }
                i.push_str("    RestoreInitialTextures\n    if $hit == 1\n        $chainDrawn = 1\n        x85 = 0\n        ps-t100 = ResourceChainPanel\n        vs-t100 = ResourceChainPanel\n        run = CustomShader\\Terminal\\DrawPortrait\n    endif\nendif\n");
                continue;
            }
            Surface::Echo => (&["bf0bc6e8", "68349bb0"], "$shore == 1"),
            Surface::EchoPanel => {
                for (n, hash) in ["bf0bc6e8", "68349bb0"].into_iter().enumerate() {
                    i += &format!(
                        "\n[TextureOverrideECO{n}]\nhash = {hash}\nmatch_priority = 123\nif $shore == 1 && $\\WWMIv1\\enable_mods == 1\n    handling = skip\n    run = CommandListEchoPanel\nendif\n"
                    );
                }
                i.push_str("\n[CommandListEchoPanel]\nx85 = 0\nps-t100 = ResourceEchoPanel\nvs-t100 = ResourceEchoPanel\nrun = CustomShader\\Terminal\\DrawPortrait\n\n[ResourceEchoPanel]\nfilename = ECO-panel.dds\n");
                continue;
            }
            Surface::Forte => (&["933cf618"], "$shore == 1"),
            Surface::ForteScreen => {
                i.push_str("\n[TextureOverrideFOR0]\nhash = 933cf618\nmatch_priority = 123\nif $shore == 1 && $\\WWMIv1\\enable_mods == 1\n    handling = skip\n    run = CommandListForteScreenTest\nendif\n\n[CommandListForteScreenTest]\nx85 = 0\nps-t100 = ResourceForteScreenTest\nvs-t100 = ResourceForteScreenTest\nrun = CustomShader\\Terminal\\DrawPortrait\n\n[ResourceForteScreenTest]\nfilename = FOR-screen-test.dds\n");
                continue;
            }
            Surface::Weapon => (&["a0cb7f44"], "$shore == 1"),
            Surface::Supplies => (&["b9903765", "5d17e59e"], "$bag == 1 && $guide == 0"),
            Surface::Store | Surface::Podcast => unreachable!("Standalone DDS has no rules"),
        };
        let id = s.id();
        for (n, hash) in hashes.iter().enumerate() {
            i += &format!(
                "\n[TextureOverride{id}{n}]\nhash = {hash}\nif {cond}\n    this = Resource{id}\nendif\n"
            );
        }
        i += &format!("\n[Resource{id}]\nfilename = {id}.dds\n");
    }
    i
}
pub fn export(
    root: &Path,
    app_data: &Path,
    custom: Option<(Surface, &Selection)>,
) -> io::Result<PathBuf> {
    export_set(root, app_data, custom, None)
}
pub fn export_personal(
    root: &Path,
    app_data: &Path,
    choices: &[Selection; 4],
) -> io::Result<PathBuf> {
    for (s, p) in ALL.into_iter().zip(choices) {
        p.validate(s)?;
        if p.source.is_none() {
            return Err(io::Error::other(crate::ui_format!(
                "Choose personal artwork for {} first",
                "Elige primero una obra personal para {}",
                s.name()
            )));
        }
    }
    export_collection(
        root,
        app_data,
        &ALL.into_iter()
            .zip(choices.iter().cloned())
            .collect::<Vec<_>>(),
    )
}
pub fn export_collection(
    root: &Path,
    app_data: &Path,
    choices: &[(Surface, Selection)],
) -> io::Result<PathBuf> {
    if choices.is_empty() {
        return Err(io::Error::other(crate::i18n::text(
            "Choose personal artwork first",
            "Elige primero una obra personal",
        )));
    }
    for (n, (s, p)) in choices.iter().enumerate() {
        if s.standalone() {
            return Err(io::Error::other(crate::ui_format!(
                "Export {} separately as {}.dds",
                "Exporta {} por separado como {}.dds",
                s.name(),
                s.id()
            )));
        }
        p.validate(*s)?;
        if p.source.is_none()
            || choices[..n].iter().any(|(t, _)| {
                t == s
                    || matches!(
                        (t, s),
                        (Surface::WeaponPanel, Surface::Weapon)
                            | (Surface::Weapon, Surface::WeaponPanel)
                    )
            })
        {
            return Err(io::Error::other(crate::i18n::text(
                "Missing or conflicting artwork",
                "Faltan obras o hay un conflicto",
            )));
        }
    }
    export_set(root, app_data, None, Some(choices))
}
fn export_set(
    root: &Path,
    app_data: &Path,
    custom: Option<(Surface, &Selection)>,
    personal: Option<&[(Surface, Selection)]>,
) -> io::Result<PathBuf> {
    let _guards = guard_export_root(app_data)?;
    let parent = app_data.join("AzazelCanvas").join("exports");
    let tmp = tempfile::Builder::new()
        .prefix(".atlas-")
        .tempdir_in(&parent)?;
    let surfaces = if let Some(v) = personal {
        v.iter().map(|(s, _)| *s).collect()
    } else {
        custom.map_or_else(|| ALL.to_vec(), |(s, _)| vec![s])
    };
    let pack_name = if personal.is_some() {
        "Shorekeeper-1.0".to_owned()
    } else {
        format!("Azazel-Atlas-{}", custom.map_or("Factory", |(s, _)| s.id()))
    };
    let pack = tmp.path().join(&pack_name);
    fs::create_dir(&pack)?;
    for (i, &s) in surfaces.iter().enumerate() {
        let p = if let Some(choices) = personal {
            choices[i].1.clone()
        } else {
            custom.map_or_else(|| Selection::factory(s), |(_, p)| p.clone())
        };
        if (s.standalone()
            || matches!(s, Surface::Chain | Surface::WeaponPanel | Surface::Overview))
            && p.source.is_none()
        {
            return Err(io::Error::other(crate::i18n::text(
                "Choose artwork before exporting this panel",
                "Elige una obra antes de exportar este panel",
            )));
        }
        let r = compose(s, &p, &source(root, s, &p)?)?;
        let bytes = dds(s, r, tmp.path())?;
        let file = pack.join(format!("{}.dds", s.id()));
        fs::write(&file, &bytes)?;
        if fs::read(file)? != bytes {
            return Err(io::Error::other(crate::i18n::text(
                "Texture verification failed",
                "No se pudo verificar la textura",
            )));
        }
    }
    if let [s] = surfaces.as_slice()
        && s.standalone()
    {
        return finish_export(tmp, &parent, s.id());
    }
    let rules = ini(&surfaces);
    if surfaces.contains(&Surface::Chain) {
        fs::write(
            pack.join("Chain-witness.dds"),
            dx10_bytes((128, 128), 91, false, false, vec![0; 128 * 128 * 4]),
        )?;
    }
    if surfaces.iter().any(|s| *s != Surface::Supplies) {
        fs::write(
            pack.join(crate::installed::MARKER),
            crate::installed::CHARACTER,
        )?;
    }
    fs::write(pack.join("Atlas.ini"), &rules)?;
    if fs::read_to_string(pack.join("Atlas.ini"))? != rules {
        return Err(io::Error::other(crate::i18n::text(
            "Pack rules verification failed",
            "No se pudieron verificar las reglas del paquete",
        )));
    }
    let provider = if surfaces
        .iter()
        .any(|s| s.shared() || *s == Surface::ForteScreen)
    {
        "\nThe screen-space artwork requires the compatible Terminal T01 provider (CustomShader\\Terminal\\DrawPortrait). Its shader is not included.\n"
    } else {
        ""
    };
    fs::write(
        tmp.path().join("README.txt"),
        format!(
            "Private 16:9 content pack for Wuthering Waves\n\nRequires the compatible WWMI-DX12 loader setup used for calibration (WWMIv1 dispatch). Neither loader nor game is included.\n\nWith the game closed, manually copy only {pack_name} into the loader's Mods directory. Do not merge directories. Disable competing overrides first, including the six-screen U01 pilot or another export of the same destination. Remove only this pack to revert.\n\nAzazel Canvas and DirectXTex are not needed to use the finished pack. No external shader or ICO/REG replacement is bundled. Only the calibrated 16:9 configuration is targeted; this export has not been tested inside the game.\n"
        ) + provider,
    )?;
    if custom.is_none() {
        // Package the already verified files; never search the calibration tree for dependencies.
        let portable = if personal.is_some() {
            crate::collection::include_authored(root, &pack, &surfaces)?
        } else {
            Vec::new()
        };
        let archive = tmp.path().join(format!("{pack_name}.zip"));
        let mut zip = zip::ZipWriter::new(fs::File::create(&archive)?);
        let names = std::iter::once("README.txt".to_owned())
            .chain(portable.into_iter().map(|n| format!("{pack_name}/{n}")))
            .chain(std::iter::once(format!("{pack_name}/Atlas.ini")))
            .chain(
                surfaces
                    .contains(&Surface::Chain)
                    .then(|| format!("{pack_name}/Chain-witness.dds")),
            )
            .chain(std::iter::once(format!(
                "{pack_name}/{}",
                crate::installed::MARKER
            )))
            .chain(
                surfaces
                    .iter()
                    .map(|s| format!("{pack_name}/{}.dds", s.id())),
            )
            .collect::<Vec<_>>();
        for name in &names {
            zip.start_file(
                name,
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated),
            )?;
            io::copy(&mut fs::File::open(tmp.path().join(name))?, &mut zip)?;
        }
        zip.finish()?.sync_all()?;
        let mut result = zip::ZipArchive::new(fs::File::open(archive)?)?;
        if result.len() != names.len() {
            return Err(io::Error::other(crate::i18n::text(
                "Factory ZIP inventory mismatch",
                "El inventario del ZIP de fábrica no coincide",
            )));
        }
        for name in names {
            let expected = fs::read(tmp.path().join(&name))?;
            let mut actual = Vec::new();
            result.by_name(&name)?.read_to_end(&mut actual)?;
            if actual != expected {
                return Err(io::Error::other(crate::i18n::text(
                    "Factory ZIP verification failed",
                    "No se pudo verificar el ZIP de fábrica",
                )));
            }
        }
    }
    let label = if personal.is_some() {
        "Shorekeeper-1.0"
    } else {
        custom.map_or("Factory", |(s, _)| s.id())
    };
    finish_export(tmp, &parent, label)
}

fn finish_export(tmp: tempfile::TempDir, parent: &Path, label: &str) -> io::Result<PathBuf> {
    let id = tmp.path().file_name().unwrap().to_string_lossy();
    let dest = parent.join(format!(
        "Atlas-{label}-{}",
        id.trim_start_matches(".atlas-")
    ));
    if dest.try_exists()? {
        return Err(io::Error::other(crate::i18n::text(
            "Export destination exists",
            "El destino de exportación ya existe",
        )));
    }
    fs::rename(tmp.path(), &dest)?;
    Ok(dest)
}
