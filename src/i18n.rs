use crate::installed::{pin, safe_read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

const FILE: &str = "language-v1.json";

pub fn load_language(dir: &Path) -> io::Result<Option<bool>> {
    if !dir.try_exists()? {
        return Ok(None);
    }
    let _guard = pin(dir)?;
    let bytes = match safe_read(&dir.join(FILE), 32) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    match serde_json::from_slice::<String>(&bytes)?.as_str() {
        "es" => Ok(Some(true)),
        "en" => Ok(Some(false)),
        _ => Err(io::Error::other(text(
            "Unknown language setting.",
            "Idioma desconocido.",
        ))),
    }
}

pub fn save_language(dir: &Path, expected: Option<bool>, spanish: bool) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let _guard = pin(dir)?;
    let lock = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("language.lock"))?;
    lock.try_lock().map_err(|_| {
        io::Error::other(text(
            "Language settings are in use.",
            "Los ajustes de idioma están en uso.",
        ))
    })?;
    if load_language(dir)? != expected {
        return Err(io::Error::other(text(
            "Language changed in another window. Reopen Canvas.",
            "El idioma cambió en otra ventana. Vuelve a abrir Canvas.",
        )));
    }
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(if spanish { br#""es""# } else { br#""en""# })?;
    temp.as_file().sync_all()?;
    temp.persist(dir.join(FILE))?;
    Ok(())
}

// The editor opens one project per process. Worker messages use the same language as its window.
static SPANISH: AtomicBool = AtomicBool::new(false);

pub fn set_spanish(value: bool) {
    SPANISH.store(value, Ordering::Relaxed);
}
pub fn spanish() -> bool {
    SPANISH.load(Ordering::Relaxed)
}
pub fn text(en: &'static str, es: &'static str) -> &'static str {
    if spanish() { es } else { en }
}

#[macro_export]
macro_rules! ui_format {
    ($en:literal, $es:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::spanish() {
            format!($es $(,$arg)*)
        } else {
            format!($en $(,$arg)*)
        }
    };
}
