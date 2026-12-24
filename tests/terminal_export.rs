use azazel_canvas::{
    Direction, Project, TARGET,
    framing::{self, Frame},
    h02::{Catalog, LIBRARY},
    load, save, terminal,
};
use std::{fs, path::Path};
#[test]
#[ignore = "uses the pinned CPU encoder and H02 catalog metadata"]
fn terminal_only_never_commits_the_loading_draft() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let h02 = home.join("projects").join("isolated");
    let t01 = h02.join("terminal-t01");
    let catalog = Catalog::open(Path::new(LIBRARY)).unwrap();
    let loading = Project::from_order(catalog.entries.iter().map(|e| e.art()).collect()).unwrap();
    save(&h02, None, &loading).unwrap();
    let baseline = fs::read(h02.join("project.json")).unwrap();
    let mut pending = loading.clone();
    pending.move_art(TARGET, &catalog.entries[5].art(), Direction::Up);
    assert_ne!(loading, pending);
    let png = home.join("Terminal study.png");
    image::RgbImage::from_fn(160, 90, |x, _| {
        if x < 80 {
            image::Rgb([210, 145, 27])
        } else {
            image::Rgb([50, 175, 111])
        }
    })
    .save(&png)
    .unwrap();
    let (mut work, _, _, _) = framing::import(&png, &t01).unwrap();
    work.frame = Frame {
        x: 100,
        y: 50,
        zoom: 200,
    };
    let mut terminal = Project::terminal();
    terminal.set_terminal(work.clone()).unwrap();
    save(&t01, None, &terminal).unwrap();
    let reopened = load(&t01).unwrap().unwrap();
    assert_eq!(reopened, terminal);
    assert_eq!(reopened.order(terminal::TARGET), &[work.art()]);
    let export = terminal::export(&reopened, &t01, home).unwrap();
    assert_eq!(fs::read_dir(&export).unwrap().count(), 1);
    let dds = fs::read(export.join("T01-array.dds")).unwrap();
    let a = 1920 * 1080;
    assert_eq!(dds.len(), 148 + 2 * a);
    assert_eq!(&dds[148..148 + a], &dds[148 + a..]);
    assert_eq!(fs::read(h02.join("project.json")).unwrap(), baseline);
    assert_eq!(load(&h02).unwrap(), Some(loading.clone()));
    assert_eq!(pending.order(TARGET)[4], catalog.entries[5].art());
    assert!(terminal::export(&loading, &h02, home).is_err());
}
