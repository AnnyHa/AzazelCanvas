//! Local batch equivalent of importing variants, saving one choice per destination and exporting.
//! Arguments: project folder, application data folder, JSON array of four path lists (active first).
use azazel_canvas::atlas::{self, ALL, Selection};
use std::{fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [project, data, manifest] = args.as_slice() else {
        return Err(io::Error::other(
            "Expected project, app data and manifest paths",
        ));
    };
    let lists: [Vec<PathBuf>; 4] = serde_json::from_slice(&fs::read(manifest)?)?;
    let mut choices = ALL.map(Selection::factory);
    for (i, s) in ALL.into_iter().enumerate() {
        let Some((active, rest)) = lists[i].split_first() else {
            return Err(io::Error::other("Missing active variant"));
        };
        let old = atlas::load(project, s)?;
        for path in rest {
            atlas::import(project, s, &choices[i], path)?;
        }
        choices[i] = atlas::import(project, s, &choices[i], active)?;
        if old == Selection::factory(s) {
            atlas::save(project, s, &old, &choices[i])?
        } else if old != choices[i] {
            eprintln!(
                "Existing {} project choice preserved; staging uses the manifest.",
                s.name()
            )
        }
    }
    let dest = atlas::export_personal(project, data, &choices)?;
    println!("{}", dest.display());
    Ok(())
}
