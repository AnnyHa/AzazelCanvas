use super::*;
use crate::i18n::text as tr;
use image::{Rgba, RgbaImage, imageops};
use sha2::{Digest, Sha256};
use std::{io::Cursor, sync::Arc};

const HEADER: usize = 148;

#[derive(Clone, PartialEq, Eq)]
pub struct Cover {
    digest: [u8; 32],
    thumbnail: Arc<[u8]>,
}
impl std::fmt::Debug for Cover {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Team cover")
    }
}
impl Cover {
    pub fn thumbnail(&self) -> &[u8] {
        &self.thumbnail
    }
}

pub(super) fn legacy_binding(text: &str) -> bool {
    let mut command = false;
    let mut selectors = Vec::new();
    let mut bound_slot = false;
    let mut headers = 0;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            command = line.eq_ignore_ascii_case("[CommandListP01Marker]");
            if command {
                headers += 1;
            }
        } else if command {
            if line
                .split_once('=')
                .is_some_and(|(key, _)| key.trim().eq_ignore_ascii_case("x85"))
            {
                selectors.push(line);
            }
            bound_slot |= assignment(line, "ps-t100", "ResourceP01Marker");
        }
    }
    headers == 1
        && bound_slot
        && selectors.len() == 1
        && assignment(selectors[0], "x85", "0")
        && bound(text, "P01Marker", "P01.dds")
}

pub(super) fn read(root: &Path, pack: &Pack, cached: Option<&Cover>) -> io::Result<Cover> {
    if let Some(core) = &pack.core {
        let bytes = core.asset(&pack.folder, "P01", 32 * 1024 * 1024)?;
        return thumbnail(&bytes, cached).map_err(|e| io::Error::new(ErrorKind::InvalidData, e));
    }
    let dir = if pack.legacy {
        pack.module_root(root).join("Azazel-P01-Shorekeeper")
    } else {
        pack.folder.clone()
    };
    let _pin = pin(&dir)?;
    if pack.legacy {
        let rules = ini(&dir.join("P01.ini"))?;
        if !namespace(&rules, "Portrait") || !legacy_binding(&rules) {
            return Err(io::Error::other(tr(
                "portrait binding changed",
                "cambió la referencia del retrato",
            )));
        }
    } else if independent(&dir)?.as_ref() != Some(pack) {
        return Err(io::Error::other(tr(
            "collection changed during refresh",
            "la colección cambió durante la actualización",
        )));
    }
    let bytes = safe_read(&dir.join("P01.dds"), 32 * 1024 * 1024)?;
    if pack.legacy {
        crate::terminal::verify_portrait(&bytes, 2)?;
    }
    thumbnail(&bytes, cached)
}

fn thumbnail(bytes: &[u8], cached: Option<&Cover>) -> io::Result<Cover> {
    let digest = Sha256::digest(bytes).into();
    if let Some(old) = cached
        && old.digest == digest
    {
        return Ok(old.clone());
    }
    let thumbnail = decode(bytes)?;
    Ok(Cover {
        digest,
        thumbnail: thumbnail.into(),
    })
}

// BC7 mode 6: one subset, two RGBA endpoints sharing one p-bit per endpoint.
fn block(raw: &[u8; 16]) -> io::Result<[Rgba<u8>; 16]> {
    const WEIGHTS: [u16; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];
    let bits = u128::from_le_bytes(*raw);
    if bits & 127 != 64 {
        return Err(io::Error::other(tr(
            "expected BC7 mode 6",
            "se esperaba BC7 en modo 6",
        )));
    }
    let endpoints: [[u16; 4]; 2] = std::array::from_fn(|end| {
        let p = ((bits >> (63 + end)) & 1) as u16;
        std::array::from_fn(|channel| {
            let value = ((bits >> (7 + channel * 14 + end * 7)) & 127) as u16;
            value * 2 + p
        })
    });
    Ok(std::array::from_fn(|i| {
        // The anchor pixel omits the most significant selector bit.
        let index = if i == 0 {
            (bits >> 65) & 7
        } else {
            (bits >> (64 + i * 4)) & 15
        };
        let weight = WEIGHTS[index as usize];
        Rgba(std::array::from_fn(|c| {
            ((endpoints[0][c] * (64 - weight) + endpoints[1][c] * weight + 32) >> 6) as u8
        }))
    }))
}

pub(super) fn portrait(bytes: &[u8]) -> io::Result<RgbaImage> {
    let invalid = || io::Error::other(tr("Invalid Team portrait", "Retrato de Team no válido"));
    if bytes.len() < HEADER || &bytes[..4] != b"DDS " || &bytes[84..88] != b"DX10" {
        return Err(invalid());
    }
    let field = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    let (w, h, format, count) = (field(16), field(12), field(128), field(140));
    let bc = matches!(format, 98 | 99);
    if field(4) != 124
        || field(76) != 32
        || field(132) != 3
        || field(136) != 0
        || field(28) != 1
        || !matches!(count, 1 | 2)
        || !(1..=2048).contains(&w)
        || h <= w
        || h > 4096
        || (bc && (w % 4 != 0 || h % 4 != 0))
        || !(bc || matches!(format, 28 | 29 | 87 | 91))
    {
        return Err(invalid());
    }
    let stride = (w * h) as usize * if bc { 1 } else { 4 };
    if bytes.len() != HEADER + stride * count as usize {
        return Err(invalid());
    }
    let layer = &bytes[HEADER..HEADER + stride];
    let mut image = if bc {
        let mut image = RgbaImage::new(w, h);
        for (i, raw) in layer.as_chunks::<16>().0.iter().enumerate() {
            let x = (i as u32 % (w / 4)) * 4;
            let y = (i as u32 / (w / 4)) * 4;
            for (n, pixel) in block(raw)?.into_iter().enumerate() {
                image.put_pixel(x + n as u32 % 4, y + n as u32 / 4, pixel);
            }
        }
        image
    } else {
        RgbaImage::from_raw(w, h, layer.to_vec()).ok_or_else(invalid)?
    };
    if matches!(format, 87 | 91) {
        for p in image.pixels_mut() {
            p.0.swap(0, 2);
        }
    }
    Ok(image)
}

fn decode(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let image = portrait(bytes)?;
    let (w, h) = image.dimensions();
    let top = image
        .rows()
        .position(|mut row| row.any(|p| p[3] != 0))
        .ok_or_else(|| io::Error::other(tr("Empty Team portrait", "Retrato de Team vacío")))?
        as u32;
    let side = (w * 320 / 464).max(1).min(h - top);
    let crop = imageops::crop_imm(&image, (w - side) / 2, top, side, side);
    let mut tile = RgbaImage::from_pixel(side, side, Rgba([20, 23, 30, 255]));
    imageops::overlay(&mut tile, &*crop, 0, 0);
    let mut output = Cursor::new(Vec::new());
    imageops::resize(&tile, 160, 160, imageops::FilterType::Triangle)
        .write_to(&mut output, image::ImageFormat::Png)
        .map_err(io::Error::other)?;
    Ok(output.into_inner())
}
