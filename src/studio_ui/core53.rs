use super::*;
use core_settings::{MENUS, PROVIDERS, Settings};
use std::hash::{BuildHasher, RandomState};
use ui::Adjustment;
#[path = "visual53.rs"]
mod visual;

#[derive(Clone, Default)]
struct Sample {
    ranks: [usize; GLOBALS],
    deck: Vec<Key>,
    light: usize,
    tab: Adjustment,
    prior: Option<(Source, Key, Filter)>,
}

impl Studio {
    pub(super) fn enter_rotation(&mut self, prior: (Source, Key, Filter)) {
        self.sample.prior = Some(prior);
    }
}

#[derive(Default)]
pub(super) struct Studio {
    sample: Sample,
    history: Vec<(Settings, Sample, Source, Key, Filter)>,
    expanded: bool,
}

fn shuffle(deck: &mut [Key], avoid: Option<Key>) {
    let rng = RandomState::new();
    deck.sort_by_cached_key(|k| rng.hash_one(k.index()));
    if deck.len() > 1 && deck.first().copied() == avoid {
        let other = 1 + rng.hash_one(deck.len()) as usize % (deck.len() - 1);
        deck.swap(0, other);
    }
}

impl Sample {
    fn draw(&mut self, settings: Settings, again: bool) {
        let rng = RandomState::new();
        let old = self.ranks;
        let mut free = None;
        for scene in 0..GLOBALS {
            if !again || Menu(scene).get(settings) == 0 {
                self.ranks[scene] = (rng.hash_one(scene) & 1) as usize;
                free = Some(scene);
            }
        }
        if again
            && old == self.ranks
            && let Some(i) = free
        {
            self.ranks[i] ^= 1;
        }
    }
}

pub(crate) struct Core {
    pub saved: Settings,
    pub draft: Settings,
    pub previous: Option<Settings>,
    pub commit: Arc<dyn Fn(Settings) -> io::Result<Core> + Send + Sync>,
}

pub(super) fn lighting(settings: Option<Settings>) -> [u8; 256] {
    std::array::from_fn(|i| match settings {
        None => i as u8,
        Some(s) => (((i as f32 - 127.5) * s.contrast as f32 / 100. + 127.5) * s.brightness as f32
            / 100.)
            .round()
            .clamp(0., 255.) as u8,
    })
}

fn provider(ids: &[String], value: i32) -> Option<usize> {
    let id = PROVIDERS.get(value.checked_sub(1)? as usize)?;
    ids.iter().position(|s| s == id)
}

fn rotation(routes: &[Key], ids: &[String], settings: Settings) -> Vec<Key> {
    routes
        .iter()
        .copied()
        .filter(|k| {
            k.loading()
                && (settings.rotation == 0 || Some(k.owner) == provider(ids, settings.rotation))
        })
        .collect()
}

fn deck_for(routes: &[Key], model: &Session, s: Settings) -> Vec<Key> {
    let mut deck = rotation(routes, &model.ids, s);
    if s.autoplay != 2 {
        deck.rotate_left(s.start as usize);
    }
    deck.retain(|k| !model.hidden[k.owner]);
    if s.autoplay == 2 {
        shuffle(&mut deck, Some(model.current));
    }
    deck
}

fn project(routes: &[Key], model: &Session, s: Settings, sample: &Sample) -> Vec<Key> {
    let mut result = Vec::new();
    for &key in routes.iter().filter(|k| k.scene < GLOBALS) {
        let code = SCENES[key.scene].0;
        let index = MENUS
            .iter()
            .position(|&menu| menu == code)
            .expect("shared screen");
        let choice = s.menus[index];
        if s.enabled == 0 || choice == -1 || (code == "E01" && s.layers == 2) {
            continue;
        }
        let rule = if choice == 0 { s.priority } else { choice };
        let owner = if rule == 3 {
            let first = sample.ranks[key.scene];
            if model.hidden[first] {
                1 - first
            } else {
                first
            }
        } else {
            provider(&model.ids, rule).unwrap_or(key.owner)
        };
        result.push(Key { owner, ..key });
    }
    result.extend_from_slice(&sample.deck);
    result
}

impl installed::Catalog {
    pub(super) fn preview_routes(
        &self,
        model: &Session,
        studio: &mut Studio,
        rebuild: bool,
    ) -> Option<Vec<Key>> {
        let routes = self.disk_routes.as_ref()?;
        Some(match &self.interactive {
            Some(core) => {
                if rebuild {
                    studio.sample.deck = deck_for(routes, model, core.draft);
                }
                project(routes, model, core.draft, &studio.sample)
            }
            None => routes.clone(),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Enabled,
    Priority,
    Layers,
    Transparency,
    Rotation,
    Start,
    Autoplay,
    Menu(usize),
}
use Field::*;
const FIELDS: [Field; 7] = [
    Enabled, Priority, Layers, Transparency, Rotation, Start, Autoplay,
];

impl Field {
    fn value(self, s: &mut Settings) -> &mut i32 {
        match self {
            Enabled => &mut s.enabled,
            Priority => &mut s.priority,
            Layers => &mut s.layers,
            Transparency => &mut s.transparency,
            Rotation => &mut s.rotation,
            Start => &mut s.start,
            Autoplay => &mut s.autoplay,
            Menu(scene) => {
                &mut s.menus[MENUS
                    .iter()
                    .position(|&m| m == SCENES[scene].0)
                    .expect("shared screen")]
            }
        }
    }

    fn get(self, mut s: Settings) -> i32 {
        *self.value(&mut s)
    }

    fn set(self, mut s: Settings, n: i32) -> Settings {
        *self.value(&mut s) = n;
        if matches!(self, Rotation | Autoplay) && (s.autoplay == 2 || s.start >= s.count()) {
            s.start = 0;
        }
        s
    }
}

impl Workspace {
    pub(super) fn core(&self) -> Option<&Core> {
        self.installed
            .as_ref()?
            .catalog
            .as_ref()?
            .interactive
            .as_ref()
    }

    pub(super) fn core_dirty(&self) -> bool {
        self.core().is_some_and(|core| core.saved != core.draft)
    }

    pub(super) fn change_transparency(&mut self, value: i32, cx: &mut Context<Self>) {
        let Some(draft) = self.core().map(|c| c.draft) else { return };
        if draft.version != 3 || value == draft.transparency || !(0..=100).contains(&value)
            || self.installed.as_ref().is_some_and(|st| st.busy || st.core_conflict) {
            return;
        }
        if !self.preview.adjusting {
            self.remember();
        }
        if let Some(state) = self.installed.as_mut()
            && let Some(core) = state.catalog.as_mut().and_then(|c| c.interactive.as_mut()) {
            core.draft.transparency = value;
            state.notice.clear();
        }
        cx.notify();
    }

    pub(super) fn core_layer(&self, key: Key) -> Layer {
        if key.panel() {
            return Layer::Both;
        }
        match self.core().map(|c| c.draft.layers) {
            Some(1) => Layer::Background,
            Some(2) => Layer::Character,
            _ => Layer::Both,
        }
    }

    pub(super) fn art_draft(&self, key: Key) -> Draft {
        let mut draft = self.model.work(key).draft;
        if self.core().is_some() {
            draft.look = self.visual.sample.light;
        }
        draft
    }

    pub(super) fn native_art(&self, key: Key) -> bool {
        self.core().is_some_and(|c| {
            !key.panel()
                && (c.draft.enabled == 0
                    || (key.scene == 1 && c.draft.layers == 2)
                    || (key.scene < GLOBALS
                        && (self.section == Section::Library
                            || matches!(self.model.source, Source::Global(_)))
                        && self.model.effective(key.scene).is_none()))
        })
    }

    fn remember(&mut self) {
        let Some(draft) = self.core().map(|c| c.draft) else {
            return;
        };
        if self.visual.history.len() == 32 {
            self.visual.history.remove(0);
        }
        self.visual.history.push((
            draft,
            self.visual.sample.clone(),
            self.model.source,
            self.model.current,
            self.model.filter,
        ));
    }

    pub(super) fn update_routes(&mut self, rebuild: bool) {
        let Some(catalog) = self.installed.as_ref().and_then(|s| s.catalog.as_ref()) else {
            return;
        };
        if catalog.interactive.is_none() {
            return;
        }
        self.model.disk_routes = catalog.preview_routes(&self.model, &mut self.visual, rebuild);
        self.model.reference = None;
        if self.model.source == Source::Rotation && rebuild {
            self.model.filter = Filter::All;
            if let Some(&first) = self.visual.sample.deck.first() {
                self.model.current = first;
            }
        }
        let rows = self.model.filtered();
        if let Some(index) = rows
            .iter()
            .position(|&k| k == self.model.current)
            .or_else(|| {
                rows.iter()
                    .position(|k| k.scene == self.model.current.scene)
            })
            .or_else(|| (!rows.is_empty()).then_some(0))
        {
            self.model.current = rows[index];
            self.preview.rail.scroll_to_item(index);
        }
    }

    fn preview_core(&mut self, draft: Settings, cx: &mut Context<Self>) {
        if !draft.valid() || !self.core().is_some_and(|c| c.draft != draft) {
            return;
        }
        self.remember();
        self.apply_core(draft, false, cx);
    }

    fn apply_core(&mut self, draft: Settings, undo: bool, cx: &mut Context<Self>) {
        let Some(state) = self.installed.as_mut().filter(|s| !s.busy) else {
            return;
        };
        let Some(catalog) = state.catalog.as_mut() else {
            return;
        };
        let Some(core) = catalog.interactive.as_mut() else {
            return;
        };
        let old = std::mem::replace(&mut core.draft, draft);
        if (old.brightness, old.contrast) != (draft.brightness, draft.contrast) {
            state.generation += 1;
            state.clear_art(cx);
        }
        if !state.core_conflict {
            state.notice.clear();
        }
        self.update_routes(
            !undo
                && (old.rotation, old.autoplay, old.start)
                    != (draft.rotation, draft.autoplay, draft.start),
        );
        cx.notify();
    }

    fn field_name(&self, f: Field) -> &'static str {
        match f {
            Enabled => self.tr("Backgrounds", "Fondos"),
            Priority => self.tr("Default for menus", "Regla común"),
            Layers => self.tr("Layers", "Capas"),
            Transparency => self.tr("Image transparency", "Transparencia de imagen"),
            Rotation => self.tr("Loading pool", "Colección de cargas"),
            Start => self.tr("First slide", "Primera carga"),
            Autoplay => self.tr("Loading order", "Orden de cargas"),
            Menu(i) => SCENES[i].1,
        }
    }

    fn field_label(&self, f: Field, s: Settings) -> String {
        let value = f.get(s);
        match f {
            Transparency => return format!("{value}%"),
            Enabled => {
                if value == 1 {
                    self.tr("On", "Sí")
                } else {
                    self.tr("Off", "No")
                }
            }
            Layers => [
                self.tr("Both", "Ambas"),
                self.tr("Background", "Fondo"),
                self.tr("Character", "Personaje"),
            ][value as usize],
            Autoplay => [
                "Manual",
                self.tr("In order", "En orden"),
                self.tr("Random", "Aleatorio"),
            ][value as usize],
            Start => {
                if s.autoplay == 2 {
                    return self.tr("Random", "Aleatorio").into();
                }
                let k = self.pool(s)[value as usize];
                return format!(
                    "{} · {} · {}",
                    value + 1,
                    self.model.names[k.owner],
                    SCENES[k.scene].0
                );
            }
            Priority | Rotation | Menu(_) => match value {
                -1 => "Original",
                1 => "Shorekeeper",
                2 => "Lucy",
                3 => self.tr("Random", "Aleatorio"),
                _ if f == Priority => self.tr("Installed split", "Reparto instalado"),
                _ if f == Rotation => self.tr("All collections", "Todas las colecciones"),
                _ => self.tr("Inherit", "Heredar"),
            },
        }
        .into()
    }

    fn pool(&self, draft: Settings) -> Vec<Key> {
        let routes = self
            .installed
            .as_ref()
            .and_then(|st| st.catalog.as_ref())
            .and_then(|c| c.disk_routes.as_deref())
            .expect("interactive routes");
        rotation(routes, &self.model.ids, draft)
    }

    fn selector(
        &self,
        field: Field,
        draft: Settings,
        handle: &FocusHandle,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = self.field_label(field, draft);
        let values: Vec<_> = match field {
            Menu(_) => vec![0, 1, 2, -1],
            Enabled => vec![0, 1],
            Priority => vec![3, 1, 2, 4, 0],
            Start => self
                .pool(draft)
                .iter()
                .enumerate()
                .filter_map(|(i, key)| (!self.model.hidden[key.owner]).then_some(i as i32))
                .collect(),
            _ => vec![0, 1, 2],
        };
        let options: Vec<_> = values
            .into_iter()
            .filter(|&value| {
                !matches!(field, Priority | Rotation | Menu(_))
                    || provider(&self.model.ids, value).is_none_or(|p| !self.model.hidden[p])
            })
            .filter_map(|n| {
                if field == Priority && n == 4 {
                    let id = self.model.order.iter().find(|&&i| !self.model.hidden[i])?;
                    let resolved =
                        PROVIDERS.iter().position(|&p| p == self.model.ids[*id])? as i32 + 1;
                    Some((
                        resolved,
                        format!(
                            "{} · {}",
                            self.tr("List order", "Orden de lista"),
                            self.model.names[*id]
                        ),
                        false,
                    ))
                } else {
                    Some((
                        n,
                        self.field_label(field, field.set(draft, n)),
                        field.get(draft) == n,
                    ))
                }
            })
            .collect();
        let target = cx.weak_entity();
        let name = self.field_name(field);
        button(handle, format!("{name}: {label}"), cx)
            .pad_target(&self.controls, handle)
            .bg(rgb(GROUND))
            .h(px(34.))
            .px_2()
            .label(format!("{label}  ▾"))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, w, _| {
                menu =
                    menu.scrollable(true).max_h(px(
                        (f32::from(w.viewport_size().height) - 116.).clamp(120., 340.)
                    ));
                for (n, text, checked) in options.iter().cloned() {
                    let weak = target.clone();
                    menu = menu.item(PopupMenuItem::new(text).checked(checked).on_click(
                        move |_, _, cx| {
                            let _ = weak.update(cx, |s, cx| {
                                if s.core().is_some_and(|c| c.draft == draft) {
                                    s.preview_core(field.set(draft, n), cx);
                                }
                            });
                        },
                    ));
                }
                menu
            })
            .on_open_change(cx.listener(Self::menu_changed))
    }

    fn fields(&self, draft: Settings, fields: &[Field], cx: &mut Context<Self>) -> Div {
        let mut body = v_flex().gap_2().w_full().flex_none();
        for &field in fields {
            let i = FIELDS
                .iter()
                .position(|&f| f == field)
                .expect("common control");
            let selector = self.selector(field, draft, &self.controls.core[i], cx);
            body = body.child(
                h_flex()
                    .flex_wrap()
                    .gap_1()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(self.field_name(field))
                    .child(selector),
            );
        }
        body
    }

    pub(super) fn core_actions(&self, core: &Core, width: f32, cx: &mut Context<Self>) -> Div {
        let draft = core.draft;
        let dirty = core.saved != draft;
        let can_review = dirty && !self.installed.as_ref().is_some_and(|st| st.core_conflict);
        let can_undo = !self.visual.history.is_empty();
        let can_reset = dirty || self.visual.light() != 0;
        let notice = self
            .installed
            .as_ref()
            .map(|s| s.notice.as_str())
            .unwrap_or("");
        v_flex()
            .w_full()
            .gap_1()
            .flex_none()
            .when(!notice.is_empty(), |d| d.child(ui::notice(notice)))
            .child(
                h_flex()
                    .w_full()
                    .min_h(px(if width < 660. { 76. } else { ui::ACTION_HEIGHT }))
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(div().when(width < 660., |d| d.w_full()).text_sm().text_color(rgb(SOFT)).child(if dirty {
                        if draft.priority == 3 || draft.autoplay == 2 {
                            self.tr("Random sample · Unsaved", "Muestra aleatoria · Sin guardar")
                        } else {
                            self.tr("Preview · Unsaved", "Vista previa · Sin guardar")
                        }
                    } else if draft.priority == 3 || draft.autoplay == 2 {
                        self.tr(
                            "Random sample · Not live",
                            "Muestra aleatoria · Sin conexión al juego",
                        )
                    } else {
                        self.tr("Local preview", "Vista previa local")
                    }))
                    .child(div().flex_1())
                    .when(can_undo, |row| row.child(
                        ui::quiet("core-back")
                            .label(self.tr("Undo", "Deshacer"))
                            .pad_target(&self.controls, &self.controls.core[11])
                            .on_click(cx.listener(|s, _, _, cx| s.undo_core(cx))),
                    ))
                    .when(dirty, |row| row.child(
                        button(
                            "core-review",
                            self.tr("Review changes", "Revisar cambios"),
                            cx,
                        )
                        .label(self.tr("Review…", "Revisar…"))
                        .px_2()
                        .text_color(rgb(CYAN))
                        .when(can_review, |b| {
                            b.pad_target(&self.controls, &self.controls.core[8])
                        })
                        .disabled(!can_review)
                        .on_click(cx.listener(|s, _, w, cx| s.review_core(w, cx))),
                    ))
                    .when(can_reset, |row| row.child(
                        ui::secondary("core-discard")
                            .label(self.tr("Reset all", "Restablecer todo"))
                            .pad_target(&self.controls, &self.controls.core[9])
                            .on_click(cx.listener(|s, _, _, cx| {
                                if let Some(c) = s.core() {
                                    let saved = c.saved;
                                    s.remember();
                                    s.visual.sample.light = 0;
                                    s.apply_core(saved, false, cx);
                                }
                            })),
                    ))
                    .when_some(core.previous.filter(|_| !dirty), |row, previous| {
                        row.child(
                            ui::secondary("core-undo")
                                .label(self.tr("Preview backup", "Ver respaldo"))
                                .pad_target(&self.controls, &self.controls.core[10])
                                .on_click(
                                    cx.listener(move |s, _, _, cx| s.preview_core(previous, cx)),
                                ),
                        )
                    }),
            )
    }

    pub(super) fn review_core(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(state) = &self.installed
            && !state.busy
            && !state.core_conflict
            && let Some(c) = self.core()
            && self.core_dirty()
            && !w.has_active_dialog(cx)
        {
            self.dialog(Panel::CoreReview(state.generation, c.saved, c.draft), w, cx);
        }
    }

    pub(super) fn changes(&self, old: Settings, new: Settings) -> Div {
        let mut body = v_flex().gap_2().flex_none()
            .child(div().text_sm().child(self.installed.as_ref().expect("installed Core")
                .connection.folder.replace('\\', "\\\u{200b}")))
            .child(ui::notice(self.tr(
                "Only Azazel-Core\\Canvas.ini will change. Canvas keeps a local backup. Reload with F10 or next launch. Local looks, order and visibility are excluded.",
                "Solo cambiará Azazel-Core\\Canvas.ini. Canvas guarda un respaldo local. Recarga con F10 o al iniciar. Se excluyen estilos locales, orden y visibilidad.")));
        for field in FIELDS.into_iter().chain((0..GLOBALS).map(Menu)) {
            if field == Start && old.autoplay == 2 && new.autoplay == 2 {
                continue;
            }
            let (from, to) = (self.field_label(field, old), self.field_label(field, new));
            if from != to {
                body = body.child(
                    div()
                        .flex_none()
                        .child(format!("{}: {from} → {to}", self.field_name(field))),
                );
            }
        }
        if (old.brightness, old.contrast) != (new.brightness, new.contrast) {
            body = body.child(format!("{}: {}% / {}% → {}% / {}%",
                self.tr("Legacy brightness / contrast", "Brillo / contraste anteriores"),
                old.brightness, old.contrast, new.brightness, new.contrast));
        }
        body
    }

    pub(super) fn save_core(
        &mut self,
        generation: u64,
        saved: Settings,
        draft: Settings,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(state) = self.installed.as_mut() else {
            return;
        };
        let Some(c) = state.catalog.as_ref().and_then(|c| c.interactive.as_ref()) else {
            return;
        };
        if state.busy
            || state.core_conflict
            || state.generation != generation
            || c.saved != saved
            || c.draft != draft
            || saved == draft
        {
            self.message = self
                .tr(
                    "The preview changed. Review it again.",
                    "La vista previa cambió. Revísala de nuevo.",
                )
                .into();
            cx.notify();
            return;
        }
        let commit = c.commit.clone();
        state.busy = true;
        let task = cx.background_executor().spawn(async move { commit(draft) });
        cx.notify();
        cx.spawn_in(w, async move |weak, w| {
            let result = task.await;
            let _ = weak.update_in(w, |s, w, cx| {
                let success = s.tr("Canvas.ini saved and verified on disk. Press F10 in game or restart the game. Canvas can close.",
                    "Canvas.ini guardado y verificado en disco. Pulsa F10 en el juego o reinícialo. Puedes cerrar Canvas.");
                let failed = s.tr("Save not verified. Do not reload. Reset all and refresh Library.",
                    "No se verificó el guardado. No recargues. Usa Restablecer todo y actualiza la Biblioteca.");
                let state = s.installed.as_mut().expect("installed Core");
                state.busy = false;
                let verified = result.is_ok();
                state.notice = match result {
                    Ok(updated) => {
                        state.catalog.as_mut().expect("reviewed catalog").interactive = Some(updated);
                        state.generation += 1;
                        s.visual.history.clear();
                        success.into()
                    }
                    Err(error) => {
                        state.core_conflict = true;
                        format!("{failed} {error}")
                    }
                };
                if verified {
                    s.record_save(dialogs::Receipt::Core);
                }
                s.initial_focus(w, cx);
                cx.notify();
            });
        }).detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings {
            version: 3,
            transparency: 0,
            enabled: 1,
            brightness: 100,
            contrast: 100,
            layers: 0,
            priority: 0,
            rotation: 0,
            autoplay: 1,
            start: 0,
            menus: [0; 9],
        }
    }

    #[test]
    fn map_wire_order_by_code_and_keep_team_portraits_out_of_the_preview() {
        let model = Session::connected(1);
        let sample = Sample::default();
        let routes: Vec<_> = (0..GLOBALS).map(|scene| Key { owner: 0, scene }).collect();
        let mut s = settings();
        s.priority = 1;
        s.menus[5] = 2;
        s.menus[6] = -1;
        s.layers = 2;
        let projected = project(&routes, &model, s, &sample);
        for (code, expected) in [
            ("GB", Some(0)),
            ("T01", Some(1)),
            ("E01", None),
            ("ST01", None),
            ("A99", Some(1)),
        ] {
            assert_eq!(
                projected
                    .iter()
                    .find(|k| SCENES[k.scene].0 == code)
                    .map(|k| k.owner),
                expected
            );
        }
        assert_eq!(Menu(8).get(s), 2);
        s.enabled = 0;
        assert!(project(&routes, &model, s, &sample).is_empty());
    }

    #[test]
    fn filter_pairs_before_rotating_and_never_renumber_for_hidden_owners() {
        let mut model = Session::connected(1);
        let routes: Vec<_> = [9, 10, 11, 12, 13, 15, 14]
            .into_iter()
            .flat_map(|scene| [0, 1].map(|owner| Key { owner, scene }))
            .collect();
        let mut s = settings();
        s.start = 13;
        let mixed = deck_for(&routes, &model, s);
        assert_eq!(&mixed[..2], &[routes[13], routes[0]]);
        s = Rotation.set(s, 1);
        assert_eq!(s.start, 0);
        s.start = 5;
        let single = deck_for(&routes, &model, s);
        assert_eq!(single.len(), 7);
        assert_eq!(&single[..3], &[routes[11], routes[13], routes[1]]);
        model.available.fill([true; SCENES.len()]);
        model.disk_routes = Some(single);
        model.hidden[1] = true;
        assert!(model.rows(Source::Rotation).is_empty());
    }

    #[test]
    fn shuffled_rounds_keep_pairs_unique_and_menu_pins_stable() {
        let mut model = Session::connected(1);
        let mut s = settings();
        s.priority = 3;
        s.autoplay = 2;
        s.menus[5] = 1;
        let routes: Vec<_> = (0..16)
            .flat_map(|scene| [0, 1].map(|owner| Key { owner, scene }))
            .filter(|k| k.loading() || k.owner == 0)
            .collect();
        let mut sample = Sample::default();
        sample.draw(s, false);
        let first = project(&routes, &model, s, &sample);
        let guide = first.iter().find(|k| SCENES[k.scene].0 == "GB").unwrap();
        assert_eq!(guide.owner, 1);
        for pool in [0, 1, 2] {
            s.rotation = pool;
            for _ in 0..3 {
                let deck = deck_for(&routes, &model, s);
                assert_ne!(deck.first(), Some(&model.current));
                assert_eq!(deck.len(), s.count() as usize);
                assert_eq!(
                    deck.iter()
                        .map(|k| k.index())
                        .collect::<std::collections::BTreeSet<_>>()
                        .len(),
                    deck.len()
                );
                assert!(
                    deck.iter()
                        .all(|k| pool == 0 || Some(k.owner) == provider(&model.ids, pool))
                );
                model.current = *deck.last().unwrap();
                assert_eq!(project(&routes, &model, s, &sample), first);
            }
        }
        sample.draw(s, true);
        let second = project(&routes, &model, s, &sample);
        assert_ne!(first, second);
        assert!(second.contains(guide));
    }

    #[test]
    fn contrast_precedes_brightness_and_clamps_rgb() {
        let mut s = settings();
        s.contrast = 150;
        s.brightness = 50;
        let table = lighting(Some(s));
        assert_eq!([table[0], table[128], table[255]], [0, 64, 159]);
        s.brightness = 150;
        assert_eq!(lighting(Some(s))[255], 255);
    }
}
