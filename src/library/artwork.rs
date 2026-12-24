use super::*;
use crate::adaptive::{Scene, preview};
use image::{Pixel, Rgba, RgbaImage};
use std::io::Read;

impl Pack {
    fn panel_anchor(&self, key: &str) -> Option<u32> {
        match &self.core {
            Some(core) => core.anchors.get(key).copied(),
            None => anchor(key, self.id == "azazel.lucy" && self.version == "1.0"),
        }
    }

    pub fn read_preview(&self, key: &str) -> io::Result<Scene> {
        let bytes = self.texture_bytes(key)?;
        decode(key, self.panel_anchor(key), bytes)
    }

    pub fn preview_layers(
        &self,
        key: &str,
    ) -> io::Result<(RgbaImage, Option<RgbaImage>, Option<u32>)> {
        if let Some(core) = &self.core {
            if !self.available(key) || !SCENES.iter().any(|s| s.0 == key) {
                return Err(invalid());
            }
            let mut file = core.open_asset(&self.folder, key)?;
            let (w, h, layers) = check_header(key, &mut file)?;
            let bottom = self.panel_anchor(key);
            let factor = if bottom.is_some() { w / 512 } else { w / 1280 };
            let base = reduce_layer(&mut file, w, h, factor, false)?;
            let subject = (layers == 2 && key != "E01")
                .then(|| reduce_layer(&mut file, w, h, factor, true)).transpose()?;
            return Ok((base, subject, bottom));
        }
        #[cfg(feature = "connected")]
        let mut bytes =
            if key == "GB" && self.id == "azazel.lucy" && !self.destinations.contains_key(key) {
                let _pin = pin(&self.folder)?;
                if !pair::lucy_guide_preview(self)? {
                    return Err(invalid());
                }
                safe_read(&self.folder.join("GB.dds"), 132_710_548)?
            } else {
                self.texture_bytes(key)?
            };
        #[cfg(not(feature = "connected"))]
        let mut bytes = self.texture_bytes(key)?;
        let (w, h, layers) = layout(key, &bytes)?;
        let size = (w * h * 4) as usize;
        let (base, subject) = bytes[148..].split_at_mut(size);
        for pixel in base.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        let fg = if layers == 2 && key != "E01" {
            let mut fg = RgbaImage::new(w / 2, h);
            for (y, row) in subject.chunks_exact((w * 4) as usize).enumerate() {
                let center = &row[w as usize..3 * w as usize];
                for (x, src) in center.chunks_exact(4).enumerate() {
                    let alpha = src[3];
                    if alpha == 0 {
                        continue;
                    }
                    let mut color = Rgba([src[2], src[1], src[0], alpha]);
                    if alpha != 255 {
                        for c in &mut color.0[..3] {
                            *c = unpremultiply(*c, alpha);
                        }
                    }
                    fg.put_pixel(x as u32, y as u32, color);
                }
            }
            Some(image::imageops::thumbnail(&fg, 640, 360))
        } else {
            None
        };
        bytes.copy_within(148..148 + size, 0);
        bytes.truncate(size);
        let base = RgbaImage::from_raw(w, h, bytes).ok_or_else(invalid)?;
        let bottom = self.panel_anchor(key);
        let (width, height) = if bottom.is_some() {
            (512, 944)
        } else {
            (1280, 360)
        };
        Ok((image::imageops::thumbnail(&base, width, height), fg, bottom))
    }

    fn texture_bytes(&self, key: &str) -> io::Result<Vec<u8>> {
        if !self.available(key) || !SCENES.iter().any(|s| s.0 == key) {
            return Err(io::Error::other(tr(
                "Unavailable screen",
                "Pantalla no disponible",
            )));
        }
        if let Some(core) = &self.core {
            return core.asset(&self.folder, key, 148 + 7680 * 2160 * 8);
        }
        let _guard = pin(&self.folder)?;
        let mut expected = self.clone();
        expected.cover = None;
        let (current, path) = if self.legacy && self.id == LEGACY {
            let root = self.folder.parent().ok_or_else(invalid)?;
            (
                legacy(root)?,
                self.module_root(root).join(deployment::texture(key)),
            )
        } else {
            (
                independent(&self.folder)?,
                self.folder.join(format!("{key}.dds")),
            )
        };
        if current != Some(expected) {
            return Err(io::Error::other(tr(
                "Collection changed. Refresh Library.",
                "La colección cambió. Actualiza la Biblioteca.",
            )));
        }
        let _parent = pin(path.parent().ok_or_else(invalid)?)?;
        safe_read(&path, 148 + 7680 * 2160 * 8)
    }
}

fn invalid() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, tr("Unsupported DDS layout", "Formato DDS incompatible"))
}

// Every supported Core layout has an integral reduction factor. Hold one output
// row's worth of input, not both UHD slices and a second full-size subject.
fn reduce_layer(reader: &mut impl Read, w: u32, h: u32, factor: u32, subject: bool) -> io::Result<RgbaImage> {
    let span = if subject { w / 2 } else { w };
    let left = ((w - span) * 2) as usize;
    let mut output = RgbaImage::new(span / factor, h / factor);
    let mut strip = vec![0; (factor * w * 4) as usize];
    let mut sums = vec![[0u32; 4]; output.width() as usize];
    let area = factor * factor;
    // The same alpha/channel pairs recur along the subject edges of every slide.
    static STRAIGHT: std::sync::LazyLock<Box<[[u8; 256]]>> = std::sync::LazyLock::new(|| {
        (0..=255u8).map(|a| std::array::from_fn(|c| match a {
            0 => 0,
            255 => c as u8,
            _ => unpremultiply(c as u8, a),
        })).collect()
    });
    let straight = subject.then(|| &**STRAIGHT);
    for row in output.rows_mut() {
        reader.read_exact(&mut strip)?;
        sums.fill([0; 4]);
        for line in strip.chunks_exact(w as usize * 4) {
            let pixels = &line[left..left + span as usize * 4];
            for (sum, group) in sums.iter_mut().zip(pixels.chunks_exact(factor as usize * 4)) {
                for &[b, g, r, a] in group.as_chunks::<4>().0 {
                    let mut rgb = [r, g, b];
                    if subject && a == 0 { continue; }
                    if a != 255 && let Some(table) = straight {
                        rgb = rgb.map(|c| table[a as usize][c as usize]);
                    }
                    for i in 0..3 { sum[i] += rgb[i] as u32; }
                    sum[3] += a as u32;
                }
            }
        }
        for (pixel, sum) in row.zip(&sums) {
            *pixel = Rgba(sum.map(|c| ((c + area / 2) / area) as u8));
        }
    }
    Ok(output)
}

pub(super) fn check_header(key: &str, file: &mut fs::File) -> io::Result<(u32, u32, u32)> {
    let mut header = [0; 148];
    file.read_exact(&mut header)?;
    validate_layout(key, &header, file.metadata()?.len())
}

pub(super) fn anchor(key: &str, lucy: bool) -> Option<u32> {
    deployment::panel(key).map(|(_, bottom)| if lucy { 3776 } else { bottom })
}

pub(super) fn layout(key: &str, bytes: &[u8]) -> io::Result<(u32, u32, u32)> {
    validate_layout(key, bytes, bytes.len() as u64)
}

fn validate_layout(key: &str, bytes: &[u8], len: u64) -> io::Result<(u32, u32, u32)> {
    if bytes.len() < 148 || &bytes[..4] != b"DDS " || &bytes[84..88] != b"DX10" {
        return Err(invalid());
    }
    let field = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    let (w, h, layers) = (field(16), field(12), field(140));
    let valid = if crate::adaptive::is_panel(key) {
        layers == 1 && ((w, h) == (2048, 3776) || (key == "C3a" && (w, h) == (1024, 1888)))
    } else {
        layers == 2 && matches!((w, h), (3840, 1080) | (7680, 2160))
    };
    if !valid
        || field(4) != 124
        || field(76) != 32
        || field(28) != 1
        || field(128) != 91
        || field(132) != 3
        || field(136) != 0
    {
        return Err(invalid());
    }
    let expected = 148 + u64::from(w * h * layers * 4);
    if len < expected {
        return Err(io::Error::new(ErrorKind::UnexpectedEof, crate::ui_format!(
            "Incomplete DDS: {len} of {expected} bytes",
            "DDS incompleto: {len} de {expected} bytes"
        )));
    }
    if len != expected {
        return Err(invalid());
    }
    Ok((w, h, layers))
}

fn decode(key: &str, anchor: Option<u32>, mut bytes: Vec<u8>) -> io::Result<Scene> {
    let (w, h, layers) = layout(key, &bytes)?;
    let size = (w * h * 4) as usize;
    let (base, subject) = bytes[148..].split_at_mut(size);
    for pixel in base.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    if layers == 2 && key != "E01" {
        let stride = w as usize * 4;
        for (bg, fg) in base
            .chunks_exact_mut(stride)
            .zip(subject.chunks_exact(stride))
        {
            let center = stride / 4..3 * stride / 4;
            for (dst, src) in bg[center.clone()]
                .chunks_exact_mut(4)
                .zip(fg[center].chunks_exact(4))
            {
                let mut color = Rgba([src[2], src[1], src[0], src[3]]);
                match src[3] {
                    0 => continue,
                    255 => dst.copy_from_slice(&color.0),
                    alpha => {
                        for c in &mut color.0[..3] {
                            *c = unpremultiply(*c, alpha);
                        }
                        Rgba::from_slice_mut(dst).blend(&color);
                    }
                }
            }
        }
    }
    bytes.copy_within(148..148 + size, 0);
    bytes.truncate(size);
    let image = RgbaImage::from_raw(w, h, bytes).ok_or_else(invalid)?;
    let (width, height) = if anchor.is_some() {
        (512, 944)
    } else {
        (1280, 360)
    };
    Ok(Scene {
        anchor,
        preview: Some(preview(&image, width, height)?),
        status: "Ready".into(),
        detail: format!("{key}.dds · {w} × {h}"),
    })
}

// The subject was premultiplied in linear light before sRGB encoding.
fn unpremultiply(channel: u8, alpha: u8) -> u8 {
    let s = channel as f32 / 255.;
    let linear = if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    };
    let v = linear * 255. / alpha as f32;
    let s = if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    };
    (255. * s).round_ties_even() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamed_center_uses_only_the_subject_and_rejects_a_short_row() {
        let mut row = vec![[255, 0, 0, 255]; 8];
        row[2..6].fill([0, 0, 188, 128]);
        let input = row.repeat(2);
        let bytes = input.as_flattened();
        let fg = reduce_layer(&mut &bytes[..], 8, 2, 2, true).unwrap();
        assert_eq!(fg.dimensions(), (2, 1));
        assert!(fg.pixels().all(|p| p.0 == [255, 0, 0, 128]));
        assert_eq!(reduce_layer(&mut &bytes[..63], 8, 2, 2, true).unwrap_err().kind(),
                   ErrorKind::UnexpectedEof);
    }

    #[test]
    fn panorama_uses_centered_subject_except_on_team() {
        let mut dds = crate::atlas::dx10_bytes((3840, 1080), 91, false, true, Vec::new());
        dds.resize(148 + 3840 * 1080 * 8, 0);
        let (bg, fg) = dds[148..].split_at_mut(3840 * 1080 * 4);
        for pixel in bg.chunks_exact_mut(4) {
            pixel.copy_from_slice(&[255, 0, 0, 255]);
        }
        for pixel in fg.chunks_exact_mut(4) {
            pixel.copy_from_slice(&[0, 0, 188, 128]);
        }
        for (key, bytes) in [("E01", dds.clone()), ("T01", dds)] {
            let scene = decode(key, None, bytes).unwrap();
            let image = image::load_from_memory(&scene.preview.unwrap())
                .unwrap()
                .to_rgba8();
            assert_eq!(image.dimensions(), (1280, 360));
            assert_eq!(image.get_pixel(10, 80).0, [0, 0, 255, 255]);
            let center = image.get_pixel(640, 180);
            if key == "E01" {
                assert_eq!(center.0, [0, 0, 255, 255]);
            } else {
                assert!(center[0].abs_diff(128) <= 1 && center[2].abs_diff(127) <= 1);
            }
        }
    }

    #[test]
    fn panel_layout_and_anchors_are_destination_specific() {
        for (key, bottom) in [("O1", 3776), ("W1", 3770), ("E3", 3704), ("C3a", 3776)] {
            assert_eq!(anchor(key, false), Some(bottom));
            assert_eq!(anchor(key, true), Some(3776));
        }
        let mut bytes = crate::atlas::dx10_bytes((1024, 1888), 91, false, false, Vec::new());
        bytes.resize(148 + 1024 * 1888 * 4, 0);
        assert!(decode("W1", Some(3770), bytes.clone()).is_err());
        bytes.pop();
        assert!(decode("C3a", Some(3776), bytes).is_err());
    }
}
