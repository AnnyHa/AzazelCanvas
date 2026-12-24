use azazel_canvas::{
    Direction, Project, TARGET,
    h02::{Catalog, LIBRARY},
    load, save,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

#[test]
#[ignore = "reads the authorized H02 pack from the local workstation"]
fn relocated_five_layer_h02_export() {
    let catalog = Catalog::open(Path::new(LIBRARY)).unwrap();
    let works = catalog.entries.iter().map(|e| e.art()).collect::<Vec<_>>();
    let original = Project::from_order(works.clone()).unwrap();
    let mut draft = original.clone();
    draft.remove(&works[2]);
    while draft.move_art(TARGET, &works[5], Direction::Up) {}
    let temp = tempfile::tempdir().unwrap();
    save(temp.path(), None, &original).unwrap();
    assert_eq!(load(temp.path()).unwrap(), Some(original.clone()));
    save(temp.path(), Some(&original), &draft).unwrap();
    assert_eq!(load(temp.path()).unwrap(), Some(draft.clone()));
    let dir = catalog.export(draft.order(TARGET), temp.path()).unwrap();
    let moved = temp.path().join("Moved folder");
    fs::rename(dir, &moved).unwrap();
    let ini = fs::read_to_string(moved.join("Playlist.ini")).unwrap();
    let resource = ini
        .lines()
        .find_map(|s| s.strip_prefix("filename = "))
        .unwrap();
    let dds = fs::read(moved.join(resource)).unwrap();
    assert_eq!(u32::from_le_bytes(dds[140..144].try_into().unwrap()), 5);
    assert!(ini.contains("% 5") && ini.contains("$step = 4"));
    assert_eq!(dds.len(), 148 + 5 * 1920 * 1080);
    let index: Value =
        serde_json::from_slice(&fs::read(moved.join("index.json")).unwrap()).unwrap();
    let manifest: Value = serde_json::from_slice(
        &fs::read(Path::new(LIBRARY).join("WuWaUI-H02-manifiesto-v0.2.0.json")).unwrap(),
    )
    .unwrap();
    for (i, (block, expected)) in dds[148..]
        .as_chunks::<{ 1920 * 1080 }>()
        .0
        .iter()
        .zip(["H06", "H01", "H02", "H04", "H05"])
        .enumerate()
    {
        let entry = &index["entries"][i];
        let source = manifest["fondos"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == expected)
            .unwrap();
        assert_eq!(entry["artwork"]["asset_id"], expected);
        assert_eq!(entry["layer"], i);
        assert_eq!(
            format!("{:x}", Sha256::digest(block)),
            source["sha256_capa"].as_str().unwrap()
        );
    }
    assert_eq!(fs::read_dir(moved).unwrap().count(), 4);
    assert!(catalog.png(&catalog.entries[2]).is_ok());
    assert!(draft.include(&works[2]));
    assert!(!draft.include(&works[2]));
    assert!(catalog.export(&[], temp.path()).is_err());
    let fixed = catalog.export(&works[5..], temp.path()).unwrap();
    let ini = fs::read_to_string(fixed.join("Playlist.ini")).unwrap();
    assert!(ini.contains("x85 = 0") && !ini.contains("[Key"));
    let fixed_dds = fs::read(fixed.join("Fondos.dds")).unwrap();
    assert_eq!(
        u32::from_le_bytes(fixed_dds[140..144].try_into().unwrap()),
        2
    );
    let (a, b) = fixed_dds[148..].split_at(1920 * 1080);
    assert_eq!(a, b);
}
