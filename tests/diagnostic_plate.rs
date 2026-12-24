use azazel_canvas::{
    area::Area,
    plate::{self, Reference},
};
use sha2::{Digest, Sha256};
use std::fs;

#[test]
fn approved_echo_is_exact_including_label_stroke_alpha_and_array_header() {
    let t = tempfile::tempdir().unwrap();
    let dir = plate::export_echo(t.path(), Area::ECHO).unwrap();
    let dds = fs::read(dir.join("ECO-panel-test.dds")).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(dds)),
        "972bc44aea8893c89b72a050d345081bbfd46b18e14221c1ff533fa6f6ad99d1"
    );
    let moved = Area {
        x: 80,
        y: 135,
        w: 333,
        h: 207,
    };
    let output = plate::export_echo(t.path(), moved).unwrap();
    let im = image::open(output.join("ECO-panel-test.png"))
        .unwrap()
        .into_rgba8();
    for (x, y, rgba) in [
        (79, 135, [0; 4]),
        (80, 135, [165, 227, 151, 255]),
        (85, 340, [165, 227, 151, 255]),
        (150, 160, [14, 48, 53, 140]),
        (80, 186, [191, 227, 218, 120]),
        (413, 200, [0; 4]),
    ] {
        assert_eq!(im.get_pixel(x, y).0, rgba);
    }
    for (r, bytes) in [
        (
            Reference::Echo,
            include_bytes!("..\\fixtures\\plates\\echo.png").as_slice(),
        ),
        (
            Reference::Weapon,
            include_bytes!("..\\fixtures\\plates\\weapon.png").as_slice(),
        ),
        (
            Reference::Overview,
            include_bytes!("..\\fixtures\\plates\\overview.png").as_slice(),
        ),
    ] {
        assert_eq!(
            r.panel(Area::ECHO, (512, 944)).unwrap(),
            image::load_from_memory(bytes).unwrap().into_rgba8()
        );
    }
}
