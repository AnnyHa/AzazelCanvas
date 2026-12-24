use azazel_canvas::adaptive::{self, SCENES};
use std::{io, path::PathBuf};

fn main() -> io::Result<()> {
    let [project, source]: [PathBuf; 2] = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| io::Error::other("Provide a new staging project and a PNG folder"))?;
    if project.join("adaptive").try_exists()? {
        return Err(io::Error::other("Staging library already exists"));
    }
    let lib = adaptive::open(&project, Some(&source))?;
    for ((id, _), scene) in SCENES.iter().zip(&lib.scenes) {
        if scene.preview.is_none() {
            return Err(io::Error::other(format!("{id}: {}", scene.detail)));
        }
        if let Some(anchor) = scene.anchor {
            println!("{id}: bottom row {anchor}");
        }
    }
    println!("{} backgrounds, {} files", lib.ready(), lib.matched);
    Ok(())
}
