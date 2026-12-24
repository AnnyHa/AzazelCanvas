use crate::Artwork;
use image::{DynamicImage, ImageFormat, ImageReader, imageops::FilterType};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Cursor, Read, Write},
    path::Path,
    process::Command,
};

const PIN: &str = "dcfdec10244e02cf5037fba089c55fb7e1326b1c8181742d77d15fa5cb5eef06";
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub x: u16,
    pub y: u16,
    pub zoom: u16,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            x: 50,
            y: 50,
            zoom: 100,
        }
    }
}
impl Frame {
    pub fn valid(self) -> bool {
        self.x <= 100 && self.y <= 100 && (100..=300).contains(&self.zoom)
    }
    pub fn rect(self, w: u32, h: u32) -> (u32, u32, u32, u32) {
        self.rect_for(w, h, 16)
    }
    pub fn rect_for(self, w: u32, h: u32, wide: u8) -> (u32, u32, u32, u32) {
        self.rect_ratio(w, h, f64::from(wide.max(1)) / 9.)
    }
    pub fn portrait_rect(self, w: u32, h: u32) -> (u32, u32, u32, u32) {
        self.rect_ratio(w, h, 464. / 920.)
    }
    fn rect_ratio(self, w: u32, h: u32, ratio: f64) -> (u32, u32, u32, u32) {
        let cw = (w as f64).min(h as f64 * ratio) * 100. / self.zoom as f64;
        let ch = cw / ratio;
        let left = (w as f64 * self.x as f64 / 100. - cw / 2.).clamp(0., (w as f64 - cw).max(0.));
        let top = (h as f64 * self.y as f64 / 100. - ch / 2.).clamp(0., (h as f64 - ch).max(0.));
        let (x, y) = (
            (left.round() as u32).min(w - 1),
            (top.round() as u32).min(h - 1),
        );
        (
            x,
            y,
            ((left + cw).round() as u32).clamp(x + 1, w) - x,
            ((top + ch).round() as u32).clamp(y + 1, h) - y,
        )
    }
}
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalWork {
    pub hash: String,
    pub title: String,
    pub frame: Frame,
}
impl LocalWork {
    pub fn valid(&self) -> bool {
        self.hash.len() == 64
            && self
                .hash
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && !self.title.trim().is_empty()
            && self.frame.valid()
    }
    pub fn art(&self) -> Artwork {
        Artwork {
            pack_id: "local-png".into(),
            asset_id: self.hash.clone(),
            pack_version: "1".into(),
        }
    }
    pub fn read(&self, folder: &Path) -> io::Result<(Vec<u8>, u32, u32)> {
        if !self.valid() {
            return Err(io::Error::other(crate::i18n::text(
                "Invalid local PNG identity",
                "Identificador del PNG local no válido",
            )));
        }
        let bytes = bounded(&folder.join("originals").join(format!("{}.png", self.hash)))?;
        if format!("{:x}", Sha256::digest(&bytes)) != self.hash {
            return Err(io::Error::other(crate::i18n::text(
                "Local PNG has changed",
                "El PNG local cambió",
            )));
        }
        let (w, h) = dimensions(&bytes)?;
        Ok((bytes, w, h))
    }
}
const LIMIT: u64 = 32 * 1024 * 1024;
fn bounded(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(io::Error::other(crate::i18n::text(
            "Choose a PNG under 32 MiB",
            "Elige un PNG de menos de 32 MiB",
        )));
    }
    Ok(bytes)
}
fn dimensions(bytes: &[u8]) -> io::Result<(u32, u32)> {
    let (w, h) = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png)
        .into_dimensions()
        .map_err(io::Error::other)?;
    if w < 16 || h < 9 || w as u64 * h as u64 > 32_000_000 {
        return Err(io::Error::other(crate::i18n::text(
            "PNG dimensions must be at least 16 by 9 and at most 32 megapixels",
            "El PNG debe tener al menos 16 × 9 píxeles y como máximo 32 megapíxeles",
        )));
    }
    Ok((w, h))
}
fn decode(bytes: &[u8]) -> io::Result<DynamicImage> {
    decode_source(bytes, false)
}
fn decode_source(bytes: &[u8], portrait: bool) -> io::Result<DynamicImage> {
    decode_checked(bytes, portrait, !portrait)
}
pub(crate) fn decode_art(bytes: &[u8]) -> io::Result<DynamicImage> {
    decode_checked(bytes, false, false)
}
fn decode_checked(bytes: &[u8], portrait: bool, opaque: bool) -> io::Result<DynamicImage> {
    dimensions(bytes)?;
    // This first SDR recipe accepts RGB8 and opaque RGBA8, with sRGB or no color profile.
    let mut pos = 8;
    while let Some(header) = bytes.get(pos..pos + 8) {
        let length = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
        let data = bytes.get(pos + 8..pos + 8 + length).ok_or_else(|| {
            io::Error::other(crate::i18n::text(
                "Invalid PNG chunk",
                "Bloque PNG no válido",
            ))
        })?;
        match &header[4..] {
            b"IHDR" if portrait && data.get(9) != Some(&6) => {
                return Err(io::Error::other(crate::i18n::text(
                    "Choose a straight-alpha RGBA8 PNG for Shorekeeper",
                    "Elige un PNG RGBA8 con alfa sin premultiplicar para Shorekeeper",
                )));
            }
            b"IHDR" if data.get(8) != Some(&8) || !matches!(data.get(9), Some(2 | 6)) => {
                return Err(io::Error::other(crate::i18n::text(
                    "Choose an 8-bit RGB or opaque RGBA PNG",
                    "Elige un PNG RGB o RGBA opaco de 8 bits",
                )));
            }
            b"iCCP" | b"cICP" | b"acTL" => {
                return Err(io::Error::other(crate::i18n::text(
                    "Convert the source to a static sRGB PNG first",
                    "Convierte primero la imagen a PNG sRGB sin animación",
                )));
            }
            b"gAMA" if data != 45455u32.to_be_bytes() => {
                return Err(io::Error::other(crate::i18n::text(
                    "Unsupported PNG gamma; convert to sRGB first",
                    "Gamma incompatible. Convierte primero el PNG a sRGB",
                )));
            }
            b"cHRM"
                if data
                    != [31270u32, 32900, 64000, 33000, 30000, 60000, 15000, 6000]
                        .map(u32::to_be_bytes)
                        .concat() =>
            {
                return Err(io::Error::other(crate::i18n::text(
                    "Unsupported PNG primaries; convert to sRGB first",
                    "Primarios de color incompatibles. Convierte el PNG a sRGB",
                )));
            }
            b"IEND" => break,
            _ => {}
        }
        pos += 12 + length;
    }
    let img =
        image::load_from_memory_with_format(bytes, ImageFormat::Png).map_err(io::Error::other)?;
    if opaque
        && img
            .as_rgba8()
            .is_some_and(|im| im.pixels().any(|p| p[3] != 255))
    {
        return Err(io::Error::other(crate::i18n::text(
            "Transparent backgrounds are not supported",
            "No se admiten fondos transparentes",
        )));
    }
    Ok(img)
}
pub fn preview(bytes: &[u8]) -> io::Result<Vec<u8>> {
    preview_image(&decode(bytes)?)
}
pub fn portrait_preview(bytes: &[u8]) -> io::Result<Vec<u8>> {
    preview_image(&decode_source(bytes, true)?)
}
fn preview_image(img: &DynamicImage) -> io::Result<Vec<u8>> {
    let mut buffer = Cursor::new(Vec::new());
    img.thumbnail(1024, 1024)
        .write_to(&mut buffer, ImageFormat::Png)
        .map_err(io::Error::other)?;
    Ok(buffer.into_inner())
}
pub fn import(path: &Path, folder: &Path) -> io::Result<(LocalWork, Vec<u8>, u32, u32)> {
    import_source(path, folder, false)
}
pub fn import_source(
    path: &Path,
    folder: &Path,
    portrait: bool,
) -> io::Result<(LocalWork, Vec<u8>, u32, u32)> {
    let bytes = bounded(path)?;
    let img = decode_source(&bytes, portrait)?;
    let (w, h) = (img.width(), img.height());
    let hash = format!("{:x}", Sha256::digest(&bytes));
    let title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Untitled PNG")
        .to_owned();
    let item = LocalWork {
        hash,
        title,
        frame: Frame::default(),
    };
    let root = folder.join("originals");
    fs::create_dir_all(&root)?;
    let dest = root.join(format!("{}.png", item.hash));
    let mut temp = tempfile::NamedTempFile::new_in(&root)?;
    temp.write_all(&bytes)?;
    temp.as_file().sync_all()?;
    if let Err(err) = temp.persist_noclobber(&dest)
        && (err.error.kind() != io::ErrorKind::AlreadyExists || bounded(&dest)? != bytes)
    {
        return Err(err.error);
    }
    Ok((item, preview_image(&img)?, w, h))
}
pub fn encode_layer(item: &LocalWork, folder: &Path, stage: &Path) -> io::Result<Vec<u8>> {
    let (bytes, _, _) = item.read(folder)?;
    encode_png(&bytes, item.frame, stage)
}
pub(crate) fn encode_png(bytes: &[u8], frame: Frame, stage: &Path) -> io::Result<Vec<u8>> {
    let img = decode(bytes)?;
    let (x, y, cw, ch) = frame.rect(img.width(), img.height());
    let raster = img
        .crop_imm(x, y, cw, ch)
        .resize_exact(1920, 1080, FilterType::Lanczos3)
        .into_rgb8();
    encode_raster(DynamicImage::ImageRgb8(raster), stage, false)
}
pub(crate) fn portrait_layer(item: &LocalWork, folder: &Path, stage: &Path) -> io::Result<Vec<u8>> {
    let (bytes, w, h) = item.read(folder)?;
    let img = decode_source(&bytes, true)?;
    let (x, y, cw, ch) = item.frame.portrait_rect(w, h);
    let cropped = img.crop_imm(x, y, cw, ch).into_rgba8();
    let raster = if (cw, ch) == (464, 920) {
        cropped
    } else {
        // Filter associated samples to avoid fringes, then explicitly return straight RGB.
        let weighted = image::ImageBuffer::from_fn(cw, ch, |x, y| {
            let [r, g, b, a] = cropped.get_pixel(x, y).0;
            let a = f32::from(a) / 255.;
            image::Rgba([
                r as f32 * a / 255.,
                g as f32 * a / 255.,
                b as f32 * a / 255.,
                a,
            ])
        });
        let scaled = image::imageops::resize(&weighted, 464, 920, FilterType::Triangle);
        image::ImageBuffer::from_fn(464, 920, |x, y| {
            let [r, g, b, a] = scaled.get_pixel(x, y).0;
            if a <= 0. {
                image::Rgba([0, 0, 0, 0])
            } else {
                image::Rgba([
                    (r / a * 255.).round() as u8,
                    (g / a * 255.).round() as u8,
                    (b / a * 255.).round() as u8,
                    (a * 255.).round() as u8,
                ])
            }
        })
    };
    encode_raster(DynamicImage::ImageRgba8(raster), stage, true)
}
pub(crate) fn encode_raster(
    raster: DynamicImage,
    stage: &Path,
    portrait: bool,
) -> io::Result<Vec<u8>> {
    encode_bc7(
        raster,
        stage,
        portrait,
        if portrait { "--ignore-srgb" } else { "-srgb" },
    )
}
pub(crate) fn encode_forte(raster: DynamicImage, stage: &Path) -> io::Result<Vec<u8>> {
    encode_bc7(raster, stage, false, "-srgbi")
}
fn encode_bc7(
    raster: DynamicImage,
    stage: &Path,
    portrait: bool,
    color_flag: &str,
) -> io::Result<Vec<u8>> {
    use std::os::windows::{fs::OpenOptionsExt, process::CommandExt};
    let texconv = option_env!("AZAZEL_TEXCONV")
        .map(Path::new)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| io::Error::other(crate::i18n::text(
            "Set AZAZEL_TEXCONV to the absolute path of texconv.exe before building.",
            "Configura AZAZEL_TEXCONV con la ruta absoluta de texconv.exe antes de compilar.",
        )))?;
    let mut tool = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(texconv)?;
    let mut hash = Sha256::new();
    io::copy(&mut tool, &mut hash)?;
    if format!("{:x}", hash.finalize()) != PIN {
        return Err(io::Error::other(crate::i18n::text(
            "DirectXTex checksum mismatch",
            "La suma de verificación de DirectXTex no coincide",
        )));
    }
    let scratch = tempfile::tempdir_in(stage)?;
    let png = scratch.path().join("frame.png");
    raster.save(&png).map_err(io::Error::other)?;
    let run = Command::new(texconv)
        .current_dir(scratch.path())
        .args([
            "-nologo",
            "-nogpu",
            "-bc",
            "q",
            "-singleproc",
            "-f",
            if portrait {
                "BC7_UNORM"
            } else {
                "BC7_UNORM_SRGB"
            },
            color_flag,
            "-m",
            "1",
            "-dx10",
            "-o",
        ])
        .arg(scratch.path())
        .arg(&png)
        .creation_flags(0x08000000)
        .output()?;
    if !run.status.success() {
        return Err(io::Error::other(crate::ui_format!(
            "DirectXTex failed: {} {}",
            "Error de DirectXTex: {} {}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        )));
    }
    let dds = fs::read(scratch.path().join("frame.dds"))?;
    if portrait {
        crate::terminal::verify_portrait(&dds, 1)?
    } else {
        crate::h02::verify_header(&dds, 1)?;
    }
    Ok(dds[148..].to_vec())
}
