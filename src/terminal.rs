use crate::{
    Project,
    framing::encode_layer,
    h02::{guard_export_root, verify_header},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const TARGET: &str = "terminal-t01";
const HEADER: usize = 148;

pub fn export(project: &Project, folder: &Path, app_data: &Path) -> io::Result<PathBuf> {
    export_single(project, folder, app_data, TARGET)
}
pub fn export_portrait(project: &Project, folder: &Path, app_data: &Path) -> io::Result<PathBuf> {
    export_single(project, folder, app_data, crate::PORTRAIT)
}
pub fn export_team(project: &Project, folder: &Path, app_data: &Path) -> io::Result<PathBuf> {
    export_single(project, folder, app_data, crate::TEAM_BACKGROUND)
}
pub(crate) fn verify_portrait(dds: &[u8], count: u32) -> io::Result<()> {
    if dds.len() != HEADER + 464 * 920 * count as usize
        || &dds[..4] != b"DDS "
        || &dds[84..88] != b"DX10"
        || [
            (4, 124),
            (12, 920),
            (16, 464),
            (28, 1),
            (76, 32),
            (128, 98),
            (132, 3),
            (136, 0),
            (140, count),
        ]
        .iter()
        .any(|&(i, v)| dds[i..i + 4] != v.to_le_bytes())
    {
        return Err(io::Error::other(crate::i18n::text(
            "Expected a 464 x 920 BC7_UNORM DX10 portrait with one mip",
            "Se requiere un retrato BC7_UNORM DX10 de 464 × 920 con un solo nivel",
        )));
    }
    Ok(())
}
fn export_single(
    project: &Project,
    folder: &Path,
    app_data: &Path,
    target: &str,
) -> io::Result<PathBuf> {
    let portrait = target == crate::PORTRAIT;
    let (name, width, height, prefix) = match target {
        crate::PORTRAIT => ("P01.dds", 464u32, 920u32, "P01"),
        crate::TEAM_BACKGROUND => ("E01.dds", 1920, 1080, "E01"),
        TARGET => ("T01-array.dds", 1920, 1080, "T01"),
        _ => {
            return Err(io::Error::other(crate::i18n::text(
                "Unknown export destination",
                "Destino de exportación desconocido",
            )));
        }
    };
    let size = (width * height) as usize;
    if !project.is_single(target) {
        return Err(io::Error::other(crate::i18n::text(
            "Selection does not belong to this destination",
            "La selección no corresponde a este destino",
        )));
    }
    let art = project.order(target).first().ok_or_else(|| {
        io::Error::other(crate::i18n::text(
            "Choose a Terminal PNG first",
            "Elige primero un PNG para Terminal",
        ))
    })?;
    let work = project
        .local
        .iter()
        .find(|w| w.art() == *art)
        .ok_or_else(|| {
            io::Error::other(crate::i18n::text(
                "Missing Terminal source",
                "Falta la imagen original de Terminal",
            ))
        })?;
    let _guards = guard_export_root(app_data)?;
    let root = app_data.join("AzazelCanvas").join("exports");
    let stage = tempfile::Builder::new()
        .prefix(".single-")
        .tempdir_in(&root)?;
    let layer = if portrait {
        crate::framing::portrait_layer(work, folder, stage.path())?
    } else {
        encode_layer(work, folder, stage.path())?
    };
    if layer.len() != size {
        return Err(io::Error::other(crate::i18n::text(
            "Unexpected BC7 layer length",
            "Longitud inesperada de la capa BC7",
        )));
    }
    let mut bytes = vec![0u8; HEADER];
    bytes[..4].copy_from_slice(b"DDS ");
    bytes[84..88].copy_from_slice(b"DX10");
    // Reproduce the verified T01 DX10 resource descriptor, not the external driver or shader.
    for (offset, value) in [
        (4, 124u32),
        (8, 0xa1007),
        (12, height),
        (16, width),
        (20, size as u32),
        (24, 1),
        (28, 1),
        (76, 32),
        (80, 4),
        (108, 0x1008),
        (128, if portrait { 98 } else { 99 }),
        (132, 3),
        (140, 2),
        (144, if portrait { 1 } else { 3 }),
    ] {
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(&layer);
    bytes.extend_from_slice(&layer);
    let file = stage.path().join(name);
    fs::write(&file, &bytes)?;
    let actual = fs::read(&file)?;
    if portrait {
        verify_portrait(&actual, 2)?
    } else {
        verify_header(&actual, 2)?;
    }
    if actual != bytes || actual[HEADER..HEADER + size] != actual[HEADER + size..] {
        return Err(io::Error::other(crate::i18n::text(
            "Terminal array verification failed",
            "No se pudo verificar la matriz de Terminal",
        )));
    }
    let dest = root.join(format!(
        "{prefix}-{}",
        stage
            .path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .trim_start_matches(".single-")
    ));
    if portrait {
        fs::write(
            stage.path().join(crate::installed::MARKER),
            crate::installed::CHARACTER,
        )?;
    }
    if dest.try_exists()? {
        return Err(io::Error::other(crate::i18n::text(
            "Export folder already exists",
            "La carpeta de exportación ya existe",
        )));
    }
    fs::rename(stage.path(), &dest)?;
    if target == crate::TEAM_BACKGROUND {
        use sha2::{Digest, Sha256};
        let receipt = serde_json::json!({"version":1,"target_id":target,"folder":dest.file_name().unwrap().to_string_lossy(),"file":name,"sha256":format!("{:x}",Sha256::digest(&actual)),"artwork":art,"frame":work.frame});
        let record = (|| -> io::Result<()> {
            let mut tmp = tempfile::NamedTempFile::new_in(folder)?;
            serde_json::to_writer_pretty(&mut tmp, &receipt)?;
            tmp.as_file().sync_all()?;
            tmp.persist(folder.join("last-export.json"))?;
            Ok(())
        })();
        record.map_err(|e| {
            io::Error::other(crate::ui_format!(
                "Texture exported to {} but receipt not saved: {e}",
                "Textura exportada a {}, pero no se guardó el registro: {e}",
                dest.display()
            ))
        })?;
    }
    Ok(dest)
}
