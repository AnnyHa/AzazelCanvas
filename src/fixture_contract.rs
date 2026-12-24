//! Deterministic, offline fixtures. These tokens are not signatures or compatibility evidence.
use crate::framing::Frame;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Package {
    UnsafePath,
    ProfileCollision,
    Historical,
    Panoramic,
    Altered,
    Untrusted,
    Future,
    Partial,
    Independent,
    RepairMap,
    RepairArt,
}
impl Package {
    pub fn label(self) -> &'static str {
        match self {
            Self::UnsafePath => crate::i18n::text(
                "ZIP path outside library",
                "Ruta ZIP fuera de la biblioteca",
            ),
            Self::ProfileCollision => crate::i18n::text(
                "Changed profile, same revision",
                "Perfil distinto, misma revisión",
            ),
            Self::Historical => crate::i18n::text("Historical pack", "Paquete histórico"),
            Self::Panoramic => "32:9 variant",
            Self::Altered => crate::i18n::text("Altered payload", "Contenido alterado"),
            Self::Untrusted => crate::i18n::text("Unknown signer", "Firmante desconocido"),
            Self::Future => crate::i18n::text("Future schema", "Esquema posterior"),
            Self::Partial => crate::i18n::text("Unsupported mask", "Máscara incompatible"),
            Self::Independent => {
                crate::i18n::text("New character card", "Nueva tarjeta de personaje")
            }
            Self::RepairMap => crate::i18n::text("Mapping-only patch", "Parche de asignación"),
            Self::RepairArt => crate::i18n::text("Single-art patch", "Parche de una obra"),
        }
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum RatioRule {
    #[default]
    Inherit,
    Recommended,
    Custom,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Contracts {
    pub variants: BTreeMap<String, String>,
    pub card: bool,
    pub previous_card: Option<bool>,
    pub online: bool,
    pub base_clean: bool,
    pub newer_editor: bool,
    pub supported_environment: bool,
    pub aspect: u8,
    pub rules: [RatioRule; 3],
    pub map_revision: u8,
    pub art_revision: u8,
    pub pending_card: bool,
    pub last: String,
    pub clip: bool,
    pub budget: bool,
    pub mapping: u8,
    pub assignments: Vec<String>,
}
impl Default for Contracts {
    fn default() -> Self {
        Self {
            variants: BTreeMap::new(),
            card: false,
            previous_card: None,
            online: true,
            base_clean: true,
            newer_editor: false,
            supported_environment: true,
            aspect: 0,
            rules: [RatioRule::Inherit; 3],
            map_revision: 1,
            art_revision: 1,
            pending_card: false,
            last: crate::i18n::text("No fixture selected.", "Sin ejemplo seleccionado.").into(),
            clip: false,
            budget: false,
            mapping: 0,
            assignments: vec!["Copper tide".into(), "Mist atlas".into()],
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Scenario {
    Import(Package),
    ApplyCard,
    UndoCard,
    Network,
    Base,
    Reader,
    Environment,
    Aspect,
    Rule(RatioRule),
    ResetPrefs,
    Budget,
    Clip,
    Merge,
    Split,
    ResolveMapping(bool),
}
impl Contracts {
    pub const RATIOS: [&'static str; 3] = ["16:9", "21:9", "32:9"];
    pub fn effective(&self, general: Frame) -> Frame {
        match self.rules[self.aspect as usize] {
            RatioRule::Inherit => general,
            RatioRule::Recommended => Frame::default(),
            RatioRule::Custom => Frame {
                x: 70,
                y: 40,
                zoom: 150,
            },
        }
    }
    pub fn transact(&mut self, cmd: Scenario) -> io::Result<()> {
        use Package::*;
        use Scenario::*;
        self.last=match cmd{
            Import(pack)=>match pack{
                Historical|Panoramic|Independent|Partial=>{
                    let (id,hash)=match pack{Historical=>("P1/1/DX11/HD/16:9","source-a"),Panoramic=>("P1/1/DX11/HD/32:9","source-a"),Partial=>("P5/1/DX11/HD/16:9","source-b"),_=>("P6/1/DX11/HD/16:9","source-c")};
                    let duplicate=self.variants.get(id).is_some_and(|v|v==hash);self.variants.insert(id.into(),hash.into());
                    self.pending_card|=!duplicate&&!self.card&&matches!(pack,Independent|Partial);
                    if duplicate{crate::i18n::text("Already in the fixture gallery. No new source or installation.", "Ya está en la galería de práctica. No hay fuentes ni instalaciones nuevas.")}else if pack==Partial{crate::i18n::text("Supported card staged separately. Unsupported linked mask omitted; review before applying.", "Se preparó la tarjeta compatible por separado. Se omitió la máscara incompatible. Revisa antes de aplicar.")}else{crate::i18n::text("Fixture imported. Nothing applied.", "Ejemplo importado sin aplicar.")}
                }
                Altered=>return Err(io::Error::other(crate::i18n::text("Inventory hash mismatch. Existing revision preserved.", "La huella del inventario no coincide. Se conservó la revisión actual."))),
                UnsafePath=>return Err(io::Error::other(crate::i18n::text("Fixture entry escapes the library. Nothing extracted.", "La entrada sale de la biblioteca. No se extrajo nada."))),
                ProfileCollision=>return Err(io::Error::other(crate::i18n::text("Different fixture bytes for the same trusted profile revision. Keep the prior profile.", "El contenido de la misma revisión de confianza difiere. Conserva el perfil anterior."))),
                Untrusted=>return Err(io::Error::other(crate::i18n::text("Unknown fixture signer. No gallery entry or profile trust.", "Firmante desconocido. No se agrega a la galería ni se confía en el perfil."))),
                Future if !self.newer_editor=>return Err(io::Error::other(crate::i18n::text("Unsupported fixture schema. Keep the original; no writes.", "Esquema incompatible. Se conserva el original sin escribir."))),
                Future=>{self.variants.insert("P7/2/DX11/HD/16:9".into(),"source-d".into());crate::i18n::text("New reader accepted the fixture. Environment still needs its own check.", "El lector nuevo aceptó el ejemplo. Falta comprobar el entorno.")}
                RepairMap|RepairArt=>{
                    if !self.online{return Err(io::Error::other(crate::i18n::text("Offline. Catalog status unknown; retry explicitly.", "Sin conexión. Estado del catálogo desconocido. Reintenta manualmente.")))}
                    if !self.base_clean{return Err(io::Error::other(crate::i18n::text("Customized base. Nothing overwritten; use a verified full package.", "Base personalizada. No se sobrescribió nada. Usa un paquete completo verificado.")))}
                    if !self.supported_environment||self.mapping!=0{return Err(io::Error::other(crate::i18n::text("Environment or mapping needs review; patch not applied.", "Revisa el entorno o la asignación. No se aplicó el parche.")))}
                    if pack==RepairMap{self.map_revision=2;crate::i18n::text("Profile r2. Reused the same fixture texture; no art download.", "Perfil r2. Se reutilizó la textura sin descargar obras.")}else{self.art_revision=2;crate::i18n::text("Art r2. Fetched one fixture source and rebuilt the local array; order retained.", "Obra r2. Se obtuvo una fuente y se reconstruyó la matriz local sin cambiar el orden.")}
                }
            },
            ApplyCard=>{if !self.pending_card||!self.supported_environment||!self.base_clean{return Err(io::Error::other(crate::i18n::text("No independent card ready for this environment and base.", "No hay tarjeta independiente lista para este entorno y esta base.")))}self.previous_card=Some(self.card);self.card=true;self.pending_card=false;crate::i18n::text("Applied only the character card. Loading draft and current order are untouched.", "Solo se aplicó la tarjeta de personaje. El borrador de carga y su orden no cambiaron.")}
            UndoCard=>{self.card=self.previous_card.take().ok_or_else(||io::Error::other(crate::i18n::text("No card application to undo", "No hay tarjeta aplicada para deshacer")))?;crate::i18n::text("Restored the previous card. Loading draft unchanged.", "Se restauró la tarjeta anterior sin modificar el borrador.")}
            Network=>{self.online = !self.online;crate::i18n::text("Fixture connection changed.", "Cambió la conexión simulada.")}
            Base=>{self.base_clean = !self.base_clean;crate::i18n::text("Fixture file identity changed; no files downloaded.", "Cambió la identidad del archivo de prueba. No se descargaron archivos.")}
            Reader=>{self.newer_editor = !self.newer_editor;crate::i18n::text("Changed simulated reader. No automatic migration or install.", "Se cambió el lector simulado sin migrar ni instalar.")}
            Environment=>{self.supported_environment = !self.supported_environment;crate::i18n::text("Changed simulated build/backend. No prior observation certifies this combination.", "Se cambió la versión simulada. Ninguna observación previa certifica esta combinación.")}
            Aspect=>{self.aspect=(self.aspect+1)%3;crate::i18n::text("Changed preview viewport only.", "Solo cambió la vista previa.")}
            Rule(rule)=>{self.rules[self.aspect as usize]=rule;crate::i18n::text("Saved this aspect rule. Other ratios retain their own rules.", "Regla de proporción guardada. Las demás proporciones conservan sus reglas.")}
            ResetPrefs=>{self.rules=[RatioRule::Inherit;3];crate::i18n::text("Reset practice aspect preferences; packs, card and composition retained.", "Se restablecieron las proporciones de práctica sin cambiar paquetes, tarjeta ni composición.")}
            Budget=>{self.budget = !self.budget;crate::i18n::text("Changed fixture memory budget.", "Se cambió el límite de memoria de práctica.")}
            Clip=>{self.clip = !self.clip;crate::i18n::text("Changed fixture media type; the player uses a poster when the clip exceeds budget.", "Se cambió el tipo de contenido. Si el clip supera el límite se muestra una imagen fija.")}
            Merge=>{self.mapping=1;crate::i18n::text("Two destinations now share a resource. Select which assignment to keep before patching.", "Dos destinos comparten un recurso. Elige qué asignación conservar antes de aplicar el parche.")}
            Split=>{self.mapping=2;crate::i18n::text("The shared resource split. Review both proposed destinations before patching.", "El recurso se dividió. Revisa ambos destinos antes de aplicar el parche.")}
            ResolveMapping(alternate)=>{
                self.assignments=match self.mapping{
                    1=>vec![if alternate{"Mist atlas".into()}else{"Copper tide".into()}],
                    2=>{let first=self.assignments.first().cloned().unwrap_or_else(||"Original".into());vec![first.clone(),if alternate{"Original".into()}else{first}]},
                    _=>return Err(io::Error::other(crate::i18n::text("No mapping change to review", "No hay cambios de asignación que revisar")))
                };self.mapping=0;crate::i18n::text("Accepted the selected fixture assignments. Prior artwork remains in the library.", "Asignaciones de prueba aceptadas. La obra anterior sigue en la biblioteca.")
            }
        }.into();
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imports_patches_and_prefs_are_independent() {
        let mut c = Contracts::default();
        for p in [Package::Panoramic, Package::Historical, Package::Historical] {
            c.transact(Scenario::Import(p)).unwrap();
        }
        assert_eq!(c.variants.len(), 2);
        assert!(c.variants.values().all(|v| v == "source-a"));
        for p in [Package::Altered, Package::Untrusted, Package::Future] {
            let before = c.clone();
            assert!(c.transact(Scenario::Import(p)).is_err());
            assert_eq!(before, c);
        }
        c.transact(Scenario::Import(Package::Partial)).unwrap();
        c.transact(Scenario::ApplyCard).unwrap();
        assert!(c.card);
        c.transact(Scenario::UndoCard).unwrap();
        assert!(!c.card);
        for gate in [Scenario::Network, Scenario::Environment, Scenario::Base] {
            c.transact(gate).unwrap();
            assert!(c.transact(Scenario::Import(Package::RepairMap)).is_err());
            c.transact(gate).unwrap();
        }
        c.transact(Scenario::Import(Package::RepairMap)).unwrap();
        assert_eq!(c.art_revision, 1);
        let general = Frame {
            x: 25,
            y: 60,
            zoom: 125,
        };
        c.transact(Scenario::Aspect).unwrap();
        c.transact(Scenario::Rule(RatioRule::Custom)).unwrap();
        assert_ne!(c.effective(general), general);
        c.transact(Scenario::Rule(RatioRule::Recommended)).unwrap();
        assert_eq!(c.effective(general), Frame::default());
        c.transact(Scenario::Aspect).unwrap();
        assert_eq!(c.effective(general), general);
    }
}
