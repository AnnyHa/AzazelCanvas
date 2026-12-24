use azazel_canvas::{PORTRAIT, Project, framing, load, save, terminal};
use std::{fs, path::Path, process::Command};

#[test]
#[ignore = "uses the pinned CPU encoder and Pillow as an independent BC7 decoder"]
fn alpha_is_straight_and_not_composited_or_faded() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let h = base.join("project");
    let t = h.join(terminal::TARGET);
    let p = h.join(PORTRAIT);
    save(&h, None, &Project::sample()).unwrap();
    save(&t, None, &Project::terminal()).unwrap();
    let before = |dir: &Path| fs::read(dir.join("project.json")).unwrap();
    let (hb, tb) = (before(&h), before(&t));
    let png =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/portrait/Straight alpha study.png");
    assert!(framing::import(&png, &t).is_err());
    let (mut work, _, _, _) = framing::import_source(&png, &p, true).unwrap();
    // Exercise actual resampling, not just the equal-size copy path.
    work.frame.zoom = 125;
    let mut project = Project::single(true);
    project.set_illustration(PORTRAIT, work).unwrap();
    save(&p, None, &project).unwrap();
    let reopened = load(&p).unwrap().unwrap();
    assert_eq!(reopened, project);
    assert!(terminal::export(&project, &p, base).is_err());
    let out = terminal::export_portrait(&reopened, &p, base).unwrap();
    assert_eq!(fs::read_dir(&out).unwrap().count(), 2);
    assert_eq!(
        fs::read(out.join("azazel.pack")).unwrap(),
        azazel_canvas::installed::CHARACTER
    );
    let result = Command::new("python")
        .args([
            "-c",
            r#"
import io,struct,sys
from pathlib import Path
from PIL import Image
b=Path(sys.argv[1]).read_bytes(); n=464*920
assert len(b)==148+2*n and b[148:148+n]==b[148+n:]
assert struct.unpack_from('<5I',b,128)==(98,3,0,2,1)
assert struct.unpack_from('<II',b,12)==(920,464) and struct.unpack_from('<I',b,28)[0]==1
hdr=bytearray(b[:148]);struct.pack_into('<I',hdr,140,1)
out=Image.open(io.BytesIO(hdr+b[148:148+n])).convert('RGBA')
# 125% zoom: source rectangle [46,418) x [92,828). Flat columns cross the full height.
for x,a in [(24,0),(145,64),(300,128),(438,255)]:
 for y in [20,760,900]:
  rgba=out.getpixel((x,y));assert abs(rgba[3]-a)<=4,(x,y,rgba)
  if a: assert max(abs(p-q) for p,q in zip(rgba[:3],(201,88,52)))<=4,(x,y,rgba)
  # Distinguish a baked matte and premultiplied/squared alpha on black and near-white.
  for bg in (12,240):
   actual=[(v*rgba[3]+bg*(255-rgba[3]))/255 for v in rgba[:3]]
   expected=[(v*a+bg*(255-a))/255 for v in (201,88,52)]
   assert max(abs(v-w) for v,w in zip(actual,expected))<=5
assert max(abs(v-w) for v,w in zip(out.getpixel((230,420)),(55,177,205,170)))<=5
"#,
        ])
        .arg(out.join("P01.dds"))
        .status()
        .unwrap();
    assert!(result.success());
    assert_eq!(hb, before(&h));
    assert_eq!(tb, before(&t));
}
