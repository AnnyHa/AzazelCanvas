//! An isolated virtual installation. Paths are fixture keys, never OS paths.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileCase {
    Manual,
    Modified,
    Ambiguous,
    UnknownJournal,
    WrongVolume,
    NoSpace,
    ForeignOwner,
    SharedRoot,
}
impl FileCase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => crate::i18n::text("Exact manual copy", "Copia manual exacta"),
            Self::Modified => crate::i18n::text("Modified manual copy", "Copia manual modificada"),
            Self::Ambiguous => {
                crate::i18n::text("Two matching sources", "Dos fuentes coincidentes")
            }
            Self::UnknownJournal => {
                crate::i18n::text("Newer journal format", "Formato de registro más reciente")
            }
            Self::WrongVolume => crate::i18n::text("Wrong volume", "Volumen incorrecto"),
            Self::NoSpace => crate::i18n::text(
                "Insufficient staging space",
                "Espacio de preparación insuficiente",
            ),
            Self::ForeignOwner => crate::i18n::text("Occupied destination", "Destino ocupado"),
            Self::SharedRoot => {
                crate::i18n::text("Two installations, one root", "Dos instalaciones, una raíz")
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tree {
    pub files: BTreeMap<String, String>,
    pub managed: bool,
}
fn manual() -> Tree {
    Tree {
        files: [
            ("Playlist.ini".into(), "selector-r1".into()),
            ("Background.dds".into(), "copper-r1".into()),
        ]
        .into_iter()
        .collect(),
        managed: false,
    }
}
fn replacement() -> Tree {
    Tree {
        files: [
            ("Playlist.ini".into(), "selector-r1".into()),
            ("Background.dds".into(), "mist-r1".into()),
        ]
        .into_iter()
        .collect(),
        managed: true,
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileLab {
    pub case: FileCase,
    pub active: Option<Tree>,
    pub backup: Option<Tree>,
    pub journal: bool,
    pub source: Option<u8>,
    pub status: String,
}
impl Default for FileLab {
    fn default() -> Self {
        Self::fixture(FileCase::Manual)
    }
}
impl FileLab {
    pub fn fixture(case: FileCase) -> Self {
        let mut tree = manual();
        if case == FileCase::Modified {
            tree.files.insert("Notes.txt".into(), "foreign".into());
        }
        Self {
            case,
            active: Some(tree),
            backup: None,
            journal: false,
            source: None,
            status: crate::i18n::text("Not inspected", "Sin inspeccionar").into(),
        }
    }
    fn check(&self) -> io::Result<()> {
        let err = match self.case {
            FileCase::UnknownJournal => Some(crate::i18n::text(
                "Unsupported journal version. No writes.",
                "Versión de registro incompatible. No se escribirá nada.",
            )),
            FileCase::WrongVolume => Some(crate::i18n::text(
                "Volume identity differs. No writes.",
                "El volumen no coincide. No se escribirá nada.",
            )),
            FileCase::NoSpace => Some(crate::i18n::text(
                "Not enough staging space. No writes.",
                "Falta espacio de preparación. No se escribirá nada.",
            )),
            FileCase::ForeignOwner => Some(crate::i18n::text(
                "A third party owns the destination. No writes.",
                "El destino pertenece a un tercero. No se escribirá nada.",
            )),
            FileCase::SharedRoot => Some(crate::i18n::text(
                "Two fixture installations resolve to one physical root. Export separately; no shared write.",
                "Dos instalaciones simuladas comparten la ruta física. Expórtalas por separado.",
            )),
            _ => None,
        };
        if let Some(msg) = err {
            return Err(io::Error::other(msg));
        }
        Ok(())
    }
    pub fn inspect(&mut self) {
        self.status = if self.journal {
            crate::i18n::text(
                "Interrupted: previous tree is in backup",
                "Interrupción: los archivos anteriores están en el respaldo",
            )
        } else if self.active == Some(replacement()) {
            crate::i18n::text(
                "Managed fixture: receipt and files match",
                "Ejemplo administrado: el registro coincide con los archivos",
            )
        } else if self.active == Some(manual()) && self.case == FileCase::Ambiguous {
            crate::i18n::text(
                "Two matching source revisions. Select a source for viewing only.",
                "Hay dos revisiones coincidentes. Selecciona una fuente para consultarla.",
            )
        } else if self.active == Some(manual()) {
            crate::i18n::text(
                "Manual fixture: exact file inventory; not managed",
                "Ejemplo manual: inventario exacto, sin administrar",
            )
        } else {
            crate::i18n::text(
                "Incomplete or modified. Keep existing files.",
                "Incompleto o modificado. Conserva los archivos actuales.",
            )
        }
        .into();
    }
    pub fn source(&mut self, id: u8) -> io::Result<()> {
        if self.case != FileCase::Ambiguous || !(1..=2).contains(&id) {
            return Err(io::Error::other(crate::i18n::text(
                "No such source choice",
                "Fuente no disponible",
            )));
        }
        self.source = Some(id);
        self.status = crate::ui_format!(
            "Viewing source {id}; ownership has not changed.",
            "Vista de la fuente {id}. No cambió la gestión."
        );
        Ok(())
    }
    pub fn adopt(&mut self, interrupt: bool) -> io::Result<()> {
        self.check()?;
        if self.active != Some(manual())
            || self.backup.is_some()
            || self.case == FileCase::Ambiguous
        {
            return Err(io::Error::other(crate::i18n::text(
                "Cannot adopt a modified, ambiguous or already managed copy",
                "No se puede adoptar una copia modificada, ambigua o ya administrada",
            )));
        }
        self.backup = self.active.take();
        self.journal = true;
        if interrupt {
            self.status = crate::i18n::text(
                "Interrupted after moving the manual tree. Recover before continuing.",
                "Interrupción después de mover los archivos manuales. Recupera antes de continuar.",
            )
            .into();
        } else {
            self.active = Some(replacement());
            self.journal = false;
            self.status = crate::i18n::text(
                "Managed fixture written; manual backup retained.",
                "Ejemplo administrado guardado. Se conservó el respaldo manual.",
            )
            .into();
        }
        Ok(())
    }
    pub fn restore(&mut self) -> io::Result<()> {
        self.check()?;
        if self.backup.is_none() && !self.journal && self.active == Some(manual()) {
            self.status = crate::i18n::text(
                "Manual tree already intact.",
                "Los archivos manuales ya están intactos.",
            )
            .into();
            return Ok(());
        }
        if self.backup != Some(manual())
            || self.active.as_ref().is_some_and(|t| *t != replacement())
        {
            return Err(io::Error::other(crate::i18n::text(
                "Cannot verify the backup or destination; no writes",
                "No se puede verificar el respaldo o el destino. No se escribirá nada",
            )));
        }
        self.active = self.backup.take();
        self.journal = false;
        self.status = crate::i18n::text(
            "Restored exact manual tree without claiming ownership.",
            "Se restauraron los archivos manuales sin asumir su gestión.",
        )
        .into();
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_failed_and_interrupted_trees_are_preserved() {
        for case in [
            FileCase::Modified,
            FileCase::Ambiguous,
            FileCase::UnknownJournal,
            FileCase::WrongVolume,
            FileCase::NoSpace,
            FileCase::ForeignOwner,
            FileCase::SharedRoot,
        ] {
            let mut f = FileLab::fixture(case);
            if case == FileCase::Ambiguous {
                f.source(2).unwrap();
            }
            let base = f.clone();
            assert!(f.adopt(false).is_err());
            assert_eq!(f, base);
        }
        for interrupted in [true, false] {
            let mut f = FileLab::default();
            f.adopt(interrupted).unwrap();
            assert_eq!(f.journal, interrupted);
            f.restore().unwrap();
            f.restore().unwrap();
            assert_eq!(f.active, Some(manual()));
            assert!(f.backup.is_none());
        }
    }
}
