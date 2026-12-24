use azazel_canvas::atlas::{self, ALL, Selection, Settings, Surface};
use image::{Rgba, RgbaImage};
use std::{fs, path::Path, process::Command};

#[test]
fn podcast_has_its_own_variants_and_exports_the_full_frame() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("project");
    let s = Surface::Podcast;
    let old = Selection::factory(s);
    let path = t.path().join("Podcast.png");
    RgbaImage::from_fn(320, 180, |x, _| {
        Rgba(if x < 160 { [10, 20, 30, 255] } else { [40, 50, 60, 128] })
    })
    .save(&path)
    .unwrap();
    let mut p = atlas::import(&root, s, &old, &path).unwrap();
    p.settings.opacity = 50;
    atlas::save(&root, s, &old, &p).unwrap();
    assert_eq!(atlas::load(&root, s).unwrap(), p);
    assert_eq!(atlas::variants(&root, s).unwrap().len(), 1);
    assert!(atlas::variants(&root, Surface::Store).unwrap().is_empty());
    let out = atlas::export(&root, t.path(), Some((s, &p))).unwrap();
    let folder = out.join("Azazel-Atlas-P31");
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    let dds = fs::read(folder.join("P31.dds")).unwrap();
    assert_eq!(dds.len(), 148 + 1920 * 1080 * 4);
    let field = |i: usize| u32::from_le_bytes(dds[i..i + 4].try_into().unwrap());
    assert_eq!([16, 12, 28, 128, 140].map(field), [1920, 1080, 1, 91, 1]);
    for row in dds[148..].chunks_exact(1920 * 4) {
        assert_eq!(&row[..4], &[30, 20, 10, 128]);
        assert_eq!(&row[1919 * 4..], &[60, 50, 40, 64]);
    }
}

#[test]
fn store_keeps_full_preview_and_exports_only_compensated_bgra() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("project");
    let s = Surface::Store;
    let old = Selection::factory(s);
    let path = t.path().join("Store.png");
    RgbaImage::from_fn(320, 180, |x, _| {
        Rgba(if x < 160 { [10, 20, 30, 255] } else { [40, 50, 60, 128] })
    })
    .save(&path)
    .unwrap();
    let p = atlas::import(&root, s, &old, &path).unwrap();
    atlas::save(&root, s, &old, &p).unwrap();
    assert_eq!(atlas::load(&root, s).unwrap(), p);
    assert!(atlas::variants(&root, Surface::Supplies).unwrap().is_empty());
    let preview = atlas::PreviewSource::load(&root, s, &p).unwrap();
    let im = image::load_from_memory(&preview.render(s, &p).unwrap())
        .unwrap()
        .into_rgba8();
    assert_eq!(im.dimensions(), (800, 450));
    assert_eq!(im.get_pixel(0, 0).0, [10, 20, 30, 255]);
    assert_eq!(im.get_pixel(799, 449).0, [40, 50, 60, 128]);

    let out = atlas::export(&root, t.path(), Some((s, &p))).unwrap();
    let folder = out.join("Azazel-Atlas-ST01");
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    let dds = fs::read(folder.join("ST01.dds")).unwrap();
    assert_eq!(dds.len(), 148 + 1920 * 1080 * 4);
    let field = |i: usize| u32::from_le_bytes(dds[i..i + 4].try_into().unwrap());
    assert_eq!([16, 12, 28, 128, 140].map(field), [1920, 1080, 1, 91, 1]);
    for row in dds[148..].chunks_exact(1920 * 4) {
        assert!(row[..192 * 4].iter().all(|&b| b == 0));
        assert_eq!(&row[192 * 4..193 * 4], &[30, 20, 10, 255]);
        assert_eq!(&row[1727 * 4..1728 * 4], &[60, 50, 40, 128]);
        assert!(row[1728 * 4..].iter().all(|&b| b == 0));
    }
}

#[test]
fn fullscreen_switch_and_reopen_do_not_import_strip_variants() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("project");
    let s = Surface::ForteScreen;
    let saved = Selection::factory(s);
    let strip = t.path().join("Strip.png");
    RgbaImage::from_pixel(252, 76, Rgba([80u8, 120, 190, 255]))
        .save(&strip)
        .unwrap();
    let legacy = Selection::factory(Surface::Forte);
    let prior = atlas::import(&root, Surface::Forte, &legacy, &strip).unwrap();
    atlas::save(&root, Surface::Forte, &legacy, &prior).unwrap();
    assert!(atlas::import(&root, s, &saved, &strip).is_err());
    let first = atlas::import(&root, s, &saved, &png(t.path())).unwrap();
    atlas::save(&root, s, &saved, &first).unwrap();
    let path = t.path().join("Second.png");
    RgbaImage::from_pixel(320, 180, Rgba([40u8, 110, 220, 128]))
        .save(&path)
        .unwrap();
    let mut second = atlas::import(&root, s, &first, &path).unwrap();
    assert_eq!((second.settings.opacity, second.settings.top_fade), (90, 0));
    second.settings.opacity = 50;
    assert_eq!(atlas::load(&root, s).unwrap(), first);
    atlas::save(&root, s, &first, &second).unwrap();
    let reopened = atlas::load(&root, s).unwrap();
    assert_eq!(reopened, second);
    let preview = atlas::PreviewSource::load(&root, s, &reopened).unwrap();
    let im = image::load_from_memory(&preview.render(s, &reopened).unwrap())
        .unwrap()
        .into_rgba8();
    assert_eq!(im.dimensions(), (800, 450));
    for (x, y) in [(0, 0), (799, 449)] {
        assert_eq!(im.get_pixel(x, y).0, [40, 110, 220, 64]);
    }
    let variants = atlas::variants(&root, s).unwrap();
    assert_eq!(variants.len(), 2);
    assert!(!variants.iter().any(|v| v.source == prior.source));
    assert_eq!(atlas::load(&root, Surface::Forte).unwrap(), prior);
}

fn png(dir: &Path) -> std::path::PathBuf {
    let path = dir.join("Public synthetic study.png");
    RgbaImage::from_fn(160, 90, |x, y| {
        Rgba([
            if x < 80 { 205 } else { 41 },
            115,
            74,
            if y < 30 {
                0
            } else if y < 60 {
                128
            } else {
                255
            },
        ])
    })
    .save(&path)
    .unwrap();
    path
}
#[test]
fn alpha_controls_are_local_and_fit_preserves_weapon_edges() {
    let t = tempfile::tempdir().unwrap();
    let im = RgbaImage::from_pixel(644, 392, Rgba([191, 108, 53, 128]));
    let mut p = Selection::factory(Surface::Weapon);
    for (pct, alpha) in [(0, 0), (50, 64), (100, 128)] {
        p.settings.opacity = pct;
        let r = atlas::compose(Surface::Weapon, &p, &im).unwrap();
        for (x, y) in [(0, 0), (643, 391), (322, 196)] {
            assert_eq!(r.get_pixel(x, y).0, [191, 108, 53, alpha]);
        }
    }
    let old = atlas::load(t.path(), Surface::Weapon).unwrap();
    let mut imported = atlas::import(t.path(), Surface::Weapon, &old, &png(t.path())).unwrap();
    imported.settings.opacity = 55;
    atlas::save(t.path(), Surface::Weapon, &old, &imported).unwrap();
    assert_eq!(atlas::load(t.path(), Surface::Weapon).unwrap(), imported);
    for s in [Surface::Echo, Surface::Forte, Surface::Supplies] {
        assert_eq!(atlas::load(t.path(), s).unwrap(), Selection::factory(s));
    }
    let mut reset = imported.clone();
    reset.restore(Surface::Weapon);
    atlas::save(t.path(), Surface::Weapon, &imported, &reset).unwrap();
    assert_eq!(atlas::load(t.path(), Surface::Weapon).unwrap(), reset);
}
#[test]
#[ignore = "encodes Supplies with the pinned DirectXTex CPU encoder"]
fn personal_pack_exports_only_active_variants_and_preserves_library() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("project");
    let first = png(t.path());
    let alternate = t.path().join("Alternate.png");
    RgbaImage::from_pixel(160, 90, Rgba([40u8, 100, 170, 255]))
        .save(&alternate)
        .unwrap();
    let mut choices = ALL.map(Selection::factory);
    assert!(atlas::export_personal(&root, t.path(), &choices).is_err());
    for (i, s) in ALL.into_iter().enumerate() {
        atlas::import(&root, s, &choices[i], &alternate).unwrap();
        choices[i] = atlas::import(&root, s, &choices[i], &first).unwrap();
        assert_eq!(atlas::variants(&root, s).unwrap().len(), 2);
    }
    choices[2] = atlas::variants(&root, Surface::Weapon).unwrap().remove(0);
    assert_eq!(choices[2].title, "Alternate");
    choices[2].settings.opacity = 50;
    let dest = atlas::export_personal(&root, t.path(), &choices).unwrap();
    let name = "Shorekeeper-1.0";
    let pack = dest.join(name);
    let weapon = fs::read(pack.join("FIC.dds")).unwrap();
    let center = 148 + (196 * 644 + 322) * 4;
    assert_eq!(&weapon[center..center + 4], &[170, 100, 40, 128]);
    assert_eq!(
        fs::read(pack.join("azazel.pack")).unwrap(),
        b"shorekeeper\nversion=1.0\n"
    );
    let z =
        zip::ZipArchive::new(fs::File::open(dest.join(format!("{name}.zip"))).unwrap()).unwrap();
    assert_eq!(z.file_names().filter(|n| n.ends_with(".dds")).count(), 4);
    assert_eq!(z.len(), 7);
    assert_eq!(atlas::variants(&root, Surface::Weapon).unwrap().len(), 2);
}
#[test]
fn legacy_selection_keeps_its_pixels_until_a_different_image_or_explicit_restore() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("atlas-16x9/FOR");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("selection.json");
    let old = br#"{"version":1,"surface":"FOR","title":"Forte study","source":null,"settings":{"opacity":55,"zoom":125,"x":10,"y":70}}"#;
    fs::write(&file, old).unwrap();
    let legacy = atlas::load(t.path(), Surface::Forte).unwrap();
    assert_eq!(fs::read(&file).unwrap(), old);
    assert_eq!(legacy.settings.opacity, 55);
    let painted = atlas::source(t.path(), Surface::Forte, &legacy).unwrap();
    assert_eq!(painted.get_pixel(0, 0)[3], 0);
    let mut next = legacy.clone();
    next.restore(Surface::Forte);
    let raw = atlas::source(t.path(), Surface::Forte, &next).unwrap();
    assert_eq!(raw.get_pixel(0, 0)[3], 48);
    let path = png(t.path());
    let original = fs::read(&path).unwrap();
    let mut imported = atlas::import(t.path(), Surface::Forte, &legacy, &path).unwrap();
    assert_eq!(
        (
            imported.settings.opacity,
            imported.settings.top_fade,
            imported.settings.zoom
        ),
        (90, 18, 125)
    );
    imported.set_top_fade(0);
    imported.settings.opacity = 0;
    atlas::save(t.path(), Surface::Forte, &legacy, &imported).unwrap();
    let loaded = atlas::load(t.path(), Surface::Forte).unwrap();
    assert_eq!(loaded, imported);
    assert_eq!(
        atlas::import(t.path(), Surface::Forte, &loaded, &path).unwrap(),
        loaded
    );
    assert_eq!(fs::read(&path).unwrap(), original);
    assert_eq!(
        ALL.map(|s| Settings::recommended(s).opacity),
        [85, 90, 90, 80]
    );
}
#[test]
#[ignore = "uses the pinned DirectXTex CPU encoder and an independent DDS decoder"]
fn four_real_formats_alpha_and_scoped_pack() {
    let t = tempfile::tempdir().unwrap();
    let project = t.path().join("project");
    let p = png(t.path());
    let mut expected = Vec::new();
    for s in ALL {
        let mut sel = atlas::import(&project, s, &Selection::factory(s), &p).unwrap();
        sel.settings.opacity = 50;
        let out = atlas::export(&project, t.path(), Some((s, &sel))).unwrap();
        let pack = out.join(format!("Azazel-Atlas-{}", s.id()));
        let ini = fs::read_to_string(pack.join("Atlas.ini")).unwrap();
        assert_eq!(
            fs::read_dir(&pack).unwrap().count(),
            if s == Surface::Supplies { 2 } else { 3 }
        );
        assert_eq!(pack.join("azazel.pack").exists(), s != Surface::Supplies);
        assert!(ini.contains(&format!("filename = {}.dds", s.id())));
        assert!(!ini.contains("ICO") && !ini.contains("REG"));
        assert_eq!(
            ini.contains("CustomShader\\Terminal\\DrawPortrait"),
            matches!(s, Surface::ForteScreen | Surface::EchoPanel)
        );
        for other in ALL {
            if other != s {
                assert!(!ini.contains(&format!("Resource{}", other.id())));
            }
        }
        expected.push(pack.join(format!("{}.dds", s.id())));
    }
    let script = r#"
import sys,struct,io
from pathlib import Path
from PIL import Image
for n,(w,h,fmt) in enumerate([(1920,1080,99),(1920,1080,99),(644,392,91),(1920,1080,99)]):
 b=Path(sys.argv[n+1]).read_bytes()
 assert b[:4]==b'DDS ' and b[84:88]==b'DX10'
 assert struct.unpack_from('<2I',b,12)==(h,w) and struct.unpack_from('<I',b,28)[0]==1
 assert struct.unpack_from('<5I',b,128)==(fmt,3,0,2 if n in [0,1] else 1,1)
 assert len(b)==148+w*h*([2,2,4,1][n])
 im=Image.open(io.BytesIO(b)).convert('RGBA') if fmt==99 else Image.frombytes('RGBA',(w,h),b[148:],'raw','BGRA')
 assert im.getpixel((w//2,h//4))[3]<=2
 if n==0:
  assert b[148:148+w*h]==b[148+w*h:]
  alpha=im.getchannel('A')
  for box in [(0,0,160,1080),(672,0,1920,1080),(0,0,1920,112),(0,1056,1920,1080)]: assert alpha.crop(box).getextrema()==(0,0)
  for x,c in [(230,205),(600,41)]:
   r,g,bb,a=im.getpixel((x,580));assert abs(r-c)<=4 and abs(a-64)<=3
  continue
 for frac,c in [(0.4,205),(0.6,41)]:
  r,g,bb,a=im.getpixel((int(w*frac),h//2));assert abs(r-c)<=4 and abs(g-115)<=4 and abs(a-64)<=3,(n,r,g,bb,a)
 if n==3:
  for x in [0,191,1728,1919]: assert im.getpixel((x,800))[3]<=3
  for x in [192,220,1700,1727]: assert abs(im.getpixel((x,800))[3]-128)<=4
 if n==1:
  assert b[148:148+w*h]==b[148+w*h:]
  for x in [0,w-1]: assert abs(im.getpixel((x,h-2))[3]-128)<=3
"#;
    assert!(
        Command::new("python")
            .args(["-c", script])
            .args(expected)
            .status()
            .unwrap()
            .success()
    );
    // A painted source can opt out of the editor fade without changing its RGB or alpha.
    let path = t.path().join("Painted fade.png");
    RgbaImage::from_fn(756, 228, |_, y| {
        Rgba([27, 60, 220, if y < 30 { 80 } else { 200 }])
    })
    .save(&path)
    .unwrap();
    let mut sel = atlas::import(
        &project,
        Surface::Forte,
        &Selection::factory(Surface::Forte),
        &path,
    )
    .unwrap();
    let cached = atlas::PreviewSource::load(&project, Surface::Forte, &sel).unwrap();
    let out = atlas::export(&project, t.path(), Some((Surface::Forte, &sel))).unwrap();
    let masked = fs::read(out.join("Azazel-Atlas-FOR/FOR.dds")).unwrap();
    let point = |y: usize| 148 + (y * 3024 + 1512) * 4;
    assert_eq!(&masked[point(82)..point(82) + 4], &[220, 60, 27, 36]);
    let preview = image::load_from_memory(&cached.render(Surface::Forte, &sel).unwrap())
        .unwrap()
        .into_rgba8();
    assert_eq!(preview.get_pixel(400, 21).0, [27, 60, 220, 36]);
    sel.set_top_fade(0);
    for (pct, a) in [(100, 80), (50, 40)] {
        sel.settings.opacity = pct;
        let out = atlas::export(&project, t.path(), Some((Surface::Forte, &sel))).unwrap();
        let b = fs::read(out.join("Azazel-Atlas-FOR").join("FOR.dds")).unwrap();
        for y in [0, 20, 80] {
            let i = 148 + (y * 3024 + 1512) * 4;
            assert_eq!(&b[i..i + 4], &[220, 60, 27, a]);
        }
        let preview = image::load_from_memory(&cached.render(Surface::Forte, &sel).unwrap())
            .unwrap()
            .into_rgba8();
        assert_eq!(preview.width(), 800);
        assert_eq!(preview.get_pixel(400, 4).0, [27, 60, 220, a]);
    }
    let factory = atlas::export(&project, t.path(), None).unwrap();
    let pack = factory.join("Azazel-Atlas-Factory");
    assert!(!pack.join("FOR.dds").exists());
    assert!(pack.join("FOR-screen-test.dds").is_file());
    let z = zip::ZipArchive::new(fs::File::open(factory.join("Azazel-Atlas-Factory.zip")).unwrap())
        .unwrap();
    assert_eq!(z.len(), 7);
    let synthetic = t.path().join("Mods");
    fs::create_dir(&synthetic).unwrap();
    let mut z = z;
    z.extract(&synthetic).unwrap();
    let recognized = azazel_canvas::installed::scan(&synthetic).unwrap();
    assert_eq!(recognized.packs.len(), 1);
    assert_eq!(
        recognized.packs[0].destinations,
        ["Echo", "Forte", "Weapon", "Supplies"]
    );
    let ini = fs::read_to_string(pack.join("Atlas.ini")).unwrap();
    for s in [Surface::Weapon, Surface::Supplies] {
        assert!(ini.contains(&format!("this = Resource{}", s.id())));
    }
    assert!(!ini.contains("1ab65fcc") && !ini.contains("2e159069"));
    assert_eq!(fs::read_dir(pack).unwrap().count(), 6);
}
