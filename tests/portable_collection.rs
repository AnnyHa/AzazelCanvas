use azazel_canvas::{
    atlas::{self, Surface},
    collection::{self, Catalog, Group, Variant},
    installed,
};
use image::{Rgba, RgbaImage};
use std::{fs, process::Command};

#[test]
fn curated_zip_discovers_variants_and_does_not_replace_private_choices() {
    let tmp = tempfile::tempdir().unwrap();
    let author = tmp.path().join("author");
    let s = Surface::WeaponPanel;
    let old = atlas::load(&author, s).unwrap();
    let mut entries = Vec::new();
    let mut selections = Vec::new();
    for (name, color) in [("Bano-02", 40u8), ("S02", 160), ("Private", 223)] {
        let path = tmp.path().join(format!("{name}.png"));
        RgbaImage::from_pixel(32, 32, Rgba([color, 60, 90, 255]))
            .save(&path)
            .unwrap();
        let v = atlas::import(&author, s, &old, &path).unwrap();
        entries.push(Variant {
            sha256: v.source.clone().unwrap(),
            title: v.title.clone(),
        });
        selections.push(v);
    }
    let private = entries.pop().unwrap();
    let favorite = entries[0].sha256.clone();
    let cat = Catalog {
        schema: 1,
        character: "shorekeeper".into(),
        groups: vec![Group {
            destination: s.id().into(),
            favorite: favorite.clone(),
            variants: entries,
        }],
    };
    fs::write(
        author.join(collection::AUTHORED),
        serde_json::to_vec(&cat).unwrap(),
    )
    .unwrap();
    let export =
        atlas::export_collection(&author, tmp.path(), &[(s, selections[0].clone())]).unwrap();
    let mods = tmp.path().join("Synthetic Mods");
    fs::create_dir(&mods).unwrap();
    let mut zip =
        zip::ZipArchive::new(fs::File::open(export.join("Shorekeeper-1.0.zip")).unwrap()).unwrap();
    assert_eq!(zip.file_names().filter(|n| n.ends_with(".dds")).count(), 1);
    assert!(!zip.file_names().any(|n| n.contains(&private.sha256)));
    zip.extract(&mods).unwrap();
    let pack = mods.join("Shorekeeper-1.0");
    let scan = installed::scan(&mods).unwrap();
    let discovered = scan.packs[0].collection.as_ref().unwrap().as_ref().unwrap();
    assert_eq!(discovered, &cat);
    let recipient = tmp.path().join("recipient");
    let v = collection::import_group(&recipient, &pack, s, discovered, true).unwrap();
    assert_eq!(v.len(), 2);
    let first = atlas::load(&recipient, s).unwrap();
    assert_eq!(first.source.as_deref(), Some(favorite.as_str()));
    let other = v.into_iter().find(|p| p.title == "S02").unwrap();
    let dds = pack.join("Weapon-panel.dds");
    let active = fs::read(&dds).unwrap();
    atlas::save(&recipient, s, &first, &other).unwrap();
    assert_eq!(
        collection::import_group(&recipient, &pack, s, &cat, true)
            .unwrap()
            .len(),
        2
    );
    assert_eq!(atlas::load(&recipient, s).unwrap(), other);
    assert_eq!(fs::read(dds).unwrap(), active);
    let draft = tmp.path().join("draft");
    collection::import_group(&draft, &pack, s, &cat, false).unwrap();
    assert!(atlas::load(&draft, s).unwrap().source.is_none());
    let dir = pack.join(collection::DIR);
    let manifest = dir.join("catalog.json");
    let mut bad = cat.clone();
    bad.groups[0].variants[1].sha256 = "..\\escape".into();
    fs::write(&manifest, serde_json::to_vec(&bad).unwrap()).unwrap();
    assert!(collection::read_catalog(&pack).is_err());
    fs::write(&manifest, serde_json::to_vec(&cat).unwrap()).unwrap();
    let art = dir.join(format!("{}.png", cat.groups[0].variants[1].sha256));
    let linked = tmp.path().join("linked.png");
    fs::hard_link(&art, &linked).unwrap();
    assert!(collection::import_group(&recipient, &pack, s, &cat, true).is_err());
    fs::remove_file(linked).unwrap();
    fs::write(&art, b"damaged").unwrap();
    let clean = tmp.path().join("clean");
    assert!(collection::import_group(&clean, &pack, s, &cat, true).is_err());
    assert!(atlas::variants(&clean, s).unwrap().is_empty());
    let moved = tmp.path().join("moved");
    fs::rename(&dir, &moved).unwrap();
    assert!(
        Command::new("cmd")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&dir)
            .arg(&moved)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(collection::read_catalog(&pack).is_err());
}
