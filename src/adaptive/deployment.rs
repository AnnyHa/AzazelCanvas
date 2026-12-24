use super::*;
mod switches;
pub use switches::{can_switch, review_switch};

const DDS_LIMIT: u64 = 140_000_000;
const FOCUS: &str = "Azazel-Focus-16";
const ATLAS: &str = "Shorekeeper-1.0";

pub fn suggest(mods: &Path) -> io::Result<PathBuf> {
    let _mods = pin(mods)?;
    let root = mods
        .parent()
        .filter(|p| p.ends_with("WWMI") && mods.ends_with("Mods"))
        .and_then(Path::parent)
        .ok_or_else(|| {
            io::Error::other(crate::i18n::text(
                "Select the integration folder in Settings.",
                "Selecciona la carpeta de integración en Ajustes.",
            ))
        })?
        .join("PruebasUI");
    let _dir = pin(&root).map_err(|_| {
        io::Error::other(crate::i18n::text(
            "Select the integration folder in Settings.",
            "Selecciona la carpeta de integración en Ajustes.",
        ))
    })?;
    let mut candidates = Vec::new();
    for item in fs::read_dir(&root)? {
        let item = item?;
        if !item.file_type()?.is_dir()
            || !item.file_name().to_string_lossy().starts_with("Adaptive-")
        {
            continue;
        }
        let path = item.path();
        let _guard = pin(&path)?;
        if path.join("history").is_dir()
            && path.join("Adaptive.hlsl").is_file()
            && path.join("Vertical.hlsl").is_file()
        {
            candidates.push(path);
        }
    }
    require(
        candidates.len() == 1,
        crate::i18n::text(
            "Select a single integration folder in Settings.",
            "Selecciona una sola carpeta de integración en Ajustes.",
        ),
    )?;
    Ok(candidates.remove(0))
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn require(ok: bool, reason: &str) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(reason.to_owned()))
    }
}
pub(crate) fn panel(id: &str) -> Option<(&'static str, u32)> {
    match id {
        "O1" => Some(("Overview", 3776)),
        "W1" => Some(("Weapon", 3770)),
        "E3" => Some(("ECO", 3704)),
        "C3a" => Some(("Chain", 3776)),
        _ => None,
    }
}
pub(crate) fn route(id: &str) -> io::Result<(&'static str, &'static str)> {
    match id {
        "A99" => Ok((FOCUS, "Focus.ini")),
        "GB" | "FOR" | "INV" | "O1" | "W1" | "E3" | "C3a" => Ok((ATLAS, "Atlas.ini")),
        "T01" => Ok(("Azazel-T01-Terminal", "Terminal-T01.ini")),
        "E01" | "DBB" | "SYN" => Ok(("Azazel-E01-Equipo", "E01.ini")),
        "ST01" => Ok(("Azazel-Store-ST01", "Store.ini")),
        "P31" => Ok(("Azazel-Podcast-P31", "Podcast.ini")),
        "H01" | "H02" | "H03" | "H04" | "H05" | "H06" | "H06B" => {
            Ok(("WuWaUI-H02-Fondos", "Playlist.ini"))
        }
        _ => Err(io::Error::other(crate::i18n::text(
            "Unknown installation destination",
            "Destino de instalación desconocido",
        ))),
    }
}

pub(crate) fn texture(id: &str) -> PathBuf {
    if let Some((key, _)) = panel(id) {
        Path::new(ATLAS).join(format!("{key}-panel.dds"))
    } else {
        Path::new(FOCUS).join(format!("{id}-layers.dds"))
    }
}

fn premultiply(layer: &mut RgbaImage) {
    let mut lut = [[0u8; 256]; 256];
    for (a, row) in lut.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            let s = c as f32 / 255.;
            let linear = if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            };
            let x = linear * (a as f32 / 255.);
            *v = (255.
                * if x <= 0.0031308 {
                    12.92 * x
                } else {
                    1.055 * x.powf(1. / 2.4) - 0.055
                })
            .round_ties_even() as u8;
        }
    }
    for p in layer.pixels_mut() {
        let row = &lut[p[3] as usize];
        for c in &mut p.0[..3] {
            *c = row[*c as usize];
        }
    }
}
fn encode(id: &str, images: Vec<RgbaImage>) -> io::Result<Vec<u8>> {
    let mut iter = images.into_iter();
    let mut bg = iter
        .next()
        .ok_or_else(|| io::Error::other(crate::i18n::text("Missing image", "Falta la imagen")))?;
    let mut subject = iter.next();
    let array = !is_panel(id);
    if let Some((_, bottom)) = panel(id) {
        let edge = panel_anchor(&bg).ok_or_else(|| {
            io::Error::other(crate::i18n::text(
                "Missing panel edge",
                "Falta el borde del panel",
            ))
        })?;
        if edge != bottom {
            let mut aligned = RgbaImage::new(2048, 3776);
            imageops::replace(&mut aligned, &bg, 0, i64::from(bottom) - i64::from(edge));
            bg = aligned;
        }
    } else if let Some(fg) = &mut subject {
        if fg.height() == 2160 {
            bg = imageops::resize(&bg, 7680, 2160, imageops::FilterType::Lanczos3);
        }
        premultiply(fg);
    } else {
        require(
            id == "E01",
            crate::i18n::text("Missing character layer", "Falta la capa del personaje"),
        )?;
    }
    let (w, h) = bg.dimensions();
    let mut bytes = crate::atlas::dx10_bytes((w, h), 91, false, array, Vec::new());
    bytes[8..12].copy_from_slice(&0x100fu32.to_le_bytes());
    bytes[24..28].fill(0);
    bytes[144..148].fill(0);
    let size = (w * h * 4) as usize;
    bytes.reserve_exact(size * if array { 2 } else { 1 });
    bytes.extend(bg.into_raw());
    if array {
        bytes.resize(148 + size * 2, 0);
        if let Some(fg) = subject {
            let stride = fg.width() as usize * 4;
            for (y, row) in fg.as_raw().chunks_exact(stride).enumerate() {
                let offset = 148 + size + y * w as usize * 4 + stride / 2;
                bytes[offset..offset + stride].copy_from_slice(row);
            }
        }
    }
    for p in bytes[148..].chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Ok(bytes)
}

fn baseline(reference: &Path, key: &Path) -> io::Result<String> {
    let history = reference.join("history");
    let _pin = pin(&history)?;
    let mut runs = Vec::new();
    for e in fs::read_dir(&history)? {
        let e = e?;
        if e.file_type()?.is_dir()
            && e.file_name()
                .to_string_lossy()
                .bytes()
                .all(|b| b.is_ascii_digit() || b == b'-')
        {
            runs.push(e.path());
        }
    }
    runs.sort();
    for run in runs.into_iter().rev() {
        let _guard = pin(&run)?;
        if !run.join("applied").is_file() || run.join("restored").try_exists()? {
            continue;
        }
        let data: serde_json::Value =
            serde_json::from_slice(&safe_read(&run.join("manifest.json"), 1024 * 1024)?)?;
        if let Some(value) = data.get(key.to_string_lossy().as_ref()) {
            let h = value["after"].as_str().ok_or_else(|| {
                io::Error::other(crate::i18n::text(
                    "Missing installation receipt",
                    "Falta el registro de instalación",
                ))
            })?;
            require(
                h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()),
                crate::i18n::text(
                    "Invalid installation receipt",
                    "Registro de instalación no válido",
                ),
            )?;
            return Ok(h.to_ascii_lowercase());
        }
    }
    Err(io::Error::other(crate::i18n::text(
        "No applied receipt for this destination. Select the original integration folder.",
        "No hay registro de este destino. Selecciona la carpeta de integración original.",
    )))
}

fn rules(
    mods: &Path,
    reference: &Path,
    id: &str,
    history: &Path,
    switching: bool,
) -> io::Result<String> {
    let (folder, ini) = route(id)?;
    let _route = pin(&mods.join(folder))?;
    let _ref = pin(reference)?;
    let _focus = pin(&mods.join(FOCUS))?;
    let shader = if is_panel(id) {
        "Vertical.hlsl"
    } else {
        "Adaptive.hlsl"
    };
    let code = safe_read(
        &mods
            .join(if is_panel(id) { ATLAS } else { FOCUS })
            .join(shader),
        256 * 1024,
    )?;
    require(
        code == safe_read(&reference.join(shader), 256 * 1024)?,
        crate::i18n::text(
            "Shader differs from the local reference",
            "El shader difiere de la referencia local",
        ),
    )?;
    let (config, disabled) = switches::canonical(mods, reference, history, folder, ini)?;
    require(
        switching || !disabled.contains(id),
        crate::i18n::text(
            "Re-enable this replacement before changing its artwork.",
            "Reactiva este reemplazo antes de cambiar la obra.",
        ),
    )?;
    let text = std::str::from_utf8(&config).map_err(io::Error::other)?;
    let target = texture(id);
    let filename = if folder == FOCUS || is_panel(id) {
        target.file_name().unwrap().to_string_lossy().into_owned()
    } else {
        format!("..\\{}", target.display())
    };
    require(
        text.lines()
            .filter(|l| l.trim() == format!("filename = {filename}"))
            .count()
            == 1,
        crate::i18n::text(
            "Missing or ambiguous installed resource",
            "Recurso instalado ausente o ambiguo",
        ),
    )?;
    let resource = match id {
        "O1" => "AreaOverview".into(),
        "W1" => "AreaWeapon".into(),
        "E3" => "EchoPanel".into(),
        "C3a" => "ChainPanel".into(),
        "A99" => "A99".into(),
        "GB" => "FocusGuide".into(),
        _ => format!("Wide{id}"),
    };
    let normalized = text.lines().map(str::trim).collect::<Vec<_>>().join("\n");
    require(
        normalized.contains(&format!("[Resource{resource}]\nfilename = {filename}")),
        crate::i18n::text(
            "Resource binding changed",
            "Cambió la asignación del recurso",
        ),
    )?;
    if let Some((_, bottom)) = panel(id) {
        require(
            normalized.contains(&format!(
                "w93 = {bottom}\nps-t100 = Resource{resource}\nrun = CustomShaderVertical\nw93 = 0"
            )) && text.contains("[CustomShaderVertical]"),
            crate::i18n::text("Vertical anchor changed", "Cambió el anclaje vertical"),
        )?;
    } else {
        let (focus, _) = switches::canonical(mods, reference, history, FOCUS, "Focus.ini")?;
        let provider = std::str::from_utf8(&focus).map_err(io::Error::other)?;
        require(
            provider.contains("[CustomShaderAdaptive]") && provider.contains("Adaptive.hlsl"),
            crate::i18n::text("Adaptive provider missing", "Falta el proveedor adaptativo"),
        )?;
        let draw = if folder == FOCUS {
            "CustomShaderAdaptive"
        } else {
            r"CustomShader\AzazelFocus16\Adaptive"
        };
        require(
            normalized.contains(&format!("ps-t100 = Resource{resource}\nrun = {draw}")),
            crate::i18n::text("Adaptive route inactive", "Ruta adaptativa inactiva"),
        )?;
        return Ok(hash(&[config, code, focus].concat()));
    }
    Ok(hash(&[config, code].concat()))
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
struct Receipt {
    base: String,
    before: String,
    after: String,
    rules: String,
    stack: Vec<String>,
    prior: Vec<String>,
}

fn receipt(dir: &Path, id: &str) -> io::Result<Option<Receipt>> {
    if !dir.try_exists()? {
        return Ok(None);
    }
    let _guard = pin(dir)?;
    match safe_read(&dir.join(format!("{id}.json")), 32768) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
fn read_dds(path: &Path) -> io::Result<Vec<u8>> {
    let b = safe_read(path, DDS_LIMIT)?;
    require(
        b.len() >= 148 && &b[..4] == b"DDS " && &b[84..88] == b"DX10",
        crate::i18n::text("Invalid installed DDS", "DDS instalado no válido"),
    )?;
    Ok(b)
}
fn check_layout(id: &str, bytes: &[u8]) -> io::Result<()> {
    require(
        bytes.len() >= 148,
        crate::i18n::text("Truncated texture", "Textura incompleta"),
    )?;
    let field = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    let layout = (field(16), field(12), field(140));
    let valid = if is_panel(id) {
        layout == (2048, 3776, 1)
    } else {
        layout == (3840, 1080, 2) || (id == "GB" && layout == (7680, 2160, 2))
    };
    require(
        valid
            && field(128) == 91
            && field(132) == 3
            && field(28) == 1
            && bytes.len() == 148 + (layout.0 * layout.1 * layout.2 * 4) as usize,
        crate::i18n::text(
            "Texture layout does not match this destination.",
            "El formato de la textura no coincide con el destino.",
        ),
    )
}

pub struct Review {
    id: &'static str,
    mods: PathBuf,
    modules: PathBuf,
    reference: PathBuf,
    history: PathBuf,
    record: Receipt,
    previous: Option<Receipt>,
    bytes: Vec<u8>,
    restoring: bool,
    snapshot: Option<Profiles>,
    switch: Option<switches::Change>,
}
impl Review {
    fn verify_location(&self) -> io::Result<()> {
        require(
            crate::library::verified_modules(&self.mods, self.id)? == self.modules,
            crate::i18n::text(
                "Installation moved after review. Refresh Library and review again.",
                "La instalación cambió de ubicación. Actualiza la Biblioteca y repite la revisión.",
            ),
        )
    }
    pub fn destination(&self) -> PathBuf {
        if let Some(change) = &self.switch {
            return self.modules.join(&change.key);
        }
        self.modules.join(texture(self.id))
    }
    pub fn enabling(&self) -> Option<bool> {
        self.switch.as_ref().map(|s| s.enabling)
    }
    pub fn restoring(&self) -> bool {
        self.restoring
    }
    pub fn reference(&self) -> &Path {
        &self.reference
    }
    pub fn changes(&self) -> (&str, &str, usize) {
        (
            &self.record.before[..12],
            &self.record.after[..12],
            self.bytes.len(),
        )
    }
}

pub fn review(
    lib: Option<&Library>,
    root: &Path,
    mods: &Path,
    reference: &Path,
    index: usize,
    restore: bool,
) -> io::Result<Review> {
    require(
        mods.file_name()
            .is_some_and(|v| v.eq_ignore_ascii_case("Mods"))
            && !root.starts_with(mods)
            && !mods.starts_with(root),
        crate::i18n::text(
            "Connect a dedicated Mods folder outside the project.",
            "Conecta una carpeta Mods independiente fuera del proyecto.",
        ),
    )?;
    let &(id, _) = SCENES.get(index).ok_or_else(|| {
        io::Error::other(crate::i18n::text("Unknown scene", "Escena desconocida"))
    })?;
    let key = texture(id);
    let modules = crate::library::verified_modules(mods, id)?;
    let target = modules.join(&key);
    let _dir = pin(target.parent().unwrap())?;
    let history = root
        .join("recovery")
        .join(hash(mods.as_os_str().as_encoded_bytes()));
    let rules = rules(&modules, reference, id, &history, false)?;
    let base = baseline(reference, &key)?;
    let before = {
        let installed = read_dds(&target)?;
        check_layout(id, &installed)?;
        hash(&installed)
    };
    let previous = receipt(&history, id)?;
    let mut stack = match &previous {
        None if before == base => Vec::new(),
        Some(r) if r.base == base && r.rules == rules && r.after == before => r.stack.clone(),
        Some(r) if r.base == base && r.rules == rules && r.before == before => r.prior.clone(),
        _ => {
            return Err(io::Error::other(crate::i18n::text(
                "External change detected. No file will be overwritten.",
                "Se detectó un cambio externo. No se sobrescribirá ningún archivo.",
            )));
        }
    };
    let prior = stack.clone();
    let bytes = if restore {
        let previous = stack.pop().ok_or_else(|| {
            io::Error::other(crate::i18n::text(
                "No earlier version saved by this editor.",
                "Este editor no tiene una versión anterior guardada.",
            ))
        })?;
        require(
            previous.len() == 64 && previous.bytes().all(|b| b.is_ascii_hexdigit()),
            crate::i18n::text(
                "Invalid backup identity",
                "Identificador de respaldo no válido",
            ),
        )?;
        let _pin = pin(&history)?;
        let b = read_dds(&history.join(format!("{previous}.dds")))?;
        require(
            hash(&b) == previous,
            crate::i18n::text(
                "Backup failed verification",
                "El respaldo no superó la verificación",
            ),
        )?;
        b
    } else {
        let lib = lib.ok_or_else(|| {
            io::Error::other(crate::i18n::text(
                "Open the collection first.",
                "Abre primero la colección.",
            ))
        })?;
        let _pin = pin(&root.join("adaptive"))?;
        require(
            stack.len() < 128,
            crate::i18n::text(
                "Restore a previous version before adding more history.",
                "Restaura una versión anterior antes de agregar más cambios al historial.",
            ),
        )?;
        stack.push(before.clone());
        require(
            lib.scenes[index].preview.is_some(),
            crate::i18n::text("Choose a complete destination", "Elige un destino completo"),
        )?;
        require(
            Profiles::load(&root.join("adaptive"))? == lib.profiles,
            crate::i18n::text(
                "Collection changed. Reopen Gallery.",
                "La colección cambió. Vuelve a abrir Galería.",
            ),
        )?;
        encode(id, lib.images(root, id)?)?
    };
    check_layout(id, &bytes)?;
    let after = hash(&bytes);
    require(
        before != after,
        crate::i18n::text(
            "This texture is already installed",
            "Esta textura ya está instalada",
        ),
    )?;
    Ok(Review {
        id,
        mods: mods.into(),
        modules,
        reference: reference.into(),
        history,
        previous,
        record: Receipt {
            base,
            before,
            after,
            rules,
            stack,
            prior,
        },
        bytes,
        restoring: restore,
        snapshot: lib.filter(|_| !restore).map(|lib| lib.profiles.clone()),
        switch: None,
    })
}

pub fn commit(review: &Review) -> io::Result<()> {
    let Review {
        id,
        modules,
        reference,
        history,
        record,
        previous,
        bytes,
        ..
    } = review;
    let target = review.destination();
    let parent = target.parent().unwrap();
    let _guard = pin(parent)?;
    review.verify_location()?;
    let root = history.parent().unwrap().parent().unwrap();
    let _project = pin(root)?;
    let _library = if let Some(expected) = &review.snapshot {
        let dir = root.join("adaptive");
        let guard = pin(&dir)?;
        let lock = profiles::lock(&dir)?;
        require(
            &Profiles::load(&dir)? == expected,
            crate::i18n::text(
                "Collection changed after review",
                "La colección cambió después de la revisión",
            ),
        )?;
        Some((guard, lock))
    } else {
        None
    };
    for dir in [history.parent().unwrap(), history.as_path()] {
        if !dir.try_exists()? {
            fs::create_dir(dir)?;
        }
        pin(dir)?;
    }
    let _backup = pin(history)?;
    let _lock = profiles::lock(history)?;
    if let Some(change) = &review.switch {
        return switches::commit_switch(review, change);
    }
    require(
        receipt(history, id)? == *previous,
        crate::i18n::text(
            "Another operation finished. Review again.",
            "Finalizó otra operación. Vuelve a revisar.",
        ),
    )?;
    require(
        baseline(reference, &texture(id))? == record.base,
        crate::i18n::text(
            "Installation history changed",
            "Cambió el historial de instalación",
        ),
    )?;
    // Deny in-place edits until the replacement. The file must remain renameable.
    use std::os::windows::fs::OpenOptionsExt;
    let _held = fs::OpenOptions::new()
        .read(true)
        .share_mode(1 | 4)
        .custom_flags(0x00200000)
        .open(&target)?;
    let current = read_dds(&target)?;
    require(
        hash(&current) == record.before,
        crate::i18n::text(
            "Texture changed after review",
            "La textura cambió después de la revisión",
        ),
    )?;
    let backup = history.join(format!("{}.dds", record.before));
    if !backup.try_exists()? {
        let mut tmp = tempfile::NamedTempFile::new_in(history)?;
        tmp.write_all(&current)?;
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(&backup)?;
    }
    drop(current);
    for h in [&record.before, &record.base] {
        require(
            hash(&read_dds(&history.join(format!("{h}.dds")))?) == *h,
            crate::i18n::text(
                "Cannot verify recovery copy",
                "No se puede verificar la copia de recuperación",
            ),
        )?;
    }
    let mut staged = tempfile::Builder::new()
        .prefix(".canvas-")
        .suffix(".tmp")
        .tempfile_in(parent)?;
    staged.write_all(bytes)?;
    staged.as_file().sync_all()?;
    let staged = staged.into_temp_path();
    require(
        hash(&read_dds(&staged)?) == record.after,
        crate::i18n::text(
            "Staged texture verification failed",
            "No se pudo verificar la textura preparada",
        ),
    )?;
    require(
        rules(modules, reference, id, history, false)? == record.rules,
        crate::i18n::text(
            "Rules changed after review",
            "Las reglas cambiaron después de la revisión",
        ),
    )?;
    require(
        hash(&read_dds(&target)?) == record.before,
        crate::i18n::text(
            "Texture changed during backup",
            "La textura cambió durante el respaldo",
        ),
    )?;
    review.verify_location()?;
    // Journal both states so interruption before or after rename can be recovered.
    let mut journal = tempfile::NamedTempFile::new_in(history)?;
    serde_json::to_writer(&mut journal, record)?;
    journal.as_file().sync_all()?;
    journal.persist(history.join(format!("{id}.json")))?;
    require(
        receipt(history, id)?.as_ref() == Some(record),
        crate::i18n::text(
            "Recovery journal could not be verified",
            "No se pudo verificar el registro de recuperación",
        ),
    )?;
    require(
        hash(&read_dds(&target)?) == record.before,
        crate::i18n::text(
            "File changed during confirmation. No replacement made.",
            "El archivo cambió durante la confirmación. No se reemplazó.",
        ),
    )?;
    staged.persist(&target)?;
    require(
        hash(&read_dds(&target)?) == record.after,
        crate::i18n::text(
            "Write verification failed. Keep the recovery directory and review before retrying.",
            "No se pudo verificar la escritura. Conserva la carpeta de recuperación y revisa los cambios antes de reintentar.",
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn scene_encoding_preserves_slice_order_and_premultiplies_in_linear_light() {
        let bg = RgbaImage::from_pixel(8, 2, Rgba([10, 20, 30, 255]));
        let fg = RgbaImage::from_pixel(4, 2, Rgba([255, 0, 0, 128]));
        let dds = encode("H06B", vec![bg.clone(), fg]).unwrap();
        assert_eq!(dds.len(), 148 + 128);
        assert_eq!(&dds[148..152], &[30, 20, 10, 255]);
        assert_eq!(&dds[212..220], &[0; 8]);
        assert_eq!(&dds[220..224], &[0, 0, 188, 128]);
        assert_eq!(dds[140], 2);
        assert_eq!(dds[128], 91);
        assert!(
            encode("E01", vec![bg]).unwrap()[212..]
                .iter()
                .all(|&v| v == 0)
        );
    }

    #[test]
    fn review_conflicts_and_restore_are_scoped_to_one_synthetic_texture() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        let mods = temp.path().join("WWMI").join("Mods");
        let source = temp.path().join("PruebasUI").join("Adaptive-test");
        let history = source.join("history").join("20260101-123456-000001");
        let input = temp.path().join("incoming");
        for path in [
            &history,
            &input,
            &mods.parent().unwrap().join("Core").join("WWMI"),
            &mods.join(ATLAS),
            &mods.join(FOCUS),
            &mods.join("Azazel-E01-Equipo"),
        ] {
            fs::create_dir_all(path).unwrap();
        }
        let wwmi = mods.parent().unwrap();
        fs::write(wwmi.join("d3dx.ini"), "[Include]\ninclude_recursive = Mods").unwrap();
        fs::write(
            wwmi.join(r"Core\WWMI\WuWa-Model-Importer.ini"),
            "namespace=WWMIv1",
        )
        .unwrap();
        fs::write(
            mods.join(ATLAS).join("azazel.pack"),
            crate::installed::CHARACTER,
        )
        .unwrap();
        fs::write(
            mods.join(ATLAS).join("Atlas.ini"),
            "namespace=AzazelCanvasECOFORINVOVRWPNCHAIN",
        )
        .unwrap();
        fs::write(history.join("applied"), []).unwrap();
        fs::write(source.join("Vertical.hlsl"), "fixture").unwrap();
        fs::write(source.join("Adaptive.hlsl"), "fixture").unwrap();
        fs::write(mods.join(FOCUS).join("Adaptive.hlsl"), "fixture").unwrap();
        fs::write(
            mods.join(FOCUS).join("Focus.ini"),
            "namespace=AzazelFocus16\n[CustomShaderAdaptive]\nvs = Adaptive.hlsl",
        )
        .unwrap();
        let rules = mods.join("Azazel-E01-Equipo").join("E01.ini");
        let ini = "namespace=AzazelTeamE01\nrun = CommandListE01Draw\nrun = CommandListE01Draw\n[ResourceWideE01]\nfilename = ..\\Azazel-Focus-16\\E01-layers.dds\n[CommandList]\nps-t100 = ResourceWideE01\nrun = CustomShader\\AzazelFocus16\\Adaptive";
        fs::write(&rules, ini).unwrap();
        let key = texture("E01");
        let target = mods.join(&key);
        let old = encode("E01", vec![RgbaImage::new(3840, 1080)]).unwrap();
        fs::write(&target, &old).unwrap();
        let manifest =
            serde_json::json!({(key.to_string_lossy().to_string()):{"after":hash(&old)}});
        fs::write(history.join("manifest.json"), manifest.to_string()).unwrap();
        RgbaImage::from_pixel(3840, 1080, Rgba([1, 2, 3, 255]))
            .save(input.join("E01-Background.png"))
            .unwrap();
        let lib = open(&root, Some(&input)).unwrap();
        let i = SCENES.iter().position(|(id, _)| *id == "E01").unwrap();
        let plan = review(Some(&lib), &root, &mods, &source, i, false).unwrap();
        let core = mods.join("Azazel-Core");
        fs::create_dir(&core).unwrap();
        assert!(commit(&plan).is_err());
        assert!(review(Some(&lib), &root, &mods, &source, i, false).is_err());
        fs::remove_dir(core).unwrap();
        assert_eq!(fs::read(&target).unwrap(), old);
        fs::write(&target, b"external edit").unwrap();
        assert!(commit(&plan).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"external edit");
        fs::write(&target, &old).unwrap();
        commit(&plan).unwrap();
        assert!(commit(&plan).is_err());
        let stale = review(None, &root, &mods, &source, i, true).unwrap();
        let modules = temp.path().join("Modules");
        fs::create_dir(&modules).unwrap();
        for name in [ATLAS, FOCUS, "Azazel-E01-Equipo"] {
            fs::rename(mods.join(name), modules.join(name)).unwrap();
        }
        for name in [
            "Azazel-P01-Shorekeeper",
            "Azazel-GuideButtons",
            "Azazel-Podcast-P31",
            "Azazel-Store-ST01",
            "Azazel-T01-Terminal",
            "WuWaUI-H02-Fondos",
        ] {
            fs::create_dir(modules.join(name)).unwrap();
        }
        let outer = mods.join("Azazel-Shorekeeper");
        fs::create_dir(&outer).unwrap();
        fs::write(outer.join("azazel.pack"), crate::installed::CHARACTER).unwrap();
        let nested = outer.join("Modules");
        fs::rename(modules, &nested).unwrap();
        assert!(commit(&stale).is_err());
        let undo = review(None, &root, &mods, &source, i, true).unwrap();
        assert_eq!(undo.destination(), nested.join(&key));
        assert_eq!(undo.history, plan.history);
        fs::create_dir(mods.join(FOCUS)).unwrap();
        assert!(commit(&undo).is_err());
        fs::remove_dir(mods.join(FOCUS)).unwrap();
        commit(&undo).unwrap();
        assert_eq!(fs::read(nested.join(&key)).unwrap(), old);
        assert_eq!(
            fs::read_to_string(nested.join(rules.strip_prefix(&mods).unwrap())).unwrap(),
            ini
        );
        assert!(review(None, &root, &mods, &source, i, true).is_err());
    }
}
