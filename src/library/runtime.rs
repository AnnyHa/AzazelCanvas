//! Azazel Core declares disk assignments. Its manifests never authorize writes.
use super::*;
use serde::de::{Error, MapAccess, Visitor};
use sha2::{Digest, Sha256};
use std::io::Read;

const DIRECTORY: &str = "Azazel-Core";
const MANIFEST: &str = "azazel.runtime.json";
const PROVIDER: &str = "azazel.provider.json";
pub(super) const PROFILE: &str = "azazel-core-v1";

pub(super) fn present(root: &Path) -> io::Result<bool> {
    entry_exists(&root.join(DIRECTORY))
}

pub(super) fn require_legacy(root: &Path) -> io::Result<()> {
    if present(root)? {
        return Err(io::Error::other(tr(
            "Azazel Core is read-only. Legacy changes and restore are blocked.",
            "Azazel Core es de solo lectura. Los cambios y la restauración del perfil anterior están bloqueados.",
        )));
    }
    Ok(())
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Slide {
    pub pack: String,
    pub slide: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
pub struct CoreRoutes {
    #[serde(deserialize_with = "unique")]
    pub owners: BTreeMap<String, String>,
    pub loading: Vec<Slide>,
}

#[derive(Deserialize)]
struct Runtime {
    schema: u8,
    profile: String,
    collections: Vec<CoreCollection>,
    #[serde(deserialize_with = "unique")]
    files: BTreeMap<String, String>,
    #[serde(flatten)]
    routes: CoreRoutes,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
pub struct CoreCollection {
    id: String,
    name: String,
    character: String,
    version: String,
    folder: String,
    #[serde(deserialize_with = "unique")]
    destinations: BTreeMap<String, String>,
    #[serde(deserialize_with = "unique")]
    pub anchors: BTreeMap<String, u32>,
}

#[derive(Deserialize)]
struct Provider {
    schema: u8,
    #[serde(flatten)]
    collection: CoreCollection,
}

// The default map deserializer silently replaces an earlier assignment.
fn unique<'de, D, T>(input: D) -> Result<BTreeMap<String, T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Entries<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Entries<T> {
        type Value = BTreeMap<String, T>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("unique keys")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut entries = BTreeMap::new();
            while let Some((key, value)) = map.next_entry()? {
                if entries.insert(key, value).is_some() {
                    return Err(A::Error::custom(tr("Duplicate key", "Clave duplicada")));
                }
            }
            Ok(entries)
        }
    }
    input.deserialize_map(Entries(std::marker::PhantomData))
}

fn invalid(field: &str) -> io::Error {
    io::Error::new(
        ErrorKind::InvalidData,
        crate::ui_format!(
            "Invalid Azazel Core entry: {field}",
            "Entrada de Azazel Core no válida: {field}"
        ),
    )
}

fn component(s: &str) -> bool {
    let stem = s
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !s.is_empty()
        && !s.ends_with([' ', '.'])
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ._-".contains(&b))
        && !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit())
}

fn relative(path: &str) -> io::Result<&Path> {
    if path.len() > 512 || !path.split(['\\', '/']).all(component) {
        return Err(invalid("path"));
    }
    Ok(Path::new(path))
}

fn manifest<T: serde::de::DeserializeOwned>(dir: &Path, file: &str) -> io::Result<T> {
    let bytes = safe_read(&dir.join(file), 256 * 1024).map_err(|e| at(file, e))?;
    serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))
        .map_err(|e| invalid(&format!("{file}: {e}")))
}

fn at(item: &str, e: io::Error) -> io::Error {
    io::Error::new(e.kind(), format!("{item}: {e}"))
}

impl CoreCollection {
    fn verify_provider(&self, dir: &Path) -> io::Result<()> {
        let provider: Provider = manifest(dir, PROVIDER)?;
        if provider.schema != 1 || provider.collection != *self {
            return Err(invalid(PROVIDER));
        }
        Ok(())
    }

    pub(super) fn asset(&self, dir: &Path, key: &str, limit: u64) -> io::Result<Vec<u8>> {
        let _guard = pin(dir)?;
        self.verify_provider(dir)?;
        let file = self.destinations.get(key).ok_or_else(|| invalid(key))?;
        let path = dir.join(relative(file)?);
        let _parent = pin(path.parent().ok_or_else(|| invalid(key))?)?;
        safe_read(&path, limit)
    }

    pub(super) fn open_asset(&self, dir: &Path, key: &str) -> io::Result<fs::File> {
        let _guard = pin(dir)?;
        self.verify_provider(dir)?;
        let file = self.destinations.get(key).ok_or_else(|| invalid(key))?;
        let path = dir.join(relative(file)?);
        let _parent = pin(path.parent().ok_or_else(|| invalid(key))?)?;
        Ok(regular(&path)?.0)
    }

    fn into_pack(self, root: &Path) -> io::Result<Pack> {
        if !valid_id(&self.id)
            || !label(&self.name)
            || !label(&self.character)
            || !label(&self.version)
            || !self.version.split_once('.').is_some_and(|(a, b)| {
                [a, b]
                    .iter()
                    .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
            })
            || !component(&self.folder)
            || self.folder.contains('.')
            || self.folder != format!("Azazel-{}", self.character)
            || (self.id == LEGACY) != (self.folder == PACKAGE)
            || (self.id == "azazel.lucy") != (self.folder == "Azazel-Lucy")
            || self.folder.eq_ignore_ascii_case(DIRECTORY)
            || SIBLINGS
                .iter()
                .any(|s| s.eq_ignore_ascii_case(&self.folder))
            || self.destinations.is_empty()
        {
            return Err(invalid("collections"));
        }
        let folder = root.join(&self.folder);
        let _guard = pin(&folder)?;
        self.verify_provider(&folder)?;
        for (key, bottom) in &self.anchors {
            if !crate::adaptive::is_panel(key)
                || !self.destinations.contains_key(key)
                || !(1..=3776).contains(bottom)
            {
                return Err(invalid("anchors"));
            }
        }
        let mut destinations = BTreeMap::new();
        for (key, file) in &self.destinations {
            if (key != "P01" && !SCENES.iter().any(|(id, _)| *id == key))
                || (crate::adaptive::is_panel(key) && !self.anchors.contains_key(key))
                || !file.to_ascii_lowercase().ends_with(".dds")
            {
                return Err(invalid("destinations"));
            }
            let path = folder.join(relative(file)?);
            let _parent = pin(path.parent().ok_or_else(|| invalid(key))?).map_err(|e| at(file, e))?;
            let (mut handle, meta) = regular(&path).map_err(|e| at(file, e))?;
            if key != "P01" {
                artwork::check_header(key, &mut handle).map_err(|e| at(&format!("{key} · {file}"), e))?;
            } else if meta.len() <= 128 {
                return Err(invalid(file));
            }
            destinations.insert(key.clone(), State::Configured);
        }
        Ok(Pack {
            id: self.id.clone(),
            name: self.name.clone(),
            character: self.character.clone(),
            version: self.version.clone(),
            folder,
            destinations,
            legacy: false,
            consolidated: false,
            duplicate: false,
            cover: None,
            core: Some(self.into()),
        })
    }
}

pub(super) fn read(root: &Path) -> io::Result<Inventory> {
    read_verified(root).map(|(inv, _)| inv)
}

fn read_verified(root: &Path) -> io::Result<(Inventory, BTreeMap<String, String>)> {
    let dir = root.join(DIRECTORY);
    let _guard = pin(&dir).map_err(|e| at(DIRECTORY, e))?;
    let runtime: Runtime = manifest(&dir, MANIFEST)?;
    if runtime.schema != 1
        || runtime.profile != PROFILE
        || runtime.collections.is_empty()
        || !runtime.files.contains_key("Core.ini")
    {
        return Err(invalid(MANIFEST));
    }
    let mut files = BTreeSet::new();
    for (file, expected) in &runtime.files {
        let path = dir.join(relative(file)?);
        if file.eq_ignore_ascii_case(MANIFEST)
            || !files.insert(file.replace('/', "\\").to_ascii_lowercase())
            || expected.len() != 64
            || !expected
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_lowercase())
        {
            return Err(invalid("files"));
        }
        let _parent = pin(path.parent().ok_or_else(|| invalid(file))?).map_err(|e| at(file, e))?;
        if format!("{:X}", Sha256::digest(safe_read(&path, MAX).map_err(|e| at(file, e))?)) != *expected {
            return Err(invalid(&format!("SHA-256 · {file}")));
        }
    }
    let mut packs = BTreeMap::new();
    let mut folders = BTreeSet::new();
    let mut issues = Vec::new();
    for collection in runtime.collections {
        if packs.contains_key(&collection.id)
            || !folders.insert(collection.folder.to_ascii_lowercase())
            || (collection.id == LEGACY && entry_exists(&root.join(SHOREKEEPER))?)
        {
            return Err(invalid("collections"));
        }
        let id = collection.id.clone();
        let pack = collection.into_pack(root).map_err(|e| at(&id, e))?;
        let missing: Vec<_> = SCENES.iter().map(|s| s.0).chain(["P01"])
            .filter(|key| !pack.available(key)).collect();
        if !missing.is_empty() {
            issues.push(format!("{id} · {}: {}", tr("Not declared", "Sin declarar"), missing.join(", ")));
        }
        packs.insert(id, pack);
    }
    for (key, id) in &runtime.routes.owners {
        if !GLOBALS.iter().any(|(code, _)| *code == key)
            || !packs.get(id).is_some_and(|p| p.available(key))
        {
            return Err(invalid(&format!("owners · {key} · {id}")));
        }
    }
    for (key, _) in GLOBALS {
        if !runtime.routes.owners.contains_key(key) {
            issues.push(format!("{key} · {}", tr("No Core assignment", "Sin asignación de Core")));
        }
    }
    if runtime.routes.loading.is_empty() {
        issues.push(tr("No loading screens assigned", "No se asignaron pantallas de carga").into());
    }
    let mut slides = BTreeSet::new();
    for Slide { pack, slide } in &runtime.routes.loading {
        if !slide.starts_with('H')
            || !packs.get(pack).is_some_and(|p| p.available(slide))
            || !slides.insert((pack, slide))
        {
            return Err(invalid(&format!("loading · {pack} · {slide}")));
        }
    }
    Ok((Inventory {
        packs: packs.into_values().collect(),
        issues,
        core: Some(runtime.routes),
    }, runtime.files))
}

// Support snapshots are opt-in. Hash DDS payloads only here, never at startup.
fn fingerprint(dir: &Path, file: &str) -> io::Result<String> {
    let _guard = pin(dir).map_err(|e| at(file, e))?;
    Ok(format!("{:X}", Sha256::digest(safe_read(&dir.join(file), MAX).map_err(|e| at(file, e))?)))
}

pub fn diagnose(root: &Path) -> serde_json::Value {
    use serde_json::json;
    let mut report = json!({
        "schema": 1, "canvas": env!("CARGO_PKG_VERSION"), "read_only": true,
        "game_verified": false, "active_provider": null,
        "signals": {"loader_reload":"unverified", "detectors":"unverified", "draw":"unverified"},
        "stage":"wwmi", "collections":[], "status":"incomplete"
    });
    let result = (|| -> Result<(), Problem> {
        let _guard = validate(root)?;
        let wwmi = root.parent().expect("validated WWMI directory");
        report["wwmi"] = json!({
            "d3dx.ini":fingerprint(wwmi, "d3dx.ini")?,
            "WuWa-Model-Importer.ini":fingerprint(&wwmi.join("Core").join("WWMI"), "WuWa-Model-Importer.ini")?,
        });
        report["stage"] = json!("core");
        report["runtime_sha256"] = json!(fingerprint(&root.join(DIRECTORY), MANIFEST)?);
        let (inv, files) = read_verified(root)?;
        let routes = inv.core.as_ref().expect("Core inventory");
        report["profile"] = json!(PROFILE);
        report["files"] = json!(files);
        report["owners"] = json!(routes.owners);
        report["loading"] = json!(routes.loading);
        report["stage"] = json!("artwork");
        let issues = &inv.issues;
        let mut buffer = vec![0u8; 64 * 1024];
        for pack in &inv.packs {
            let core = pack.core.as_ref().expect("Core provider");
            let mut assets = BTreeMap::new();
            for (key, file) in &core.destinations {
                let mut inspect = || -> io::Result<serde_json::Value> {
                    let mut input = core.open_asset(&pack.folder, key)?;
                    let meta = input.metadata()?;
                    if meta.len() > 148 + 7680 * 2160 * 8 {
                        return Err(invalid(key));
                    }
                    let mut hash = Sha256::new();
                    if key == "P01" {
                        cover::read(root, pack, None)?;
                    }
                    let mut left = meta.len();
                    while left > 0 {
                        let n = left.min(buffer.len() as u64) as usize;
                        input.read_exact(&mut buffer[..n])?;
                        hash.update(&buffer[..n]);
                        left -= n as u64;
                    }
                    let after = input.metadata()?;
                    if meta.len() != after.len() || meta.modified()? != after.modified()? {
                        return Err(io::Error::other("File changed during diagnosis"));
                    }
                    Ok(json!({"file":file, "bytes":meta.len(), "sha256":format!("{:X}", hash.finalize())}))
                };
                let asset = inspect().map_err(|e| at(&format!("{} · {key} · {file}", pack.id), e))?;
                assets.insert(key, asset);
            }
            report["collections"].as_array_mut().unwrap().push(json!({
                "id":pack.id, "version":pack.version, "anchors":core.anchors, "assets":assets,
                "provider_sha256":fingerprint(&pack.folder, PROVIDER)?
            }));
        }
        report["stage"] = json!("recheck");
        let (current, current_files) = read_verified(root)?;
        if files != current_files || inv != current
            || report["runtime_sha256"] != fingerprint(&root.join(DIRECTORY), MANIFEST)? {
            return Err(Problem::Unavailable("Installation changed during diagnosis".into()));
        }
        report["stage"] = json!("disk");
        report["status"] = json!(if issues.is_empty() { "consistent" } else { "partial" });
        report["issues"] = json!(issues);
        Ok(())
    })();
    if let Err(problem) = result {
        report["status"] = json!(match &problem {
            Problem::Invalid(_) => "incompatible",
            Problem::File(_) => "file_error",
            Problem::Unavailable(_) => "unavailable",
        });
        report["error"] = json!(problem.to_string());
    }
    report
}
