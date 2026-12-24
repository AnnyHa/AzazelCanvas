use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Write},
    path::Path,
};
use tempfile::NamedTempFile;
#[cfg(windows)]
pub mod adaptive;
pub mod area;
pub mod atlas;
pub mod collection;
pub mod fixture_contract;
pub mod fixture_files;
pub mod fixture_player;
pub mod fixture_zip;
pub mod framing;
pub mod h02;
pub mod i18n;
#[cfg(windows)]
pub mod installed;
#[cfg(windows)]
pub mod library;
pub mod packs;
pub mod plate;
pub mod practice;
pub mod review;
pub mod terminal;
pub const PORTRAIT: &str = "team-2d-shorekeeper-p01";
pub const TEAM_BACKGROUND: &str = "team-2d-background-e01";
use framing::LocalWork;

pub const TARGET: &str = "shared-loading";

#[derive(Clone, Debug, Eq, Hash, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Artwork {
    pub pack_id: String,
    pub asset_id: String,
    pub pack_version: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct TargetList {
    target_id: String,
    order: Vec<Artwork>,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    schema_version: u32,
    targets: Vec<TargetList>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub local: Vec<LocalWork>,
}

#[derive(Clone, Copy)]
pub enum Direction {
    Up,
    Down,
}

impl Project {
    pub fn terminal() -> Self {
        Self::single(false)
    }
    pub fn single(portrait: bool) -> Self {
        Self::single_target(if portrait { PORTRAIT } else { terminal::TARGET })
    }
    pub fn single_target(target: &str) -> Self {
        Self {
            schema_version: 2,
            local: Vec::new(),
            targets: vec![TargetList {
                target_id: target.into(),
                order: Vec::new(),
            }],
        }
    }

    pub fn set_terminal(&mut self, work: LocalWork) -> io::Result<()> {
        self.set_illustration(terminal::TARGET, work)
    }
    pub fn set_illustration(&mut self, id: &str, work: LocalWork) -> io::Result<()> {
        if !matches!(id, PORTRAIT | terminal::TARGET | TEAM_BACKGROUND)
            || !self.is_single(id)
            || !work.valid()
        {
            return Err(io::Error::other(crate::i18n::text(
                "Invalid destination or illustration",
                "Destino o ilustración no válidos",
            )));
        }
        let art = work.art();
        if !self.local.iter().any(|a| a.hash == work.hash) {
            self.local.push(work);
        }
        self.targets[0].order = vec![art];
        Ok(())
    }
    pub fn is_terminal(&self) -> bool {
        self.is_single(terminal::TARGET)
    }
    pub fn is_single(&self, id: &str) -> bool {
        self.targets.len() == 1
            && self.targets[0].target_id == id
            && self.targets[0].order.len() <= 1
            && self.targets[0]
                .order
                .iter()
                .all(|a| self.local.iter().any(|w| w.art() == *a))
    }
    pub fn from_order(order: Vec<Artwork>) -> io::Result<Self> {
        let project = Self {
            schema_version: 1,
            local: Vec::new(),
            targets: vec![TargetList {
                target_id: TARGET.into(),
                order,
            }],
        };
        project.validate()?;
        Ok(project)
    }

    pub fn include(&mut self, art: &Artwork) -> bool {
        if self.order(TARGET).contains(art) {
            return false;
        }
        if let Some(list) = self
            .targets
            .iter_mut()
            .find(|list| list.target_id == TARGET)
        {
            list.order.push(art.clone());
        } else {
            self.targets.push(TargetList {
                target_id: TARGET.into(),
                order: vec![art.clone()],
            });
        }
        true
    }

    pub fn remove(&mut self, art: &Artwork) {
        if let Some(list) = self
            .targets
            .iter_mut()
            .find(|list| list.target_id == TARGET)
        {
            list.order.retain(|entry| entry != art);
        }
    }

    pub fn sample() -> Self {
        Self::decode(include_bytes!("..\\fixtures\\project.json")).expect("valid bundled fixture")
    }

    fn decode(bytes: &[u8]) -> io::Result<Self> {
        let project: Self = serde_json::from_slice(bytes)?;
        project.validate()?;
        Ok(project)
    }

    fn validate(&self) -> io::Result<()> {
        if self.schema_version != 1 && self.schema_version != 2 {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                crate::ui_format!(
                    "Unsupported project schema {}",
                    "Versión de proyecto incompatible: {}",
                    self.schema_version
                ),
            ));
        }
        let mut local_ids = HashSet::new();
        for item in &self.local {
            if self.schema_version != 2 || !item.valid() || !local_ids.insert(&item.hash) {
                return Err(io::Error::other(crate::i18n::text(
                    "Invalid local PNG or framing metadata",
                    "PNG local o metadatos de encuadre no válidos",
                )));
            }
        }
        let mut ids = HashSet::new();
        for list in &self.targets {
            if list.target_id.trim().is_empty() || !ids.insert(&list.target_id) {
                return Err(io::Error::new(
                    ErrorKind::InvalidData,
                    crate::i18n::text("Empty or duplicate target", "Destino vacío o duplicado"),
                ));
            }
            let mut seen = HashSet::new();
            for art in &list.order {
                if [&art.pack_id, &art.asset_id, &art.pack_version]
                    .iter()
                    .any(|id| id.trim().is_empty())
                    || !seen.insert(art)
                {
                    return Err(io::Error::new(
                        ErrorKind::InvalidData,
                        crate::i18n::text(
                            "Incomplete or duplicate artwork reference",
                            "Referencia de obra incompleta o duplicada",
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn order(&self, target: &str) -> &[Artwork] {
        self.targets
            .iter()
            .find(|list| list.target_id == target)
            .map_or(&[], |list| list.order.as_slice())
    }

    pub fn add_local(&mut self, work: LocalWork) {
        self.schema_version = 2;
        let art = work.art();
        if !self.local.iter().any(|a| a.hash == work.hash) {
            self.local.push(work);
        }
        self.include(&art);
    }

    pub fn move_art(&mut self, target: &str, art: &Artwork, direction: Direction) -> bool {
        let Some(list) = self
            .targets
            .iter_mut()
            .find(|list| list.target_id == target)
        else {
            return false;
        };
        let Some(index) = list.order.iter().position(|item| item == art) else {
            return false;
        };
        let next = match direction {
            Direction::Up if index > 0 => index - 1,
            Direction::Down if index + 1 < list.order.len() => index + 1,
            _ => return false,
        };
        list.order.swap(index, next);
        true
    }
}

pub fn load(folder: &Path) -> io::Result<Option<Project>> {
    match fs::read(folder.join("project.json")) {
        Ok(bytes) => Project::decode(&bytes).map(Some),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

pub fn save(folder: &Path, previous: Option<&Project>, draft: &Project) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(folder.join("project.lock"))?;
    lock.try_lock().map_err(io::Error::other)?;
    if load(folder)?.as_ref() != previous {
        return Err(io::Error::other(crate::i18n::text(
            "The saved project changed. Reopen it before saving.",
            "El proyecto guardado cambió. Vuelve a abrirlo antes de guardar.",
        )));
    }
    draft.validate()?;
    if previous.is_some_and(|p| p.schema_version == 1) && draft.schema_version == 2 {
        let mut backup = NamedTempFile::new_in(folder)?;
        backup.write_all(&fs::read(folder.join("project.json"))?)?;
        backup.as_file().sync_all()?;
        if let Err(e) = backup.persist_noclobber(folder.join("project.before-png.json"))
            && (e.error.kind() != ErrorKind::AlreadyExists
                || fs::read(folder.join("project.before-png.json"))?
                    != fs::read(folder.join("project.json"))?)
        {
            return Err(e.error);
        }
    }
    let mut temp = NamedTempFile::new_in(folder)?;
    serde_json::to_writer_pretty(&mut temp, draft)?;
    temp.write_all(b"\n")?;
    temp.as_file().sync_all()?;
    temp.persist(folder.join("project.json"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopen_keeps_order_and_stale_writer_cannot_replace_it() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let original = Project::sample();
        let mut draft = original.clone();
        let first = original.order(TARGET)[0].clone();
        assert!(!draft.move_art(TARGET, &first, Direction::Up));
        assert!(draft.move_art(TARGET, &first, Direction::Down));
        assert_eq!(draft.order(TARGET)[1], first);
        assert_eq!(load(folder).unwrap(), None);
        save(folder, None, &original).unwrap();
        save(folder, Some(&original), &draft).unwrap();
        assert!(save(folder, Some(&original), &original).is_err());
        assert_eq!(load(folder).unwrap(), Some(draft));
    }

    #[test]
    fn empty_single_and_missing_art_are_not_replaced_by_samples() {
        let mut project = Project::sample();
        project.targets[0].order.truncate(1);
        project.targets[0].order[0].pack_version = "unavailable".into();
        let art = project.order(TARGET)[0].clone();
        assert!(!project.move_art(TARGET, &art, Direction::Down));
        assert_eq!(
            Project::decode(&serde_json::to_vec(&project).unwrap()).unwrap(),
            project
        );
        project.targets[0].order.clear();
        assert!(!project.move_art(TARGET, &art, Direction::Up));
        assert!(project.order(TARGET).is_empty());
    }

    #[test]
    fn unreadable_projects_remain_untouched() {
        let folder = tempfile::tempdir().unwrap();
        let mut invalid = Project::sample();
        let same = invalid.order(TARGET)[0].clone();
        invalid.targets[0].order.push(same);
        for bytes in [
            serde_json::to_vec(&invalid).unwrap(),
            br#"{"schema_version":3,"targets":[]}"#.to_vec(),
            b"{".to_vec(),
        ] {
            let path = folder.path().join("project.json");
            fs::write(&path, &bytes).unwrap();
            assert!(load(folder.path()).is_err());
            assert!(save(folder.path(), None, &Project::sample()).is_err());
            assert_eq!(fs::read(path).unwrap(), bytes);
        }
    }
}
