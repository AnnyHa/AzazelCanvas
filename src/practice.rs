use crate::framing::Frame;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Art {
    Copper,
    Mist,
}
impl Art {
    pub fn title(self) -> &'static str {
        match self {
            Self::Copper => "Copper tide",
            Self::Mist => "Mist atlas",
        }
    }
    pub fn pack(self) -> &'static str {
        match self {
            Self::Copper => "Cantarella",
            Self::Mist => "Shorekeeper",
        }
    }
    pub fn index(self) -> usize {
        match self {
            Self::Copper => 0,
            Self::Mist => 1,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub order: Vec<Art>,
    pub frames: [Frame; 2],
}
impl Default for Selection {
    fn default() -> Self {
        Self {
            order: vec![Art::Copper],
            frames: [Frame::default(); 2],
        }
    }
}
impl Selection {
    pub fn names(&self) -> String {
        if self.order.is_empty() {
            "Original".into()
        } else {
            self.order
                .iter()
                .map(|a| a.title())
                .collect::<Vec<_>>()
                .join(" / ")
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Update {
    #[default]
    Ready,
    Offline,
    Available,
    Incompatible,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Practice {
    #[serde(default)]
    pub contracts: crate::fixture_contract::Contracts,
    #[serde(default)]
    pub files: crate::fixture_files::FileLab,
    #[serde(default)]
    pub incompatible: bool,
    version: u8,
    pub added: bool,
    pub current: Selection,
    pub draft: Selection,
    pub previous: Option<Selection>,
    pub observed: bool,
    pub guide: bool,
    pub conflict: bool,
    pub interrupted: bool,
    pub update: Update,
    pub revision: u32,
    #[serde(default)]
    pub live: bool,
    #[serde(default)]
    pub generation: u64,
    #[serde(default)]
    pub reloaded: Option<u64>,
    #[serde(default)]
    pub seen: Option<u64>,
}
impl Default for Practice {
    fn default() -> Self {
        Self {
            version: 1,
            contracts: Default::default(),
            files: Default::default(),
            incompatible: false,
            added: false,
            current: Selection::default(),
            draft: Selection::default(),
            previous: None,
            observed: false,
            guide: true,
            conflict: false,
            interrupted: false,
            update: Update::Ready,
            revision: 1,
            live: false,
            generation: 0,
            reloaded: None,
            seen: None,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Action {
    Live,
    Reload,
    Seen,
    Scenario(crate::fixture_contract::Scenario),
    Fixture(crate::fixture_files::FileCase),
    Inspect,
    Source(u8),
    Adopt(bool),
    RestoreTree,
    Import,
    Choose(Art),
    Include(Art),
    Remove(Art),
    Move(Art, i8),
    Original,
    Frame(Art, Frame),
    Guide,
    Apply,
    Undo,
    Observe,
    Conflict,
    Keep,
    Replace,
    Interrupt,
    Recover,
    Offline,
    Check,
    Patch,
    Incompatible,
}
impl Practice {
    pub fn changes(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if self.current.order != self.draft.order {
            lines.push(crate::ui_format!(
                "Order: {} → {}",
                "Orden: {} → {}",
                self.current.names(),
                self.draft.names()
            ));
        }
        for art in [Art::Copper, Art::Mist] {
            let a = self.current.frames[art.index()];
            let b = self.draft.frames[art.index()];
            for (label, x, y) in [
                ("Horizontal", a.x, b.x),
                ("Vertical", a.y, b.y),
                (crate::i18n::text("Zoom", "Ampliación"), a.zoom, b.zoom),
            ] {
                if x != y {
                    lines.push(format!("{} / {label}: {x}% → {y}%", art.title()));
                }
            }
        }
        lines
    }
    pub fn can_apply(&self) -> bool {
        self.current != self.draft
            && !self.conflict
            && !self.interrupted
            && !self.incompatible
            && !self.live
    }
    fn validate(&self) -> io::Result<()> {
        if self.version != 1
            || self.revision == 0
            || self.contracts.aspect > 2
            || [
                Some(&self.current),
                Some(&self.draft),
                self.previous.as_ref(),
            ]
            .into_iter()
            .flatten()
            .any(|s| {
                s.order.len() > 2
                    || s.order.len() == 2 && s.order[0] == s.order[1]
                    || !self.added && s.order.contains(&Art::Mist)
                    || s.frames.iter().any(|f| !f.valid())
            })
        {
            return Err(io::Error::other(crate::i18n::text(
                "Unrecognized or invalid practice workspace",
                "Espacio de práctica no válido",
            )));
        }
        Ok(())
    }
    pub fn act(&mut self, action: Action) -> io::Result<()> {
        use Action::*;
        if self.interrupted && !matches!(action, Recover) {
            return Err(io::Error::other(crate::i18n::text(
                "Recover the simulated interrupted operation first",
                "Recupera primero la operación interrumpida",
            )));
        }
        match action {
            Live => {
                self.live = !self.live;
            }
            Reload => {
                if !self.live {
                    return Err(io::Error::other(crate::i18n::text(
                        "Enter the simulated session first",
                        "Inicia primero la sesión simulada",
                    )));
                }
                self.reloaded = Some(self.generation);
            }
            Seen => {
                if !self.live || self.reloaded != Some(self.generation) {
                    return Err(io::Error::other(crate::i18n::text(
                        "Reload the current fixture generation first",
                        "Recarga primero la generación actual del ejemplo",
                    )));
                }
                self.seen = Some(self.generation);
            }
            Scenario(cmd) => self.contracts.transact(cmd)?,
            Fixture(case) => self.files = crate::fixture_files::FileLab::fixture(case),
            Inspect => self.files.inspect(),
            Source(id) => self.files.source(id)?,
            Adopt(stop) => self.files.adopt(stop)?,
            RestoreTree => self.files.restore()?,
            Import => self.added = true,
            Choose(a) | Include(a) | Remove(a) | Move(a, _) | Frame(a, _)
                if a == Art::Mist && !self.added =>
            {
                return Err(io::Error::other(crate::i18n::text(
                    "Add Shorekeeper to the practice library first",
                    "Agrega primero a Shorekeeper a la biblioteca de práctica",
                )));
            }
            Choose(a) => self.draft.order = vec![a],
            Include(a) => {
                if !self.draft.order.contains(&a) {
                    self.draft.order.push(a)
                }
            }
            Remove(a) => self.draft.order.retain(|v| *v != a),
            Move(a, d) => {
                let i = self
                    .draft
                    .order
                    .iter()
                    .position(|v| *v == a)
                    .ok_or_else(|| {
                        io::Error::other(crate::i18n::text(
                            "Work is not included",
                            "La obra no está incluida",
                        ))
                    })?;
                let j = i
                    .checked_add_signed(d as isize)
                    .filter(|j| *j < self.draft.order.len())
                    .ok_or_else(|| {
                        io::Error::other(crate::i18n::text(
                            "Already at the end of the list",
                            "Ya está al final de la lista",
                        ))
                    })?;
                self.draft.order.swap(i, j);
            }
            Original => self.draft.order.clear(),
            Frame(a, f) => {
                if !f.valid() {
                    return Err(io::Error::other(crate::i18n::text(
                        "Invalid frame",
                        "Encuadre no válido",
                    )));
                }
                self.draft.frames[a.index()] = f;
            }
            Guide => self.guide = !self.guide,
            Apply => {
                if !self.can_apply() {
                    return Err(io::Error::other(crate::i18n::text(
                        "No applicable change, or a conflict or compatibility issue remains",
                        "No hay cambios aplicables o queda un conflicto o incompatibilidad",
                    )));
                }
                self.previous = Some(std::mem::replace(&mut self.current, self.draft.clone()));
                self.generation = self.generation.checked_add(1).ok_or_else(|| {
                    io::Error::other(crate::i18n::text(
                        "Generation limit reached",
                        "Se alcanzó el límite de generaciones",
                    ))
                })?;
                self.observed = false;
            }
            Undo => {
                if self.conflict || self.incompatible || self.live {
                    return Err(io::Error::other(crate::i18n::text(
                        "Resolve the conflict or restore compatibility first",
                        "Primero resuelve el conflicto o restaura la compatibilidad",
                    )));
                }
                let keep = self.current != self.draft;
                self.current = self.previous.take().ok_or_else(|| {
                    io::Error::other(crate::i18n::text(
                        "No change to undo",
                        "No hay cambios para deshacer",
                    ))
                })?;
                self.generation = self.generation.checked_add(1).ok_or_else(|| {
                    io::Error::other(crate::i18n::text(
                        "Generation limit reached",
                        "Se alcanzó el límite de generaciones",
                    ))
                })?;
                if !keep {
                    self.draft = self.current.clone()
                }
                self.observed = false;
            }
            Observe => self.observed = true,
            Conflict => {
                if !self.added {
                    return Err(io::Error::other(crate::i18n::text(
                        "Two packs are required",
                        "Se requieren dos paquetes",
                    )));
                }
                self.conflict = true;
            }
            Keep => self.conflict = false,
            Replace => {
                if !self.conflict {
                    return Err(io::Error::other(crate::i18n::text(
                        "No conflict to resolve",
                        "No hay conflictos por resolver",
                    )));
                }
                self.conflict = false;
                self.draft.order = vec![Art::Mist];
            }
            Interrupt => {
                if !self.can_apply() {
                    return Err(io::Error::other(crate::i18n::text(
                        "Prepare a valid pending change first",
                        "Primero prepara un cambio válido",
                    )));
                }
                self.interrupted = true;
            }
            Recover => self.interrupted = false,
            Offline => self.update = Update::Offline,
            Check => self.update = Update::Available,
            Patch => {
                if self.update != Update::Available {
                    return Err(io::Error::other(crate::i18n::text(
                        "Check for a practice patch first",
                        "Busca antes una corrección de práctica",
                    )));
                }
                self.revision += 1;
                self.update = Update::Ready;
                self.incompatible = false;
                self.observed = false;
            }
            Incompatible => {
                self.update = Update::Incompatible;
                self.incompatible = true;
            }
        }
        Ok(())
    }
    pub fn load(folder: &Path) -> io::Result<Self> {
        match fs::read(folder.join("practice.json")) {
            Ok(bytes) => {
                let s: Self = serde_json::from_slice(&bytes)?;
                s.validate()?;
                Ok(s)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    pub fn commit(&mut self, action: Action, folder: &Path) -> io::Result<()> {
        let mut next = self.clone();
        next.act(action)?;
        next.validate()?;
        fs::create_dir_all(folder)?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(folder.join("practice.lock"))?;
        lock.try_lock().map_err(io::Error::other)?;
        if Self::load(folder)? != *self {
            return Err(io::Error::other(crate::i18n::text(
                "Practice changed in another window. Reopen the practice workspace.",
                "La práctica cambió en otra ventana. Vuelve a abrirla.",
            )));
        }
        let mut tmp = tempfile::NamedTempFile::new_in(folder)?;
        serde_json::to_writer_pretty(&mut tmp, &next)?;
        tmp.flush()?;
        tmp.as_file().sync_all()?;
        tmp.persist(folder.join("practice.json"))?;
        *self = next;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn staged_recovery_undo_and_update_preserve_work() {
        let d = tempfile::tempdir().unwrap();
        let mut p = Practice::default();
        let original = p.current.clone();
        for a in [
            Action::Import,
            Action::Include(Art::Mist),
            Action::Move(Art::Mist, -1),
            Action::Conflict,
        ] {
            p.commit(a, d.path()).unwrap();
        }
        assert!(p.commit(Action::Apply, d.path()).is_err());
        p.commit(Action::Keep, d.path()).unwrap();
        p.commit(Action::Interrupt, d.path()).unwrap();
        p = Practice::load(d.path()).unwrap();
        assert!(p.interrupted);
        assert_eq!(p.current, original);
        for a in [
            Action::Recover,
            Action::Apply,
            Action::Observe,
            Action::Original,
            Action::Undo,
        ] {
            p.commit(a, d.path()).unwrap();
        }
        assert!(!p.observed);
        assert!(p.draft.order.is_empty());
        assert_eq!(p.current, original);
        assert!(p.added);
        for a in [
            Action::Incompatible,
            Action::Offline,
            Action::Check,
            Action::Patch,
            Action::Apply,
        ] {
            p.commit(a, d.path()).unwrap();
        }
        assert_eq!(p.revision, 2);
        assert!(p.current.order.is_empty());
    }

    #[test]
    fn observation_is_not_inherited_and_checking_a_catalog_does_not_restore_compatibility() {
        let mut p = Practice::default();
        for action in [
            Action::Import,
            Action::Choose(Art::Mist),
            Action::Incompatible,
            Action::Offline,
            Action::Check,
        ] {
            p.act(action).unwrap();
        }
        assert!(!p.can_apply());
        p.act(Action::Patch).unwrap();
        p.act(Action::Apply).unwrap();
        p.act(Action::Live).unwrap();
        assert!(p.act(Action::Seen).is_err());
        p.act(Action::Reload).unwrap();
        p.act(Action::Seen).unwrap();
        let seen = p.seen;
        p.act(Action::Original).unwrap();
        assert!(!p.can_apply());
        assert!(p.act(Action::Undo).is_err());
        p.act(Action::Live).unwrap();
        p.act(Action::Undo).unwrap();
        assert_ne!(seen, Some(p.generation));
        assert!(p.draft.order.is_empty());
    }
}
