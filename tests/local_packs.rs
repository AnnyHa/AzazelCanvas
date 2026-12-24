use azazel_canvas::{
    Direction, Project, TARGET,
    h02::{Catalog, LIBRARY},
    load, packs, save,
};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
fn sample(n: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join("packs")
        .join(n)
}
#[test]
fn import_is_independent_and_conflicts_do_not_replace_history() {
    for names in [["Maris.zip", "Nereid.zip"], ["Nereid.zip", "Maris.zip"]] {
        let t = tempfile::tempdir().unwrap();
        let folder = t.path().join("isolated");
        let base = Project::sample();
        save(&folder, None, &base).unwrap();
        let before = fs::read(folder.join("project.json")).unwrap();
        let a = packs::import(&sample(names[0]), &folder).unwrap();
        let b = packs::import(&sample(names[1]), &folder).unwrap();
        assert_ne!(a.manifest.art(), b.manifest.art());
        assert!(packs::import(&sample(names[0]), &folder).unwrap().duplicate);
        let collision = t.path().join("collision.zip");
        let mut z = zip::ZipArchive::new(fs::File::open(sample(names[1])).unwrap()).unwrap();
        let mut out = zip::ZipWriter::new(fs::File::create(&collision).unwrap());
        for name in ["local-art.json", "Sources/background.png"] {
            let mut buf = Vec::new();
            z.by_name(name).unwrap().read_to_end(&mut buf).unwrap();
            if name == "local-art.json" {
                let mut json: serde_json::Value = serde_json::from_slice(&buf).unwrap();
                json["pack_id"] = a
                    .manifest
                    .art()
                    .pack_id
                    .trim_start_matches("unsigned:")
                    .into();
                buf = serde_json::to_vec(&json).unwrap();
            }
            out.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            out.write_all(&buf).unwrap();
        }
        out.finish().unwrap();
        assert!(
            packs::import(&collision, &folder)
                .unwrap_err()
                .to_string()
                .contains("different contents")
        );
        assert_eq!(packs::list(&folder).unwrap().len(), 2);
        assert!(packs::import(&sample(names[0]), &folder).unwrap().duplicate);
        assert_eq!(fs::read(folder.join("project.json")).unwrap(), before);
        let mut draft = Project::from_order(vec![a.manifest.art(), b.manifest.art()]).unwrap();
        assert!(draft.move_art(TARGET, &b.manifest.art(), Direction::Up));
        save(&folder, Some(&base), &draft).unwrap();
        assert_eq!(load(&folder).unwrap(), Some(draft));
    }
}
#[test]
fn unexpected_archive_paths_are_never_extracted() {
    let tmp = tempfile::tempdir().unwrap();
    let pack = tmp.path().join("unrecognized.zip");
    let folder = tmp.path().join("project");
    for path in [
        "../outside.png",
        "Sources/Background.png",
        "install.ini",
        "pack.sig",
    ] {
        let mut out = zip::ZipWriter::new(fs::File::create(&pack).unwrap());
        for n in ["local-art.json", path] {
            out.start_file(n, zip::write::SimpleFileOptions::default())
                .unwrap();
            out.write_all(b"{}").unwrap();
        }
        out.finish().unwrap();
        assert!(packs::import(&pack, &folder).is_err());
        assert!(!folder.exists());
        assert!(!tmp.path().join("outside.png").exists());
    }
}
#[test]
#[ignore = "uses the pinned H02 template and DirectXTex CPU encoder"]
fn export_two_real_bundles() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("isolated");
    let a = packs::import(&sample("Maris.zip"), &folder).unwrap();
    let b = packs::import(&sample("Nereid.zip"), &folder).unwrap();
    let p = Project::from_order(vec![b.manifest.art(), a.manifest.art()]).unwrap();
    let result = Catalog::open(Path::new(LIBRARY))
        .unwrap()
        .export_project(&p, &folder, tmp.path())
        .unwrap();
    let bytes = fs::read(result.join("Fondos.dds")).unwrap();
    assert_eq!(bytes.len(), 148 + 2 * 1920 * 1080);
    assert_ne!(&bytes[148..148 + 1920 * 1080], &bytes[148 + 1920 * 1080..]);
    let index: serde_json::Value =
        serde_json::from_slice(&fs::read(result.join("index.json")).unwrap()).unwrap();
    assert_eq!(index["entries"][0]["artwork"]["pack_id"], "unsigned:nereid");
    assert_eq!(index["entries"][1]["artwork"]["pack_id"], "unsigned:maris");
}
