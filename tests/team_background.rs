use azazel_canvas::{PORTRAIT, Project, TEAM_BACKGROUND, framing, load, save, terminal};
use std::{fs, path::Path};

#[test]
#[ignore = "uses the pinned DirectXTex CPU encoder"]
fn shared_team_export_owns_only_its_texture_and_receipt() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().join("project");
    let portrait = base.join(PORTRAIT);
    let term = base.join(terminal::TARGET);
    let team = base.join(TEAM_BACKGROUND);
    for (folder, p) in [
        (&base, Project::sample()),
        (&portrait, Project::single(true)),
        (&term, Project::terminal()),
    ] {
        save(folder, None, &p).unwrap();
        fs::write(folder.join("last-export.json"), b"unrelated receipt").unwrap();
    }
    let sibling_state = || {
        [&base, &portrait, &term].map(|p| {
            (
                fs::read(p.join("project.json")).unwrap(),
                fs::read(p.join("last-export.json")).unwrap(),
            )
        })
    };
    let before = sibling_state();
    let png = tmp.path().join("Team.png");
    image::RgbImage::from_fn(160, 120, |x, y| image::Rgb([x as u8, y as u8, 108]))
        .save(&png)
        .unwrap();
    let (mut work, _, _, _) = framing::import(&png, &team).unwrap();
    work.frame.zoom = 125;
    let mut project = Project::single_target(TEAM_BACKGROUND);
    project
        .set_illustration(TEAM_BACKGROUND, work.clone())
        .unwrap();
    save(&team, None, &project).unwrap();
    let reopened = load(&team).unwrap().unwrap();
    assert_eq!(reopened, project);
    assert!(terminal::export_team(&Project::terminal(), &team, tmp.path()).is_err());
    let out = terminal::export_team(&reopened, &team, tmp.path()).unwrap();
    assert_eq!(fs::read_dir(&out).unwrap().count(), 1);
    let bytes = fs::read(out.join("E01.dds")).unwrap();
    let n = 1920 * 1080;
    assert_eq!(bytes.len(), 148 + 2 * n);
    assert_eq!(&bytes[148..148 + n], &bytes[148 + n..]);
    assert_eq!(bytes[128..132], 99u32.to_le_bytes());
    let record: serde_json::Value =
        serde_json::from_slice(&fs::read(team.join("last-export.json")).unwrap()).unwrap();
    use sha2::{Digest, Sha256};
    assert_eq!(record["sha256"], format!("{:x}", Sha256::digest(&bytes)));
    assert_eq!(record["target_id"], TEAM_BACKGROUND);
    assert_eq!(record["frame"]["zoom"], 125);
    assert_eq!(sibling_state(), before);
    assert!(
        framing::import(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("fixtures/portrait/Straight alpha study.png"),
            &team
        )
        .is_err()
    );
}
