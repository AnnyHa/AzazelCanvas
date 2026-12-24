use super::*;
use std::collections::BTreeMap;

#[cfg(feature = "connected")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operation {
    Standard,
    Live,
    Restore,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Selection {
    pub order: Vec<usize>,
    pub hidden: Vec<bool>,
    pub pins: [Option<usize>; GLOBALS],
    pub priority: bool,
}

impl Session {
    pub fn selection(&self) -> Selection {
        Selection {
            order: self.order.clone(),
            hidden: self.hidden.clone(),
            pins: self.pins,
            priority: self.priority,
        }
    }
}

type Raw = (image::RgbaImage, Option<image::RgbaImage>, Option<u32>);
#[cfg(feature = "connected")]
pub(crate) struct Plan {
    pub summary: String,
    pub changed: usize,
    pub commit: Box<dyn FnOnce() -> io::Result<()> + Send>,
}
pub(crate) struct Catalog {
    pub interactive: Option<core_ui::Core>,
    pub ids: Vec<String>,
    pub names: Vec<String>,
    pub disk_routes: Option<Vec<Key>>,
    pub panel_route: bool,
    pub direct_sizes: [Option<(u32, u32)>; SCENES.len()],
    pub selection: Selection,
    pub available: Vec<[bool; SCENES.len()]>,
    pub covers: Vec<Option<Vec<u8>>>,
    pub versions: Vec<String>,
    #[cfg(feature = "connected")]
    pub valid: bool,
    pub status: String,
    #[cfg(feature = "connected")]
    pub keys: Vec<(&'static str, u8)>,
    pub load: Arc<dyn Fn(usize, usize) -> io::Result<Raw> + Send + Sync>,
    #[cfg(feature = "connected")]
    pub review: Arc<dyn Fn(Selection, u64, Operation, bool) -> io::Result<Plan> + Send + Sync>,
    pub save: Arc<dyn Fn(Selection) -> io::Result<()> + Send + Sync>,
}
pub(crate) struct Connection {
    pub folder: String,
    pub set_language: fn(bool),
    pub scan: Arc<dyn Fn() -> io::Result<Catalog> + Send + Sync>,
}
type Picture = (usize, usize);
const FULL_LIMIT: usize = 4;
const TILE_LIMIT: usize = 36;
struct Layers {
    base: Arc<RenderImage>,
    subject: Option<Arc<RenderImage>>,
    anchor: Option<u32>,
}
impl Layers {
    fn release(self, cx: &mut App) {
        cx.drop_image(self.base, None);
        if let Some(image) = self.subject { cx.drop_image(image, None); }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Request {
    key: Key,
    look: usize,
    full: bool,
}
impl Request {
    fn id(self) -> Picture { (self.key.index(), self.look) }
}

fn insert_bounded(
    cache: &mut BTreeMap<Picture, Layers>,
    request: Request,
    value: Layers,
    wanted: &[Request],
    full: bool,
) -> Option<Layers> {
    let limit = if full { FULL_LIMIT } else { TILE_LIMIT };
    if let Some(old) = cache.insert(request.id(), value) { return Some(old); }
    if cache.len() <= limit { return None; }
    // An in-flight result may no longer be visible. Keep the latest viewport, not the old one.
    let victim = cache.keys().copied().find(|&id| {
        !wanted.iter().any(|r| (!full || r.full) && r.id() == id)
    }).unwrap_or(request.id());
    cache.remove(&victim)
}

pub(super) struct State {
    pub connection: Connection,
    pub catalog: Option<Catalog>,
    pub saved_selection: Option<Selection>,
    pub covers: Vec<Option<Arc<Image>>>,
    layers: BTreeMap<Picture, Layers>,
    tiles: BTreeMap<Picture, Layers>,
    // Regrade the current reduced image without reopening the full DDS for each step.
    source: Option<(Key, Arc<Raw>)>,
    loading: bool,
    wanted: Vec<Request>,
    errors: BTreeMap<usize, String>,
    pub(super) generation: u64,
    pub busy: bool,
    pub core_conflict: bool,
    pub notice: String,
}
fn direct_bounds(canvas_width: f32, height: f32, code: &str, size: (u32, u32)) -> (f32, f32) {
    let span = height * size.0 as f32 / size.1 as f32;
    let left = if code == "E3" {
        // Estimated ECO0 right edge at x=1840 on the centered 1920 × 1080 reference.
        canvas_width / 2. + (1840. - 960.) * height / 1080. - span
    } else {
        (canvas_width - span) / 2.
    };
    (left, span)
}

#[cfg(test)]
mod tests {
    use super::direct_bounds;

    #[test]
    fn echo_uses_full_height_and_keeps_its_reference_edge() {
        for (canvas, height, right) in [(1920., 1080., 1840.), (960., 540., 920.), (3840., 1080., 2800.)] {
            let (left, width) = direct_bounds(canvas, height, "E3", (2040, 1440));
            assert_eq!(left + width, right);
            assert_eq!(width * 1440., height * 2040.);
        }
    }
}

impl State {
    pub fn new(connection: Connection) -> Self {
        Self {
            connection,
            catalog: None,
            saved_selection: None,
            covers: Vec::new(),
            layers: BTreeMap::new(),
            tiles: BTreeMap::new(),
            source: None,
            loading: false,
            wanted: Vec::with_capacity(TILE_LIMIT),
            errors: BTreeMap::new(),
            generation: 0,
            busy: false,
            core_conflict: false,
            notice: String::new(),
        }
    }
    pub fn ready(&self, key: Key, look: usize) -> bool {
        self.layers.contains_key(&(key.index(), look))
    }
    pub fn available(&self, key: Key, look: usize) -> bool {
        self.ready(key, look) || (!self.errors.contains_key(&key.index()) && self.tiles.contains_key(&(key.index(), look)))
    }
    pub fn image(&self, key: Key, look: usize) -> Option<ImageSource> {
        let id = (key.index(), look);
        self.layers.get(&id).or_else(|| self.tiles.get(&id)).map(|l| l.base.clone().into())
    }
    pub(super) fn clear_art(&mut self, cx: &mut App) {
        for (_, layers) in std::mem::take(&mut self.layers).into_iter().chain(std::mem::take(&mut self.tiles)) {
            layers.release(cx);
        }
        self.errors.clear();
    }
    pub fn draw(&self, key: Key, d: Draft, l: &Layout, (width, height): (f32, f32), layer: Layer, es: bool, thumbnail: bool) -> Div {
        let mut canvas = h_flex()
            .absolute()
            .top_0()
            .left_0()
            .w(px(l.width))
            .h(px(l.stage))
            .items_center()
            .justify_center()
            .overflow_hidden();
        let id = (key.index(), d.look);
        let tile = self.tiles.get(&id).filter(|_| !self.errors.contains_key(&key.index()));
        let full = self.layers.get(&id);
        let Some(layers) = (if thumbnail { tile.or(full) } else { full.or(tile) }) else {
            return canvas.child(div().text_sm().child(
                self.errors.get(&key.index()).cloned().unwrap_or_else(|| {
                    if width < 250. { "…".into() }
                    else { format!("{} {}…", if es { "Cargando" } else { "Loading" }, SCENES[key.scene].1) }
                }),
            ));
        };
        let scale = height / 1080.;
        let art = img(layers.base.clone())
            .absolute()
            .object_fit(ObjectFit::Contain);
        let top = (l.stage - height) / 2.;
        if let Some(bottom) = layers.anchor {
            let k = scale * (width / (1920. * scale)).min(1.);
            return canvas.child(
                art.left(px((l.width - width) / 2. + 160. * k))
                    .top(px(top + height - bottom as f32 * k / 4.))
                    .w(px(512. * k))
                    .h(px(944. * k)),
            );
        }
        let source_size = self.catalog.as_ref()
            .and_then(|c| c.direct_sizes[key.scene]).unwrap_or((3840, 1080));
        let (left, span) = direct_bounds(l.width, height, SCENES[key.scene].0, source_size);
        if layer != Layer::Character || layers.subject.is_none() {
            canvas = canvas.child(art.left(px(left)).top(px(top)).w(px(span)).h(px(height)));
        }
        if layer != Layer::Background && let Some(subject) = &layers.subject {
            let z = d.scale as f32 / 100.;
            let scale = if self.catalog.as_ref().is_some_and(|c| c.disk_routes.is_some()) {
                scale.min(width / 1920.)
            } else {
                scale
            };
            let subject_height = 1080. * scale;
            canvas = canvas.child(
                div()
                    .absolute()
                    .overflow_hidden()
                    .left(px((l.width - 1920. * scale) / 2.))
                    .top(px(top + height - subject_height))
                    .w(px(1920. * scale))
                    .h(px(subject_height))
                    .child(
                        img(subject.clone())
                            .absolute()
                            .left(px((960. * (1. - z) + d.x as f32) * scale))
                            .top(px((540. * (1. - z) + d.y as f32) * scale))
                            .w(px(1920. * scale * z))
                            .h(px(subject_height * z))
                            .object_fit(ObjectFit::Contain),
                    ),
            );
        }
        canvas
    }
}

fn bitmap(mut image: image::RgbaImage, look: usize, light: &[u8; 256], neutral: bool) -> image::RgbaImage {
    if neutral && look == 0 {
        for p in image.pixels_mut() { p.0.swap(0, 2); }
    } else {
        for p in image.pixels_mut() {
            let [r, g, b] = grade([p[0], p[1], p[2]], look);
            p.0[..3].copy_from_slice(&[b, g, r].map(|v| light[v as usize]));
        }
    }
    image
}

fn prepare((base, subject, anchor): Raw, request: Request, profile: Option<core_settings::Settings>, make_tile: bool) -> (Option<Layers>, Option<Layers>) {
    let neutral = profile.is_none_or(|s| (s.brightness, s.contrast) == (100, 100));
    let light = core_ui::lighting(profile);
    let convert = |im| bitmap(im, request.look, &light, neutral);
    let base = convert(base);
    let subject = subject.map(convert);
    let render = |im| Arc::new(RenderImage::new([image::Frame::new(im)]));
    let small = |im: &image::RgbaImage| render(image::imageops::thumbnail(im, (im.width()/4).max(1), (im.height()/4).max(1)));
    let tile = make_tile.then(|| Layers { base: small(&base), subject: subject.as_ref().map(small), anchor });
    let full = request.full.then(|| Layers { base: render(base), subject: subject.map(render), anchor });
    (full, tile)
}

#[cfg(not(feature = "desktop"))]
#[path = "..\\..\\tools\\story\\cache_report.rs"]
mod report;
#[cfg(not(feature = "desktop"))]
pub(crate) use report::cache_report;

impl Workspace {
    // Only one decode runs. Recompute priority after each completion, not once per scan.
    pub(super) fn request_art(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !w.is_visible() || !w.is_window_active() { return; }
        let Some(state) = self.installed.as_mut() else { return };
        let Some(catalog) = state.catalog.as_ref() else { return };
        if state.busy { return; }
        let m = &self.model;
        let library = self.section == Section::Library;
        let rows = if library { m.rows(Source::Global(None)) } else { m.filtered() };
        let wanted = &mut state.wanted;
        wanted.clear();
        let request = |key: Key, full| Request {
            key, look: if catalog.interactive.is_some() { self.visual.light() } else { m.work(key).draft.look }, full
        };
        if library && catalog.interactive.is_some()
            && let Some(&first) = m.rows(Source::Rotation).first() {
            wanted.push(request(first, false));
        }
        if !library && let Some(pos) = rows.iter().position(|&k| k == m.current) {
            wanted.push(request(m.current, true));
            if let Some(reference) = m.reference {
                let (key, draft) = m.comparison_art(reference);
                wanted.push(Request { key, look: draft.look, full: true });
            }
            if self.section == Section::Studio && !self.preview.focus_mode && catalog.interactive.is_some()
                && self.visual.screen_visible() && m.source != Source::Rotation {
                for &owner in &m.order {
                    if !m.hidden[owner] && m.available[owner][m.current.scene] {
                        wanted.push(request(Key { owner, ..m.current }, false));
                    }
                }
            }
            if rows.len() > 1 {
                for i in [pos + 1, pos + rows.len() - 1] {
                    wanted.push(request(rows[i % rows.len()], true));
                }
            }
        }
        if !self.preview.focus_mode {
            let rail = &self.preview.rail;
            let start = if library { 0 } else {
                let left = rail.bounds().left() - rail.offset().x;
                (0..rows.len()).take_while(|&i| rail.bounds_for_item(i)
                    .is_some_and(|item| item.right() < left)).count().saturating_sub(2)
            };
            let visible = if library { GLOBALS } else {
                let width = f32::from(rail.bounds().size.width);
                if width > 0. { Layout::columns(width) + 4 } else { 4 }
            };
            wanted.extend(rows.iter().skip(start).take(visible).map(|&k| request(k, false)));
            if self.finding && w.has_active_dialog(cx) {
                let query = self.finder.read(cx).value();
                let skip = ((-f32::from(self.finder_scroll.offset().y) / 56.) as usize).saturating_sub(4);
                wanted.extend(m.rows(m.source).into_iter().filter(|k| k.matches(query.as_ref(), &m.names))
                    .skip(skip).take(18).map(|k| request(k, false)));
            }
        }
        if state.loading { return; }
        let Some(next) = wanted.iter().copied().find(|r| {
            !state.errors.contains_key(&r.key.index()) && !state.layers.contains_key(&r.id())
                && (r.full || !state.tiles.contains_key(&r.id()))
        }) else { return };
        state.loading = true;
        let generation = state.generation;
        let load = catalog.load.clone();
        let profile = catalog.interactive.as_ref().map(|c| c.draft);
        let make_tile = !state.tiles.contains_key(&next.id());
        let keep = profile.is_some() && next.key == m.current && next.full;
        let cached = state.source.as_ref().filter(|(key,_)| *key == next.key).map(|(_,raw)| raw.clone());
        let task = cx.background_executor().spawn(async move {
            let raw = match cached {
                Some(raw) => raw,
                None => Arc::new(load(next.key.owner, next.key.scene)?),
            };
            let source = keep.then(|| (next.key, raw.clone()));
            Ok::<_, io::Error>((prepare(Arc::unwrap_or_clone(raw), next, profile, make_tile), source))
        });
        cx.spawn_in(w, async move |weak, cx| {
            let result = task.await;
            let _ = weak.update_in(cx, |s, w, cx| {
                let current = next.key == s.model.current && next.look == s.art_draft(s.model.current).look;
                let Some(state) = s.installed.as_mut() else { return };
                state.loading = false;
                if w.is_window_active() && w.is_visible() { cx.notify(); }
                if state.generation != generation { return; }
                match result {
                    Ok(((full, tile), source)) => {
                        if next.key == s.model.current && source.is_some() { state.source = source; }
                        if let Some(art) = full {
                            if current && make_tile && w.is_window_active() && w.is_visible() {
                                s.transition += 1;
                            }
                            if let Some(old) = insert_bounded(&mut state.layers, next, art, &state.wanted, true) {
                                old.release(cx);
                            }
                        }
                        if let Some(tile) = tile
                            && let Some(old) = insert_bounded(&mut state.tiles, next, tile, &state.wanted, false) {
                            old.release(cx);
                        }
                    }
                    Err(error) => {
                        state.errors.insert(next.key.index(), format!("{} · {}: {error}",
                            s.model.names[next.key.owner], SCENES[next.key.scene].0));
                    }
                }
            });
        }).detach();
    }

    pub(super) fn refresh_installed(&mut self, cx: &mut Context<Self>) {
        if self.core_dirty() { return; }
        let Some(state) = self.installed.as_mut() else {
            return;
        };
        if state.busy {
            return;
        }
        state.busy = true;
        state.generation += 1;
        let scan = state.connection.scan.clone();
        let task = cx.background_executor().spawn(async move { scan() });
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |s, cx| {
                let changed_message = s.tr("Collections changed while you had unsaved edits. Restore the previous set and retry, or close to discard.",
                    "Las colecciones cambiaron con ediciones pendientes. Recupera el conjunto anterior y reintenta, o cierra para descartar.");
                let Some(state) = s.installed.as_mut() else { return };
                state.busy = false;
                state.source = None;
                state.clear_art(cx);
                cx.notify();
                let mut catalog = match result {
                    Ok(c) => c,
                    Err(err) => {
                        state.notice = err.to_string();
                        state.catalog = None;
                        state.covers.clear();
                        return;
                    }
                };
                state.core_conflict = false;
                if state.catalog.is_none() {
                    state.notice.clear();
                }
                // A failed refresh invalidates the catalog, not the user's unsaved choices.
                let dirty = state.saved_selection.as_ref().is_some_and(|old| old != &s.model.selection());
                if catalog.ids != s.model.ids && (dirty || s.model.has_drafts()) {
                    state.catalog = None;
                    state.notice = changed_message.into();
                    return;
                }
                let previous = state.saved_selection.replace(catalog.selection.clone());
                s.model.reindex(catalog.ids.clone(), std::mem::take(&mut catalog.names));
                if !dirty {
                    let selection = &catalog.selection;
                    s.model.order.clone_from(&selection.order);
                    s.model.hidden.clone_from(&selection.hidden);
                    s.model.priority = selection.priority;
                    s.model.pins = selection.pins;
                }
                state.covers = catalog.covers.drain(..).map(|cover|
                    cover.map(|b| Arc::new(Image::from_bytes(ImageFormat::Png, b)))
                ).collect();
                s.model.available = std::mem::take(&mut catalog.available);
                s.model.interactive = catalog.interactive.is_some();
                s.visual = core_ui::Studio::new(catalog.interactive.as_ref());
                s.model.disk_routes = catalog.preview_routes(&s.model, &mut s.visual, true);
                s.model.direct_sizes = catalog.direct_sizes;
                s.model.panel_route = catalog.panel_route;
                if previous.is_none() && catalog.disk_routes.is_some() && !s.settings.first_library
                    && s.model.open(Source::Global(None))
                {
                    s.section = Section::Immersive;
                }
                if s.section != Section::Library && !s.model.filtered().contains(&s.model.current)
                    && !s.model.open(Source::Global(None)) {
                    s.section = Section::Library;
                    s.preview.focus_mode = false;
                }
                state.catalog = Some(catalog);
            });
        })
        .detach();
    }

    pub(super) fn installed_panel(&self, cx: &mut Context<Self>) -> Div {
        let state = self.installed.as_ref().expect("installed library");
        if let Some(catalog) = &state.catalog && let Some(core) = &catalog.interactive {
            return self.common_rules(core, cx)
                .when(!catalog.status.is_empty(), |d| d.child(ui::notice(&catalog.status)));
        }
        let mut panel = v_flex()
            .gap_2()
            .w_full()
            .p_3()
            .rounded(px(12.))
            .bg(rgb(PANEL))
            .child(
                div()
                    .font_semibold()
                    .child(self.tr("Configuration on disk", "Configuración en disco")),
            );
        if !state.notice.is_empty() {
            panel = panel.child(ui::notice(&state.notice));
        }
        if let Some(catalog) = &state.catalog
            && catalog.disk_routes.is_some()
        {
            if !catalog.status.is_empty() {
                panel = panel.child(ui::notice(&catalog.status));
            }
            return panel.child(ui::notice(self.tr(
                "Azazel Core · Read-only. Canvas cannot verify the game state.",
                "Azazel Core · Solo lectura. Canvas no puede verificar el estado del juego.",
            )));
        }
        #[cfg(not(feature = "connected"))]
        return panel;
        #[cfg(feature = "connected")]
        {
        if let Some(catalog) = &state.catalog {
            let mut keys = h_flex().flex_wrap().gap_2();
            for &(id, f) in &catalog.keys {
                let name = SCENES.iter().find(|s| s.0 == id).map_or(id, |s| s.1);
                keys = keys.child(
                    h_flex()
                        .rounded_md()
                        .bg(rgb(GROUND))
                        .px_2()
                        .py_1()
                        .gap_1()
                        .child(div().text_color(rgb(CYAN)).child(format!("F{f}")))
                        .child(name),
                );
            }
            panel=panel.child(div().text_sm().text_color(rgb(SOFT)).child(catalog.status.clone()))
                .child(self.tr("Live: after verification, press F10 once. In game, Ctrl + Shift without Alt toggles each menu. Canvas cannot observe the game.",
                    "Live: tras verificar, pulsa F10 una vez. En el juego, Ctrl + Mayús sin Alt alterna cada menú. Canvas no lee el juego."))
                .child(keys);
        }
        panel.child(div().text_sm().text_color(rgb(SOFT)).child(
            self.tr("Save preferences changes Canvas only. Standard fixes the seven providers. Restore removes Live. Guidebook and Quests stay with Shorekeeper.",
                "Guardar preferencias solo cambia Canvas. Estándar fija los siete proveedores. Restaurar retira Live. Guidebook y Quests siguen con Shorekeeper.")))
        }
    }

    pub(super) fn library_actions(&self, l: &Layout, cx: &mut Context<Self>) -> Div {
        let compact = l.viewport < 850.;
        let mut actions = h_flex()
            .w(px(l.width))
            .flex_none()
            .justify_center()
            .items_center()
            .flex_wrap()
            .gap(px(6.))
            .child(
                button(
                    "demo-rotation",
                    self.tr("Preview rotation", "Ver rotación"),
                    cx,
                )
                .when(!self.model.rows(Source::Rotation).is_empty(), |b| b.pad_target(&self.controls, &self.controls.actions[0]))
                .h(px(36.))
                .px(px(9.))
                .bg(rgb(PANEL))
                .text_color(rgb(CYAN))
                .label(self.tr("Preview rotation", "Ver rotación"))
                .disabled(self.model.rows(Source::Rotation).is_empty())
                .on_click(cx.listener(|s, _, w, cx| {
                    s.open(Source::Rotation, Section::Immersive, w, cx);
                })),
            );
        if let Some(state) = &self.installed
            && let Some(catalog) = &state.catalog
        {
            let dirty = self.model.selection() != catalog.selection && !self.core_dirty();
            actions = actions.child(
                ui::secondary("installed-save")
                    .when(dirty, |b| {
                        b.pad_target(&self.controls, &self.controls.actions[1])
                    })
                    .h(px(36.))
                    .label(if catalog.interactive.is_some() {
                        self.tr("Save order & visibility", "Guardar orden y visibilidad")
                    } else if compact {
                        self.tr("Save", "Guardar")
                    } else {
                        self.tr("Save preferences", "Guardar preferencias")
                    })
                    .accessibility_label(self.tr("Save preferences", "Guardar preferencias"))
                    .disabled(state.busy || !dirty)
                    .on_click(cx.listener(|s, _, _, cx| s.save_selection(cx))),
            );
            #[cfg(feature = "connected")]
            for (i, (op, label)) in [
                (Operation::Live, self.tr("Prepare Live…", "Preparar Live…")),
                (Operation::Standard, self.tr("Standard…", "Estándar…")),
                (
                    Operation::Restore,
                    self.tr("Restore rules…", "Restaurar reglas…"),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let disabled = state.busy
                    || !catalog.valid
                    || (op != Operation::Restore
                        && (0..7).any(|i| self.model.effective(i).is_none()));
                actions = actions.child(
                    button(("installed-operation", i), label, cx)
                        .when(!disabled, |b| {
                            b.pad_target(&self.controls, &self.controls.actions[2 + i])
                        })
                        .label(if compact && i == 2 {
                            self.tr("Restore…", "Restaurar…")
                        } else {
                            label
                        })
                        .h(px(36.))
                        .px(px(8.))
                        .when(i == 0, |b| {
                            b.bg(rgb(0x20393f))
                                .text_color(rgb(CYAN))
                                .border_1()
                                .border_color(rgb(0x427e7a))
                        })
                        .disabled(disabled)
                        .on_click(cx.listener(move |s, _, w, cx| s.review_installed(op, w, cx))),
                );
            }
            actions = actions.child(
                ui::quiet("installed-refresh")
                    .when(!self.core_dirty(), |b| b.pad_target(&self.controls, &self.controls.actions[5]))
                    .h(px(36.))
                    .label(self.tr("Refresh", "Actualizar"))
                    .disabled(state.busy || self.core_dirty())
                    .on_click(cx.listener(|s, _, _, cx| {
                        if let Some(state) = &mut s.installed {
                            state.notice.clear();
                        }
                        s.refresh_installed(cx)
                    })),
            );
        }
        h_flex()
            .w_full()
            .flex_none()
            .justify_center()
            .bg(rgb(0x0e1620))
            .border_t_1()
            .border_color(rgb(0x2a3a49))
            .py(px(8.))
            .child(actions)
    }

    fn save_selection(&mut self, cx: &mut Context<Self>) {
        if self.core_dirty() { return; }
        let selection = self.model.selection();
        let Some(state) = self.installed.as_mut().filter(|s| !s.busy) else {
            return;
        };
        let Some(catalog) = &state.catalog else {
            return;
        };
        let save = catalog.save.clone();
        state.busy = true;
        let draft = selection.clone();
        let task = cx
            .background_executor()
            .spawn(async move { save(draft) });
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |s, cx| {
                let msg = s.tr(
                    "Saved in Canvas only. No rules changed.",
                    "Guardado solo en Canvas. Las reglas no cambiaron.",
                );
                let state = s.installed.as_mut().unwrap();
                state.busy = false;
                match result {
                    Ok(()) => {
                        state.saved_selection = Some(selection);
                        state.notice = msg.into();
                        s.record_save(dialogs::Receipt::Library);
                        s.refresh_installed(cx);
                    }
                    Err(err) => state.notice = err.to_string(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    #[cfg(feature = "connected")]
    fn review_installed(&mut self, op: Operation, w: &mut Window, cx: &mut Context<Self>) {
        let selection = self.model.selection();
        let seed = self.model.seed;
        let spanish = self.spanish;
        let Some(state) = self.installed.as_mut().filter(|s| !s.busy) else {
            return;
        };
        let Some(catalog) = &state.catalog else {
            return;
        };
        state.busy = true;
        let review = catalog.review.clone();
        let draft = selection.clone();
        let task = cx
            .background_executor()
            .spawn(async move { review(draft, seed, op, spanish) });
        cx.notify();
        cx.spawn_in(w,async move|weak,w|{
            let result=task.await;
            let _=weak.update_in(w,|s,w,cx|{
                let state=s.installed.as_mut().unwrap();
                state.busy=false;
                cx.notify();
                let plan=match result {
                    Ok(p)=>p,
                    Err(err)=>{state.notice=err.to_string();return;}
                };
                if s.section!=Section::Library || selection!=s.model.selection() || w.has_active_dialog(cx){
                    state.notice=if spanish {"La selección cambió. Revisa de nuevo."}else{"Selection changed. Review again."}.into();return;
                }
                let generation=state.generation;
                let title=match op{Operation::Live=>s.tr("Prepare Live","Preparar Live"),Operation::Standard=>s.tr("Apply standard rules","Aplicar reglas estándar"),Operation::Restore=>s.tr("Restore original rules","Restaurar reglas originales")};
                let note=s.tr("Only these INI files will change. Wait for verification before pressing F10. Session artwork edits are not applied.",
                    "Solo se modificarán estos INI. Espera la verificación antes de pulsar F10. Los ajustes visuales de la sesión no se aplican.");
                let summary=plan.summary.replace('\\',"\\\u{200b}");
                let total=plan.changed;
                let hint=if spanish {format!("{total} archivos INI · Usa la rueda o Av Pág para ver las rutas y el respaldo.")}
                    else {format!("{total} INI files · Scroll or press Page Down to review all paths and the backup.")};
                let scroll=ScrollHandle::new();
                let commit=std::rc::Rc::new(std::cell::RefCell::new(Some(plan.commit)));
                let entity=cx.entity();
                let cancel=cx.focus_handle();
                let first=std::cell::Cell::new(true);
                let cancel_label=s.tr("Cancel","Cancelar");
                let confirm=s.tr("Confirm write","Confirmar escritura");
                w.open_dialog(cx,move|d,w,cx|{
                    if first.replace(false){cancel.focus(w,cx);}
                    let entity=entity.clone();
                    let selection=selection.clone();
                    let commit=commit.clone();
                    let scroll_keys=scroll.clone();
                    let height=px((f32::from(w.viewport_size().height)-265.).clamp(86.,550.));
                    d.title(title).centered().width(px((f32::from(w.viewport_size().width)-40.).min(780.))).overlay_closable(false)
                        .child(div().text_sm().font_semibold().text_color(rgb(CYAN)).child(hint.clone()))
                        .child(div().relative().w_full().h(height)
                            .child(v_flex().id("pair-paths").size_full().overflow_y_scroll().track_scroll(&scroll)
                                .pr(px(16.)).child(v_flex().w_full().flex_none().gap_2().child(ui::notice(note))
                                    .children(summary.lines().map(|line|div().flex_none().text_sm().child(line.to_owned())))))
                            .vertical_scrollbar(&scroll))
                        .footer(ui::dialog_actions().child(ui::secondary("pair-cancel").track_focus(&cancel).label(cancel_label).on_click(|_,w,cx|w.close_dialog(cx)))
                            .child(ui::accent("pair-write",confirm,cx).on_click(move|_,w,cx|{
                                w.close_dialog(cx);
                                let Some(commit)=commit.borrow_mut().take() else{return};
                                entity.update(cx,|s,cx|{
                                    if s.model.selection()!=selection || s.section!=Section::Library ||
                                        !s.installed.as_ref().is_some_and(|st|!st.busy && st.generation==generation){
                                            s.message=s.tr("Selection changed. Review again.","La selección cambió. Revisa de nuevo.").into();
                                            cx.notify();return;
                                        }
                                    s.installed.as_mut().unwrap().busy=true;
                                    let task=cx.background_executor().spawn(async move{commit()});
                                    cx.notify();
                                    cx.spawn(async move|weak,cx|{
                                        let result=task.await;
                                        let _=weak.update(cx,|s,cx|{
                                            let success=s.tr("Rules verified on disk. Press F10 manually. In-game result unknown.","Reglas verificadas en disco. Pulsa F10 manualmente. Resultado en el juego sin verificar.");
                                            let error=s.tr("Do not reload","No recargues");
                                            let state=s.installed.as_mut().unwrap();
                                            state.busy=false;
                                            state.notice=match result {Ok(())=>success.into(),Err(e)=>format!("{error}: {e}")};
                                            s.refresh_installed(cx);
                                        });
                                    }).detach();
                                });
                            })).on_key_down(move|e,w,cx|{
                                if scroll_keys_for(&scroll_keys,e.keystroke.key.as_str()){w.refresh();cx.stop_propagation();}
                            }))
                });
            });
        }).detach();
    }
}
