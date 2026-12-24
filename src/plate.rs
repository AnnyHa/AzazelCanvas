use crate::{area::Area, h02::guard_export_root};
use image::{Rgba, RgbaImage};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

#[derive(Clone, Copy)]
pub enum Reference {
    Echo,
    Weapon,
    Overview,
    Chain,
}
impl Reference {
    pub fn accent(self) -> u32 {
        let [r, g, b, _] = self.image().get_pixel(0, 0).0;
        u32::from_be_bytes([0, r, g, b])
    }
    fn image(self) -> &'static RgbaImage {
        static IMAGES: [OnceLock<RgbaImage>; 4] = [const { OnceLock::new() }; 4];
        let bytes: &[u8] = match self {
            Self::Echo => include_bytes!("..\\fixtures\\plates\\echo.png"),
            Self::Weapon => include_bytes!("..\\fixtures\\plates\\weapon.png"),
            Self::Overview => include_bytes!("..\\fixtures\\plates\\overview.png"),
            Self::Chain => include_bytes!("..\\fixtures\\plates\\chain.png"),
        };
        IMAGES[self as usize].get_or_init(|| {
            image::load_from_memory(bytes)
                .expect("built-in diagnostic plate PNG")
                .into_rgba8()
        })
    }

    /// Sample the panel in canvas pixels (not scaled coordinates of the entire screen).
    pub fn panel(self, area: Area, output: (u32, u32)) -> io::Result<RgbaImage> {
        if !area.valid() || output.0 == 0 || output.1 == 0 || output.0 > 1920 || output.1 > 1080 {
            return Err(io::Error::other(crate::i18n::text(
                "Invalid diagnostic panel dimensions",
                "Dimensiones de diagnóstico no válidas",
            )));
        }
        let (w, h) = (area.w as u32, area.h as u32);
        let reference = self.image();
        let bg = *reference.get_pixel(20, 50);
        let border = *reference.get_pixel(0, 0);
        let line = *reference.get_pixel(20, 236);
        // The label tile includes the antialiased black outline on its straight-alpha background.
        // Keep its native size and right inset unless a small area requires a smaller label.
        let (tw, th) = (160u32, 32u32);
        let k = ((w.saturating_sub(12)) as f32 / tw as f32)
            .min(h.saturating_sub(12) as f32 / th as f32)
            .min(1.);
        let (dw, dh) = ((tw as f32 * k) as u32, (th as f32 * k) as u32);
        let (lx, ly) = (w.saturating_sub(6 + dw), 5);
        let ys = [h / 4, h / 2, h * 3 / 4];
        Ok(RgbaImage::from_fn(output.0, output.1, |i, j| {
            let x = (2 * i + 1) * w / (2 * output.0);
            let y = (2 * j + 1) * h / (2 * output.1);
            if ys.iter().any(|&v| y == v || y == v + 1) {
                line
            } else if x < 5 || y < 5 || x + 5 >= w || y + 5 >= h {
                border
            } else if x >= lx && x < lx + dw && y >= ly && y < ly + dh {
                *reference.get_pixel(512 - 6 - tw + (x - lx) * tw / dw, 5 + (y - ly) * th / dh)
            } else {
                bg
            }
        }))
    }
}

pub fn export_echo(data: &Path, area: Area) -> io::Result<PathBuf> {
    let panel = Reference::Echo.panel(area, (area.w as u32, area.h as u32))?;
    let mut canvas = RgbaImage::from_pixel(1920, 1080, Rgba([0; 4]));
    image::imageops::replace(&mut canvas, &panel, i64::from(area.x), i64::from(area.y));
    let _guards = guard_export_root(data)?;
    let parent = data.join("AzazelCanvas").join("exports");
    let stage = tempfile::Builder::new()
        .prefix(".plate-")
        .tempdir_in(&parent)?;
    canvas
        .save(stage.path().join("ECO-panel-test.png"))
        .map_err(io::Error::other)?;
    let mut bgra = canvas.into_raw();
    for p in bgra.as_chunks_mut::<4>().0 {
        p.swap(0, 2)
    }
    let dds = crate::atlas::dx10_bytes((1920, 1080), 91, false, true, bgra);
    fs::write(stage.path().join("ECO-panel-test.dds"), dds)?;
    let id = stage.path().file_name().unwrap().to_string_lossy();
    let dest = parent.join(format!("Echo-test-{}", id.trim_start_matches(".plate-")));
    if dest.try_exists()? {
        return Err(io::Error::other(crate::i18n::text(
            "Diagnostic export already exists",
            "La exportación de diagnóstico ya existe",
        )));
    }
    fs::rename(stage.path(), &dest)?;
    Ok(dest)
}
