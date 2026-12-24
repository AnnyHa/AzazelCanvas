use super::*;
use azazel_canvas::{adaptive::SCENES, installed};
use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::menu::{DropdownMenu, PopupMenuItem};
use library::{GLOBALS, Inventory, Preferences};
use std::time::Duration;
use studio_ui as ui;
#[cfg(feature = "connected")]
mod pair_ui;

#[derive(Clone)]
struct CardPortrait {
    image: Option<Arc<Image>>,
    initials: String,
}
impl CardPortrait {
    fn new(pack: &library::Pack) -> Self {
        let initials = pack
            .character
            .split_whitespace()
            .filter_map(|word| word.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase();
        Self {
            initials,
            image: pack
                .cover
                .as_ref()
                .map(|c| Arc::new(Image::from_bytes(ImageFormat::Png, c.thumbnail().to_vec()))),
        }
    }
    fn view(&self, side: f32) -> Div {
        let tile = h_flex()
            .size(px(side))
            .flex_none()
            .overflow_hidden()
            .rounded_md()
            .items_center()
            .justify_center()
            .bg(rgb(ui::MAT));
        if let Some(image) = &self.image {
            tile.child(
                img(image.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            )
        } else {
            tile.child(
                div()
                    .font_semibold()
                    .text_lg()
                    .text_color(rgb(ui::MUTED))
                    .child(self.initials.clone()),
            )
        }
    }
}

#[derive(Clone)]
struct DragPack {
    id: String,
    title: String,
    description: String,
    order: Arc<[String]>,
    position: usize,
    portrait: CardPortrait,
}
fn grip() -> Div {
    let mut dots = v_flex().gap(px(4.));
    for _ in 0..3 {
        let dot = || div().size(px(4.)).rounded_full().bg(rgb(ui::MUTED));
        dots = dots.child(h_flex().gap(px(4.)).child(dot()).child(dot()));
    }
    h_flex()
        .size(px(ui::ACTION_HEIGHT))
        .items_center()
        .justify_center()
        .child(dots)
}
impl Render for DragPack {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ui::selection(true, ui::PANEL)
            .w(px(310.))
            .p_2()
            .gap_1()
            .child(
                h_flex()
                    .items_center()
                    .child(grip())
                    .child(self.portrait.view(44.))
                    .gap_2()
                    .child(ui::title(self.title.clone())),
            )
            .child(div().text_sm().child(self.description.clone()))
            .child(div().text_sm().text_color(rgb(ui::SKY)).child(tr(
                "Drop to reorder · Esc to cancel",
                "Suelta para ordenar · Esc para cancelar",
            )))
    }
}

pub(super) struct Manager {
    pub section: Section,
    pub reference: Option<PathBuf>,
    data: PathBuf,
    language: Option<bool>,
    language_error: Option<String>,
    path: Entity<InputState>,
    saved: Option<Preferences>,
    draft: Preferences,
    inventory: Option<Result<Inventory, library::Problem>>,
    portraits: Vec<CardPortrait>,
    session: u64,
    generation: u64,
    checking: bool,
    conflict: bool,
    legacy_connection: bool,
    message: String,
    #[cfg(feature = "connected")]
    pair_status: String,
    pub(super) opening_art: bool,
    pub(super) focus_art: bool,
    selected: Option<String>,
    pub(super) collection_only: bool,
    menu: usize,
}

impl Manager {
    pub fn new(
        data: PathBuf,
        language: io::Result<Option<bool>>,
        w: &mut Window,
        cx: &mut Context<Editor>,
    ) -> Self {
        let path = cx.new(|cx| InputState::new(w, cx).placeholder(r"C:\…\WWMI\Mods"));
        cx.subscribe(&path, |e, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                e.check_path(cx);
            }
        })
        .detach();
        Self {
            section: Section::Library,
            reference: None,
            data,
            language: language.as_ref().ok().copied().flatten(),
            language_error: language.err().map(|err| err.to_string()),
            path,
            saved: None,
            draft: Default::default(),
            inventory: None,
            portraits: Vec::new(),
            session: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as u64,
            generation: 0,
            checking: false,
            conflict: false,
            legacy_connection: false,
            message: String::new(),
            #[cfg(feature = "connected")]
            pair_status: String::new(),
            opening_art: false,
            focus_art: false,
            selected: None,
            collection_only: false,
            menu: 0,
        }
    }
    fn inventory(&self) -> Option<&Inventory> {
        self.inventory.as_ref()?.as_ref().ok()
    }
    pub fn connected(&self) -> Option<PathBuf> {
        self.inventory()?;
        self.draft.folder.clone()
    }
    pub(super) fn artwork(&self, i: usize) -> Result<&library::Pack, String> {
        let inv = self.inventory().ok_or_else(|| {
            tr(
                "Connect a valid WWMI folder in Library.",
                "Conecta una carpeta WWMI válida en Biblioteca.",
            )
            .to_owned()
        })?;
        self.draft.preview_provider(
            inv,
            self.session,
            self.selected.as_deref(),
            SCENES[i].0,
            self.collection_only,
        )
    }
    pub(super) fn sources(&self) -> Vec<Option<library::Pack>> {
        (0..SCENES.len())
            .map(|i| self.artwork(i).ok().cloned())
            .collect()
    }
    pub(super) fn next_personal_collection(&mut self) -> bool {
        let Some(inv) = self.inventory() else {
            return false;
        };
        let next = self
            .order(inv)
            .into_iter()
            .map(|i| &inv.packs[i])
            .skip_while(|p| Some(&p.id) != self.selected.as_ref())
            .skip(1)
            .find(|p| {
                self.draft.visible(p)
                    && SCENES
                        .iter()
                        .any(|(id, _)| kind(id) != 1 && p.available(id))
            });
        let Some(pack) = next else { return false };
        self.selected = Some(pack.id.clone());
        true
    }
    fn has_art(&self) -> bool {
        self.inventory()
            .is_some_and(|inv| inv.packs.iter().any(|p| self.draft.visible(p)))
    }
    pub(super) fn no_art(&mut self, reason: &str) {
        self.section = Section::Library;
        self.message = reason.to_owned();
    }
    fn choose_visible(&mut self) {
        let Some(inv) = self.inventory() else { return };
        if inv
            .packs
            .iter()
            .any(|p| self.draft.visible(p) && Some(&p.id) == self.selected.as_ref())
        {
            return;
        }
        self.selected = self
            .order(inv)
            .into_iter()
            .map(|i| &inv.packs[i])
            .find(|p| self.draft.visible(p))
            .map(|p| p.id.clone());
        self.collection_only = false;
    }
    fn unhide_all(&mut self) {
        let Some(Ok(inv)) = &self.inventory else {
            return;
        };
        if self.draft.hidden_count(inv) == 0 {
            return;
        }
        self.draft.unhide_all(inv);
        self.choose_visible();
        self.message = if self.dirty() {
            tr("Collections visible in Canvas. Save preferences to keep this change. WWMI is unchanged.", "Colecciones visibles en Canvas. Guarda las preferencias para conservar el cambio. WWMI no cambió.")
        } else {
            tr("Collections visible in Canvas. WWMI is unchanged.", "Colecciones visibles en Canvas. WWMI no cambió.")
        }.into();
    }
    fn visibility(&mut self, id: &str, hidden: bool, others: bool) {
        let Some(Ok(inv)) = &self.inventory else {
            return;
        };
        if !inv.packs.iter().any(|p| p.id == id && !p.duplicate)
            || self.draft.hidden.contains(id) != hidden
        {
            self.message = tr(
                "Collection changed. Refresh Library.",
                "La colección cambió. Actualiza la Biblioteca.",
            )
            .into();
            return;
        }
        if others {
            self.draft.hide_others(inv, id);
            self.selected = Some(id.to_owned());
        } else if hidden {
            self.draft.hidden.remove(id);
            self.selected = Some(id.to_owned());
        } else {
            self.draft.hidden.insert(id.to_owned());
        }
        self.choose_visible();
        self.message=tr("Canvas draft updated. WWMI folders are unchanged. F10 cannot apply visibility preferences.", "Borrador actualizado. Las carpetas de WWMI no cambiaron. F10 no aplica las preferencias de visibilidad.").into();
    }
    fn dirty(&self) -> bool {
        let mut initial = self.saved.clone().unwrap_or_default();
        if let Some(inv) = self.inventory() {
            initial.reconcile(inv);
        }
        initial != self.draft || self.legacy_connection
    }
    fn order(&self, inv: &Inventory) -> Vec<usize> {
        let mut rows: Vec<_> = (0..inv.packs.len()).collect();
        rows.sort_by_key(|&i| {
            self.draft
                .order
                .iter()
                .position(|id| id == &inv.packs[i].id)
                .unwrap_or(usize::MAX)
        });
        rows
    }
    fn reload(&mut self) {
        self.collection_only = false;
        self.opening_art = false;
        self.generation += 1;
        self.checking = false;
        match library::load(&self.data) {
            Ok(saved) => {
                self.saved = saved;
                self.legacy_connection = false;
                self.draft = self.saved.clone().unwrap_or_default();
                self.conflict = false;
                self.message.clear();
                self.inventory = None;
                self.portraits.clear();
                if self.saved.is_none() {
                    match installed::load(&self.data.join("mods-folder.json")) {
                        Ok(Some(pref)) => {
                            self.legacy_connection = pref.folder.is_some();
                            self.draft.folder = pref.folder;
                        }
                        Ok(None) => {}
                        Err(e) => {
                            self.message = azazel_canvas::ui_format!(
                                "Previous location could not be read: {e}",
                                "No se pudo leer la ubicación anterior: {e}"
                            )
                        }
                    }
                }
            }
            Err(err) => {
                self.conflict = true;
                self.message = azazel_canvas::ui_format!(
                    "Saved preferences could not be read: {err}. The file is unchanged.",
                    "No se pudieron leer las preferencias: {err}. El archivo no cambió."
                );
            }
        }
    }
}

impl Editor {
    pub(super) fn start_manager(
        &mut self,
        initial: Option<PathBuf>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.manager.reload();
        if let Some(folder) = initial
            && self.manager.saved.is_none()
        {
            self.manager.draft.folder = Some(folder);
        }
        match library::reference(&self.project_root) {
            Ok(path) => self.manager.reference = path,
            Err(e) => {
                self.manager.message = azazel_canvas::ui_format!(
                    "Could not read the previous integration reference: {e}",
                    "No se pudo leer la referencia de integración anterior: {e}"
                )
            }
        }
        if let Some(root) = self.manager.draft.folder.clone() {
            self.manager.opening_art = !cfg!(feature = "connected");
            self.manager.section = if cfg!(feature = "connected") {
                Section::Library
            } else {
                Section::Immersive
            };
            self.manager
                .path
                .update(cx, |s, cx| s.set_value(root.display().to_string(), w, cx));
            self.scan(root, false, cx);
        } else {
            self.manager.path.update(cx, |s, cx| s.focus(w, cx));
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(3)).await;
                if this
                    .update(cx, |e, cx| {
                        if !e.busy
                            && !e.manager.checking
                            && !e.manager.inventory().is_some_and(|inv| inv.core.is_some())
                            && let Some(path) = e.manager.draft.folder.clone()
                        {
                            e.scan(path, false, cx);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
    fn scan(&mut self, path: PathBuf, connect: bool, cx: &mut Context<Self>) {
        let m = &mut self.manager;
        m.checking = true;
        m.generation += 1;
        let token = m.generation;
        let dir = m.data.clone();
        let expected = m.saved.clone();
        let previous = m.inventory().cloned();
        let task = cx.background_executor().spawn(async move {
            let result = if path.starts_with(&dir) || dir.starts_with(&path) {
                Err(library::Problem::Invalid(
                    tr(
                        "Choose a folder separate from Canvas data.",
                        "Elige una carpeta separada de los datos de Canvas.",
                    )
                    .into(),
                ))
            } else {
                #[cfg(feature = "connected")]
                let scan = library::pair::scan_cards;
                #[cfg(not(feature = "connected"))]
                let scan = library::scan_cards;
                scan(&path, previous.as_ref())
            };
            let prefs = library::load(&dir);
            #[cfg(feature = "connected")]
            let status = result
                .as_ref()
                .ok()
                .filter(|inv| inv.core.is_none() && inv.packs.len() == 2)
                .map(|_| library::pair::status(&path).unwrap_or_else(|err| err.to_string()))
                .unwrap_or_default();
            #[cfg(not(feature = "connected"))]
            let status = ();
            (path, result, prefs, status)
        });
        cx.spawn(async move |this, cx| {
            let (path, result, prefs,_status) = task.await;
            let _ = this.update(cx, |e, cx| {
                let m = &mut e.manager;
                if m.generation != token {
                    return;
                }
                m.checking = false;
                if m.saved == expected && prefs.as_ref().ok() != Some(&m.saved) {
                    m.conflict = true;
                }
                if connect && let Err(err) = &result {
                    m.opening_art=false;
                    m.message = azazel_canvas::ui_format!("{err} The previous connection was kept.", "{err} Se mantuvo la conexión anterior.");
                    cx.notify();
                    return;
                }
                if connect {
                    m.collection_only = false;
                    m.opening_art=true;
                    if m.draft.folder.as_ref() != Some(&path) {
                        m.draft.folder = Some(path);
                        m.selected = None;
                        e.adaptive = Default::default();
                    }
                    m.section = Section::Immersive;
                    m.message = if m.saved.as_ref().and_then(|s| s.folder.as_ref())
                        == m.draft.folder.as_ref()
                    {
                        tr("Folder verified.", "Carpeta verificada.")
                    } else {
                        tr("Folder verified. Save preferences to remember this connection.", "Carpeta verificada. Guarda las preferencias para recordar la conexión.")
                    }
                    .into();
                }
                #[cfg(feature="connected")]
                if m.pair_status!=_status {m.pair_status=_status;cx.notify();}
                let changed = m.inventory.as_ref() != Some(&result);
                if let Ok(inv) = &result {
                    m.draft.reconcile(inv);
                }
                if changed {
                    m.portraits=result.as_ref().map(|inv|inv.packs.iter().map(CardPortrait::new).collect()).unwrap_or_default();
                }
                m.inventory = Some(result);
                if !cfg!(feature = "connected") && m.inventory().is_some_and(|inv| inv.core.is_some()) {
                    m.opening_art = false;
                    m.section = Section::Library;
                    m.message = if m.dirty() {
                        tr("Azazel Core found. Check the collection names, then save and open the viewer.",
                           "Se encontró Azazel Core. Revisa las colecciones, guarda y abre el visor.")
                    } else {
                        tr("Reopen Canvas to view the layers.", "Vuelve a abrir Canvas para ver las capas.")
                    }.into();
                    cx.notify();
                    return;
                }
                if m.collection_only && matches!(m.section, Section::Immersive | Section::Studio)
                    && !m.inventory().is_some_and(|inv| inv.packs.iter().any(|p|
                        Some(&p.id) == m.selected.as_ref() && m.draft.visible(p)))
                {
                    m.no_art(tr("Collection unavailable. Choose another card.", "Colección no disponible. Elige otra tarjeta."));
                }
                m.choose_visible();
                if m.opening_art {
                    if m.has_art() && !e.busy {
                        e.load_adaptive(cx);
                        return;
                    }
                    m.opening_art=false;
                    m.section=Section::Library;
                    if m.inventory().is_some_and(|inv|!inv.packs.is_empty()) {
                        m.message=tr("No visible collection has a compatible local library. Review the cards below or choose Unhide.", "Ninguna colección visible tiene una biblioteca local compatible. Revisa las tarjetas o elige Mostrar.").into();
                    }
                }
                if changed
                    && !e.busy
                    && matches!(m.section, Section::Immersive | Section::Studio)
                    && m.has_art()
                    && !e.adaptive.matches_sources(&m.sources())
                {
                    e.load_adaptive(cx);
                    return;
                }
                if changed || connect || m.conflict {
                    cx.notify();
                }
            });
        })
        .detach();
        if connect || m.inventory.is_none() {
            cx.notify();
        }
    }
    fn check_path(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let value = self.manager.path.read(cx).value();
        self.scan(PathBuf::from(value.trim().trim_matches('"')), true, cx);
    }
    fn connect_path(&mut self, p: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.manager
            .path
            .update(cx, |s, cx| s.set_value(p.display().to_string(), w, cx));
        self.scan(p, true, cx);
    }
    fn browse(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        let dialog = cx.prompt_for_paths(PathPromptOptions {
            directories: true,
            files: false,
            multiple: false,
            prompt: Some(tr("Choose WWMI Mods folder", "Elige la carpeta Mods de WWMI").into()),
        });
        cx.notify();
        cx.spawn_in(w, async move |this, w| {
            let result = dialog
                .await
                .map_err(io::Error::other)
                .and_then(|r| r.map_err(io::Error::other));
            let _ = this.update_in(w, |e, w, cx| {
                e.busy = false;
                match result {
                    Ok(Some(v)) => {
                        if let Some(folder) = v.into_iter().next() {
                            e.connect_path(folder, w, cx);
                        }
                    }
                    Ok(None) => {}
                    Err(err) => {
                        e.manager.message = azazel_canvas::ui_format!(
                            "Folder picker failed: {err}",
                            "No se pudo elegir la carpeta: {err}"
                        )
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn navigate(&mut self, section: Section, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if !cfg!(feature = "connected") && matches!(section, Section::Immersive | Section::Studio)
            && self.manager.inventory().is_some_and(|inv| inv.core.is_some()) {
            self.manager.section = Section::Library;
            cx.notify();
            return;
        }
        if section == Section::Library
            && matches!(self.manager.section, Section::Immersive | Section::Studio)
            && let Some(n) = GLOBALS
                .iter()
                .position(|(id, _)| *id == SCENES[self.adaptive.selected].0)
        {
            self.manager.menu = n;
        }
        let from_library = self.manager.section == Section::Library;
        self.manager.section = section;
        self.manager.opening_art = false;
        if matches!(section, Section::Studio | Section::Immersive) {
            self.adaptive.collections = section == Section::Studio;
            self.echo_focus.focus(w, cx);
            if self.manager.has_art()
                && (from_library || !self.adaptive.matches_sources(&self.manager.sources()))
            {
                self.load_adaptive(cx);
            }
        }
        cx.notify();
    }
    fn open_card(&mut self, section: Section, w: &mut Window, cx: &mut Context<Self>) {
        self.manager.collection_only = true;
        self.adaptive.show_all();
        self.adaptive.pick_available = true;
        self.reset_art_scroll();
        self.navigate(section, w, cx);
    }
    fn focus_menu(&mut self, n: usize, cx: &mut Context<Self>) {
        self.manager.collection_only = false;
        self.manager.menu = n;
        if let Some(i) = SCENES.iter().position(|(id, _)| *id == GLOBALS[n].0) {
            self.adaptive.select_destination(i);
            self.reset_art_scroll();
        }
        cx.notify();
    }
    fn reset_art_scroll(&self) {
        for page in [Section::Immersive, Section::Studio] {
            if let Some(scroll) = self.scrolls.get(page.label(false)) {
                scroll.set_offset(Default::default());
            }
        }
    }
    fn persist(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let m = &mut self.manager;
        if m.conflict || self.busy || m.checking || (m.draft.folder.is_some() && m.inventory().is_none()) {
            return;
        }
        match library::save(&m.data, &m.saved, &m.draft) {
            Ok(()) => {
                m.saved = Some(m.draft.clone());
                m.legacy_connection = false;
                if !cfg!(feature = "connected") && m.inventory().is_some_and(|inv| inv.core.is_some()) {
                    match std::env::current_exe().and_then(|exe| {
                        let mut command = std::process::Command::new(exe);
                        if std::env::args_os().nth(1).is_some_and(|arg| arg == "--compact") {
                            command.arg("--compact");
                        }
                        command.spawn()
                    }) {
                        Ok(_) => w.remove_window(),
                        Err(err) => {
                            m.message = azazel_canvas::ui_format!(
                                "Connection saved. Reopen Canvas manually: {err}",
                                "Conexión guardada. Vuelve a abrir Canvas manualmente: {err}"
                            );
                            cx.notify();
                        }
                    }
                    return;
                }
                m.message = tr("Saved in Canvas only. No game files changed. F10 reloads WWMI files, not these preferences.", "Guardado solo en Canvas. Los archivos del juego no cambiaron. F10 recarga los archivos de WWMI, no estas preferencias.").into();
            }
            Err(e) => {
                m.message = azazel_canvas::ui_format!(
                    "Preferences not saved: {e}",
                    "No se guardaron las preferencias: {e}"
                )
            }
        }
        cx.notify();
    }
    fn connection(&self, cx: &mut Context<Self>) -> Div {
        let mut card=ui::panel()
            .child(ui::heading("XXMI Launcher",tr("Connect your Mods folder", "Conecta tu carpeta Mods")))
            .child(tr("Choose WWMI\\Mods from XXMI Launcher, not Azazel-Core or a character folder. Drop it here, browse, or paste the full path.",
                      "Elige WWMI\\Mods en XXMI Launcher, no Azazel-Core ni la carpeta de un personaje. Arrástrala aquí, búscala o pega la ruta completa."))
            .child(tr("Canvas checks files without changing them. Save preferences only after you recognize the collections.",
                      "Canvas revisa los archivos sin modificarlos. Guarda las preferencias cuando reconozcas tus colecciones."))
            .child(Input::new(&self.manager.path).aria_label(tr("WWMI Mods folder", "Carpeta Mods de WWMI")).disabled(self.busy).w_full())
            .child(ui::toolbar()
                .child(ui::accent("check-path",tr("Check folder", "Verificar carpeta"),cx).disabled(self.busy)
                    .on_click(cx.listener(|e,_,_,cx|e.check_path(cx))))
                .child(ui::secondary("choose-path").label(tr("Browse…", "Buscar…")).disabled(self.busy)
                    .on_click(cx.listener(|e,_,w,cx|e.browse(w,cx)))));
        if self.manager.checking {
            card = card.child(
                div()
                    .text_color(rgb(ui::GUIDE_INK))
                    .child(tr("Checking WWMI files…", "Verificando archivos de WWMI…")),
            );
        }
        if self.manager.draft.folder.is_some() {
            card = card.child(
                ui::quiet("disconnect")
                    .label(tr("Disconnect in Canvas", "Desconectar en Canvas"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|e, _, _, cx| {
                        let m = &mut e.manager;
                        m.generation += 1;
                        m.opening_art = false;
                        m.checking = false;
                        m.draft.folder = None;
                        m.inventory = None;
                        m.portraits.clear();
                        m.selected = None;
                        m.message =
                            tr("Disconnected here. Save preferences to remember this change.", "Carpeta desconectada. Guarda las preferencias para conservar el cambio.").into();
                        e.adaptive = Default::default();
                        cx.notify();
                    })),
            );
        }
        card
    }
    fn save_bar(&self, cx: &mut Context<Self>) -> Div {
        let m = &self.manager;
        let dirty = m.dirty();
        ui::toolbar()
            .child({
                let enabled = !self.busy
                    && !m.checking
                    && dirty
                    && !m.conflict
                    && (m.draft.folder.is_none() || m.inventory().is_some());
                ui::action_surface(
                    ui::accent(
                        "save-library",
                        if !cfg!(feature = "connected") && m.inventory().is_some_and(|inv| inv.core.is_some()) {
                            tr("Save and open viewer", "Guardar y abrir visor")
                        } else {
                            tr("Save preferences", "Guardar preferencias")
                        },
                        cx,
                    )
                    .disabled(!enabled)
                    .on_click(cx.listener(|e, _, w, cx| e.persist(w, cx))),
                    enabled,
                )
            })
            .child(
                ui::quiet("reload-prefs")
                    .label(if dirty {
                        tr("Discard draft and reload", "Descartar borrador y recargar")
                    } else {
                        tr("Reload preferences", "Recargar preferencias")
                    })
                    .disabled(self.busy)
                    .on_click(cx.listener(|e, _, w, cx| {
                        e.manager.reload();
                        e.manager.path.update(cx, |s, cx| {
                            s.set_value(
                                e.manager
                                    .draft
                                    .folder
                                    .as_ref()
                                    .map(|p| p.display().to_string())
                                    .unwrap_or_default(),
                                w,
                                cx,
                            )
                        });
                        if let Some(path) = e.manager.draft.folder.clone() {
                            e.scan(path, false, cx);
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(if dirty { ui::GOLD } else { ui::MUTED }))
                    .child(if dirty {
                        tr("Unsaved · Canvas only", "Sin guardar · Solo Canvas")
                    } else {
                        tr("Canvas preferences", "Preferencias de Canvas")
                    }),
            )
    }
    fn summary(&self, inv: &Inventory, cx: &mut Context<Self>) -> Div {
        let m = &self.manager;
        let mut bar = if inv.core.is_some() {
            ui::toolbar()
        } else {
            ui::toolbar()
            .child(
                ui::segment(
                    "auto",
                    tr("Rotate by session", "Rotar por sesión"),
                    !m.draft.priority,
                    cx,
                )
                .on_click(cx.listener(|e, _, _, cx| {
                    e.manager.draft.priority = false;
                    cx.notify();
                })),
            )
            .child(
                ui::segment(
                    "priority",
                    tr("Use list order", "Usar orden de la lista"),
                    m.draft.priority,
                    cx,
                )
                .on_click(cx.listener(|e, _, _, cx| {
                    e.manager.draft.priority = true;
                    cx.notify();
                })),
            )
        };
        if let Some(path) = m.draft.folder.clone() {
            bar = bar.child(
                ui::quiet("refresh")
                    .h(px(ui::COMPACT_HEIGHT))
                    .label(tr("Refresh", "Actualizar"))
                    .on_click(cx.listener(move |e, _, _, cx| e.scan(path.clone(), false, cx))),
            );
        }
        let hidden_count = m.draft.hidden_count(inv);
        let heading = h_flex()
            .items_center()
            .gap_2()
            .flex_wrap()
            .child(ui::title(azazel_canvas::ui_format!(
                "Collections · {}",
                "Colecciones · {}",
                inv.packs.len()
            )))
            .when(hidden_count > 0, |d| {
                d.child(div().text_sm().text_color(rgb(ui::MUTED)).child(
                    azazel_canvas::ui_format!("{hidden_count} hidden", "Ocultas: {hidden_count}"),
                ))
                .child(
                    ui::secondary("unhide-all")
                        .label(tr("Unhide all", "Mostrar todas"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|e, _, _, cx| {
                            e.manager.unhide_all();
                            cx.notify();
                        })),
                )
            });
        let mut content=ui::page().child(heading).child(bar)
            .child(div().text_sm().text_color(rgb(ui::MUTED)).child(if inv.core.is_some() {
                tr("Azazel Core · Read-only. Reordering and hiding affect Canvas only. The game has not been checked.",
                   "Azazel Core · Solo lectura. Ordenar y ocultar solo afecta a Canvas. No se ha comprobado el juego.")
            }else if m.draft.priority{
                tr("Each shared menu uses the first visible collection with that screen. Drag the six dots or use the arrows to reorder.", "Cada menú compartido usa la primera colección visible que ofrece esa pantalla. Arrastra los seis puntos o usa las flechas para cambiar el orden.")
            }else{tr("Canvas picks one visible provider per shared menu when it opens. The choice stays until availability changes or Canvas restarts. A new session can repeat a choice.", "Al iniciar, Canvas elige una colección visible para cada menú compartido. La mantiene hasta que cambia la disponibilidad o reinicias Canvas. La elección puede repetirse.")}))
            .child(ui::notice(tr("Canvas preferences do not change the game. F10 reloads WWMI files only. Folder switching is blocked until exclusive ownership is verified.", "Las preferencias de Canvas no cambian el juego. F10 solo recarga archivos de WWMI. Para activar o desactivar carpetas hay que verificar su propiedad exclusiva.")));
        let rows = m.order(inv);
        let movable: Vec<_> = rows
            .iter()
            .map(|&i| &inv.packs[i])
            .filter(|p| !p.duplicate)
            .collect();
        let order: Arc<[String]> = movable.iter().map(|p| p.id.clone()).collect();
        let mut selection_details = None;
        for i in rows {
            let pack = &inv.packs[i];
            let portrait = &m.portraits[i];
            let id = pack.id.clone();
            let hidden = m.draft.hidden.contains(&id);
            let current = m.selected.as_ref() == Some(&id) && !pack.duplicate;
            let available = pack
                .destinations
                .values()
                .filter(|s| **s == library::State::Configured)
                .count();
            let description = if pack.duplicate {
                tr(
                    "Conflicting collection ID or folder name · excluded from provider selection",
                    "Conflicto de ID o carpeta · No se puede seleccionar",
                )
                .to_owned()
            } else {
                azazel_canvas::ui_format!(
                    "{available} of {} destinations configured · {}",
                    "Destinos configurados: {available} de {} · {}",
                    pack.destinations.len(),
                    if pack.consolidated {
                        tr("Consolidated package", "Paquete consolidado")
                    } else if pack.legacy {
                        tr("Shared installation", "Instalación compartida")
                    } else {
                        tr("Pack declaration", "Declaración del paquete")
                    }
                )
            };
            let mut row = ui::selection(current, ui::PANEL)
                .id(("library-row", i))
                .p_3()
                .gap_2();
            let mut controls = h_flex().flex_wrap().gap_1();
            let selected = id.clone();
            let open =
                move |e: &mut Editor, _: &ClickEvent, w: &mut Window, cx: &mut Context<Editor>| {
                    e.manager.selected = Some(selected.clone());
                    e.open_card(Section::Immersive, w, cx);
                };
            let blocked = pack.duplicate || hidden || self.busy;
            controls = controls.child(
                ui::segment(
                    ("select-pack", i),
                    format!("{}  ·  {}", pack.name, pack.version),
                    current,
                    cx,
                )
                .disabled(blocked)
                .on_click(cx.listener(open.clone())),
            );
            if hidden {
                controls = controls.child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .text_color(rgb(ui::MUTED))
                        .child(Icon::new(IconName::EyeOff))
                        .child(tr("Hidden in Canvas", "Oculta en Canvas")),
                );
            }
            if !pack.duplicate && m.draft.priority {
                let pos = movable.iter().position(|p| p.id == id).unwrap();
                let target = id.clone();
                let order = order.clone();
                let drag = DragPack {
                    id: id.clone(),
                    title: format!("{} · {}", pack.name, pack.version),
                    description: description.clone(),
                    position: pos,
                    portrait: portrait.clone(),
                    order: order.clone(),
                };
                controls = h_flex()
                    .flex_wrap()
                    .gap_1()
                    .items_center()
                    .child(
                        grip()
                            .id(("grip", i))
                            .cursor(CursorStyle::OpenHand)
                            .hover(|s| s.bg(rgb(ui::SELECTED)).rounded_md())
                            .on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone())),
                    )
                    .child(controls);
                row = row
                    .drag_over::<DragPack>(move |style, source, _, _| {
                        if source.position == pos {
                            return style;
                        }
                        let style = style.bg(rgb(ui::SELECTED)).border_color(rgb(ui::SKY));
                        if source.position > pos {
                            style.border_t_4()
                        } else {
                            style.border_b_4()
                        }
                    })
                    .on_drop(cx.listener(move |e, source: &DragPack, _, cx| {
                        if source.id == target {
                            return;
                        }
                        if e.manager.draft.priority && source.order == order {
                            e.manager.draft.move_to(&source.id, &target);
                            e.manager.message =
                                tr("Priority updated. Save preferences to keep the new order.", "Prioridad actualizada. Guarda las preferencias para conservar el orden.").into();
                        } else {
                            e.manager.message =
                                tr("Collections changed. Drag again to reorder.", "Las colecciones cambiaron. Vuelve a arrastrar para ordenarlas.").into();
                        }
                        cx.notify();
                    }));
                for (key, label, arrow, to) in [
                    ("up", tr("Move up", "Subir"), "↑", pos.checked_sub(1)),
                    ("down", tr("Move down", "Bajar"), "↓", Some(pos + 1)),
                ] {
                    let target = to.and_then(|n| movable.get(n)).map(|p| p.id.clone());
                    let source = id.clone();
                    controls = controls.child(
                        ui::quiet((key, i))
                            .label(arrow)
                            .w(px(ui::ACTION_HEIGHT))
                            .tooltip(label)
                            .accessibility_label(format!("{label}: {}", pack.name))
                            .disabled(target.is_none() || to == Some(pos))
                            .on_click(cx.listener(move |e, _, _, cx| {
                                if let Some(target) = &target {
                                    e.manager.draft.move_to(&source, target);
                                    cx.notify();
                                }
                            })),
                    );
                }
            }
            let entity = cx.weak_entity();
            let duplicate = pack.duplicate;
            let reason = pack.blocked_reason();
            let reason_short = if pack.legacy && !pack.consolidated {
                tr("Shared modules", "Módulos compartidos")
            } else if duplicate {
                tr("Duplicate ID", "Conflicto")
            } else {
                tr("Ownership unverified", "Propiedad sin verificar")
            };
            let more = ui::quiet(SharedString::from(format!("collection-menu:{id}:{i}")))
                .w(px(ui::ACTION_HEIGHT))
                .label("•••")
                .accessibility_label(azazel_canvas::ui_format!(
                    "Options for {}",
                    "Opciones de {}",
                    pack.name
                ))
                .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                    let visibility = |others: bool| {
                        let weak = entity.clone();
                        let key = id.clone();
                        PopupMenuItem::new(if others {
                            tr("Hide all except this", "Ocultar todas excepto esta")
                        } else if hidden {
                            tr("Unhide", "Mostrar")
                        } else {
                            tr("Hide", "Ocultar")
                        })
                        .disabled(duplicate)
                        .on_click(move |_, _, cx| {
                            let _ = weak.update(cx, |e, cx| {
                                e.manager.visibility(&key, hidden, others);
                                cx.notify();
                            });
                        })
                    };
                    menu.min_w(px(216.))
                        .max_w(px(280.))
                        .item(visibility(false))
                        .item(visibility(true))
                        .item(
                            PopupMenuItem::element(move |_, _| {
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(tr("Remove", "Eliminar"))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(ui::MUTED))
                                            .child(reason_short),
                                    )
                            })
                            .accessibility_label(azazel_canvas::ui_format!(
                                "Remove unavailable: {reason}",
                                "No se puede eliminar: {reason}"
                            ))
                            .disabled(true),
                        )
                });
            content = content.child(
                row.child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .justify_between()
                        .child(
                            ui::thumbnail(
                                ("open-portrait", i),
                                size(px(72.), px(72.)),
                                current,
                                azazel_canvas::ui_format!(
                                    "Open {} in Immersive",
                                    "Abrir {} en Inmersiva",
                                    pack.name
                                ),
                                portrait.view(72.),
                            )
                            .disabled(blocked)
                            .on_click(cx.listener(open)),
                        )
                        .child(controls.flex_1().min_w_0())
                        .child(more),
                )
                .child(div().text_sm().child(description)),
            );
            if current && !hidden {
                let mut details = ui::panel().child(ui::heading(
                    &pack.character,
                    if pack.legacy {
                        tr("Installed configuration", "Configuración instalada")
                    } else {
                        tr("Declared destinations", "Destinos declarados")
                    },
                ));
                {
                    details = details.child(
                        ui::toolbar()
                            .child(
                                ui::secondary("view-pack")
                                    .label(tr("Immersive", "Inmersivo"))
                                    .on_click(cx.listener(|e, _, w, cx| {
                                        e.open_card(Section::Immersive, w, cx)
                                    })),
                            )
                            .child(
                                ui::secondary("studio-pack")
                                    .label(tr("Open Studio", "Abrir Estudio"))
                                    .on_click(cx.listener(|e, _, w, cx| {
                                        e.open_card(Section::Studio, w, cx)
                                    })),
                            ),
                    );
                    let mut destinations = ui::toolbar();
                    for (n, (code, title)) in SCENES.iter().enumerate() {
                        if pack.destinations.get(*code).is_some_and(|s| {
                            *s == library::State::Configured
                                || (pack.legacy && *s == library::State::Off)
                        }) {
                            destinations = destinations.child(
                                ui::quiet(("studio-destination", n)).label(*title).on_click(
                                    cx.listener(move |e, _, w, cx| {
                                        e.manager.collection_only = true;
                                        e.adaptive.select_destination(n);
                                        e.reset_art_scroll();
                                        e.navigate(Section::Studio, w, cx);
                                    }),
                                ),
                            );
                        }
                    }
                    details = details.child(destinations);
                }
                for (label, group) in [
                    (tr("Personal", "Personales"), 0),
                    (tr("Shared menus", "Menús compartidos"), 1),
                    (tr("Loading", "Cargas"), 2),
                ] {
                    let items: Vec<_> = pack
                        .destinations
                        .iter()
                        .filter(|(k, _)| kind(k) == group)
                        .map(|(k, v)| format!("{}: {}", inventory_screen(inv, k), v.label()))
                        .collect();
                    if !items.is_empty() {
                        details = details
                            .child(div().font_semibold().child(label))
                            .child(div().text_sm().child(items.join("  ·  ")));
                    }
                }
                selection_details = Some(details);
            }
        }
        if !inv.packs.iter().any(|p| m.draft.visible(p)) {
            content=content.child(ui::notice(tr("No visible collection is eligible. Use Unhide all, unhide one card or resolve duplicate IDs.", "No hay colecciones visibles disponibles. Elige Mostrar todas, muestra una tarjeta o resuelve los conflictos.")));
        }
        content
            .when_some(selection_details, |d, details| d.child(details))
            .child(self.providers(inv, cx))
    }
    fn providers(&self, inv: &Inventory, cx: &mut Context<Self>) -> Div {
        let m = &self.manager;
        let assignments = m.draft.providers(inv, m.session);
        let mut menus = ui::toolbar();
        for (n, (key, _)) in GLOBALS.iter().enumerate() {
            let label = inventory_screen(inv, key);
            let name = assignments
                .get(key)
                .and_then(|id| inv.packs.iter().find(|p| p.id == *id))
                .map_or(tr("No provider", "Sin proveedor"), |p| p.name.as_str());
            menus = menus.child(
                ui::segment(
                    ("global-menu", n),
                    format!("{label} · {name}"),
                    m.menu == n,
                    cx,
                )
                .on_click(cx.listener(move |e, _, _, cx| {
                    e.focus_menu(n, cx);
                })),
            );
        }
        let key = GLOBALS[m.menu].0;
        let label = inventory_screen(inv, key);
        if let Some(core) = &inv.core {
            return ui::panel()
                .child(ui::title(tr("Shared menu previews", "Vistas previas de menús compartidos")))
                .child(menus)
                .child(ui::notice(&azazel_canvas::ui_format!(
                    "{label} · On disk: {}",
                    "{label} · En disco: {}",
                    core.owners.get(key).map_or(tr("Unassigned", "Sin asignar"), String::as_str)
                )));
        }
        #[cfg(feature = "connected")]
        if matches!(key, "A99" | "GB") {
            return ui::panel()
                .child(ui::title(tr("Shared menu preferences","Preferencias de menús compartidos")))
                .child(menus)
                .child(ui::notice(tr(
                    "Reserved for Shorekeeper in the installed pair. Hiding a card does not change this rule.",
                    "Reservado a Shorekeeper en el par instalado. Ocultar una tarjeta no cambia esta regla."
                )));
        }
        let menu_index = m.menu;
        let pinned = m.draft.overrides.get(key);
        let suspended = m.draft.suspended(inv, key);
        let mode = if m.draft.priority {
            tr("Use list order", "Usar orden de la lista")
        } else {
            tr("Rotate by session", "Rotar por sesión")
        };
        let reason = match assignments
            .get(key)
            .and_then(|id| inv.packs.iter().find(|p| p.id == *id))
        {
            None => azazel_canvas::ui_format!(
                "{label}: no visible collection supplies this screen. The game is the intended fallback.",
                "{label}: ninguna colección visible ofrece esta pantalla. Se prevé usar la imagen del juego."
            ),
            Some(p) if pinned == Some(&p.id) => azazel_canvas::ui_format!(
                "{label}: always use {}. This choice overrides {mode}.",
                "{label}: usar siempre {}. Esta elección tiene prioridad sobre «{mode}».",
                p.name
            ),
            Some(p) if m.draft.priority => azazel_canvas::ui_format!(
                "{label}: {} is first in the list with this screen available.",
                "{label}: {} es la primera colección de la lista que ofrece esta pantalla.",
                p.name
            ),
            Some(p) => {
                let eligible = inv
                    .packs
                    .iter()
                    .filter(|p| m.draft.visible(p) && p.assignable(key))
                    .count();
                if eligible == 1 {
                    azazel_canvas::ui_format!(
                        "{label}: {} is the only visible provider for this screen.",
                        "{label}: {} es la única colección visible que ofrece esta pantalla.",
                        p.name
                    )
                } else {
                    azazel_canvas::ui_format!(
                        "{label}: Canvas picked {} from {eligible} available collections for this session.",
                        "{label}: Canvas eligió {} entre {eligible} colecciones disponibles para esta sesión.",
                        p.name
                    )
                }
            }
        };
        let mut choices = ui::toolbar().child(
            ui::segment(
                "follow-mode",
                azazel_canvas::ui_format!("Follow: {mode}", "Seguir: {mode}"),
                pinned.is_none(),
                cx,
            )
            .on_click(cx.listener(move |e, _, _, cx| {
                e.manager.draft.overrides.remove(key);
                e.focus_menu(menu_index, cx);
            })),
        );
        for (i, p) in inv
            .packs
            .iter()
            .enumerate()
            .filter(|(_, p)| p.assignable(key) && !m.draft.hidden.contains(&p.id))
        {
            let id = p.id.clone();
            choices = choices.child(
                ui::segment(
                    ("override", i),
                    azazel_canvas::ui_format!("Always use {}", "Usar siempre {}", p.name),
                    pinned == Some(&id),
                    cx,
                )
                .on_click(cx.listener(move |e, _, _, cx| {
                    e.manager.draft.overrides.insert(key.into(), id.clone());
                    e.focus_menu(menu_index, cx);
                })),
            );
        }
        let mut view = ui::panel()
            .child(ui::title(tr(
                "Shared menu preferences",
                "Preferencias de menús compartidos",
            )))
            .child(if m.dirty() {
                tr(
                    "Draft preview · Not saved or applied to WWMI.",
                    "Vista previa del borrador · Sin guardar ni aplicar a WWMI.",
                )
            } else {
                tr(
                    "Canvas preview · In-game provider not verified.",
                    "Vista previa de Canvas · Proveedor sin verificar en el juego.",
                )
            })
            .child(menus)
            .child(div().font_semibold().child(reason))
            .child(choices);
        if let Some(id) = pinned
            && suspended
        {
            let name = inv
                .packs
                .iter()
                .find(|p| p.id == *id)
                .map_or(id.as_str(), |p| p.name.as_str());
            let why = if m.draft.hidden.contains(id) {
                tr("hidden", "oculta")
            } else {
                tr("unavailable", "no disponible")
            };
            view = view.child(ui::notice(&azazel_canvas::ui_format!("Always use {name} is paused because this collection is {why}. Canvas follows {mode} until it is visible and available again.", "«Usar siempre {name}» está en pausa porque la colección está {why}. Canvas usa «{mode}» hasta que vuelva a estar visible y disponible.")));
        }
        view
    }
    fn language_panel(&self, cx: &mut Context<Self>) -> Div {
        let mut row = ui::toolbar();
        for (es, label) in [(false, "English (EN)"), (true, "Español (ES)")] {
            row = row.child(
                ui::segment(("language", es as usize), label, es == i18n::spanish(), cx)
                    .disabled(self.busy)
                    .on_click(cx.listener(move |e, _, _, cx| {
                        if e.busy || es == i18n::spanish() {
                            return;
                        }
                        let m = &mut e.manager;
                        match i18n::save_language(&m.data, m.language, es) {
                            Ok(()) => {
                                m.language = Some(es);
                                m.language_error = None;
                                i18n::set_spanish(es);
                                gpui::component::set_locale(if es { "es" } else { "en" });
                                m.message = tr("Language saved.", "Idioma guardado.").into();
                                if !m.checking
                                    && let Some(path) = m.draft.folder.clone()
                                {
                                    e.scan(path, false, cx);
                                }
                            }
                            Err(err) => m.language_error = Some(err.to_string()),
                        }
                        cx.notify();
                    })),
            );
        }
        ui::panel().child(ui::title(tr("Language", "Idioma"))).child(row)
            .child(tr("Saved immediately. Game screen names stay in English.", "Se guarda al instante. Los nombres de las pantallas del juego se mantienen en inglés."))
    }
    fn manager_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let m = &self.manager;
        #[cfg(feature = "connected")]
        if self.busy && m.section == Section::Library {
            return ui::page().child(ui::notice(&m.message)).into_any_element();
        }
        let mut page = ui::page().id("library-page").on_drop(cx.listener(
            |e, paths: &ExternalPaths, w, cx| {
                if let [p] = paths.0.as_slice() {
                    e.connect_path(p.clone(), w, cx);
                } else {
                    e.manager.message = tr(
                        "Drop a single WWMI Mods folder.",
                        "Suelta una sola carpeta Mods de WWMI.",
                    )
                    .into();
                    cx.notify();
                }
            },
        ));
        if m.section == Section::Settings || (m.draft.folder.is_none() && m.saved.is_none()) {
            page = page.child(self.language_panel(cx));
        }
        if let Some(error) = &m.language_error {
            page = page.child(ui::notice(&azazel_canvas::ui_format!(
                "Language setting unavailable: {error}",
                "No se pudo acceder al ajuste de idioma: {error}"
            )));
        }
        if m.conflict {
            page = page.child(ui::notice(
                tr("Preferences changed externally or cannot be read. Reload before saving.", "Las preferencias cambiaron fuera de Canvas o no se pueden leer. Recárgalas antes de guardar."),
            ));
        }
        if !m.message.is_empty() {
            page = page.child(ui::notice(&m.message));
        }
        if let Some(Err(err)) = &m.inventory {
            page = page.child(ui::notice(&err.to_string()));
        }
        if m.section == Section::Settings || m.draft.folder.is_none() || m.inventory().is_none()
            || (!cfg!(feature = "connected") && m.inventory().is_some_and(|inv| inv.core.is_some())) {
            page = page.child(self.connection(cx));
        }
        if let Some(path) = &m.draft.folder {
            page = page.child(
                div()
                    .text_sm()
                    .text_color(rgb(ui::MUTED))
                    .child(path.display().to_string().replace('\\', "\\\u{200b}")),
            );
        }
        page = page.child(self.save_bar(cx));
        #[cfg(feature = "connected")]
        if m.section == Section::Library && m.inventory().is_some_and(|i| i.core.is_none()) {
            page = page.child(self.pair_panel(cx));
        }
        if let Some(inv) = m.inventory() {
            for issue in &inv.issues {
                page = page.child(ui::notice(issue));
            }
            if inv.packs.is_empty() && inv.issues.is_empty() {
                page = page.child(ui::notice(tr(
                    "Valid WWMI folder. No Azazel collections found.",
                    "Carpeta WWMI válida. No se encontraron colecciones de Azazel.",
                )));
            } else if m.section == Section::Installed {
                page = page.child(ui::title(tr(
                    "Installed collections",
                    "Colecciones instaladas",
                )));
                page=page.child(ui::notice(tr("Hiding excludes a collection from Canvas only. Disable and re-enable are unavailable for these folders. Pressing F10 will not apply Canvas preferences.", "Ocultar solo excluye la colección de Canvas. No puedes desactivar ni reactivar estas carpetas. F10 no aplica las preferencias de Canvas.")));
                for (i, p) in inv.packs.iter().enumerate() {
                    page = page.child(
                        ui::panel()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(m.portraits[i].view(56.))
                                    .child(ui::title(p.name.clone())),
                            )
                            .when(m.draft.hidden.contains(&p.id), |d| {
                                d.child(tr(
                                    "Hidden in Canvas · Still installed",
                                    "Oculta en Canvas · Sigue instalada",
                                ))
                            })
                            .child(p.folder.display().to_string().replace('\\', "\\\u{200b}"))
                            .child(ui::notice(p.blocked_reason()))
                            .child(
                                h_flex().child(
                                    ui::secondary(("blocked", i))
                                        .label(tr(
                                            "Uninstall unavailable",
                                            "Desinstalación no disponible",
                                        ))
                                        .disabled(true),
                                ),
                            ),
                    );
                }
            } else if m.section == Section::Library && !inv.packs.is_empty() {
                page = page.child(self.summary(inv, cx));
            }
        }
        page.into_any_element()
    }
}

fn inventory_screen(inv: &Inventory, id: &str) -> &'static str {
    if inv.core.is_some() && id == "GB" {
        tr("Guidebook · Game icons", "Guidebook · Iconos del juego")
    } else {
        screen(id)
    }
}

fn screen(id: &str) -> &'static str {
    if id == "GB" {
        return "Guidebook + controls";
    }
    if id == "P01" {
        return "Team portrait";
    }
    SCENES
        .iter()
        .find(|(key, _)| *key == id)
        .map_or(tr("Unknown", "Sin verificar"), |(_, title)| title)
}
fn kind(id: &str) -> usize {
    if id.starts_with('H') {
        2
    } else if GLOBALS.iter().any(|(key, _)| *key == id) {
        1
    } else {
        0
    }
}

impl Render for Editor {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let section = self.manager.section;
        if std::mem::take(&mut self.manager.focus_art) && section == Section::Immersive {
            cx.on_next_frame(w, |e, w, cx| {
                if e.manager.section == Section::Immersive {
                    e.echo_focus.focus(w, cx);
                }
            });
        }
        let content = match section {
            Section::Library | Section::Installed | Section::Settings => self.manager_page(cx),
            _ if self.manager.opening_art=>ui::page()
                .child(ui::notice(if self.manager.checking {tr("Checking installed collections…", "Verificando colecciones instaladas…")}else{tr("Opening the first available artwork…", "Abriendo la primera imagen disponible…")}))
                .into_any_element(),
            _ if !self.manager.inventory().is_some_and(|inv|inv.packs.iter().any(|p|self.manager.draft.visible(p)))=>ui::page()
                .child(ui::notice(tr("No visible collection is available. Connect a folder or unhide a collection in Library.", "No hay colecciones visibles disponibles. Conecta una carpeta o muestra una colección en Biblioteca.")))
                .child(h_flex().child(ui::secondary("recover-library").label(tr("Open Library", "Abrir Biblioteca")).on_click(cx.listener(|e,_,w,cx|e.navigate(Section::Library,w,cx)))))
                .into_any_element(),
            _ => self.adaptive_screen(w, cx),
        };
        ui::shell(
            ui::header(
                w.viewport_size().width.into(),
                section,
                self.busy,
                i18n::spanish(),
                cx,
                Self::navigate,
                |_, d| d,
            ),
            section.label(false),
            self.scrolls.entry(section.label(false)).or_default(),
            content,
        )
    }
}
