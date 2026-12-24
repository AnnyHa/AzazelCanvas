//! Team 2D P01 only. No profile, file writes, input generation or game transport.
use super::{cover, pin, safe_read, validate};
use crate::i18n::text as tr;
use image::RgbaImage;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io,
    path::{Path, PathBuf},
};

pub const NAMES: [&str; 2] = ["Shorekeeper", "Lucy"];
pub const SOURCES: [&str; 4] = ["auto", "shorekeeper", "lucy", "grid"];
pub const MODES: [&str; 3] = ["mod", "original", "split"];
pub const STEPS: [i32; 4] = [4, 4, 5, 5];
pub const MIN: [i32; 4] = [-96, -96, 50, 0];
pub const MAX: [i32; 4] = [96, 96, 150, 100];
pub const KEYS: [&str; 4] = ["F7", "F8", "F9", "F11"];
const BASE: [&str; 2] = [
    "8FCF3ACCA4348D396CF31D656AA240D9F1A4532BA8B86B5433F945E86DCBA72B",
    "8B56A51CB557B55C774C8C6A1B552870FAFB101BD25175A7A73EFF0B054FBE0A",
];
const LAB: [&str; 2] = [
    "B4DAC669E5C0D8CD945C743E5EC081CD9621D83603EA4987271A013A39D33301",
    "C0C45417BE99C5C880FAC1DBE6A17DEB1999556FB62311983CBCFBC051550CE5",
];
const ADAPTIVE: [&str; 2] = [
    "3710494B62F8DF84D7B28406809F06A43F892E229E50295193C07D4E93630E71",
    "DBD3DA8494EF2BF513F8ABC631E201CE92E433FC1B6EDB8D7F14D56132A444DE",
];
const HOVER: [&str; 2] = [
    ADAPTIVE[0],
    "99DF294B8BDD3F4E65C15D34AE6B5EE5942EB2078549C4B96BE4B05C3A1004E9",
];
const ISOLATED: [&str; 2] = [
    ADAPTIVE[0],
    "C58AFCC549FEA6CC5F64FF372E007C654A5CFECE5F17AE5CC451951C963B0B09",
];

pub fn hover_warning() -> &'static str {
    tr(
        "Team Lab v2.1 was superseded: hovering over Rebecca can show Lucy's portrait.",
        "Team Lab v2.1 se retiró porque al pasar el cursor sobre Rebecca puede aparecer el retrato de Lucy.",
    )
}

fn identify(hashes: [&str; 2]) -> io::Result<&'static str> {
    match hashes {
        BASE => Ok("teamcards-v1"),
        LAB => Ok("team-lab-v1"),
        ADAPTIVE => Ok("team-lab-v2"),
        HOVER => Ok("team-lab-v2.1"),
        ISOLATED => Ok("team-lab-v2.2"),
        _ => Err(io::Error::other(tr(
            "Unrecognized TeamCards pair. Do not use shortcuts.",
            "Par TeamCards desconocido. No uses los atajos.",
        ))),
    }
}
const PORTRAITS: [(&str, &str); 2] = [
    (
        r"Azazel-Shorekeeper\Modules\Azazel-P01-Shorekeeper\P01.dds",
        "EB94D48BE44C9852220257B41AF4836FE8A62DC50CF7FA1DB78D15A3A53C306F",
    ),
    (
        r"Azazel-Lucy\P01.dds",
        "6BFFBF8101D6819E9FDC0402F968A43220442BF47D9CE83D3ADEC73E59734A08",
    ),
];
pub const ART_WIDTH: f32 = 729. * 464. / 920.;
pub const ART_HEIGHT: f32 = 729.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub values: [i32; 4],
    pub source: usize,
}
impl Default for Card {
    fn default() -> Self {
        Self {
            values: [0, 0, 100, 100],
            source: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub cards: [Card; 2],
    pub edit: usize,
    pub mode: usize,
    pub diagnostics: bool,
}

pub struct Request {
    pub root: Option<PathBuf>,
    pub settings: Settings,
    pub spanish: bool,
    pub viewport: Option<Viewport>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
}

impl Viewport {
    fn parse(value: &str) -> Option<Self> {
        let (w, h) = value.split_once(['x', 'X'])?;
        if !w.bytes().chain(h.bytes()).all(|b| b.is_ascii_digit()) {
            return None;
        }
        let width = w.parse::<u32>().ok()?;
        let height = h.parse::<u32>().ok()?;
        let (w, h) = (u64::from(width), u64::from(height));
        (w >= 960 && h >= 540 && 2 * w >= h && w <= h * 4).then_some(Self { width, height })
    }

    fn scale(self) -> f64 {
        (f64::from(self.width) / 1920.).min(f64::from(self.height) / 1080.)
    }

    pub fn geometry(self, card: Card) -> ([[f64; 2]; 3], [f64; 2]) {
        let [x, y, zoom, _] = card.values;
        let scale = self.scale();
        let centers = [491, 1056, 1621].map(|cx| {
            [
                f64::from(self.width) / 2. + f64::from(cx + x - 960) * scale,
                f64::from(self.height) / 2. + (515.5 + f64::from(y) - 540.) * scale,
            ]
        });
        let height = f64::from(ART_HEIGHT) * scale * f64::from(zoom) / 100.;
        (centers, [height * 464. / 920., height])
    }

    pub fn requires_v2(self) -> bool {
        (self.width, self.height) != (1920, 1080)
    }
}

pub fn help(es: bool) -> Value {
    json!({
        "usage":"azazel dev help | status --mods <path> | preview [--mods <path>] [--viewport WIDTHxHEIGHT] [--shorekeeper X,Y,SCALE,OPACITY,SOURCE] [--lucy X,Y,SCALE,OPACITY,SOURCE] [--mode mod|original|split] [--edit shorekeeper|lucy] [--diagnostics] [--es]",
        "gui":"AzazelCanvas.exe --dev --mods <path> [same preview options]",
        "scope":"Team 2D P01", "reference_resolution":[1920,1080],"sources":SOURCES, "modes":MODES,
        "axes":["x","y","scale_percent","opacity_percent"],"min":MIN,"max":MAX,"step":STEPS,
        "keys":{"Ctrl+Backspace":"reset","Ctrl+F1":"edit","Ctrl+F2":"mode","Ctrl+F3":"diagnostics","Ctrl+F4":"source","increase":"Ctrl","decrease":"Shift","axes":KEYS},
        "instructions":instructions(es),"writes":false,"sends_input":false,"acknowledged":null,
        "diagnostic_legend":legend(es),"viewport_source":"user","game_verified":false
    })
}

pub fn legend(es: bool) -> &'static str {
    if es {
        "Ctrl+F3 fija la barra. Testigos: emblema, nombre, brillo, contraste e identidad. En v2, si emblema y nombre son concluyentes, brillo y contraste solo informan. Amarillo: en edición; blanco: otro personaje; oscuro: sin identificar. Solo se observan en el juego."
    } else {
        "Ctrl+F3 pins the bar. Indicators: emblem, label, highlight, contrast, identity. In v2, highlight and contrast are informational when emblem and label are conclusive. Yellow: editing; white: another character; dark: unidentified. Visible only in the game."
    }
}

pub fn instructions(es: bool) -> &'static str {
    if es {
        "Referencia: 1920 × 1080. V1 exige esa resolución. V2 requiere Team 2D en inglés, al menos 960 × 540 y relación de 1:2 a 4:1. No se ha verificado todo el rango. Solo con el módulo cargado: usa Ctrl o Mayús por separado, sin Alt. Reiniciar borra ambos ajustes. Canvas no envía teclas ni recibe confirmación."
    } else {
        "Reference: 1920 × 1080. V1 requires that resolution. V2 targets English Team 2D, at least 960 × 540 and ratios from 1:2 to 4:1. The full range is unverified. Only with the module loaded: use Ctrl or Shift separately, without Alt. Reset clears both cards. Canvas sends no keys and receives no confirmation."
    }
}

pub fn parse(args: &[String]) -> Result<Request, String> {
    let spanish = args.iter().any(|s| s == "--es");
    crate::i18n::set_spanish(spanish);
    let invalid = || {
        tr(
            "Invalid Team Lab option or step. See azazel dev help.",
            "Opción o paso de Team Lab no válido. Consulta azazel dev help --es.",
        )
        .to_owned()
    };
    let mut root = None;
    let mut viewport = None;
    let mut settings = Settings::default();
    let mut seen = std::collections::BTreeSet::new();
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        if !seen.insert(flag) {
            return Err(invalid());
        }
        if flag == "--es" {
            continue;
        }
        if flag == "--diagnostics" {
            settings.diagnostics = true;
            continue;
        }
        let value = args.next().ok_or_else(invalid)?;
        match flag.as_str() {
            "--mods" => root = Some(PathBuf::from(value)),
            "--viewport" => {
                viewport = Some(Viewport::parse(value).ok_or_else(|| {
                    tr(
                        "Expected WIDTHxHEIGHT, at least 960 × 540 and aspect ratio 1:2 to 4:1.",
                        "Usa ANCHOxALTO, mínimo 960 × 540 y relación de 1:2 a 4:1.",
                    )
                    .to_owned()
                })?)
            }
            "--mode" => {
                settings.mode = MODES.iter().position(|s| s == value).ok_or_else(invalid)?
            }
            "--edit" => {
                settings.edit = NAMES
                    .iter()
                    .position(|s| s.eq_ignore_ascii_case(value))
                    .ok_or_else(invalid)?
            }
            "--shorekeeper" | "--lucy" => {
                let card = &mut settings.cards[usize::from(flag == "--lucy")];
                let mut parts = value.split(',');
                for i in 0..4 {
                    let v = parts
                        .next()
                        .ok_or_else(invalid)?
                        .parse::<i32>()
                        .map_err(|_| invalid())?;
                    if !(MIN[i]..=MAX[i]).contains(&v) || v % STEPS[i] != 0 {
                        return Err(invalid());
                    }
                    card.values[i] = v;
                }
                let source = parts.next().ok_or_else(invalid)?;
                card.source = SOURCES
                    .iter()
                    .position(|&s| s == source)
                    .ok_or_else(invalid)?;
                if parts.next().is_some() {
                    return Err(invalid());
                }
            }
            _ => return Err(invalid()),
        }
    }
    Ok(Request {
        root,
        settings,
        spanish,
        viewport,
    })
}

impl Settings {
    pub fn sequence(self) -> Vec<(String, u32)> {
        let mut result = vec![("Ctrl+Backspace".into(), 1)];
        let mut add = |key: &str, count: u32| {
            if count > 0 {
                result.push((key.to_owned(), count));
            }
        };
        add("Ctrl+F2", self.mode as u32);
        add("Ctrl+F3", self.diagnostics as u32);
        let mut selected = 0;
        for (index, card) in self.cards.iter().enumerate() {
            if *card == Card::default() {
                continue;
            }
            if selected != index {
                add("Ctrl+F1", 1);
                selected = index;
            }
            add("Ctrl+F4", card.source as u32);
            for i in 0..4 {
                let steps = (card.values[i] - Card::default().values[i]) / STEPS[i];
                let modifier = if steps < 0 { "Shift" } else { "Ctrl" };
                add(&format!("{modifier}+{}", KEYS[i]), steps.unsigned_abs());
            }
        }
        if selected != self.edit {
            add("Ctrl+F1", 1);
        }
        result
    }

    pub fn options(self, viewport: Option<Viewport>) -> String {
        let mut result = format!(
            "--edit {} --mode {}",
            NAMES[self.edit].to_lowercase(),
            MODES[self.mode]
        );
        if self.diagnostics {
            result.push_str(" --diagnostics");
        }
        if let Some(v) = viewport {
            result.push_str(&format!(" --viewport {}x{}", v.width, v.height));
        }
        for (name, card) in NAMES.into_iter().zip(self.cards) {
            let [x, y, scale, opacity] = card.values;
            result.push_str(&format!(
                " --{} {x},{y},{scale},{opacity},{}",
                name.to_lowercase(),
                SOURCES[card.source]
            ));
        }
        result
    }

    pub fn document(self, es: bool, viewport: Option<Viewport>) -> Value {
        let mut cards = json!({});
        for (name, card) in NAMES.into_iter().zip(self.cards) {
            let [x, y, scale, opacity] = card.values;
            let k = scale as f32 / 100.;
            cards[name.to_lowercase()] = json!({"x":x,"y":y,"scale_percent":scale,"opacity_percent":opacity,
                "source":SOURCES[card.source],"art_size":[ART_WIDTH*k,ART_HEIGHT*k],
                "possible_centers":([491,1056,1621].map(|center| (center+x,515.5+y as f32)))});
            if let Some(v) = viewport {
                let (centers, size) = v.geometry(card);
                cards[name.to_lowercase()]["physical"] = json!({"possible_centers":centers,"art_size":size,
                        "offset":[f64::from(x)*v.scale(), f64::from(y)*v.scale()]});
            }
        }
        json!({"scope":"Team 2D P01","resolution":[1920,1080],"mode":MODES[self.mode],
            "edit":NAMES[self.edit].to_lowercase(),"diagnostics":self.diagnostics,"cards":cards,
            "manual_from_reset":self.sequence().into_iter().map(|(keys,presses)|json!({"keys":keys,"presses":presses})).collect::<Vec<_>>(),
            "viewport":viewport.map(|v|[v.width,v.height]),"viewport_source":viewport.map(|_|"user"),
            "viewport_scale":viewport.map(Viewport::scale),
            "options":self.options(viewport),"instructions":instructions(es),"written":false,"sent":false,"acknowledged":null,
            "game_verified":false,"original_frame_available":false})
    }
}

pub struct Assets {
    pub portraits: [RgbaImage; 2],
    pub module: &'static str,
    pub hashes: [String; 2],
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Assets {
    // The checkerboard represents unavailable game pixels, not a captured frame.
    pub fn render_card(&self, settings: Settings, owner: usize) -> RgbaImage {
        let card = settings.cards[owner];
        let [dx, dy, zoom, opacity] = card.values;
        let scale = zoom as f32 / 100.;
        let source = match card.source {
            1 => 0,
            2 => 1,
            _ => owner,
        };
        let tint = if owner == 0 {
            [0.20, 0.42, 0.59]
        } else {
            [0.38, 0.29, 0.50]
        };
        RgbaImage::from_fn(354, 660, |i, j| {
            let x = i as f32 + 0.5 - 177.;
            let y = j as f32 + 0.5;
            let edge = x.hypot((y - 176.25).min(0.));
            if edge >= 176.25 || y >= 659. {
                return image::Rgba([0; 4]);
            }
            let checker = if (i / 16 + j / 16) % 2 == 0 {
                [31., 43., 56.]
            } else {
                [39., 53., 67.]
            };
            let ax = (x - dx as f32) / scale;
            let ay = (y - 364.5 - dy as f32) / scale;
            let u = ax / ART_WIDTH + 0.5;
            let v = ay / ART_HEIGHT + 0.5;
            let mut art = [0.; 4];
            if (0.0..=1.).contains(&u) && (0.0..=1.).contains(&v) {
                if card.source == 3 {
                    let line = |v: f32| ((v + 16.).rem_euclid(32.) - 16.).abs() < 1.;
                    art = if ax.abs() < 1.5 || ay.abs() < 1.5 {
                        [255., 204., 69., 255.]
                    } else if line(ax) || line(ay) {
                        [74., 194., 207., 255.]
                    } else {
                        [17., 36., 51., 255.]
                    };
                } else {
                    let sample = &self.portraits[source];
                    let sx = (u * 464. - 0.5).clamp(0., 463.);
                    let sy = (v * 920. - 0.5).clamp(0., 919.);
                    if let Some(pixel) = image::imageops::interpolate_bilinear(sample, sx, sy) {
                        art = pixel.0.map(f32::from);
                    }
                }
            }
            let fade = (1. - smooth(489., 676.5, y)) * art[3] / 255.;
            let mut alpha = (1. - smooth(174.75, 176.25, edge))
                * (1. - smooth(619., 659., y))
                * smooth(15., 17., (x - 133.).hypot(y - 585.))
                * opacity as f32
                / 100.;
            if (y - 610.).abs() < 0.85 {
                alpha *= 0.56;
            }
            if settings.mode == 1 || (settings.mode == 2 && x < 0.) {
                alpha = 0.;
            }
            let gradient = smooth(170., 694., y);
            let glow = 0.36 * (1. - (x + 48.).hypot(y - 205.) / 280.).max(0.);
            let mut pixel = [255u8; 4];
            for c in 0..3 {
                let back = 255.
                    * ([0.065, 0.10, 0.14][c] * (1. - gradient)
                        + [0.29, 0.39, 0.47][c] * gradient
                        + tint[c] * glow);
                let color = back + (art[c] - back) * fade;
                pixel[c] = (checker[c] + (color - checker[c]) * alpha).round() as u8;
            }
            if settings.mode == 2 && (0.0..2.).contains(&x) {
                pixel = [215, 215, 215, 255];
            }
            image::Rgba(pixel)
        })
    }
}

pub fn load(root: &Path) -> io::Result<Assets> {
    let _guard = validate(root).map_err(io::Error::other)?;
    let read = |index: usize| -> io::Result<RgbaImage> {
        let (relative, expected) = PORTRAITS[index];
        let path = root.join(relative);
        let _pin = pin(path.parent().unwrap())?;
        let bytes = safe_read(&path, 148 + 464 * 920 * 2)?;
        crate::terminal::verify_portrait(&bytes, 2)?;
        if format!("{:X}", Sha256::digest(&bytes)) != expected {
            return Err(io::Error::other(format!(
                "{}: {}",
                NAMES[index],
                tr("P01 hash mismatch", "La huella de P01 no coincide")
            )));
        }
        cover::portrait(&bytes)
    };
    let dir = root.join("UI-TeamCards-4.0");
    let _pin = pin(&dir)?;
    let digest = |name: &str| -> io::Result<String> {
        Ok(format!(
            "{:X}",
            Sha256::digest(safe_read(&dir.join(name), 512 * 1024)?)
        ))
    };
    let hashes = [digest("TeamCards.ini")?, digest("TeamCards.hlsl")?];
    let module = identify(hashes.each_ref().map(String::as_str))?;
    Ok(Assets {
        portraits: [read(0)?, read(1)?],
        module,
        hashes,
    })
}

pub fn cli(args: &[String]) -> Result<Value, String> {
    let es = args.iter().any(|s| s == "--es");
    let Some((command, args)) = args.split_first() else {
        return Ok(help(es));
    };
    if matches!(command.as_str(), "help" | "--help") && (args.is_empty() || args == ["--es"]) {
        return Ok(help(es));
    }
    let request = parse(args)?;
    if !matches!(command.as_str(), "preview" | "status")
        || (command == "status"
            && (request.root.is_none()
                || args
                    .iter()
                    .any(|a| a.starts_with("--") && !matches!(a.as_str(), "--mods" | "--es"))))
    {
        return Err(tr("Use azazel dev help", "Consulta azazel dev help --es").into());
    }
    let mut doc = if command == "status" {
        json!({"scope":"Team 2D P01","resolution":[1920,1080],"written":false,"sent":false,
            "game_verified":false,"acknowledged":null,"runtime_settings":null})
    } else {
        request.settings.document(es, request.viewport)
    };
    if request.settings.diagnostics {
        doc["diagnostic_legend"] = legend(es).into();
    }
    doc["module_on_disk"] = Value::Null;
    doc["reference_resolution"] = json!([1920, 1080]);
    doc["runtime_resolution"] = Value::Null;
    doc["lab_on_disk"] = Value::Null;
    if let Some(root) = request.root {
        let assets = load(&root).map_err(|e| e.to_string())?;
        doc["module_on_disk"] = assets.module.into();
        doc["lab_on_disk"] = matches!(
            assets.module,
            "team-lab-v1" | "team-lab-v2" | "team-lab-v2.1" | "team-lab-v2.2"
        )
        .into();
        doc["module_loaded_in_game"] = Value::Null;
        if assets.module == "team-lab-v2.1" {
            doc["notice"] = hover_warning().into();
            doc["superseded_by"] = "team-lab-v2.2".into();
        } else if assets.module == "team-lab-v1" && request.viewport.is_some_and(Viewport::requires_v2) {
            doc["notice"] = tr(
                "Projection only. The installed v1 module requires 1920 × 1080.",
                "Solo proyección. El módulo v1 instalado requiere 1920 × 1080.",
            )
            .into();
        } else if assets.module == "teamcards-v1" {
            doc["notice"] = tr(
                "Base module only. Team Lab shortcuts are unavailable.",
                "Solo está el módulo base. Los atajos de Team Lab no están disponibles.",
            )
            .into();
        }
        doc["teamcards_sha256"] = json!(assets.hashes);
        doc["p01_sha256"] = json!(PORTRAITS.map(|(_, hash)| hash));
        if command == "preview" {
            for (index, name) in NAMES.iter().enumerate() {
                let card = assets.render_card(request.settings, index);
                let small = image::imageops::thumbnail(&card, 32, 28);
                let rows = small
                    .rows()
                    .map(|row| {
                        row.map(|p| {
                            if p[3] == 0 {
                                return ' ';
                            }
                            let l = (p[0] as usize * 3 + p[1] as usize * 6 + p[2] as usize) / 10;
                            b" .:-=+*#%@"[l * 9 / 255] as char
                        })
                        .collect::<String>()
                    })
                    .collect::<Vec<_>>();
                doc["cards"][name.to_lowercase()]["preview_ascii"] = json!(rows);
            }
        }
    }
    doc["operation"] = command.clone().into();
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn module_files_cannot_cross_revisions() {
        for ini in [BASE, LAB, ADAPTIVE] {
            for shader in [BASE, LAB, ADAPTIVE, HOVER, ISOLATED] {
                assert_eq!(identify([ini[0], shader[1]]).is_ok(), ini[0] == shader[0]);
            }
        }
        assert_eq!(identify(HOVER).unwrap(), "team-lab-v2.1");
        assert_eq!(identify(ISOLATED).unwrap(), "team-lab-v2.2");
        assert_eq!(identify(ADAPTIVE).unwrap(), "team-lab-v2");
        assert!(identify([ADAPTIVE[0], "unknown"]).is_err());
    }
    #[test]
    fn viewport_preserves_reference_geometry_and_centers_both_axes() {
        let settings = parse(&["--lucy".into(), "8,-4,105,90,grid".into()])
            .unwrap()
            .settings;
        let viewport = Viewport::parse("5120x1417").unwrap();
        let projected = settings.document(false, Some(viewport));
        let reference = settings.document(false, None);
        for field in ["possible_centers", "art_size"] {
            assert_eq!(
                projected["cards"]["lucy"][field],
                reference["cards"]["lucy"][field]
            );
        }
        let (centers, size) = viewport.geometry(settings.cards[1]);
        let k = 1417. / 1080.;
        assert!((centers[1][0] - (2560. + 104. * k)).abs() < 1e-8);
        assert!((centers[1][1] - 511.5 * k).abs() < 1e-8);
        assert!((size[1] - 729. * 1.05 * k).abs() < 1e-8);
        let narrow = Viewport::parse("1104x1218").unwrap();
        let (centers, size) = narrow.geometry(settings.cards[1]);
        assert!((centers[1][0] - 611.8).abs() < 1e-8);
        assert!((centers[1][1] - 592.6125).abs() < 1e-8);
        assert!((size[1] - 729. * 1.05 * 0.575).abs() < 1e-8);
        assert_eq!(
            projected["manual_from_reset"],
            reference["manual_from_reset"]
        );
        let args = settings
            .options(Some(viewport))
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let roundtrip = parse(&args).unwrap();
        assert_eq!(roundtrip.viewport, Some(viewport));
        assert_eq!(roundtrip.settings, settings);
    }

    #[test]
    fn viewport_bounds_are_inclusive_and_reject_malformed_input() {
        for text in [
            "960x540",
            "960x1920",
            "2160x540",
            "1104x1218",
            "1280x720",
            "2880x720",
            "1920x1080",
            "5120X1417",
        ] {
            assert!(Viewport::parse(text).is_some());
        }
        for text in [
            "959x720",
            "960x1921",
            "960x539",
            "2881x720",
            "2161x540",
            "0x0",
            "1x",
            "-1x720",
            "5120x1417x2",
            "4294967296x1080",
        ] {
            assert!(Viewport::parse(text).is_none());
        }
    }
    #[test]
    fn steps_follow_identity_and_return_to_selected_card() {
        let args = [
            "--shorekeeper",
            "-8,4,95,100,auto",
            "--lucy",
            "0,0,100,80,grid",
            "--mode",
            "split",
            "--diagnostics",
        ]
        .map(str::to_owned);
        let state = parse(&args).unwrap().settings;
        assert_eq!(
            state.sequence(),
            [
                ("Ctrl+Backspace", 1),
                ("Ctrl+F2", 2),
                ("Ctrl+F3", 1),
                ("Shift+F7", 2),
                ("Ctrl+F8", 1),
                ("Shift+F9", 1),
                ("Ctrl+F1", 1),
                ("Ctrl+F4", 3),
                ("Shift+F11", 4),
                ("Ctrl+F1", 1)
            ]
            .map(|(key, n)| (key.to_owned(), n))
        );
        let copied = state
            .options(None)
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        assert_eq!(parse(&copied).unwrap().settings, state);
    }
    #[test]
    fn rejects_settings_that_cannot_be_reached_by_the_manual_keys() {
        for value in [
            "-97,0,100,100,auto",
            "2,0,100,100,auto",
            "0,0,102,95,auto",
            "0,0,100,105,grid",
            "0,0,100,100,other",
        ] {
            assert!(parse(&["--lucy".into(), value.into()]).is_err());
        }
    }
}
