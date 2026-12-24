#![cfg(windows)]

use azazel_canvas::adaptive;
use azazel_canvas::adaptive::{Action, Frame, SCENES};
use image::{Rgba, RgbaImage};
use std::fs;

#[test]
fn collections_keep_variants_favorites_and_profile_framing_separate() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    let input = temp.path().join("incoming");
    fs::create_dir(&input).unwrap();
    let id = SCENES.iter().position(|(id, _)| *id == "H06B").unwrap();
    let bg = input.join("H06B-Background.png");
    let fg = input.join("H06B-Character.png");
    RgbaImage::from_pixel(3840, 1080, Rgba([1, 2, 3, 255]))
        .save(&bg)
        .unwrap();
    let mut character = RgbaImage::new(1920, 1080);
    character.put_pixel(90, 80, Rgba([50, 80, 120, 255]));
    character.save(&fg).unwrap();
    let lib = adaptive::drop_paths(&root, &[bg.clone(), fg.clone()]).unwrap();
    let copy = lib.change(&root, id, Action::Duplicate).unwrap();
    assert!(lib.change(&root, id, Action::Favorite(0)).is_err());
    let frame = Frame {
        x: 10,
        y: -10,
        scale: 100,
    };
    let edited = copy.change(&root, id, Action::Adjust(frame)).unwrap();
    let out = edited.export(&root, temp.path()).unwrap();
    let shifted = image::open(out.join("H06B-Character.png"))
        .unwrap()
        .into_rgba8();
    assert_eq!(shifted.get_pixel(100, 70)[3], 255);
    assert_eq!(shifted.get_pixel(90, 80)[3], 0);
    assert!(!out.join("H06-Background.png").exists());
    let first = edited.change(&root, id, Action::Switch(0)).unwrap();
    assert_eq!(first.frame("H06B"), Frame::default());
    character.put_pixel(91, 80, Rgba([90, 60, 30, 255]));
    character.save(&fg).unwrap();
    let updated = adaptive::drop_paths(&root, &[bg, fg]).unwrap();
    assert_eq!(updated.variants("H06B"), [(false, false), (true, false)]);
    updated.change(&root, id, Action::Favorite(0)).unwrap();
    let loaded = adaptive::open(&root, None).unwrap();
    assert_eq!(loaded.variants("H06B"), [(false, true), (true, false)]);
    let second = loaded.change(&root, id, Action::Switch(1)).unwrap();
    assert_eq!(second.frame("H06B"), frame);
    assert_eq!(second.variants("H06B"), [(true, true), (false, false)]);
}

#[test]
fn browsing_an_empty_gallery_does_not_create_a_project_or_lock() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("unopened");
    assert_eq!(adaptive::open(&root, None).unwrap().ready(), 0);
    assert!(!root.exists());
    fs::create_dir_all(root.join("adaptive")).unwrap();
    assert_eq!(adaptive::open(&root, None).unwrap().ready(), 0);
    assert_eq!(fs::read_dir(root.join("adaptive")).unwrap().count(), 0);
}

#[test]
fn vertical_anchor_ignores_sparse_rows_and_only_guidebook_layers_export() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    let input = temp.path().join("input");
    fs::create_dir(&input).unwrap();
    let mut panel = RgbaImage::new(2048, 3776);
    for x in 0..13 {
        panel.put_pixel(x, 3703, Rgba([0, 0, 0, 128]));
        panel.put_pixel(x, 3775, Rgba([0, 0, 0, if x == 12 { 127 } else { 255 }]));
    }
    panel.save(input.join("E3.png")).unwrap();
    let mut character = RgbaImage::new(3840, 2160);
    character.put_pixel(500, 500, Rgba([255; 4]));
    let gb = input.join("GB-Character.png");
    character.save(&gb).unwrap();
    RgbaImage::from_pixel(3840, 1080, Rgba([255; 4]))
        .save(input.join("GB-Background.png"))
        .unwrap();
    let lib = adaptive::open(&root, Some(&input)).unwrap();
    assert_eq!(lib.ready(), 1);
    let panels = lib.export_kind(&root, temp.path(), true).unwrap();
    assert_eq!(fs::read_dir(&panels).unwrap().count(), 1);
    assert_eq!(
        fs::read(panels.join("E3.png")).unwrap(),
        fs::read(input.join("E3.png")).unwrap()
    );
    assert_eq!(lib.scenes.iter().find_map(|s| s.anchor), Some(3704));
    let out = lib.export(&root, temp.path()).unwrap();
    assert_eq!(fs::read_dir(&out).unwrap().count(), 2);
    assert_eq!(
        fs::read(out.join("GB-Character.png")).unwrap(),
        fs::read(gb).unwrap()
    );
}

#[test]
fn partial_import_reopens_and_exports_only_complete_named_layers() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    let input = temp.path().join("input");
    fs::create_dir(&input).unwrap();
    let bg = input.join("A99-Background.png");
    RgbaImage::from_pixel(3840, 1080, Rgba([10, 20, 30, 255]))
        .save(&bg)
        .unwrap();
    fs::copy(&bg, input.join("E01-Background.png")).unwrap();
    fs::write(input.join("E01-Character.png"), b"ignore").unwrap();
    fs::write(input.join("N1.png"), b"unrelated").unwrap();
    let first = adaptive::open(&root, Some(&input)).unwrap();
    assert_eq!((first.matched, first.ready()), (2, 1));
    let partial = first.export(&root, temp.path()).unwrap();
    assert_eq!(fs::read_dir(&partial).unwrap().count(), 1);
    assert_eq!(
        fs::read(partial.join("E01-Background.png")).unwrap(),
        fs::read(&bg).unwrap()
    );
    let second = temp.path().join("second");
    fs::create_dir(&second).unwrap();
    let fg = second.join("A99-Character.png");
    RgbaImage::from_fn(1920, 1080, |x, _| {
        if x < 960 {
            Rgba([250, 0, 0, 255])
        } else {
            Rgba([0; 4])
        }
    })
    .save(&fg)
    .unwrap();
    adaptive::open(&root, Some(&second)).unwrap();
    assert!(first.export(&root, temp.path()).is_err());
    let saved = adaptive::open(&root, None).unwrap();
    assert_eq!(saved.ready(), 2);
    let quests = adaptive::SCENES
        .iter()
        .position(|(id, _)| *id == "A99")
        .unwrap();
    let preview = saved.scenes[quests].preview.as_deref().unwrap();
    let image = image::load_from_memory(preview).unwrap().into_rgba8();
    assert_eq!(image.dimensions(), (1280, 360));
    assert_eq!(image.get_pixel(319, 100).0, [10, 20, 30, 255]);
    assert_eq!(image.get_pixel(320, 100).0, [250, 0, 0, 255]);
    assert_eq!(image.get_pixel(640, 100).0, [10, 20, 30, 255]);
    let output = saved.export(&root, temp.path()).unwrap();
    assert_eq!(fs::read_dir(&output).unwrap().count(), 3);
    assert_eq!(
        fs::read(output.join("A99-Character.png")).unwrap(),
        fs::read(&fg).unwrap()
    );
    assert_eq!(
        fs::read(output.join("A99-Background.png")).unwrap(),
        fs::read(&bg).unwrap()
    );
    RgbaImage::from_pixel(1920, 1080, Rgba([0, 0, 0, 255]))
        .save(&fg)
        .unwrap();
    let bad = adaptive::open(&root, Some(&second)).unwrap();
    assert_eq!(bad.ready(), 1);
    assert!(bad.scenes[quests].detail.contains("transparent"));
    assert_eq!(adaptive::open(&root, None).unwrap().ready(), 2);
}
