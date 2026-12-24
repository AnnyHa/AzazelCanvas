use crate::i18n::text as tr;
use crate::{
    adaptive::{SCENES, deployment},
    installed::{self, pin, regular, safe_read},
};
use serde::{Deserialize, Serialize};
mod artwork;
pub mod assignment;
mod cover;
mod runtime;
#[cfg(all(feature = "desktop", not(any(feature = "connected", feature = "preview", feature = "authoring"))))]
pub mod interactive;
pub mod core_settings;
pub use runtime::{CoreCollection, CoreRoutes, Slide, diagnose};
#[cfg(feature = "connected")]
pub mod team_lab;
#[cfg(feature = "connected")]
pub mod pair;
pub mod preview_preferences;
pub use cover::Cover;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

pub const GLOBALS: [(&str, &str); 9] = [
    ("T01", "Terminal"),
    ("E01", "Team"),
    ("DBB", "Data Bank"),
    ("SYN", "Synthesis"),
    ("INV", "Supplies"),
    ("ST01", "Store"),
    ("P31", "Pioneer Podcast"),
    ("A99", "Quests"),
    ("GB", "Guidebook + controls"),
];
const LEGACY: &str = "azazel.shorekeeper";
const PACKAGE: &str = "Azazel-Shorekeeper";
const SHOREKEEPER: &str = "Shorekeeper-1.0";
const SIBLINGS: [&str; 8] = [
    "Azazel-Focus-16",
    "Azazel-E01-Equipo",
    "Azazel-GuideButtons",
    "Azazel-P01-Shorekeeper",
    "Azazel-Podcast-P31",
    "Azazel-Store-ST01",
    "Azazel-T01-Terminal",
    "WuWaUI-H02-Fondos",
];
const INDEX: &str = "azazel.collection.json";
const MAX: u64 = 2 * 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Problem {
    Invalid(String),
    File(String),
    Unavailable(String),
}
impl std::error::Error for Problem {}
impl From<io::Error> for Problem {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            ErrorKind::NotFound | ErrorKind::UnexpectedEof => Self::File(e.to_string()),
            ErrorKind::InvalidData
            | ErrorKind::InvalidInput
            | ErrorKind::NotADirectory => Self::Invalid(e.to_string()),
            _ => Self::Unavailable(e.to_string()),
        }
    }
}
impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::File(s) => write!(f, "{} {s}", tr(
                "Missing or incomplete file. Check the installation and retry.",
                "Falta un archivo o está incompleto. Revisa la instalación y reintenta."
            )),
            Self::Invalid(s) => write!(
                f,
                "{} {s}",
                tr(
                    "Incompatible folder or collection.",
                    "Carpeta o colección incompatible."
                )
            ),
            Self::Unavailable(s) => write!(
                f,
                "{} {s}",
                tr(
                    "Folder unavailable. Check the drive and read permissions.",
                    "Carpeta no disponible. Comprueba la unidad y los permisos de lectura."
                )
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Configured,
    Off,
    Missing,
    Unknown,
}
impl State {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Configured => tr("Configured", "Configurado"),
            Self::Off => tr("Disabled", "Desactivado"),
            Self::Missing => tr("Incomplete", "Incompleto"),
            Self::Unknown => tr("Unverified", "Sin verificar"),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub character: String,
    pub version: String,
    pub folder: PathBuf,
    pub destinations: BTreeMap<String, State>,
    pub legacy: bool,
    pub consolidated: bool,
    pub duplicate: bool,
    pub cover: Option<Cover>,
    pub core: Option<std::sync::Arc<CoreCollection>>,
}
impl Pack {
    pub fn assignable(&self, id: &str) -> bool {
        self.core.is_none()
            && !matches!(id, "FOR" | "E3" | "W1" | "O1" | "C3a")
            && self.available(id)
            && !(cfg!(feature = "connected")
                && self.id == "azazel.lucy"
                && matches!(id, "A99" | "GB"))
    }
    fn module_root(&self, mods: &Path) -> PathBuf {
        if self.consolidated {
            self.folder.join("Modules")
        } else {
            mods.to_owned()
        }
    }
    pub fn available(&self, id: &str) -> bool {
        !self.duplicate && self.destinations.get(id) == Some(&State::Configured)
    }
    pub fn blocked_reason(&self) -> &'static str {
        if self.consolidated {
            tr(
                "The package markers identify Shorekeeper but do not prove ownership of every file.",
                "Los marcadores identifican a Shorekeeper, pero no demuestran la propiedad de todos los archivos.",
            )
        } else if self.legacy {
            tr(
                "Shorekeeper shares folders and drawing providers. Removing the folder would affect other screens.",
                "Shorekeeper comparte carpetas y recursos gráficos. Eliminar la carpeta afectaría a otras pantallas.",
            )
        } else if self.duplicate {
            tr(
                "Several folders claim this collection ID. Ownership is ambiguous.",
                "Hay varias carpetas en conflicto. No se puede verificar su propiedad.",
            )
        } else {
            tr(
                "No trusted release inventory proves exclusive ownership of every file. The pack description alone is not proof.",
                "Ningún inventario fiable confirma la propiedad exclusiva de todos los archivos. La descripción del paquete no basta.",
            )
        }
    }
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inventory {
    pub packs: Vec<Pack>,
    pub issues: Vec<String>,
    pub core: Option<CoreRoutes>,
}

fn ini(path: &Path) -> io::Result<String> {
    let bytes = safe_read(path, MAX)?;
    let raw = std::str::from_utf8(&bytes).map_err(|_| {
        io::Error::new(
            ErrorKind::InvalidData,
            tr(
                "Unreadable INI encoding.",
                "No se puede leer la codificación del INI.",
            ),
        )
    })?;
    Ok(raw.trim_start_matches('\u{feff}').replace("\r\n", "\n"))
}
fn assignment(line: &str, key: &str, value: &str) -> bool {
    line.split(';')
        .next()
        .and_then(|s| s.split_once('='))
        .is_some_and(|(k, v)| {
            k.trim().eq_ignore_ascii_case(key) && v.trim().eq_ignore_ascii_case(value)
        })
}
fn namespace(text: &str, value: &str) -> bool {
    let mut entries = text
        .lines()
        .take_while(|l| !l.trim_start().starts_with('['))
        .filter(|l| {
            l.split_once('=')
                .is_some_and(|(key, _)| key.trim().eq_ignore_ascii_case("namespace"))
        });
    entries
        .next()
        .is_some_and(|line| assignment(line, "namespace", value))
        && entries.next().is_none()
}
fn includes_mods(text: &str) -> bool {
    let mut include = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            include = l.eq_ignore_ascii_case("[Include]");
        }
        if include && assignment(l, "include_recursive", "Mods") {
            return true;
        }
    }
    false
}
pub fn validate(root: &Path) -> Result<Vec<fs::File>, Problem> {
    let invalid = || {
        Problem::Invalid(
            tr(
                "Select the Mods directory used by XXMI Launcher, inside WWMI.",
                "Selecciona la carpeta Mods que usa XXMI Launcher dentro de WWMI.",
            )
            .into(),
        )
    };
    let parent = root.parent().ok_or_else(invalid)?;
    if !root.is_absolute()
        || !root
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("Mods"))
        || !parent
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("WWMI"))
        || root
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(invalid());
    }
    let mut guards = pin(root)?;
    let _access = fs::read_dir(root)?;
    let core = parent.join("Core").join("WWMI");
    guards.extend(pin(&core)?);
    let config = |dir: &Path, name: &str| ini(&dir.join(name))
        .map_err(|e| io::Error::new(e.kind(), format!("{name}: {e}")));
    if !includes_mods(&config(parent, "d3dx.ini")?)
        || !namespace(&config(&core, "WuWa-Model-Importer.ini")?, "WWMIv1")
    {
        return Err(invalid());
    }
    Ok(guards)
}
fn present(p: &Path) -> bool {
    regular(p).is_ok_and(|(_, meta)| {
        meta.len()
            > if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dds")) {
                128
            } else {
                0
            }
    })
}
fn legacy_namespace(file: &str) -> &'static str {
    match file {
        "Atlas.ini" => "AzazelCanvasECOFORINVOVRWPNCHAIN",
        "Focus.ini" => "AzazelFocus16",
        "E01.ini" => "AzazelTeamE01",
        "Terminal-T01.ini" => "Terminal",
        "Store.ini" => "AzazelStoreST01",
        "Podcast.ini" => "AzazelPodcastP31",
        "Playlist.ini" => "WuWaUIH02",
        _ => "",
    }
}
fn module(root: &Path, folder: &str, file: &str, ns: &str) -> io::Result<String> {
    let dir = root.join(folder);
    let _guard = pin(&dir)?;
    let text = ini(&dir.join(file))?;
    if !namespace(&text, ns) {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            tr(
                "Unrecognized rule namespace",
                "Espacio de nombres de reglas desconocido",
            ),
        ));
    }
    Ok(text)
}
fn bound(text: &str, resource: &str, file: &str) -> bool {
    let section = format!("[Resource{resource}]");
    let mut inside = false;
    let mut seen = false;
    let mut count = 0;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line.eq_ignore_ascii_case(&section);
            if inside && seen {
                return false;
            }
            seen |= inside;
        }
        if inside
            && line
                .split_once('=')
                .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("filename"))
        {
            if !assignment(line, "filename", file) {
                return false;
            }
            count += 1;
        }
    }
    count == 1
}
fn controls(root: &Path) -> bool {
    let folder = "Azazel-GuideButtons";
    let dir = root.join(folder);
    let Ok(_guard) = pin(&dir) else { return false };
    module(root, folder, "Buttons.ini", "AzazelGuideButtons").is_ok_and(|s| {
        ["Nav", "Daily", "Weekly"].iter().all(|name| {
            let filename = format!("{name}.dds");
            bound(&s, name, &filename) && present(&dir.join(filename))
        })
    })
}
fn legacy_state(root: &Path, id: &str, text: &str, provider: bool) -> State {
    let Ok((folder, _)) = deployment::route(id) else {
        return State::Unknown;
    };
    let texture = deployment::texture(id);
    let file = root.join(&texture);
    let Some(dir) = file.parent() else {
        return State::Unknown;
    };
    let Ok(_guard) = pin(dir) else {
        return State::Missing;
    };
    let Ok((_, meta)) = regular(&file) else {
        return State::Missing;
    };
    let panel = crate::adaptive::is_panel(id);
    let valid = if panel {
        meta.len() == 30_933_140 && present(&dir.join("Vertical.hlsl"))
    } else {
        provider && (meta.len() == 33_177_748 || (id == "GB" && meta.len() == 132_710_548))
    };
    if !valid || id == "GB" && !controls(root) {
        return State::Missing;
    }
    let filename = if panel || folder == "Azazel-Focus-16" {
        texture.file_name().unwrap().to_string_lossy().into_owned()
    } else {
        format!("..\\{}", texture.display())
    };
    let resource = match id {
        "A99" => "A99".into(),
        "GB" => "FocusGuide".into(),
        "E3" => "EchoPanel".into(),
        "W1" => "AreaWeapon".into(),
        "O1" => "AreaOverview".into(),
        "C3a" => "ChainPanel".into(),
        _ => format!("Wide{id}"),
    };
    if !bound(text, &resource, &filename) {
        return State::Unknown;
    }
    let normalized = text.lines().map(str::trim).collect::<Vec<_>>().join("\n");
    #[cfg(feature = "connected")]
    if panel && text.contains("[CustomShaderPanelRoute]") {
        let module_dir = root.join(folder);
        let Ok(_pin) = pin(&module_dir) else { return State::Missing };
        return if safe_read(&module_dir.join("Atlas.ini"), MAX)
            .is_ok_and(|raw| pair::panel_shore_rule(&raw))
            && present(&module_dir.join("PanelRoute.hlsl"))
        {
            State::Configured
        } else {
            State::Unknown
        };
    }
    #[cfg(feature = "connected")]
    let direct_resource = match id {
        "FOR" => "Forte",
        "E3" => "Echo",
        _ => id,
    };
    #[cfg(feature = "connected")]
    if matches!(id, "T01" | "ST01" | "A99" | "FOR" | "E3") && text.contains(&format!("[Resource{direct_resource}Direct]")) {
        // ini() normalizes CRLF for parsing; the manifest covers the original bytes.
        let module_dir = root.join(folder);
        let Ok(_pin) = pin(&module_dir) else { return State::Missing };
        let Ok((_, rule)) = deployment::route(id) else { return State::Unknown };
        let Ok(raw) = safe_read(&module_dir.join(rule), MAX) else { return State::Missing };
        let filename = format!("{id}-Direct.dds");
        return if pair::direct_shore_rule(id, &raw)
            && bound(text, &format!("{direct_resource}Direct"), &filename)
            && present(&module_dir.join(filename))
        {
            State::Configured
        } else {
            State::Missing
        };
    }
    let expected = match id {
        "E3" => Some(("EchoPanel", 2)),
        "O1" => Some(("AreaOverview", 1)),
        "W1" => Some(("AreaWeapon", 1)),
        "FOR" => Some(("ForteScreenTest", 1)),
        "DBB" | "SYN" | "E01" => Some(("E01Draw", 2)),
        "T01" => Some(("T01Draw", 2)),
        _ => None,
    };
    if let Some((command, count)) = expected
        && normalized
            .lines()
            .filter(|l| *l == format!("run = CommandList{command}"))
            .count()
            != count
    {
        return State::Unknown;
    }
    if id.starts_with('H') {
        if !["DriverState.ini", "LoadingScreenHashes.ini"]
            .iter()
            .all(|file| module(root, folder, file, "LoadingScreen").is_ok())
        {
            return State::Missing;
        }
        let pos = match id {
            "H01" => 0,
            "H02" => 1,
            "H03" => 2,
            "H04" => 3,
            "H05" => 4,
            "H06" => 5,
            "H06B" => 6,
            _ => return State::Unknown,
        };
        if !normalized.contains(&format!(
            "if $position == {pos}\nps-t100 = Resource{resource}\n"
        )) || !normalized.contains("$position = ($position + $step) % 7")
        {
            return State::Unknown;
        }
    }
    let draw = if panel {
        "CustomShaderVertical"
    } else if id == "A99" {
        "CustomShaderAdaptive"
    } else {
        r"CustomShader\AzazelFocus16\Adaptive"
    };
    if !normalized.contains(&format!("ps-t100 = Resource{resource}\nrun = {draw}")) {
        return State::Unknown;
    }
    let Some(first) = text.lines().next() else {
        return State::Unknown;
    };
    let declared = first
        .strip_prefix("; Azazel Canvas | disabled: ")
        .is_some_and(|s| s.split(',').any(|v| v == id));
    let guard = match id {
        "E01" => "($previous != 2 && $previous != 3)".to_owned(),
        "DBB" => "$previous == 2".to_owned(),
        "SYN" => "$previous == 3".to_owned(),
        "T01" => "if 0 == 1\nhandling = skip\nrun = CommandListT01Draw".into(),
        "FOR" => "if 0 == 1\nhandling = skip\nrun = CommandListForteScreenTest".into(),
        "W1" => "if 0 == 1\nhandling = skip\nrun = CommandListAreaWeapon".into(),
        "E3" => "if 0 == 1\nhandling = skip\nrun = CommandListEchoPanel".into(),
        "O1" => "if 0 == 1\nrun = CommandListAreaOverview".into(),
        "C3a" => "if 0 == 1\nw93 = 3776\nps-t100 = ResourceChainPanel".into(),
        _ => format!("if 0 == 1\nhandling = skip\nps-t100 = Resource{resource}\n"),
    };
    let count = if matches!(id, "E01" | "DBB" | "SYN") {
        normalized
            .lines()
            .filter(|line| {
                line.starts_with("if ")
                    && line.contains(&guard)
                    && normalized.contains(&format!(
                        "{line}\n$coast = 1\nelse\nhandling = skip\nrun = CommandListE01Draw"
                    ))
            })
            .count()
    } else {
        normalized.matches(&guard).count()
    };
    let expected = if matches!(id, "E01" | "DBB" | "SYN" | "INV" | "GB" | "T01" | "E3") {
        2
    } else {
        1
    };
    match (declared, count) {
        (true, n) if n == expected => State::Off,
        (false, 0) => State::Configured,
        _ => State::Unknown,
    }
}
fn entry_exists(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

fn legacy(mods: &Path) -> io::Result<Option<Pack>> {
    let current = mods.join(PACKAGE);
    let previous = mods.join(SHOREKEEPER);
    let folder = match (entry_exists(&current)?, entry_exists(&previous)?) {
        (true, true) => {
            return Err(io::Error::other(tr(
                "Both Azazel-Shorekeeper and Shorekeeper-1.0 are installed. Keep only one.",
                "Se encontraron Azazel-Shorekeeper y Shorekeeper-1.0. Conserva solo una instalación.",
            )));
        }
        (true, false) => current,
        (false, true) => previous,
        (false, false) => return Ok(None),
    };
    let mut guards = pin(&folder)?;
    if entry_exists(&folder.join(INDEX))? {
        return Err(io::Error::other(tr(
            "A Shorekeeper package cannot also declare an independent collection.",
            "Un paquete de Shorekeeper no puede declarar también una colección independiente.",
        )));
    }
    let marker = safe_read(&folder.join(installed::MARKER), 64)?;
    let nested = folder.join("Modules");
    let consolidated = entry_exists(&nested)?;
    if folder.ends_with(PACKAGE) && !consolidated {
        return Err(io::Error::other(tr(
            "Azazel-Shorekeeper requires a Modules directory.",
            "Azazel-Shorekeeper requiere una carpeta Modules.",
        )));
    }
    let root = if consolidated {
        guards.extend(pin(&nested)?);
        if entry_exists(&folder.join("Atlas.ini"))? {
            return Err(io::Error::other(tr(
                "Both flat and consolidated Shorekeeper rules are present.",
                "Hay reglas de Shorekeeper tanto en la estructura anterior como en la consolidada.",
            )));
        }
        for sibling in SIBLINGS {
            if entry_exists(&mods.join(sibling))? {
                return Err(io::Error::other(crate::ui_format!(
                    "Ambiguous installation: {sibling} also exists outside Modules.",
                    "Instalación ambigua: {sibling} también existe fuera de Modules."
                )));
            }
            guards.extend(pin(&nested.join(sibling))?);
        }
        let inner = nested.join(SHOREKEEPER);
        guards.extend(pin(&inner)?);
        let inner_marker = safe_read(&inner.join(installed::MARKER), 64)?;
        if [&marker, &inner_marker].into_iter().any(|bytes| {
            !std::str::from_utf8(bytes).is_ok_and(|s| s.lines().eq(["shorekeeper", "version=1.0"]))
        }) {
            return Err(io::Error::other(tr(
                "Both Shorekeeper 1.0 package markers are required.",
                "Se necesitan ambos marcadores de Shorekeeper 1.0.",
            )));
        }
        if entry_exists(&inner.join("Modules"))? {
            return Err(io::Error::other(tr(
                "Nested Shorekeeper packages are not supported.",
                "No se admiten paquetes anidados de Shorekeeper.",
            )));
        }
        &nested
    } else {
        mods
    };
    let Some(version) = installed::parse_marker(&marker) else {
        return Ok(None);
    };
    let mut modules = BTreeMap::new();
    for &(id, _) in &SCENES {
        let (dir, file) = deployment::route(id)?;
        modules
            .entry(file)
            .or_insert_with(|| module(root, dir, file, legacy_namespace(file)));
    }
    let focus = modules["Focus.ini"]
        .as_ref()
        .is_ok_and(|s| s.contains("[CustomShaderAdaptive]") && s.contains("Adaptive.hlsl"))
        && pin(&root.join("Azazel-Focus-16"))
            .is_ok_and(|_guard| present(&root.join("Azazel-Focus-16").join("Adaptive.hlsl")));
    if consolidated && modules["Atlas.ini"].is_err() {
        return Err(io::Error::other(tr(
            "Cannot verify the consolidated Atlas.ini.",
            "No se pudo verificar Atlas.ini en el paquete consolidado.",
        )));
    }
    if !focus && modules["Atlas.ini"].is_err() {
        return Ok(None);
    }
    let mut destinations = BTreeMap::new();
    for (id, _) in SCENES {
        let (_, file) = deployment::route(id)?;
        let state = match &modules[file] {
            Ok(text) => legacy_state(root, id, text, focus),
            Err(e) if e.kind() == ErrorKind::NotFound => State::Missing,
            Err(_) => State::Unknown,
        };
        destinations.insert(id.into(), state);
    }
    let portrait = "Azazel-P01-Shorekeeper";
    if root.join(portrait).try_exists()? {
        let configured = module(root, portrait, "P01.ini", "Portrait")
            .is_ok_and(|s| cover::legacy_binding(&s))
            && pin(&root.join(portrait))
                .is_ok_and(|_guard| present(&root.join(portrait).join("P01.dds")));
        destinations.insert(
            "P01".into(),
            if configured {
                State::Configured
            } else {
                State::Unknown
            },
        );
    }
    Ok(Some(Pack {
        id: LEGACY.into(),
        name: "Shorekeeper".into(),
        character: "Shorekeeper".into(),
        version: version
            .map(|v| v.to_string())
            .unwrap_or_else(|| tr("Version unknown", "Versión desconocida").into()),
        folder,
        destinations,
        legacy: true,
        consolidated,
        duplicate: false,
        cover: None,
        core: None,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Descriptor {
    schema: u8,
    id: String,
    name: String,
    version: String,
    character: String,
    destinations: BTreeMap<String, bool>,
}
fn valid_id(s: &str) -> bool {
    s.strip_prefix("azazel.").is_some_and(|v| {
        !v.is_empty()
            && v.len() <= 64
            && v.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}
fn label(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 80 && !s.chars().any(char::is_control)
}
fn independent(dir: &Path) -> io::Result<Option<Pack>> {
    let _pin = pin(dir)?;
    let bytes = match safe_read(&dir.join(INDEX), 32 * 1024) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let d: Descriptor = serde_json::from_slice(&bytes)?;
    if d.schema != 1
        || !valid_id(&d.id)
        || d.id == LEGACY
        || ![&d.name, &d.version, &d.character]
            .into_iter()
            .all(|v| label(v))
        || d.destinations.is_empty()
    {
        return Err(io::Error::other(tr(
            "Invalid collection identity or schema",
            "Identidad o esquema de colección no válido",
        )));
    }
    let config = match ini(&dir.join("Azazel.ini")) {
        Ok(s) if namespace(&s, &format!("Azazel_{}", d.id[7..].replace('-', "_"))) => Some(s),
        Ok(_) => {
            return Err(io::Error::other(tr(
                "Collection namespace mismatch",
                "El espacio de nombres no corresponde a la colección",
            )));
        }
        Err(err) if err.kind() == ErrorKind::NotFound => None,
        Err(err) => return Err(err),
    };
    let mut destinations = BTreeMap::new();
    for (id, enabled) in d.destinations {
        if id != "P01" && !SCENES.iter().any(|(s, _)| *s == id) {
            return Err(io::Error::other(tr(
                "Unknown destination",
                "Destino desconocido",
            )));
        }
        let complete = |key: &str| {
            let file = format!("{key}.dds");
            config.as_ref().is_some_and(|s| bound(s, key, &file)) && present(&dir.join(file))
        };
        let ok =
            complete(&id) && (id != "GB" || ["Nav", "Daily", "Weekly"].iter().all(|k| complete(k)));
        let state = if !ok {
            State::Missing
        } else if !enabled {
            State::Off
        } else {
            State::Configured
        };
        destinations.insert(id, state);
    }
    Ok(Some(Pack {
        id: d.id,
        name: d.name,
        character: d.character,
        version: d.version,
        folder: dir.into(),
        destinations,
        legacy: false,
        consolidated: false,
        duplicate: false,
        cover: None,
        core: None,
    }))
}
pub fn scan(root: &Path) -> Result<Inventory, Problem> {
    let _pin = validate(root)?;
    inventory(root, false)
}

pub fn core_folder(data: &Path) -> io::Result<Option<PathBuf>> {
    let folder = match load(data)? {
        Some(prefs) => prefs.folder,
        None => installed::load(&data.join("mods-folder.json"))?.and_then(|p| p.folder),
    };
    let Some(root) = folder else { return Ok(None) };
    // The regular Library handles recovery for disconnected or invalid locations.
    let Ok(_guard) = validate(&root) else { return Ok(None) };
    Ok(runtime::present(&root)?.then_some(root))
}

fn inventory(root: &Path, pair_only: bool) -> Result<Inventory, Problem> {
    if runtime::present(root)? {
        return runtime::read(root).map_err(Problem::from);
    }
    let mut inv = Inventory::default();
    let mut duplicate = BTreeSet::new();
    match legacy(root) {
        Ok(Some(pack)) => inv.packs.push(pack),
        Ok(None) => {}
        Err(e) => {
            duplicate.insert(LEGACY.to_owned());
            inv.issues.push(format!("Shorekeeper: {e}"));
        }
    }
    for item in fs::read_dir(root)? {
        let e = item?;
        let Some(name) = e.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if name.eq_ignore_ascii_case(SHOREKEEPER) || name.eq_ignore_ascii_case(PACKAGE) {
            continue;
        }
        if pair_only && name != "Azazel-Lucy" {
            let lower = name.to_ascii_lowercase();
            if (lower.starts_with("azazel-") || lower.starts_with("shorekeeper-"))
                && e.file_type()?.is_dir()
            {
                inv.issues.push(crate::ui_format!(
                    "Unexpected Azazel folder: {name}. Pair changes blocked.",
                    "Carpeta Azazel inesperada: {name}. Cambios del par bloqueados."
                ));
            }
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if ["shorekeeper", "azazel-shorekeeper"]
            .iter()
            .any(|prefix| lower.starts_with(prefix))
            && e.file_type()?.is_dir()
            && inv.packs.iter().any(|p| p.legacy)
        {
            let dir = e.path();
            let _guard = pin(&dir)?;
            let marker = dir.join(installed::MARKER);
            if entry_exists(&marker)?
                && installed::is_shorekeeper(&safe_read(&marker, 64)?)
                && (entry_exists(&dir.join("Atlas.ini"))? || entry_exists(&dir.join("Modules"))?)
            {
                inv.packs.retain(|p| !p.legacy);
                duplicate.insert(LEGACY.to_owned());
                inv.issues.push(crate::ui_format!("Another Shorekeeper installation was found in {name}. Keep only one installation.", "Se encontró otra instalación de Shorekeeper en {name}. Conserva solo una."));
            }
        }
        let Some(character) = name.strip_prefix("Azazel-") else {
            continue;
        };
        if character.trim().is_empty()
            || character.contains('.')
            || !e.file_type()?.is_dir()
            || SIBLINGS
                .iter()
                .any(|module| name.eq_ignore_ascii_case(module))
        {
            continue;
        }
        match independent(&e.path()) {
            Ok(Some(pack)) => inv.packs.push(pack),
            Ok(None) => {}
            Err(err) => inv.issues.push(format!("{name}: {err}")),
        }
    }
    inv.packs
        .sort_by(|a, b| a.id.cmp(&b.id).then(a.folder.cmp(&b.folder)));
    let mut seen = BTreeSet::new();
    let mut aliases = BTreeMap::new();
    for p in &inv.packs {
        if !seen.insert(p.id.clone()) {
            duplicate.insert(p.id.clone());
        }
        let name = p
            .folder
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| {
                Problem::Invalid(
                    tr(
                        "Invalid collection folder name.",
                        "Nombre de carpeta de colección no válido.",
                    )
                    .into(),
                )
            })?;
        let alias = if p.legacy {
            "shorekeeper"
        } else {
            name.split_once('-').map_or(name, |(_, suffix)| suffix)
        }
        .to_lowercase();
        if let Some(other) = aliases.insert(alias, p.id.clone())
            && other != p.id
        {
            inv.issues.push(
                tr("Two collection folders claim the same character name. Keep only one.", "Hay dos carpetas de colección con el mismo nombre de personaje. Conserva solo una.").into(),
            );
            duplicate.insert(other);
            duplicate.insert(p.id.clone());
        }
    }
    for p in &mut inv.packs {
        p.duplicate = duplicate.contains(&p.id);
    }
    inv.issues.sort();
    Ok(inv)
}

pub(crate) fn verified_modules(mods: &Path, id: &str) -> io::Result<PathBuf> {
    let _guard = validate(mods).map_err(io::Error::other)?;
    runtime::require_legacy(mods)?;
    let inv = inventory(mods, false).map_err(io::Error::other)?;
    inv.packs
        .iter()
        .find(|p| {
            p.legacy
                && !p.duplicate
                && matches!(p.destinations.get(id), Some(State::Configured | State::Off))
        })
        .map(|p| p.module_root(mods))
        .ok_or_else(|| {
            io::Error::other(tr("Shorekeeper is missing, ambiguous or unverified. Refresh Library.", "No se ha podido identificar una única instalación válida de Shorekeeper. Actualiza la Biblioteca."))
        })
}

pub fn scan_cards(root: &Path, previous: Option<&Inventory>) -> Result<Inventory, Problem> {
    cards(root, previous, false)
}

fn cards(root: &Path, previous: Option<&Inventory>, pair_only: bool) -> Result<Inventory, Problem> {
    let _guard = validate(root)?;
    let mut inv = inventory(root, pair_only)?;
    for p in &mut inv.packs {
        if !p.duplicate
            && matches!(
                p.destinations.get("P01"),
                Some(State::Configured | State::Off)
            )
        {
            let cached = previous
                .and_then(|inv| {
                    inv.packs.iter().find(|old| {
                        old.id == p.id
                            && old.folder == p.folder
                            && old.character == p.character
                            && old.legacy == p.legacy
                            && old.consolidated == p.consolidated
                    })
                })
                .and_then(|old| old.cover.as_ref());
            match cover::read(root, p, cached) {
                Ok(cover) => p.cover = Some(cover),
                Err(err) => inv.issues.push(crate::ui_format!(
                    "{} · Team portrait unavailable: {err}. Showing initials.",
                    "{} · Retrato de Team no disponible: {err}. Se muestran las iniciales.",
                    p.name
                )),
            }
        }
    }
    inv.issues.sort();
    Ok(inv)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub folder: Option<PathBuf>,
    pub priority: bool,
    pub order: Vec<String>,
    pub hidden: BTreeSet<String>,
    pub overrides: BTreeMap<String, String>,
}
impl Preferences {
    pub fn hidden_count(&self, inv: &Inventory) -> usize {
        inv.packs
            .iter()
            .filter(|p| !p.duplicate && self.hidden.contains(&p.id))
            .count()
    }
    pub fn unhide_all(&mut self, inv: &Inventory) {
        for p in &inv.packs {
            if !p.duplicate {
                self.hidden.remove(&p.id);
            }
        }
    }
    pub fn visible(&self, pack: &Pack) -> bool {
        !pack.duplicate && !self.hidden.contains(&pack.id)
    }
    pub fn hide_others(&mut self, inv: &Inventory, keep: &str) {
        if inv.packs.iter().any(|p| !p.duplicate && p.id == keep) {
            self.hidden.remove(keep);
            self.hidden.extend(
                inv.packs
                    .iter()
                    .filter(|p| !p.duplicate && p.id != keep)
                    .map(|p| p.id.clone()),
            );
        }
    }
    pub fn suspended(&self, inv: &Inventory, key: &str) -> bool {
        self.overrides.get(key).is_some_and(|id| {
            !inv.packs
                .iter()
                .any(|p| p.id == *id && self.visible(p) && p.assignable(key))
        })
    }
    pub fn artwork_provider<'a>(
        &self,
        inv: &'a Inventory,
        session: u64,
        selected: Option<&str>,
        key: &str,
    ) -> Result<&'a Pack, String> {
        self.preview_provider(inv, session, selected, key, false)
    }

    pub fn preview_provider<'a>(
        &self,
        inv: &'a Inventory,
        session: u64,
        selected: Option<&str>,
        key: &str,
        collection_only: bool,
    ) -> Result<&'a Pack, String> {
        let shared = !collection_only && GLOBALS.iter().any(|(code, _)| *code == key);
        let id = if shared {
            self.provider(inv, session, key).or_else(|| {
                selected.filter(|id| {
                    inv.packs.iter().any(|p| {
                        p.id == *id
                            && p.legacy
                            && self.visible(p)
                            && p.destinations.get(key) == Some(&State::Off)
                    })
                })
            })
        } else {
            selected
        };
        let Some(id) = id else {
            return Err(if shared {
                tr(
                    "No eligible collection for this screen.",
                    "No hay colecciones disponibles para esta pantalla.",
                )
            } else {
                tr(
                    "Select a collection in Library.",
                    "Selecciona una colección en Biblioteca.",
                )
            }
            .into());
        };
        if self.hidden.contains(id) {
            return Err(tr(
                "This collection is hidden. Choose Unhide on its Library card.",
                "Esta colección está oculta. Elige Mostrar en su tarjeta de Biblioteca.",
            )
            .into());
        }
        let pack = inv
            .packs
            .iter()
            .find(|p| p.id == id && !p.duplicate)
            .ok_or_else(|| {
                tr("The selected provider is missing or has a duplicate ID. Check Library.", "El proveedor elegido no está disponible o está en conflicto. Revisa la Biblioteca.").to_owned()
            })?;
        if !pack.available(key) && !(pack.legacy && pack.destinations.get(key) == Some(&State::Off))
        {
            return Err(crate::ui_format!(
                "{} has no available artwork for this screen.",
                "{} no tiene imágenes disponibles para esta pantalla.",
                pack.name
            ));
        }
        Ok(pack)
    }
    pub fn reconcile(&mut self, inv: &Inventory) {
        for p in &inv.packs {
            if !p.duplicate && !self.order.contains(&p.id) {
                self.order.push(p.id.clone());
            }
        }
    }
    pub fn move_to(&mut self, source: &str, target: &str) {
        let Some(from) = self.order.iter().position(|id| id == source) else {
            return;
        };
        let Some(to) = self.order.iter().position(|id| id == target) else {
            return;
        };
        let item = self.order.remove(from);
        self.order.insert(to, item);
    }
    fn provider<'a>(&'a self, inv: &'a Inventory, session: u64, key: &str) -> Option<&'a str> {
        if !GLOBALS.iter().any(|(code, _)| *code == key) {
            return None;
        }
        if let Some(core) = &inv.core {
            let id = core.owners.get(key)?;
            return inv
                .packs
                .iter()
                .find(|p| &p.id == id && self.visible(p) && p.available(key))
                .map(|p| p.id.as_str());
        }
        assignment::provider(
            session,
            key,
            self.priority,
            self.overrides.get(key).map(String::as_str),
            self.order.iter().map(String::as_str),
            |id| {
                inv.packs
                    .iter()
                    .any(|p| p.id == id && self.visible(p) && p.assignable(key))
            },
        )
    }
    pub fn providers(&self, inv: &Inventory, session: u64) -> BTreeMap<&'static str, String> {
        GLOBALS
            .into_iter()
            .filter_map(|(key, _)| {
                self.provider(inv, session, key)
                    .map(|id| (key, id.to_owned()))
            })
            .collect()
    }
}
pub fn reference(root: &Path) -> io::Result<Option<PathBuf>> {
    if !root.try_exists()? {
        return Ok(None);
    }
    let _pin = pin(root)?;
    match safe_read(&root.join("canvas-settings-v1.json"), 32 * 1024) {
        Ok(bytes) => {
            let settings: serde_json::Value = serde_json::from_slice(&bytes)?;
            Ok(settings["reference"].as_str().map(PathBuf::from))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
pub fn load(dir: &Path) -> io::Result<Option<Preferences>> {
    if !dir.try_exists()? {
        return Ok(None);
    }
    let _guard = pin(dir)?;
    match safe_read(&dir.join("library-v1.json"), 256 * 1024) {
        Ok(bytes) => {
            let p: Preferences = serde_json::from_slice(&bytes)?;
            if p.order.iter().collect::<BTreeSet<_>>().len() != p.order.len()
                || p.order
                    .iter()
                    .chain(p.hidden.iter())
                    .chain(p.overrides.values())
                    .any(|id| !valid_id(id))
                || p.overrides
                    .keys()
                    .any(|key| !GLOBALS.iter().any(|(id, _)| *id == key))
            {
                return Err(io::Error::other(tr(
                    "Invalid saved collection preferences",
                    "Las preferencias de colecciones guardadas no son válidas",
                )));
            }
            Ok(Some(p))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
pub fn save(dir: &Path, previous: &Option<Preferences>, next: &Preferences) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let _guard = pin(dir)?;
    let lock = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("library.lock"))?;
    lock.try_lock().map_err(|_| {
        io::Error::other(tr(
            "Preferences in use. Retry after the other operation.",
            "Preferencias en uso. Inténtalo cuando termine la otra operación.",
        ))
    })?;
    if &load(dir)? != previous {
        return Err(io::Error::other(tr(
            "Preferences changed outside this window. Reload them before saving.",
            "Las preferencias cambiaron fuera de esta ventana. Recárgalas antes de guardar.",
        )));
    }
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    let bytes = serde_json::to_vec(next)?;
    if bytes.len() > 256 * 1024 {
        return Err(io::Error::other(tr(
            "The preference file is too large.",
            "El archivo de preferencias es demasiado grande.",
        )));
    }
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(dir.join("library-v1.json"))?;
    Ok(())
}
