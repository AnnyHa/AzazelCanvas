use super::*;
use azazel_canvas::adaptive::{self, Library, SCENES, Scene};
use studio_ui::{INK, MUTED, PANEL, SKY, segment};

const GROUPS: [&str; 4] = ["All", "Menus", "Loading", "Panels"];

fn group(id: &str) -> usize {
    if adaptive::is_panel(id) {
        3
    } else if id.starts_with('H') {
        2
    } else {
        1
    }
}

const FRAMES: [(&str, u32); 6] = [
    ("16:9", 1920),
    ("21:9", 2520),
    ("32:9", 3840),
    ("3440 × 1440", 2580),
    ("16:10", 1728),
    ("4:3", 1440),
];

#[derive(Default)]
pub(super) struct Workspace {
    pub collections: bool,
    pub(super) before: Option<(usize, Arc<Image>, Option<u32>)>,
    pub(super) comparing: bool,
    pub(super) drag: Option<Point<Pixels>>,
    library: Option<Arc<Library>>,
    sources: Vec<Option<library::Pack>>,
    installed: Vec<Option<Scene>>,
    pub(super) pick_available: bool,
    previews: Vec<Option<Arc<Image>>>,
    pub(super) selected: usize,
    focused: bool,
    category: usize,
    carousel: bool,
    frame: usize,
    pub(super) message: String,
}

impl Workspace {
    pub(super) fn select_destination(&mut self, i: usize) {
        self.selected = i;
        self.focused = true;
        self.category = group(SCENES[i].0);
        self.comparing = false;
        self.drag = None;
    }
    pub(super) fn show_all(&mut self) {
        self.focused = false;
        self.category = 0;
        self.comparing = false;
        self.drag = None;
    }
    pub(super) fn replace(&mut self, lib: Library) {
        self.library = Some(Arc::new(lib));
        self.refresh_images();
    }
    pub(super) fn matches_sources(&self, sources: &[Option<library::Pack>]) -> bool {
        self.sources == sources
    }
    fn scene(&self, i: usize) -> Option<&Scene> {
        if self.sources.get(i)?.as_ref()?.legacy && LEGACY_EDITING {
            self.library.as_ref()?.scenes.get(i)
        } else {
            self.installed.get(i)?.as_ref()
        }
    }
    fn pick_screen(&mut self, opening: bool) -> bool {
        let ready = |i: usize| {
            self.scene(i).is_some_and(|s| s.preview.is_some())
                && self.sources[i]
                    .as_ref()
                    .is_some_and(|p| p.available(SCENES[i].0))
        };
        if !opening && ready(self.selected) {
            return true;
        }
        let first = (0..SCENES.len()).find(|&i| ready(i));
        self.selected = first
            .or_else(|| self.sources.iter().position(Option::is_some))
            .unwrap_or(0);
        first.is_some()
    }
    fn refresh_images(&mut self) {
        self.previews = (0..SCENES.len())
            .map(|i| {
                let png = self.scene(i)?.preview.as_ref()?;
                Some(Arc::new(Image::from_bytes(ImageFormat::Png, png.clone())))
            })
            .collect();
        self.comparing = false;
        self.drag = None;
    }
    pub(super) fn library(&self) -> Option<Arc<Library>> {
        self.library.clone()
    }
    pub(super) fn remember(&mut self) {
        if let (Some(Some(im)), Some(lib)) = (self.previews.get(self.selected), &self.library)
            && self.sources[self.selected]
                .as_ref()
                .is_some_and(|p| p.legacy)
        {
            self.before = Some((self.selected, im.clone(), lib.scenes[self.selected].anchor));
        }
    }
    fn indices(&self) -> Vec<usize> {
        if self.focused {
            return vec![self.selected];
        }
        let items: Vec<_> = SCENES
            .iter()
            .enumerate()
            .filter(|(i, (id, _))| {
                self.sources.get(*i).is_some_and(Option::is_some)
                    && (self.category == 0 || self.category == group(id))
            })
            .map(|(i, _)| i)
            .collect();
        if items.is_empty() {
            vec![self.selected]
        } else {
            items
        }
    }

    fn move_by(&mut self, delta: isize) {
        self.comparing = false;
        self.drag = None;
        let items = self.indices();
        let pos = items.iter().position(|i| *i == self.selected).unwrap_or(0);
        self.selected = items[(pos as isize + delta).rem_euclid(items.len() as isize) as usize];
    }

    fn filter(&mut self, category: usize) {
        self.focused = false;
        self.comparing = false;
        self.drag = None;
        self.category = category;
        let items = self.indices();
        if !items.contains(&self.selected) {
            self.selected = items
                .iter()
                .copied()
                .find(|&i| self.previews.get(i).is_some_and(Option::is_some))
                .unwrap_or(items[0]);
        }
    }
}

impl Editor {
    pub(super) fn load_adaptive(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        let root = self.project_root.clone();
        let sources = self.manager.sources();
        self.adaptive.sources.clear();
        self.adaptive.before = None;
        self.adaptive.message = tr("Opening artwork…", "Abriendo imágenes…").into();
        let task = cx.background_executor().spawn(async move {
            let legacy = sources
                .iter()
                .flatten()
                .any(|p| p.legacy && LEGACY_EDITING)
                .then(|| adaptive::open(&root, None))
                .transpose();
            let installed: Vec<_> = sources
                .iter()
                .enumerate()
                .map(|(i, source)| {
                    let pack = source
                        .as_ref()
                        .filter(|p| !p.legacy || !LEGACY_EDITING)?;
                    let key = SCENES[i].0;
                    Some(pack.read_preview(key).unwrap_or_else(|err| Scene {
                        anchor: None,
                        preview: None,
                        status: "Check files".into(),
                        detail: format!("{key}.dds: {err}"),
                    }))
                })
                .collect();
            (sources, legacy, installed)
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (sources, legacy, installed) = task.await;
            let _ = this.update(cx, |e, cx| {
                e.busy = false;
                if sources != e.manager.sources() {
                    e.load_adaptive(cx);
                    return;
                }
                let state = &mut e.adaptive;
                state.sources = sources;
                state.installed = installed;
                state.message.clear();
                state.library = match legacy {
                    Ok(lib) => lib.map(Arc::new),
                    Err(err) => {
                        state.message = azazel_canvas::ui_format!("Cannot read Shorekeeper: {err}", "No se pudo leer Shorekeeper: {err}");
                        None
                    }
                };
                state.refresh_images();
                let opening = std::mem::take(&mut e.manager.opening_art);
                let pick = std::mem::take(&mut state.pick_available);
                if opening || pick {
                    let available = state.pick_screen(opening);
                    if opening && !available && e.manager.next_personal_collection() {
                        e.manager.opening_art = true;
                        e.load_adaptive(cx);
                        return;
                    } else if opening && !available {
                        e.manager.no_art(tr("No compatible local preview. Check the collection files in Library.", "No hay una vista previa compatible. Revisa los archivos en Biblioteca."));
                    } else if opening {
                        state.show_all();
                        state.collections = false;
                        e.manager.section = Section::Immersive;
                        e.manager.focus_art = true;
                        e.scrolls.remove(Section::Immersive.label(false));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn gallery_tile(
        &self,
        i: usize,
        status: &str,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (id, title) = SCENES[i];
        let supported = self.manager.artwork(i).is_ok();
        let status = if supported {
            self.local_label(status)
        } else {
            tr("Unavailable", "No disponible")
        };
        let active = self.adaptive.selected == i;
        let mut tile = studio_ui::selection(active, PANEL)
            .w(px(width))
            .h(px(height + 32.))
            .flex_none();
        let mut picture = h_flex()
            .w_full()
            .h(px(height))
            .flex_none()
            .justify_center()
            .items_center()
            .overflow_hidden()
            .bg(rgb(studio_ui::MAT));
        if supported && let Some(image) = &self.adaptive.previews[i] {
            picture = picture.child(img(image.clone()).size_full().object_fit(
                if adaptive::is_panel(id) {
                    ObjectFit::Contain
                } else {
                    ObjectFit::Cover
                },
            ));
        } else {
            picture = picture.child(
                div()
                    .text_sm()
                    .text_color(rgb(MUTED))
                    .child(status.to_owned()),
            );
        }
        tile = tile.child(picture).child(
            div()
                .px_2()
                .text_sm()
                .text_color(rgb(if active { SKY } else { INK }))
                .child(if width >= 132. { title } else { id }),
        );
        studio_ui::thumbnail(
            ("gallery-tile", i),
            size(px(width), px(height + 32.)),
            active,
            format!("{title}, {id}, {status}"),
            tile,
        )
        .disabled(self.busy)
        .on_click(cx.listener(move |e, _, w, cx| {
            e.adaptive.selected = i;
            e.adaptive.comparing = false;
            e.adaptive.drag = None;
            e.echo_focus.focus(w, cx);
            cx.notify();
        }))
        .into_any_element()
    }

    fn gallery_browser(&self, width: f32, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let state = &self.adaptive;
        let items = state.indices();
        let pos = items.iter().position(|i| *i == state.selected).unwrap_or(0);
        let mut strip = h_flex().w_full().items_center().justify_center().gap_2();
        let (offset, step) = if state.carousel {
            let radius = if width >= 960. {
                3
            } else if width >= 600. {
                2
            } else {
                1
            };
            let radius = radius.min((items.len() - 1) / 2);
            let base = ((width - 16. * radius as f32 - 12.) / (2. * radius as f32 + 1.36))
                .floor()
                .min(if compact { 128. } else { 180. });
            for n in 0..=2 * radius {
                let i = items[(pos + items.len() + n - radius) % items.len()];
                let size = if n == radius { base * 1.36 } else { base };
                strip = strip.child(self.gallery_tile(
                    i,
                    state.scene(i).map_or("Unavailable", |s| s.status.as_str()),
                    size,
                    size * 0.55,
                    cx,
                ));
            }
            (pos, 1)
        } else {
            let columns = if compact {
                ((width + 8.) / 119.).floor().clamp(2., 7.) as usize
            } else {
                2
            };
            let per_page = columns * if compact { 1 } else { 3 };
            let start = pos / per_page * per_page;
            let size = ((width - 8. * (columns - 1) as f32 - 8.) / columns as f32).floor();
            strip = strip.flex_wrap().justify_start();
            for &i in items.iter().skip(start).take(per_page) {
                strip = strip.child(self.gallery_tile(
                    i,
                    state.scene(i).map_or("Unavailable", |s| s.status.as_str()),
                    size,
                    (size * 0.56).min(if compact { 76. } else { 124. }),
                    cx,
                ));
            }
            (start, per_page)
        };
        let mut nav = h_flex().justify_between().items_center().gap_2();
        for (next, label) in [
            (false, self.tr("Previous", "Anterior")),
            (true, self.tr("Next", "Siguiente")),
        ] {
            let target = if next {
                (offset + step) % items.len()
            } else {
                (offset + items.len() - 1) % items.len()
            };
            let target = if !state.carousel && next && offset + step >= items.len() {
                0
            } else {
                target
            };
            let i = items[target];
            nav = nav.child(
                Button::new(("gallery-browse", usize::from(next)))
                    .ghost()
                    .h(px(32.))
                    .label(label)
                    .disabled(self.busy || items.len() <= step)
                    .on_click(cx.listener(move |e, _, _, cx| {
                        e.adaptive.selected = i;
                        e.adaptive.comparing = false;
                        e.adaptive.drag = None;
                        cx.notify();
                    })),
            );
            if !next {
                nav = nav.child(
                    div()
                        .text_sm()
                        .text_color(rgb(MUTED))
                        .child(if state.carousel {
                            format!("{} / {}", pos + 1, items.len())
                        } else {
                            format!(
                                "{}–{} / {}",
                                offset + 1,
                                (offset + step).min(items.len()),
                                items.len()
                            )
                        }),
                );
            }
        }
        v_flex()
            .w(px(width))
            .flex_none()
            .gap_1()
            .child(strip)
            .child(nav)
            .into_any_element()
    }

    pub(super) fn adaptive_screen(&self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let state = &self.adaptive;
        if state.sources.len() != SCENES.len()
            || state
                .sources
                .iter()
                .enumerate()
                .any(|(i, source)| source.as_ref() != self.manager.artwork(i).ok())
        {
            return studio_ui::page()
                .child(studio_ui::notice(&state.message))
                .into_any_element();
        }

        let content = f32::from(w.viewport_size().width) - 52.;
        let wide = content >= 880. && !state.carousel && !state.focused;
        let mut page = studio_ui::page()
            .id("adaptive-workspace")
            .track_focus(&self.echo_focus)
            .tab_stop(true)
            .focus_visible(|d| d.border_1().border_color(rgb(SKY)))
            .on_key_down(cx.listener(|e, event: &KeyDownEvent, w, cx| {
                if e.busy {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "escape" if e.adaptive.focused => e.adaptive.show_all(),
                    "escape" => e.navigate(Section::Library, w, cx),
                    "left" if event.keystroke.modifiers.shift => {
                        e.adaptive.frame = (e.adaptive.frame + FRAMES.len() - 1) % FRAMES.len()
                    }
                    "right" if event.keystroke.modifiers.shift => {
                        e.adaptive.frame = (e.adaptive.frame + 1) % FRAMES.len()
                    }
                    "up" | "left" => e.adaptive.move_by(-1),
                    "down" | "right" => e.adaptive.move_by(1),
                    "g" => e.adaptive.carousel = false,
                    "c" => e.adaptive.carousel = true,
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }));
        let browser_width = if wide {
            (content * 0.32).clamp(310., 420.)
        } else {
            content
        };
        let mut categories = studio_ui::toolbar();
        for (i, label) in GROUPS.into_iter().enumerate() {
            categories = categories.child(
                segment(
                    ("gallery-group", i),
                    self.local_label(label),
                    state.category == i,
                    cx,
                )
                .disabled(
                    (self.busy && state.category != i)
                        || (i != 0
                            && !state
                                .sources
                                .iter()
                                .enumerate()
                                .any(|(n, p)| p.is_some() && group(SCENES[n].0) == i)),
                )
                .on_click(cx.listener(move |e, _, _, cx| {
                    if e.busy {
                        return;
                    }
                    e.adaptive.filter(i);
                    cx.notify();
                })),
            );
        }
        let mut modes = studio_ui::toolbar();
        for (i, label) in ["Grid", "Carousel"].into_iter().enumerate() {
            modes = modes.child(
                segment(
                    ("gallery-mode", i),
                    self.local_label(label),
                    state.carousel == (i == 1),
                    cx,
                )
                .disabled(self.busy && state.carousel != (i == 1))
                .on_click(cx.listener(move |e, _, _, cx| {
                    if e.busy {
                        return;
                    }
                    e.adaptive.carousel = i == 1;
                    cx.notify();
                })),
            );
        }
        if state.focused {
            page = page.child(
                studio_ui::toolbar()
                    .child(
                        studio_ui::secondary("all-destinations")
                            .label(tr("All screens", "Todas las pantallas"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|e, _, _, cx| {
                                e.adaptive.show_all();
                                cx.notify();
                            })),
                    )
                    .child(if self.manager.collection_only {
                        SCENES[state.selected].1.to_owned()
                    } else {
                        azazel_canvas::ui_format!(
                            "{} · Assigned screen",
                            "{} · Pantalla asignada",
                            SCENES[state.selected].1
                        )
                    }),
            );
        } else {
            page = page.child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .justify_between()
                    .child(categories)
                    .child(modes),
            );
        };
        let list = (!state.focused).then(|| self.gallery_browser(browser_width, !wide, cx));
        let (id, title) = SCENES[state.selected];
        let provider = match self.manager.artwork(state.selected) {
            Ok(provider) => provider,
            Err(reason) => {
                return page
                    .when_some(list, |p, list| p.child(list))
                    .child(studio_ui::title(format!("{title} · {id}")))
                    .child(studio_ui::notice(&reason))
                    .child(
                        h_flex().child(
                            studio_ui::secondary("choose-provider")
                                .label(tr("Back to Library", "Volver a Biblioteca"))
                                .on_click(
                                    cx.listener(|e, _, w, cx| e.navigate(Section::Library, w, cx)),
                                ),
                        ),
                    )
                    .into_any_element();
            }
        };
        let editable = state.library.as_deref().filter(|_| LEGACY_EDITING && provider.legacy);
        let Some(scene) = state.scene(state.selected) else {
            page = page.child(studio_ui::notice(&state.message));
            if provider.legacy && LEGACY_EDITING && !self.busy {
                page = page.child(self.recovery_controls(state.selected, cx));
            }
            return page
                .when_some(list, |p, list| p.child(list))
                .into_any_element();
        };
        let mut frames = h_flex().flex_wrap().gap_2();
        for (i, &(label, _)) in FRAMES.iter().enumerate() {
            frames = frames.child(
                segment(("layer-frame", i), label, i == state.frame, cx)
                    .disabled(self.busy)
                    .on_click(cx.listener(move |e, _, _, cx| {
                        e.adaptive.frame = i;
                        cx.notify();
                    })),
            );
        }
        let mut detail = v_flex().min_w_0().gap_2().when(wide, |d| d.flex_1()).child(
            h_flex()
                .flex_wrap()
                .gap_1()
                .items_center()
                .justify_between()
                .child(studio_ui::heading(
                    &provider.name,
                    format!("{title} · {id}"),
                ))
                .child(
                    studio_ui::quiet("back-library")
                        .label(tr("‹ Library", "‹ Biblioteca"))
                        .h(px(studio_ui::COMPACT_HEIGHT))
                        .disabled(self.busy)
                        .on_click(cx.listener(|e, _, w, cx| e.navigate(Section::Library, w, cx))),
                ),
        );
        let info = div()
            .text_sm()
            .text_color(rgb(MUTED))
            .child(azazel_canvas::ui_format!(
                "{} · Local: {} · Installed rules: {} · In-game provider unverified",
                "{} · Local: {} · Reglas instaladas: {} · Proveedor sin verificar en el juego",
                provider.name,
                self.local_label(&scene.status),
                provider.destinations[id].label()
            ));
        if state.collections
            && let Some(lib) = editable
        {
            detail = detail.child(self.profile_bar(lib, cx));
        }
        if cfg!(feature = "connected") && provider.core.is_none() {
            detail = detail.child(studio_ui::notice(tr(
                "Installed DDS preview. Review and apply menu assignments in Library.",
                "Vista del DDS instalado. Revisa y aplica las asignaciones de menús en Biblioteca.",
            )));
        } else if !provider.legacy || !LEGACY_EDITING {
            detail = detail.child(studio_ui::notice(tr(
                "DDS preview only. Editing, applying and restoring are unavailable.",
                "Solo vista previa DDS. No se puede editar, aplicar ni restaurar.",
            )));
        }
        if let Some(image) = &state.previews[state.selected] {
            let before = state
                .before
                .as_ref()
                .filter(|(i, _, _)| provider.legacy && *i == state.selected && state.comparing);
            let image = before.map_or(image, |(_, im, _)| im);
            let anchor = before.map_or(scene.anchor, |(_, _, anchor)| *anchor);
            let (label, width) = FRAMES[state.frame];
            let width = width as f32;
            let available = if wide {
                content - browser_width - 16.
            } else {
                content
            };
            let height = (available * 1080. / width).min(
                (studio_ui::content_height(w) - if state.carousel { 426. } else { 256. }).max(180.),
            );
            let scale = height / 1080.;
            let art = if let Some(bottom) = anchor {
                let ui_scale = scale * (width / 1920.).min(1.);
                img(image.clone())
                    .absolute()
                    .left(px(160. * ui_scale))
                    .top(px(height - bottom as f32 * ui_scale / 4.))
                    .w(px(512. * ui_scale))
                    .h(px(944. * ui_scale))
            } else {
                img(image.clone())
                    .absolute()
                    .top_0()
                    .left(px((width - 3840.) * scale / 2.))
                    .w(px(3840. * scale))
                    .h(px(height))
            };
            detail = detail
                .child(
                    studio_ui::canvas()
                        .when(anchor.is_some(), |d| d.bg(rgb(studio_ui::ARTBOARD)))
                        .child(
                            div()
                                .id("layer-preview")
                                .when(
                                    state.collections
                                        && editable.is_some()
                                        && !adaptive::is_panel(id)
                                        && id != "E01"
                                        && before.is_none()
                                        && !self.busy,
                                    |d| {
                                        d.cursor_crosshair()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|e, event: &MouseDownEvent, _, _| {
                                                    e.adaptive.drag = Some(event.position)
                                                }),
                                            )
                                            .on_mouse_up(
                                                MouseButton::Left,
                                                cx.listener(
                                                    move |e, event: &MouseUpEvent, _, cx| {
                                                        if let Some(origin) = e.adaptive.drag.take()
                                                        {
                                                            let dx = (f32::from(
                                                                event.position.x - origin.x,
                                                            ) / scale)
                                                                .round()
                                                                as i32;
                                                            let dy = (f32::from(
                                                                event.position.y - origin.y,
                                                            ) / scale)
                                                                .round()
                                                                as i32;
                                                            e.adjust_subject(dx, dy, 0, cx);
                                                        }
                                                    },
                                                ),
                                            )
                                    },
                                )
                                .role(gpui::accesskit::Role::Group)
                                .aria_label(azazel_canvas::ui_format!(
                                    "{title} preview, {label}",
                                    "Vista previa de {title}, {label}"
                                ))
                                .relative()
                                .overflow_hidden()
                                .flex_none()
                                .w(px(width * scale))
                                .h(px(height))
                                .child(art),
                        ),
                )
                .child(frames)
                .when_some(editable, |d, lib| {
                    d.child(self.collection_controls(lib, cx))
                })
                .child(if scene.anchor.is_some() {
                    format!(
                        "{label} · {} · {}",
                        self.tr("Bottom aligned", "Anclaje inferior"),
                        scene.detail
                    )
                } else {
                    format!(
                        "{label} · {} × 1080 · {}",
                        width as u32,
                        self.tr("Center crop", "Recorte central")
                    )
                });
        } else if !provider.legacy || !LEGACY_EDITING {
            detail = detail.child(studio_ui::notice(&scene.detail));
        } else {
            detail = detail.child(studio_ui::notice(tr(
                "No editable artwork for this screen in the current Shorekeeper profile.",
                "El perfil actual de Shorekeeper no tiene imágenes editables para esta pantalla.",
            )));
        }
        detail = if self.busy && !state.message.is_empty() {
            detail.child(
                div()
                    .text_sm()
                    .text_color(rgb(SKY))
                    .child(state.message.clone()),
            )
        } else {
            detail.child(info).when(!state.message.is_empty(), |d| {
                d.child(studio_ui::notice(&state.message))
            })
        };
        if scene.preview.is_none()
            && state.collections
            && let Some(lib) = editable
        {
            detail = detail.child(self.collection_controls(lib, cx));
        }
        detail = detail.child(div().text_sm().text_color(rgb(MUTED)).child(self.tr(
            "Arrows: artwork · Shift + ←/→: frame · G: grid · C: carousel · Esc: Library",
            "Flechas: obra · Shift + ←/→: formato · G: cuadrícula · C: carrusel · Esc: Biblioteca",
        )));
        page = if let Some(list) = list {
            if wide {
                page.child(
                    h_flex()
                        .items_start()
                        .gap_4()
                        .flex_none()
                        .child(detail)
                        .child(list),
                )
            } else {
                page.child(list).child(detail.flex_none())
            }
        } else {
            page.child(detail.flex_none())
        };
        page.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{PathBuf, SCENES, Scene, Workspace, library};

    #[test]
    fn card_keeps_the_destination_or_picks_a_readable_scene_in_that_pack() {
        let mut state = Workspace {
            sources: vec![None; SCENES.len()],
            installed: vec![None; SCENES.len()],
            ..Default::default()
        };
        let pack = library::Pack {
            id: "azazel.example".into(),
            name: "Example".into(),
            character: "Example".into(),
            version: "1.0".into(),
            folder: PathBuf::new(),
            destinations: ["T01", "E01"]
                .map(|id| (id.into(), library::State::Configured))
                .into(),
            legacy: false,
            consolidated: false,
            duplicate: false,
            cover: None,
            core: None,
        };
        for i in 0..2 {
            state.sources[i] = Some(pack.clone());
            state.installed[i] = Some(Scene {
                anchor: None,
                preview: Some(vec![i as u8]),
                status: "Ready".into(),
                detail: String::new(),
            });
        }
        state.select_destination(1);
        state.show_all();
        assert!(state.pick_screen(false));
        assert_eq!(state.selected, 1);
        assert_eq!(state.indices(), [0, 1]);
        state.installed[1].as_mut().unwrap().preview = None;
        assert!(state.pick_screen(false));
        assert_eq!(state.selected, 0);
        state.sources[0] = None;
        assert!(state.scene(0).is_none());
        assert!(!state.pick_screen(false));
        assert_eq!(state.selected, 1);
    }
}
