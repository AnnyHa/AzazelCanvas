use azazel_canvas::atlas::{self, Area, Selection, Surface};
use image::{Rgba, RgbaImage};

#[test]
fn draw_in_either_direction_and_resize_without_jumping_the_opposite_edge() {
    let a = Area::between((672, 1056), (160, 112));
    assert_eq!(a, Area::ECHO);
    assert_eq!(a.hit((162, 110), 12), Some((-1, -1)));
    let resized = a.edges((-1, -1), -13, 17);
    assert_eq!((resized.x + resized.w, resized.y + resized.h), (672, 1056));
    assert_eq!(a.translate(-400, 2000), Area { x: 0, y: 136, ..a });
    assert_eq!(Area::between((2000, 1100), (-50, -40)), Area::FULL);
    for x in [279, 475, 610] {
        assert!(x >= a.x && x < a.x + a.w && 999 >= a.y && 999 < a.y + a.h);
    }
}

#[test]
fn legacy_sources_migrate_without_writes_and_area_clips_without_stretching() {
    let t = tempfile::tempdir().unwrap();
    let file = t.path().join("Test circle.png");
    let src = RgbaImage::from_fn(160, 90, |x, y| {
        Rgba([
            if (x as i32 - 80).pow(2) + (y as i32 - 45).pow(2) < 100 {
                240u8
            } else {
                20
            },
            70,
            100,
            128,
        ])
    });
    src.save(&file).unwrap();
    let old = Selection::factory(Surface::Echo);
    let legacy = atlas::import(t.path(), Surface::Echo, &old, &file).unwrap();
    atlas::save(t.path(), Surface::Echo, &old, &legacy).unwrap();
    let s = Surface::EchoPanel;
    let first = atlas::load(t.path(), s).unwrap();
    assert_eq!(first.source, legacy.source);
    assert_eq!(first.settings.area, Some(Area::ECHO));
    assert_eq!(atlas::variants(t.path(), s).unwrap().len(), 1);
    let mut p = first.clone();
    p.settings.area = Some(Area {
        x: 321,
        y: 70,
        w: 200,
        h: 180,
    });
    let im = atlas::compose(s, &p, &src).unwrap();
    for (x, y) in [(320, 140), (521, 140), (421, 69), (421, 250)] {
        assert_eq!(im.get_pixel(x, y).0, [0; 4]);
    }
    for (x, y) in [(321, 70), (520, 249)] {
        assert_eq!(im.get_pixel(x, y)[3], 109)
    }
    for (dx, dy) in [(17, 0), (0, 17), (-17, 0), (0, -17)] {
        assert!(im.get_pixel((421 + dx) as u32, (160 + dy) as u32)[0] > 200)
    }
    for (dx, dy) in [(23, 0), (0, 23)] {
        assert!(im.get_pixel((421 + dx) as u32, (160 + dy) as u32)[0] < 40)
    }
    atlas::save(t.path(), s, &first, &p).unwrap();
    assert_eq!(atlas::load(t.path(), s).unwrap(), p);
    assert_eq!(atlas::load(t.path(), Surface::Echo).unwrap(), legacy);
    p.settings.area = Some(Area::FULL);
    let full = atlas::compose(s, &p, &src).unwrap();
    assert_eq!(full.get_pixel(1919, 1079)[3], 109);
}
