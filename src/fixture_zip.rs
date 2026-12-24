use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
const NAME: &str = "practice-pack.json";
const RECORD:&[u8]=br#"{"fixture":"AzazelCanvas.practice.v1","pack":"Shorekeeper","asset":"Mist atlas","source":"bundled-synthetic"}"#;

pub fn create(folder: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let dest = folder.join("Shorekeeper-practice.zip");
    if dest.try_exists()? {
        read(&dest)?;
        return Ok(dest);
    }
    let mut tmp = tempfile::NamedTempFile::new_in(folder)?;
    {
        let mut zip = ZipWriter::new(tmp.as_file_mut());
        zip.start_file(
            NAME,
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
        )?;
        zip.write_all(RECORD)?;
        zip.finish()?;
    }
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(&dest)?;
    Ok(dest)
}
pub fn read(path: &Path) -> io::Result<()> {
    let file = fs::File::open(path)?;
    if file.metadata()?.len() > 64 * 1024 {
        return Err(io::Error::other(crate::i18n::text(
            "Only the small generated practice ZIP is supported",
            "Solo se admite el ZIP pequeño generado para práctica",
        )));
    }
    let mut archive = ZipArchive::new(file)?;
    if archive.len() != 1 {
        return Err(io::Error::other(crate::i18n::text(
            "Unexpected entries in practice ZIP",
            "Entradas inesperadas en el ZIP de práctica",
        )));
    }
    let entry = archive.by_index(0)?;
    if entry.name() != NAME || entry.size() != RECORD.len() as u64 || entry.is_symlink() {
        return Err(io::Error::other(crate::i18n::text(
            "Unknown practice inventory",
            "Inventario de práctica desconocido",
        )));
    }
    let mut bytes = Vec::new();
    entry
        .take(RECORD.len() as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes != RECORD {
        return Err(io::Error::other(crate::i18n::text(
            "Practice manifest differs; no files imported",
            "El manifiesto de práctica difiere. No se importaron archivos",
        )));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reopens_without_overwriting_an_altered_archive() {
        let root = tempfile::tempdir().unwrap();
        let path = create(root.path()).unwrap();
        read(&path).unwrap();
        fs::write(&path, b"foreign").unwrap();
        assert!(create(root.path()).is_err());
        assert!(read(&path).is_err());
        assert_eq!(fs::read(path).unwrap(), b"foreign");
    }
}
