use azazel_canvas::{
    Direction, Project, TARGET,
    framing::{self, Frame},
    h02::{Catalog, LIBRARY},
    load, save,
};
use image::{Rgb, RgbImage};
use std::{fs, path::Path};

#[test]
fn import_migrate_reframe_and_reopen() {
    assert_eq!(Frame::default().rect(17, 9), (1, 0, 16, 9));
    assert_eq!(
        Frame {
            x: 100,
            y: 100,
            zoom: 200
        }
        .rect(320, 180),
        (160, 90, 160, 90)
    );
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("project");
    let path = root.path().join("My blue.png");
    RgbImage::from_pixel(32, 18, Rgb([21, 71, 120]))
        .save(&path)
        .unwrap();
    let old = Project::sample();
    save(&folder, None, &old).unwrap();
    let old_bytes = fs::read(folder.join("project.json")).unwrap();
    let (w, _, _, _) = framing::import(&path, &folder).unwrap();
    let art = w.art();
    let mut draft = old.clone();
    draft.add_local(w.clone());
    draft.add_local(w.clone());
    assert_eq!(draft.local.len(), 1);
    save(&folder, Some(&old), &draft).unwrap();
    assert_eq!(
        fs::read(folder.join("project.before-png.json")).unwrap(),
        old_bytes
    );
    let mut changed = draft.clone();
    changed.local[0].frame = Frame {
        x: 75,
        y: 25,
        zoom: 150,
    };
    assert_eq!(draft.order(TARGET), changed.order(TARGET));
    save(&folder, Some(&draft), &changed).unwrap();
    fs::remove_file(path).unwrap();
    assert_eq!(load(&folder).unwrap(), Some(changed.clone()));
    assert!(changed.local[0].read(&folder).is_ok());
    changed.remove(&art);
    assert_eq!(changed.local.len(), 1);
}

#[test]
#[ignore = "uses the pinned DirectXTex binary and verified local H02 ZIP"]
fn mixed_export_keeps_cached_layer_and_encodes_only_personal_png() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("project");
    let path = temp.path().join("Two halves.png");
    RgbImage::from_fn(160, 90, |x, _| {
        if x < 80 {
            Rgb([171, 73, 55])
        } else {
            Rgb([41, 122, 189])
        }
    })
    .save(&path)
    .unwrap();
    let catalog = Catalog::open(Path::new(LIBRARY)).unwrap();
    let existing = catalog.entries[5].art();
    let mut project = Project::from_order(vec![existing.clone()]).unwrap();
    let (mut item, _, _, _) = framing::import(&path, &folder).unwrap();
    item.frame = Frame {
        x: 100,
        y: 50,
        zoom: 200,
    };
    let personal = item.art();
    project.add_local(item);
    project.move_art(TARGET, &personal, Direction::Up);
    let export = catalog
        .export_project(&project, &folder, temp.path())
        .unwrap();
    let index: serde_json::Value =
        serde_json::from_slice(&fs::read(export.join("index.json")).unwrap()).unwrap();
    assert_eq!(
        index["entries"][0]["artwork"]["asset_id"],
        personal.asset_id
    );
    assert_eq!(index["entries"][0]["frame"]["zoom"], 200);
    assert_eq!(
        index["entries"][1]["sha256"],
        "efa01acc28b4ca00d9edf7fc180edbb1703c58b0128c91d92d7f4164ac831c5d"
    );
    let dds = fs::read(export.join("Fondos.dds")).unwrap();
    assert_eq!(dds.len(), 148 + 2 * 1920 * 1080);
    assert!(
        fs::read_to_string(export.join("Playlist.ini"))
            .unwrap()
            .contains("% 2")
    );
}
