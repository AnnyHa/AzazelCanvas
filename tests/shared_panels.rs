use azazel_canvas::{
    area::Area,
    atlas::{self, Surface},
};
use image::{Rgba, RgbaImage};
use std::{fs, process::Command};

#[test]
#[ignore = "uses the pinned CPU DDS encoder and independent Pillow decoder"]
fn one_rectangle_four_artworks_and_only_the_chain_filter() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("project");
    let four = [
        Surface::Overview,
        Surface::WeaponPanel,
        Surface::EchoPanel,
        Surface::Chain,
    ];
    let original = Area {
        x: 161,
        y: 117,
        w: 505,
        h: 909,
    };
    let next = Area {
        x: 203,
        y: 133,
        w: 481,
        h: 827,
    };
    let echo_dir = root.join("atlas-16x9/ECO-panel");
    fs::create_dir_all(&echo_dir).unwrap();
    let mut legacy = atlas::Selection::factory(Surface::EchoPanel);
    legacy.settings.area = Some(original);
    let bytes = serde_json::to_vec(&legacy).unwrap();
    fs::write(echo_dir.join("selection.json"), &bytes).unwrap();
    let mut before = Vec::new();
    for (i, s) in four.into_iter().enumerate() {
        let old = atlas::load(&root, s).unwrap();
        assert_eq!(old.settings.area, Some(original));
        let path = tmp.path().join(format!("Study-{i}.png"));
        RgbaImage::from_fn(160, 120, |x, y| {
            Rgba([45 + i as u8 * 50, (x + y) as u8, 99, 220])
        })
        .save(&path)
        .unwrap();
        let mut p = atlas::import(&root, s, &old, &path).unwrap();
        p.settings.opacity = 55 + i as u8 * 10;
        p.settings.zoom = 115 + i as u16 * 5;
        p.settings.x = 32 + i as u8;
        p.settings.y = 61 - i as u8;
        atlas::save(&root, s, &old, &p).unwrap();
        before.push(p);
    }
    let excluded = [
        Surface::ForteScreen,
        Surface::Supplies,
        Surface::Weapon,
        Surface::Forte,
    ];
    let outside = excluded.map(|s| atlas::load(&root, s).unwrap());
    let mut changed = before[3].clone();
    changed.settings.area = Some(next);
    atlas::save(&root, Surface::Chain, &before[3], &changed).unwrap();
    assert!(atlas::save(&root, Surface::EchoPanel, &before[2], &before[2]).is_err());
    let mut choices = Vec::new();
    for (s, mut p) in four.into_iter().zip(before) {
        p.settings.area = Some(next);
        assert_eq!(atlas::load(&root, s).unwrap(), p);
        let preview = atlas::PreviewSource::load(&root, s, &p)
            .unwrap()
            .render(s, &p)
            .unwrap();
        let im = image::load_from_memory(&preview).unwrap().into_rgba8();
        assert_eq!(im.get_pixel(0, 0)[3], 0);
        assert!(im.get_pixel(200, 190)[3] > 0);
        choices.push((s, p));
    }
    assert_eq!(fs::read(echo_dir.join("selection.json")).unwrap(), bytes);
    let persisted = fs::read_to_string(root.join("atlas-16x9/shorekeeper-panels.json")).unwrap();
    assert_eq!(persisted.matches("\"w\":").count(), 1);
    for (s, p) in excluded.into_iter().zip(outside) {
        assert_eq!(atlas::load(&root, s).unwrap(), p);
    }
    let export = atlas::export_collection(&root, tmp.path(), &choices).unwrap();
    let pack = export.join("Shorekeeper-1.0");
    let ini = fs::read_to_string(pack.join("Atlas.ini")).unwrap();
    assert_eq!(ini.matches("match_dhash").count(), 1);
    assert!(ini.contains("match_dhash = 1e34306020404040"));
    assert_eq!(ini.matches("run = CommandListChain\n").count(), 7);
    for n in 0..8 {
        assert!(ini.contains(&format!("ResourceChainSlot{n} = ref ps-t{n}")));
        assert!(ini.contains(&format!("@ps-t{n} == @ResourceChainWitness\n        $hit = 1\n        ps-t{n} = ref ResourceChainSlot{n}")))
    }
    assert!(ini.contains("RestoreInitialTextures\n    if $hit == 1"));
    assert!(!ini.contains("Survey"));
    assert!(!ini.contains("C16.dds"));
    let witness = fs::read(pack.join("Chain-witness.dds")).unwrap();
    assert!(witness[148..].iter().all(|b| *b == 0));
    let script = r#"from PIL import Image
import sys,struct
for i,path in enumerate(sys.argv[1:]):
 b=open(path,'rb').read();assert struct.unpack_from('<5I',b,128)==(99,3,0,2,1) and b[148:148+1920*1080]==b[148+1920*1080:]
 im=Image.open(path).convert('RGBA');a=im.getchannel('A');assert a.getbbox()==(203,133,684,960),(path,a.getbbox())
 p=im.getpixel((440,530));assert abs(p[0]-(45+i*50))<=5 and abs(p[3]-220*(55+i*10)/100)<=4,(path,p)
"#;
    assert!(
        Command::new("python")
            .args(["-c", script])
            .args(four.map(|s| pack.join(format!("{}.dds", s.id()))))
            .status()
            .unwrap()
            .success()
    );
    let shared = atlas::load_layout(&root).unwrap();
    assert!(!shared.individual);
    let mut individual = shared.clone();
    individual.individual = true;
    let custom = Area {
        x: 308,
        y: 145,
        w: 493,
        h: 743,
    };
    individual.set(Surface::Chain, custom);
    let old = atlas::load(&root, Surface::Chain).unwrap();
    let mut adjusted = old.clone();
    adjusted.settings.area = Some(custom);
    atlas::save_with_layout(&root, Surface::Chain, &old, &adjusted, &shared, &individual).unwrap();
    assert_eq!(atlas::load_layout(&root).unwrap(), individual);
    let resolved = four.map(|s| (s, atlas::load(&root, s).unwrap()));
    let per_tab = atlas::export_collection(&root, tmp.path(), &resolved)
        .unwrap()
        .join("Shorekeeper-1.0");
    for (s, p) in resolved {
        let name = format!("{}.dds", s.id());
        assert_eq!(
            p.settings.area,
            Some(if s == Surface::Chain { custom } else { next })
        );
        if s != Surface::Chain {
            assert_eq!(
                fs::read(pack.join(&name)).unwrap(),
                fs::read(per_tab.join(&name)).unwrap()
            );
        }
    }
    assert!(Command::new("python").args(["-c","from PIL import Image;import sys; assert Image.open(sys.argv[1]).convert('RGBA').getchannel('A').getbbox()==(308,145,801,888)"]).arg(per_tab.join("Chain-panel.dds")).status().unwrap().success());
    let mut off = individual.clone();
    off.individual = false;
    atlas::save_with_layout(&root, Surface::Chain, &adjusted, &old, &individual, &off).unwrap();
    let mut restored = atlas::load_layout(&root).unwrap();
    assert_eq!(restored.effective(Surface::Chain), next);
    restored.individual = true;
    assert_eq!(restored.effective(Surface::Chain), custom);
    restored.reset(Surface::Chain);
    assert_eq!(restored.effective(Surface::Chain), next);
    restored.individual = false;
    restored.set(Surface::Overview, Area::FULL);
    restored.individual = true;
    assert_eq!(restored.effective(Surface::Chain), Area::FULL);
}
