use super::*;
use azazel_canvas::practice::{Action, Art, Practice, Selection, Update};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    Packs,
    Screens,
    Frame,
    Review,
    Settings,
    Updates,
    Files,
    Player,
    Contracts,
}
impl Page {
    fn label(self) -> &'static str {
        match self {
            Self::Packs => azazel_canvas::i18n::text("My packs", "Mis paquetes"),
            Self::Screens => azazel_canvas::i18n::text("My screens", "Mis pantallas"),
            Self::Frame => azazel_canvas::i18n::text("Framing", "Encuadre"),
            Self::Review => azazel_canvas::i18n::text("Review", "Revisión"),
            Self::Settings => azazel_canvas::i18n::text("Settings", "Ajustes"),
            Self::Updates => {
                azazel_canvas::i18n::text("Updates & recovery", "Actualizaciones y recuperación")
            }
            Self::Files => azazel_canvas::i18n::text("File lab", "Laboratorio de archivos"),
            Self::Player => azazel_canvas::i18n::text("Player preview", "Vista del reproductor"),
            Self::Contracts => azazel_canvas::i18n::text("Pack lab", "Laboratorio de paquetes"),
        }
    }
}
pub(super) struct Workspace {
    menu: bool,
    lab_section: usize,
    player: azazel_canvas::fixture_player::Player,
    state: Practice,
    folder: PathBuf,
    page: Page,
    back: Page,
    art: Art,
    compare: bool,
    pub(super) message: String,
    blocked: bool,
    images: [Arc<Image>; 2],
}
impl Workspace {
    pub fn new(folder: PathBuf) -> Self {
        let (state, message, blocked) = match Practice::load(&folder) {
            Ok(p) => (p, String::new(), false),
            Err(e) => (
                Practice::default(),
                azazel_canvas::ui_format!(
                    "Practice cannot open: {e}. No writes are allowed.",
                    "No se puede abrir la práctica: {e}. La escritura está bloqueada."
                ),
                true,
            ),
        };
        let works = samples();
        Self {
            menu: false,
            lab_section: 0,
            player: Default::default(),
            state,
            folder,
            page: Page::Packs,
            back: Page::Packs,
            art: Art::Copper,
            compare: false,
            message,
            blocked,
            images: [works[0].image.clone(), works[1].image.clone()],
        }
    }
}
impl Editor {
    fn accept_fixture_zip(&mut self, path: &Path, cx: &mut Context<Self>) {
        match azazel_canvas::fixture_zip::read(path) {
            Ok(()) => self.practice_act(Action::Import, cx),
            Err(e) => {
                self.practice.message = azazel_canvas::ui_format!(
                    "Cannot import practice ZIP: {e}",
                    "No se puede importar el ZIP de práctica: {e}"
                );
                cx.notify();
            }
        }
    }
    fn pick_fixture_zip(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.practice.blocked {
            return;
        }
        self.busy = true;
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                azazel_canvas::i18n::text("Open practice ZIP", "Abrir ZIP de práctica").into(),
            ),
        });
        cx.notify();
        cx.spawn_in(window, async move |this, win| {
            let result = picker
                .await
                .map_err(io::Error::other)
                .and_then(|r| r.map_err(io::Error::other));
            let _ = this.update_in(win, |e, _, cx| {
                e.busy = false;
                match result {
                    Ok(Some(files)) => {
                        if let Some(path) = files.first() {
                            e.accept_fixture_zip(path, cx)
                        }
                    }
                    Ok(None) => {}
                    Err(err) => {
                        e.practice.message = azazel_canvas::ui_format!(
                            "Picker failed: {err}",
                            "Error del selector: {err}"
                        )
                    }
                };
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn tick_player(&mut self, cx: &mut Context<Self>) {
        if self.practice_visible() && self.practice.page == Page::Player {
            let p = &mut self.practice;
            let c = &p.state.contracts;
            if p.player
                .tick(c.clip && c.budget && p.player.art(&p.state.current.order).is_some())
            {
                cx.notify();
            }
        }
    }
    pub(super) fn practice_back(&mut self, cx: &mut Context<Self>) {
        self.practice.page = match self.practice.page {
            Page::Settings => self.practice.back,
            Page::Frame | Page::Review => Page::Screens,
            _ => Page::Packs,
        };
        cx.notify();
    }
    fn practice_act(&mut self, a: Action, cx: &mut Context<Self>) {
        let p = &mut self.practice;
        if p.blocked {
            return;
        }
        p.message = match p.state.commit(a, &p.folder) {
            Ok(()) => match a {
                Action::Import => azazel_canvas::i18n::text(
                    "Added Shorekeeper. The current composition did not change.",
                    "Shorekeeper agregada sin cambiar la composición actual.",
                ),
                Action::Apply => azazel_canvas::i18n::text(
                    "Applied to practice files. Preview pending review.",
                    "Aplicado a los archivos de práctica. Revisa la vista previa.",
                ),
                Action::Undo => azazel_canvas::i18n::text(
                    "Restored the previous practice composition.",
                    "Se restauró la composición anterior de práctica.",
                ),
                Action::Interrupt => azazel_canvas::i18n::text(
                    "Simulated interruption. Current files were not replaced.",
                    "Interrupción simulada. No se reemplazaron los archivos actuales.",
                ),
                Action::Recover => azazel_canvas::i18n::text(
                    "Recovered the previous composition. Your draft is intact.",
                    "Se recuperó la composición anterior sin cambiar el borrador.",
                ),
                Action::Patch => azazel_canvas::i18n::text(
                    "Practice profile updated. Artwork and draft retained.",
                    "Perfil de práctica actualizado. Se conservaron las obras y el borrador.",
                ),
                Action::Keep => azazel_canvas::i18n::text(
                    "Kept the draft. No other pack was removed.",
                    "Se conservó el borrador sin quitar otros paquetes.",
                ),
                _ => "",
            }
            .into(),
            Err(e) => azazel_canvas::ui_format!(
                "Action not completed: {e}",
                "No se completó la acción: {e}"
            ),
        };
        cx.notify();
    }
    fn operation(
        &self,
        id: &'static str,
        label: &'static str,
        a: Action,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(id)
            .label(label)
            .h(px(studio_ui::ACTION_HEIGHT))
            .disabled(
                !enabled
                    || self.practice.blocked
                    || self.practice.state.interrupted && !matches!(a, Action::Recover),
            )
            .on_click(cx.listener(move |e, _, _, cx| e.practice_act(a, cx)))
    }
    fn confirm_op(
        &self,
        id: &'static str,
        label: &'static str,
        a: Action,
        enabled: bool,
        body: String,
        cx: &mut Context<Self>,
    ) -> Button {
        studio_ui::secondary(id)
            .label(label)
            .disabled(!enabled || self.practice.blocked)
            .on_click(cx.listener(move |e, _, w, cx| {
                let entity = cx.entity();
                let body = body.clone();
                let snapshot = e.practice.state.clone();
                w.open_dialog(cx, move |d, w, cx| {
                    let entity = entity.clone();
                    let snapshot = snapshot.clone();
                    d.title(label)
                        .overlay_closable(false)
                        .close_button(false)
                        .width(studio_ui::dialog_width(w))
                        .child(
                            studio_ui::dialog_body(w)
                                .child(studio_ui::heading(
                                    azazel_canvas::i18n::text("Practice only", "Solo práctica"),
                                    azazel_canvas::i18n::text(
                                        "Simulated change",
                                        "Cambio simulado",
                                    ),
                                ))
                                .child(studio_ui::notice(&body)),
                        )
                        .footer(
                            studio_ui::dialog_actions()
                                .child(
                                    studio_ui::secondary("safe-cancel")
                                        .label(azazel_canvas::i18n::text("Cancel", "Cancelar"))
                                        .on_click(|_, w, c| w.close_dialog(c)),
                                )
                                .child(
                                    studio_ui::accent(
                                        "confirm-practice",
                                        azazel_canvas::i18n::text(
                                            "Confirm in practice",
                                            "Confirmar en práctica",
                                        ),
                                        cx,
                                    )
                                    .h(px(studio_ui::ACTION_HEIGHT))
                                    .on_click(
                                        move |_, w, c| {
                                            w.close_dialog(c);
                                            entity.update(c, |e, cx| {
                                                if e.practice.state == snapshot {
                                                    e.practice_act(a, cx)
                                                } else {
                                                    e.practice.message = azazel_canvas::i18n::text(
                                                        "The reviewed state changed. Review again.",
                                                        "El estado cambió. Revisa otra vez.",
                                                    )
                                                    .into();
                                                    cx.notify();
                                                }
                                            });
                                        },
                                    ),
                                ),
                        )
                });
            }))
    }
    fn goto(&self, page: Page, cx: &mut Context<Self>) -> Button {
        Button::new(SharedString::from(format!("page-{}", page.label())))
            .ghost()
            .label(page.label())
            .when(page == Page::Settings, |b| {
                b.track_focus(&self.practice_settings_focus)
            })
            .h(px(studio_ui::ACTION_HEIGHT))
            .selected(self.practice.page == page)
            .on_click(cx.listener(move |e, _, _, cx| {
                if page == Page::Settings && e.practice.page != Page::Settings {
                    e.practice.back = e.practice.page
                }
                e.practice.page = page;
                e.practice.menu = false;
                if page != Page::Player {
                    e.practice.player.leave();
                }
                e.practice.message.clear();
                cx.notify();
            }))
    }
    fn scene(&self, art: Option<Art>, selection: &Selection, width: f32, guide: bool) -> Div {
        self.scene_ratio(art, selection, width, guide, 16)
    }
    fn scene_ratio(
        &self,
        art: Option<Art>,
        selection: &Selection,
        width: f32,
        guide: bool,
        wide: u8,
    ) -> Div {
        let h = width * 9. / f32::from(wide);
        let mut frame = div()
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(h))
            .overflow_hidden()
            .bg(rgb(0x101318));
        if let Some(art) = art {
            let f = selection.frames[art.index()];
            let (x, y, cw, ch) = f.rect_for(320, 180, wide);
            let sx = width / cw as f32;
            let sy = h / ch as f32;
            frame = frame.child(
                img(self.practice.images[art.index()].clone())
                    .absolute()
                    .top(px(-(y as f32) * sy))
                    .left(px(-(x as f32) * sx))
                    .w(px(320. * sx))
                    .h(px(180. * sy))
                    .object_fit(ObjectFit::Fill),
            );
            if guide {
                frame = frame.child(
                    div()
                        .absolute()
                        .bottom(px(12.))
                        .left(px(14.))
                        .right(px(14.))
                        .h(px(4.))
                        .bg(rgb(0xe4c491)),
                );
            }
        } else {
            frame = frame
                .flex()
                .items_center()
                .justify_center()
                .child(azazel_canvas::i18n::text(
                    "Original screen",
                    "Pantalla original",
                ))
        }
        frame
    }
    pub(super) fn practice_view(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.busy {
            return studio_ui::page()
                .child(azazel_canvas::i18n::text(
                    "Waiting for the Windows file picker…",
                    "Esperando el selector de Windows…",
                ))
                .into_any_element();
        }
        let p = &self.practice;
        let s = &p.state;
        let wide = window.viewport_size().width >= px(820.);
        let width = (f32::from(window.viewport_size().width) - if wide { 278. } else { 64. })
            .clamp(240., 1160.);
        let paired = width >= 640.;
        let half = if paired { (width - 20.) / 2. } else { width };
        let mut body = v_flex().gap_3();
        let names = [Art::Copper, Art::Mist];
        let mut nav = v_flex().gap_2().when(wide, |d| d.w(px(180.)).flex_none());
        for (group, pages) in [
            (
                azazel_canvas::i18n::text("Composition", "Composición"),
                &[Page::Packs, Page::Screens, Page::Frame, Page::Review][..],
            ),
            (
                azazel_canvas::i18n::text("Experiments", "Experimentos"),
                &[Page::Player, Page::Files, Page::Contracts, Page::Updates][..],
            ),
            (
                azazel_canvas::i18n::text("Preferences", "Preferencias"),
                &[Page::Settings][..],
            ),
        ] {
            let mut items = div()
                .flex()
                .gap_1()
                .when(wide, |d| d.flex_col())
                .when(!wide, |d| d.flex_wrap());
            for &page in pages {
                items = items.child(
                    div()
                        .rounded_md()
                        .when(page == p.page, |d| {
                            d.bg(rgb(0x323336))
                                .border_l_2()
                                .border_color(rgb(studio_ui::GOLD))
                        })
                        .child(self.goto(page, cx)),
                );
            }
            nav = nav
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(studio_ui::MUTED))
                        .child(group),
                )
                .child(items);
        }
        let caption = |s: &str| div().font_semibold().text_lg().child(s.to_owned());
        match p.page {
            Page::Packs => {
                body = body.child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("make-zip")
                                .label(azazel_canvas::i18n::text(
                                    "Create sample ZIP",
                                    "Crear ZIP de ejemplo",
                                ))
                                .h(px(studio_ui::ACTION_HEIGHT))
                                .on_click(cx.listener(|e, _, _, cx| {
                                    e.practice.message = match azazel_canvas::fixture_zip::create(
                                        &e.practice.folder.join("samples"),
                                    ) {
                                        Ok(path) => azazel_canvas::ui_format!(
                                            "Open or drop this practice ZIP: {}",
                                            "Abre o suelta este ZIP de práctica: {}",
                                            path.display()
                                        ),
                                        Err(err) => azazel_canvas::ui_format!(
                                            "Cannot create sample: {err}",
                                            "No se pudo crear el ejemplo: {err}"
                                        ),
                                    };
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("pick-zip")
                                .label(azazel_canvas::i18n::text(
                                    "Open practice ZIP…",
                                    "Abrir ZIP de práctica…",
                                ))
                                .h(px(studio_ui::ACTION_HEIGHT))
                                .on_click(cx.listener(Self::pick_fixture_zip)),
                        ),
                );
                body = body.child(
                    studio_ui::secondary("real-open")
                        .label(azazel_canvas::i18n::text(
                            "Open personal PNG in studio…",
                            "Abrir PNG personal en el estudio…",
                        ))
                        .track_focus(&self.open_focus)
                        .on_click(cx.listener(|e, event, w, cx| {
                            e.open_png(event, w, cx);
                            cx.notify();
                        })),
                );
                let mut deck = div().flex().gap_4().when(!paired, |d| d.flex_col());
                for art in names {
                    let included = art == Art::Copper || s.added;
                    let mut tile = v_flex()
                        .gap_2()
                        .w(px(half))
                        .child(self.scene(Some(art), &Selection::default(), half, false))
                        .child(caption(art.pack()))
                        .child(azazel_canvas::ui_format!(
                            "{} · Shared loading screen",
                            "{} · Pantalla de carga compartida",
                            art.title()
                        ));
                    if included {
                        tile = tile.child(
                            Button::new(SharedString::from(format!("view-{}", art.index())))
                                .label(azazel_canvas::i18n::text("View screen", "Ver pantalla"))
                                .accessibility_label(azazel_canvas::ui_format!(
                                    "View {} screen",
                                    "Ver pantalla de {}",
                                    art.pack()
                                ))
                                .h(px(studio_ui::ACTION_HEIGHT))
                                .on_click(cx.listener(move |e, _, _, cx| {
                                    e.practice.art = art;
                                    e.practice.page = Page::Screens;
                                    cx.notify();
                                })),
                        )
                    } else {
                        tile = tile.child(self.operation(
                            "import",
                            azazel_canvas::i18n::text("Add to library", "Agregar a la biblioteca"),
                            Action::Import,
                            true,
                            cx,
                        ));
                    }
                    deck = deck.child(tile);
                }
                body = v_flex()
                    .gap_4()
                    .child(deck)
                    .child(caption(azazel_canvas::i18n::text(
                        "Library tools",
                        "Herramientas de biblioteca",
                    )))
                    .child(body);
            }
            Page::Screens => {
                body = body
                    .child(caption(azazel_canvas::i18n::text(
                        "Shared loading screen",
                        "Pantalla de carga compartida",
                    )))
                    .child(azazel_canvas::ui_format!(
                        "Current: {}   /   Draft: {}",
                        "Actual: {}   /   Borrador: {}",
                        s.current.names(),
                        s.draft.names()
                    ))
                    .child(self.scene(Some(p.art), &s.draft, width.min(640.), s.guide));
                for art in names {
                    if art == Art::Mist && !s.added {
                        body = body.child(self.operation(
                            "add-pack",
                            azazel_canvas::i18n::text("Add Shorekeeper", "Agregar Shorekeeper"),
                            Action::Import,
                            true,
                            cx,
                        ));
                        continue;
                    }
                    let at = s.draft.order.iter().position(|a| *a == art);
                    let key = art.index();
                    let button = |cmd: &str, label: &str, action: Action, enabled: bool| {
                        Button::new(SharedString::from(format!("screen-{key}-{cmd}")))
                            .label(label.to_owned())
                            .accessibility_label(format!("{label}: {}", art.title()))
                            .h(px(studio_ui::ACTION_HEIGHT))
                            .disabled(!enabled || s.interrupted || p.blocked)
                            .on_click(cx.listener(move |e, _, _, cx| {
                                e.practice.art = art;
                                e.practice_act(action, cx);
                            }))
                    };
                    body = body.child(
                        v_flex()
                            .gap_1()
                            .child(format!(
                                "{}   {} · {}",
                                at.map_or(
                                    azazel_canvas::i18n::text("Library", "Biblioteca").into(),
                                    |i| azazel_canvas::ui_format!(
                                        "Position {}",
                                        "Posición {}",
                                        i + 1
                                    )
                                ),
                                art.title(),
                                art.pack()
                            ))
                            .child(
                                h_flex()
                                    .gap_2()
                                    .flex_wrap()
                                    .child(button(
                                        "choose",
                                        azazel_canvas::i18n::text("Use only", "Usar solo esta"),
                                        Action::Choose(art),
                                        true,
                                    ))
                                    .child(button(
                                        "member",
                                        if at.is_some() {
                                            azazel_canvas::i18n::text("Remove", "Quitar")
                                        } else {
                                            azazel_canvas::i18n::text("Include", "Incluir")
                                        },
                                        if at.is_some() {
                                            Action::Remove(art)
                                        } else {
                                            Action::Include(art)
                                        },
                                        true,
                                    ))
                                    .child(button(
                                        "up",
                                        azazel_canvas::i18n::text("Move up", "Subir"),
                                        Action::Move(art, -1),
                                        at.is_some_and(|i| i > 0),
                                    ))
                                    .child(button(
                                        "down",
                                        azazel_canvas::i18n::text("Move down", "Bajar"),
                                        Action::Move(art, 1),
                                        at.is_some_and(|i| i + 1 < s.draft.order.len()),
                                    )),
                            ),
                    );
                }
                body = body.child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(self.operation(
                            "original",
                            azazel_canvas::i18n::text("Use original", "Usar original"),
                            Action::Original,
                            !s.draft.order.is_empty(),
                            cx,
                        ))
                        .child(self.operation(
                            "conflict",
                            azazel_canvas::i18n::text(
                                "Simulate competing pack",
                                "Simular paquete en conflicto",
                            ),
                            Action::Conflict,
                            s.added && !s.conflict,
                            cx,
                        )),
                );
                if s.conflict {
                    body=body.child(caption(azazel_canvas::i18n::text("Two packs target this screen", "Dos paquetes usan esta pantalla"))).child(azazel_canvas::i18n::text("Keep the current draft or use Shorekeeper alone. Nothing is applied until review.", "Conserva el borrador o usa solo Shorekeeper. No se aplicará nada hasta la revisión."))
                    .child(h_flex().gap_2().flex_wrap().child(self.operation("keep",azazel_canvas::i18n::text("Keep draft", "Conservar borrador"),Action::Keep,true,cx)).child(self.operation("replace",azazel_canvas::i18n::text("Use Shorekeeper", "Usar Shorekeeper"),Action::Replace,true,cx)));
                }
            }
            Page::Frame | Page::Review => {
                let editing = p.page == Page::Frame;
                let compare = !editing || p.compare;
                let w = if compare {
                    half.min(480.)
                } else {
                    width.min(640.)
                };
                let mut figures = div().flex().gap_4().when(!paired, |d| d.flex_col());
                if compare {
                    figures = figures.child(
                        v_flex()
                            .gap_1()
                            .child(caption(azazel_canvas::i18n::text("Current", "Actual")))
                            .child(self.scene(
                                s.current.order.first().copied(),
                                &s.current,
                                w,
                                s.guide,
                            ))
                            .child(s.current.names()),
                    );
                }
                let art = if editing {
                    Some(p.art)
                } else {
                    s.draft.order.first().copied()
                };
                figures = figures.child(
                    v_flex()
                        .gap_1()
                        .child(caption(azazel_canvas::i18n::text("Draft", "Borrador")))
                        .child(self.scene(art, &s.draft, w, s.guide))
                        .child(if editing {
                            p.art.title().to_string()
                        } else {
                            s.draft.names()
                        }),
                );
                body = body.child(figures);
                if editing {
                    body = body.child(
                        h_flex()
                            .gap_2()
                            .flex_wrap()
                            .child(
                                studio_ui::secondary("compare-practice")
                                    .label(if p.compare {
                                        azazel_canvas::i18n::text(
                                            "Hide comparison",
                                            "Ocultar comparación",
                                        )
                                    } else {
                                        azazel_canvas::i18n::text("Compare", "Comparar")
                                    })
                                    .on_click(cx.listener(|e, _, _, cx| {
                                        e.practice.compare = !e.practice.compare;
                                        cx.notify();
                                    })),
                            )
                            .child(self.operation(
                                "guide",
                                azazel_canvas::i18n::text(
                                    "Toggle loading guide",
                                    "Alternar guía de carga",
                                ),
                                Action::Guide,
                                true,
                                cx,
                            )),
                    );
                    let f = s.draft.frames[p.art.index()];
                    let mut row = h_flex().flex_wrap().gap_3();
                    for (k, name, value, step, min, max) in [
                        (0, "Horizontal", f.x, 5, 0, 100),
                        (1, "Vertical", f.y, 5, 0, 100),
                        (
                            2,
                            azazel_canvas::i18n::text("Zoom", "Ampliación"),
                            f.zoom,
                            25,
                            100,
                            300,
                        ),
                    ] {
                        let mut pair = h_flex().gap_1();
                        for inc in [false, true] {
                            let mut next = f;
                            let val = if inc {
                                value.saturating_add(step)
                            } else {
                                value.saturating_sub(step)
                            }
                            .clamp(min, max);
                            match k {
                                0 => next.x = val,
                                1 => next.y = val,
                                _ => next.zoom = val,
                            }
                            let art = p.art;
                            pair = pair.child(
                                Button::new(SharedString::from(format!("adj-{k}-{inc}")))
                                    .label(if inc { "+" } else { "−" })
                                    .w(px(studio_ui::ACTION_HEIGHT))
                                    .h(px(studio_ui::ACTION_HEIGHT))
                                    .disabled(next == f || p.blocked || s.interrupted)
                                    .accessibility_label(format!(
                                        "{} {name}",
                                        if inc {
                                            azazel_canvas::i18n::text("Increase", "Aumentar")
                                        } else {
                                            azazel_canvas::i18n::text("Decrease", "Reducir")
                                        }
                                    ))
                                    .on_click(cx.listener(move |e, _, _, cx| {
                                        e.practice_act(Action::Frame(art, next), cx)
                                    })),
                            );
                        }
                        row = row.child(
                            v_flex()
                                .gap_1()
                                .child(format!("{name}: {value}%"))
                                .child(pair),
                        );
                    }
                    body = body.child(row).child(self.operation(
                        "reset",
                        azazel_canvas::i18n::text("Reset framing", "Restablecer encuadre"),
                        Action::Frame(p.art, Frame::default()),
                        f != Frame::default(),
                        cx,
                    ));
                } else {
                    let diffs = s.changes();
                    let details = azazel_canvas::ui_format!(
                        "{}\n\nAfter applying, reload and visit the simulated loading screen in Updates & recovery. No system keys will be sent.",
                        "{}\n\nDespués de aplicar, recarga y visita la pantalla de carga simulada en Actualizaciones y recuperación. No se enviarán teclas al sistema.",
                        diffs.join("\n")
                    );
                    body = body
                        .child(caption(if diffs.is_empty() {
                            azazel_canvas::i18n::text(
                                "No pending changes",
                                "Sin cambios pendientes",
                            )
                        } else {
                            azazel_canvas::i18n::text("Changes to apply", "Cambios por aplicar")
                        }))
                        .children(diffs);
                    body = body
                        .child(azazel_canvas::i18n::text("Terminal and character cards are unchanged.", "Terminal y las tarjetas de personaje no cambian."))
                        .child(
                            h_flex()
                                .flex_wrap()
                                .gap_2()
                                .child(self.confirm_op(
                                    "apply",
                                    azazel_canvas::i18n::text("Apply to practice", "Aplicar en práctica"),
                                    Action::Apply,
                                    s.can_apply(),
                                    details,
                                    cx,
                                ))
                                .child(self.confirm_op(
                                    "undo",
                                    azazel_canvas::i18n::text("Undo last application", "Deshacer la última aplicación"),
                                    Action::Undo,
                                    s.previous.is_some()
                                        && !s.interrupted
                                        && !s.conflict
                                        && !s.incompatible
                                        && !s.live,
                                    azazel_canvas::ui_format!("Restore {} in practice. Unapplied edits are kept.", "Restaurar {} en práctica. Se conservan los cambios sin aplicar.",
                                            s.previous
                                                .as_ref()
                                                .map_or_else(String::new, Selection::names)
                                        ),
                                    cx,
                                ))
                                .child(self.operation(
                                    "observe",
                                    if s.observed {
                                        azazel_canvas::i18n::text("Preview reviewed", "Vista previa revisada")
                                    } else {
                                        azazel_canvas::i18n::text("Mark preview reviewed", "Marcar vista como revisada")
                                    },
                                    Action::Observe,
                                    !s.observed,
                                    cx,
                                )),
                        );
                }
            }
            Page::Settings => {
                body=body.child(caption(azazel_canvas::i18n::text("Preview preferences", "Preferencias de vista previa"))).child(azazel_canvas::ui_format!("Loading guide: {}", "Guía de carga: {}",if s.guide{self.tr("on","activada")}else{self.tr("off","desactivada")}))
                .child(self.operation("pref",azazel_canvas::i18n::text("Toggle loading guide", "Alternar guía de carga"),Action::Guide,true,cx))
                .child(azazel_canvas::i18n::text("Keyboard: Tab / Shift+Tab, Enter and Escape. XInput: D-pad moves focus, A activates, B goes back.", "Teclado: Tab, Mayús+Tab, Intro y Esc. XInput: la cruceta mueve el foco, A activa y B vuelve."))
                .child(Button::new("done").primary().label(azazel_canvas::i18n::text("Done", "Listo")).h(px(studio_ui::ACTION_HEIGHT)).on_click(cx.listener(|e,_,window,cx|{e.practice.page=e.practice.back;e.practice_settings_focus.focus(window,cx);cx.notify();})));
            }
            Page::Contracts => {
                use azazel_canvas::fixture_contract::{
                    Contracts, Package::*, RatioRule, Scenario::*,
                };
                let c = &s.contracts;
                let mut tabs = h_flex().flex_wrap().gap_1();
                for (i, name) in [
                    azazel_canvas::i18n::text("Distributions", "Distribuciones"),
                    azazel_canvas::i18n::text("Compatibility", "Compatibilidad"),
                    azazel_canvas::i18n::text("Aspect rules", "Reglas de proporción"),
                ]
                .into_iter()
                .enumerate()
                {
                    tabs = tabs.child(
                        Button::new(name)
                            .outline()
                            .h(px(studio_ui::ACTION_HEIGHT))
                            .label(name)
                            .selected(p.lab_section == i)
                            .on_click(cx.listener(move |e, _, _, cx| {
                                e.practice.lab_section = i;
                                cx.notify();
                            })),
                    );
                }
                body = body.child(tabs);
                if p.lab_section == 0 {
                    body=body.child(azazel_canvas::i18n::text("Local fixtures only; package signatures and network results are simulated.", "Solo ejemplos locales. Las firmas y los resultados de red son simulados."))
                    .child(caption(azazel_canvas::i18n::text("Import and partial installation", "Importación e instalación parcial")))
                    .child(azazel_canvas::ui_format!("{} distributions · {} unique sources · Character card: {}", "{} distribuciones · {} fuentes únicas · Tarjeta de personaje: {}",c.variants.len(),c.variants.values().collect::<std::collections::BTreeSet<_>>().len(),if c.card{self.tr("managed","administrada")}else{"original"}));
                    let mut packages = h_flex().flex_wrap().gap_2();
                    for pack in [
                        Historical,
                        UnsafePath,
                        ProfileCollision,
                        Panoramic,
                        Altered,
                        Untrusted,
                        Future,
                        Partial,
                        Independent,
                    ] {
                        packages = packages.child(self.operation(
                            pack.label(),
                            pack.label(),
                            Action::Scenario(Import(pack)),
                            true,
                            cx,
                        ));
                    }
                    body=body.child(packages).child(h_flex().gap_2().flex_wrap()
                    .child(self.confirm_op("partial-card",azazel_canvas::i18n::text("Apply only the card", "Aplicar solo la tarjeta"),Action::Scenario(ApplyCard),c.pending_card&&!s.interrupted,azazel_canvas::ui_format!("Install the independent card only. Keep current loading: {}. Leave draft {} pending.", "Instala solo la tarjeta independiente. Conserva la carga actual: {}. Deja pendiente el borrador {}.",s.current.names(),s.draft.names()),cx))
                    .child(self.confirm_op("undo-card",azazel_canvas::i18n::text("Undo card", "Deshacer tarjeta"),Action::Scenario(UndoCard),c.previous_card.is_some()&&!s.interrupted,azazel_canvas::i18n::text("Restore the previous card and keep loading changes.", "Restaurar la tarjeta anterior y conservar los cambios de carga.").into(),cx)));
                }
                if p.lab_section == 1 {
                    body = body
                        .child(caption(azazel_canvas::i18n::text(
                            "Compatibility and updates",
                            "Compatibilidad y actualizaciones",
                        )))
                        .child(azazel_canvas::ui_format!(
                            "{} · {} · {} · {} · Profile r{} / art r{}",
                            "{} · {} · {} · {} · Perfil r{} / obra r{}",
                            if c.online {
                                azazel_canvas::i18n::text("Online", "En línea")
                            } else {
                                azazel_canvas::i18n::text("Offline", "Sin conexión")
                            },
                            if c.base_clean {
                                azazel_canvas::i18n::text("Verified base", "Base verificada")
                            } else {
                                azazel_canvas::i18n::text(
                                    "Customized files",
                                    "Archivos personalizados",
                                )
                            },
                            if c.newer_editor {
                                azazel_canvas::i18n::text("New reader", "Lector nuevo")
                            } else {
                                azazel_canvas::i18n::text("Old reader", "Lector anterior")
                            },
                            if c.supported_environment {
                                azazel_canvas::i18n::text("Known build", "Versión conocida")
                            } else {
                                azazel_canvas::i18n::text(
                                    "Unverified build",
                                    "Versión sin verificar",
                                )
                            },
                            c.map_revision,
                            c.art_revision
                        ));
                    let mut ops = h_flex().flex_wrap().gap_2();
                    for (id, label, cmd) in [
                        (
                            "conn",
                            azazel_canvas::i18n::text("Toggle network", "Alternar conexión"),
                            Network,
                        ),
                        (
                            "base",
                            azazel_canvas::i18n::text(
                                "Toggle file integrity",
                                "Alternar integridad",
                            ),
                            Base,
                        ),
                        (
                            "reader",
                            azazel_canvas::i18n::text("Switch reader", "Cambiar lector"),
                            Reader,
                        ),
                        (
                            "env",
                            azazel_canvas::i18n::text("Switch environment", "Cambiar entorno"),
                            Environment,
                        ),
                        (
                            "merge",
                            azazel_canvas::i18n::text("Merge mappings", "Unir asignaciones"),
                            Merge,
                        ),
                        (
                            "split",
                            azazel_canvas::i18n::text("Split mapping", "Separar asignación"),
                            Split,
                        ),
                    ] {
                        ops = ops.child(self.operation(id, label, Action::Scenario(cmd), true, cx));
                    }
                    body = body
                        .child(ops)
                        .child(
                            h_flex()
                                .flex_wrap()
                                .gap_2()
                                .child(self.operation(
                                    "accept-map",
                                    if c.mapping == 2 {
                                        azazel_canvas::i18n::text(
                                            "Copy frame to both",
                                            "Copiar encuadre a ambos",
                                        )
                                    } else {
                                        azazel_canvas::i18n::text(
                                            "Keep Copper tide",
                                            "Conservar Copper tide",
                                        )
                                    },
                                    Action::Scenario(ResolveMapping(false)),
                                    c.mapping != 0,
                                    cx,
                                ))
                                .child(self.operation(
                                    "other-map",
                                    if c.mapping == 2 {
                                        azazel_canvas::i18n::text(
                                            "Keep second original",
                                            "Conservar segundo original",
                                        )
                                    } else {
                                        azazel_canvas::i18n::text(
                                            "Keep Mist atlas",
                                            "Conservar Mist atlas",
                                        )
                                    },
                                    Action::Scenario(ResolveMapping(true)),
                                    c.mapping != 0,
                                    cx,
                                ))
                                .child(self.operation(
                                    "map-patch",
                                    azazel_canvas::i18n::text(
                                        "Apply mapping-only fixture",
                                        "Aplicar solo asignaciones",
                                    ),
                                    Action::Scenario(Import(RepairMap)),
                                    true,
                                    cx,
                                ))
                                .child(self.operation(
                                    "art-patch",
                                    azazel_canvas::i18n::text(
                                        "Apply one-art fixture",
                                        "Aplicar una sola obra",
                                    ),
                                    Action::Scenario(Import(RepairArt)),
                                    true,
                                    cx,
                                )),
                        )
                        .child(azazel_canvas::ui_format!(
                            "Fixture mappings: {}",
                            "Asignaciones de prueba: {}",
                            c.assignments.join(" / ")
                        ));
                }
                if p.lab_section == 2 {
                    body = body.child(caption(azazel_canvas::i18n::text(
                        "Practice viewport preferences",
                        "Preferencias de vista de práctica",
                    )));
                    let effective = c.effective(s.draft.frames[p.art.index()]);
                    let aspect = Contracts::RATIOS[c.aspect as usize];
                    let mut projection = s.draft.clone();
                    projection.frames[p.art.index()] = effective;
                    body = body.child(self.scene_ratio(
                        Some(p.art),
                        &projection,
                        width.min(400.),
                        s.guide,
                        [16, 21, 32][c.aspect as usize],
                    ));
                    let rule = match c.rules[c.aspect as usize] {
                        RatioRule::Inherit => self.tr("Inherit", "Heredada"),
                        RatioRule::Recommended => self.tr("Recommended", "Recomendada"),
                        RatioRule::Custom => self.tr("Custom", "Personalizada"),
                    };
                    body=body.child(azazel_canvas::ui_format!("{aspect} · {rule} · Horizontal {}%, vertical {}%, zoom {}%", "{aspect} · {rule} · Horizontal {} %, vertical {} %, ampliación {} %",effective.x,effective.y,effective.zoom))
                    .child(h_flex().gap_2().flex_wrap().child(self.operation("aspect",azazel_canvas::i18n::text("Next aspect", "Siguiente proporción"),Action::Scenario(Aspect),true,cx))
                    .child(self.operation("inherit",azazel_canvas::i18n::text("Inherit general", "Heredar ajuste general"),Action::Scenario(Rule(RatioRule::Inherit)),true,cx)).child(self.operation("recommended",azazel_canvas::i18n::text("Use recommended", "Usar valor recomendado"),Action::Scenario(Rule(RatioRule::Recommended)),true,cx))
                    .child(self.operation("custom",azazel_canvas::i18n::text("Use fixture override", "Usar ajuste de prueba"),Action::Scenario(Rule(RatioRule::Custom)),true,cx))
                    .child(self.confirm_op("clear-prefs",azazel_canvas::i18n::text("Reset aspect preferences", "Restablecer proporciones"),Action::Scenario(ResetPrefs),!s.interrupted,azazel_canvas::i18n::text("Remove fixture aspect overrides. Keep the packs, art and installation.", "Quita las excepciones de proporción. Conserva paquetes, obras e instalación.").into(),cx)))
                    ;
                }
                body = body.child(studio_ui::notice(&c.last));
            }
            Page::Player => {
                let player = &p.player;
                let order = &s.current.order;
                let mut actions = h_flex().flex_wrap().gap_2();
                for (id, label, on) in [
                    (
                        0,
                        if player.loading {
                            azazel_canvas::i18n::text(
                                "Leave loading screen",
                                "Salir de la pantalla de carga",
                            )
                        } else {
                            azazel_canvas::i18n::text(
                                "Enter loading screen",
                                "Abrir pantalla de carga",
                            )
                        },
                        true,
                    ),
                    (
                        1,
                        azazel_canvas::i18n::text("Previous", "Anterior"),
                        player.loading && order.len() > 1,
                    ),
                    (
                        2,
                        azazel_canvas::i18n::text("Next", "Siguiente"),
                        player.loading && order.len() > 1,
                    ),
                    (
                        3,
                        if player.hide_bar {
                            azazel_canvas::i18n::text("Show bar", "Mostrar barra")
                        } else {
                            azazel_canvas::i18n::text("Hide bar", "Ocultar barra")
                        },
                        player.loading,
                    ),
                    (
                        4,
                        if player.hide_text {
                            azazel_canvas::i18n::text("Show text", "Mostrar texto")
                        } else {
                            azazel_canvas::i18n::text("Hide text", "Ocultar texto")
                        },
                        player.loading,
                    ),
                    (
                        5,
                        if player.ultra {
                            "16:9 viewport"
                        } else {
                            "32:9 viewport"
                        },
                        true,
                    ),
                ] {
                    actions = actions.child(
                        Button::new(SharedString::from(format!("player-{id}")))
                            .outline()
                            .h(px(studio_ui::ACTION_HEIGHT))
                            .label(label)
                            .disabled(!on)
                            .on_click(cx.listener(move |e, _, _, cx| {
                                let pl = &mut e.practice.player;
                                let order = &e.practice.state.current.order;
                                match id {
                                    0 => {
                                        if pl.loading {
                                            pl.leave()
                                        } else {
                                            pl.enter()
                                        }
                                    }
                                    1 => pl.step(order, -1),
                                    2 => pl.step(order, 1),
                                    3 => pl.hide_bar = !pl.hide_bar,
                                    4 => pl.hide_text = !pl.hide_text,
                                    _ => pl.ultra = !pl.ultra,
                                };
                                cx.notify();
                            })),
                    );
                }
                let w = width.min(720.);
                let clip = s.contracts.clip;
                let playable = clip && s.contracts.budget;
                let mut projection = s.current.clone();
                if playable && let Some(a) = player.art(order) {
                    let f = &mut projection.frames[a.index()];
                    f.x = [35, 50, 65][player.phase as usize];
                    f.zoom = f.zoom.max(150);
                }
                let viewport = h_flex()
                    .justify_center()
                    .items_center()
                    .w(px(w))
                    .bg(rgb(0x101318))
                    .child(self.scene(
                        player.art(order),
                        &projection,
                        if player.ultra { w / 2. } else { w },
                        player.loading && !player.hide_bar,
                    ));
                body=body.child(azazel_canvas::i18n::text("Simulated viewport · applied practice order only", "Vista simulada · solo el orden aplicado en práctica")).child(viewport)
                    .when(player.loading&&!player.hide_text,|d|d.child(azazel_canvas::i18n::text("Loading…", "Cargando…"))).child(actions)
                    .child(azazel_canvas::i18n::text("Leaving the loading screen restores both overlays. A wider viewport shows the unchanged 16:9 art with side bands.", "Al salir se restauran ambas capas. Una vista más ancha muestra la obra 16:9 sin cambios y con bandas laterales."))
                    .child(caption(azazel_canvas::i18n::text("Clip budget fixture", "Límite de memoria del clip"))).child(if !clip{azazel_canvas::i18n::text("Still image", "Imagen fija")}else if playable{azazel_canvas::i18n::text("Three-frame synthetic loop · no audio", "Bucle de tres fotogramas simulados · sin audio")}else{azazel_canvas::i18n::text("Poster fallback · fixture memory budget exceeded", "Imagen fija · se superó el límite de memoria")})
                    .child(h_flex().flex_wrap().gap_2().child(self.operation("clip",azazel_canvas::i18n::text("Switch still / clip", "Alternar imagen y clip"),Action::Scenario(azazel_canvas::fixture_contract::Scenario::Clip),true,cx))
                    .child(self.operation("budget",azazel_canvas::i18n::text("Switch clip budget", "Cambiar límite del clip"),Action::Scenario(azazel_canvas::fixture_contract::Scenario::Budget),true,cx)));
            }
            Page::Files => {
                use azazel_canvas::fixture_files::FileCase::*;
                body=body.child(azazel_canvas::i18n::text("Virtual files only. Loading a fixture replaces this lab scenario, not the gallery or your studio project.", "Solo archivos virtuales. El ejemplo sustituye este escenario de laboratorio sin cambiar la galería ni el proyecto."));
                let mut chooser = h_flex().flex_wrap().gap_2();
                for case in [
                    Manual,
                    Modified,
                    Ambiguous,
                    UnknownJournal,
                    WrongVolume,
                    NoSpace,
                    ForeignOwner,
                    SharedRoot,
                ] {
                    chooser = chooser.child(self.operation(
                        case.label(),
                        case.label(),
                        Action::Fixture(case),
                        case != s.files.case,
                        cx,
                    ));
                }
                let tree = |t: Option<&azazel_canvas::fixture_files::Tree>| match t {
                    None => azazel_canvas::i18n::text("Empty", "Vacío").into(),
                    Some(t) => format!(
                        "{} · {}",
                        if t.managed {
                            azazel_canvas::i18n::text("Managed", "Administrado")
                        } else {
                            "Manual"
                        },
                        t.files
                            .iter()
                            .map(|(k, v)| format!("{k}: {v}"))
                            .collect::<Vec<_>>()
                            .join("; ")
                    ),
                };
                body = body
                    .child(chooser)
                    .child(caption(s.files.case.label()))
                    .child(azazel_canvas::ui_format!(
                        "Active: {}",
                        "Activo: {}",
                        tree(s.files.active.as_ref())
                    ))
                    .child(azazel_canvas::ui_format!(
                        "Backup: {}",
                        "Respaldo: {}",
                        tree(s.files.backup.as_ref())
                    ))
                    .child(s.files.status.clone());
                let mut actions = h_flex().flex_wrap().gap_2().child(self.operation(
                    "inspect",
                    azazel_canvas::i18n::text("Inspect files", "Inspeccionar archivos"),
                    Action::Inspect,
                    true,
                    cx,
                ));
                if s.files.case == Ambiguous {
                    for (id, label) in [
                        (
                            1,
                            azazel_canvas::i18n::text("View source 1", "Ver fuente 1"),
                        ),
                        (
                            2,
                            azazel_canvas::i18n::text("View source 2", "Ver fuente 2"),
                        ),
                    ] {
                        actions = actions.child(self.operation(
                            label,
                            label,
                            Action::Source(id),
                            true,
                            cx,
                        ));
                    }
                }
                body=body.child(actions).child(h_flex().flex_wrap().gap_2()
                    .child(self.confirm_op("adopt",azazel_canvas::i18n::text("Manage fixture", "Administrar ejemplo"),Action::Adopt(false),!s.files.journal&&!s.interrupted,azazel_canvas::i18n::text("Compare the entire virtual inventory, back up the manual tree, then publish the managed fixture.", "Compara el inventario virtual, respalda los archivos manuales y publica el ejemplo administrado.").into(),cx))
                    .child(self.operation("cut",azazel_canvas::i18n::text("Interrupt after backup", "Interrumpir tras el respaldo"),Action::Adopt(true),!s.files.journal,cx))
                    .child(self.confirm_op("restore",azazel_canvas::i18n::text("Recover or undo files", "Recuperar o deshacer archivos"),Action::RestoreTree,!s.interrupted,azazel_canvas::i18n::text("Restore the verified backup to its original virtual location and keep its manual ownership.", "Restaura el respaldo verificado en su ubicación virtual original y conserva la gestión manual.").into(),cx)));
            }
            Page::Updates => {
                body=body.child(caption(azazel_canvas::i18n::text("Practice profile", "Perfil de práctica"))).child(azazel_canvas::ui_format!("Revision {} · {}", "Revisión {} · {}",s.revision,match s.update{Update::Ready=>azazel_canvas::i18n::text("Ready", "Listo"),Update::Available=>azazel_canvas::i18n::text("Fixture correction available", "Corrección de ejemplo disponible"),Update::Offline=>azazel_canvas::i18n::text("Offline · update status unknown", "Sin conexión · estado desconocido"),Update::Incompatible=>azazel_canvas::i18n::text("Incompatible · application blocked", "Incompatible · aplicación bloqueada")}))
                .child(h_flex().flex_wrap().gap_2().child(self.operation("offline",azazel_canvas::i18n::text("Simulate offline", "Simular desconexión"),Action::Offline,true,cx)).child(self.operation("incompatible",azazel_canvas::i18n::text("Simulate incompatible build", "Simular versión incompatible"),Action::Incompatible,true,cx)).child(self.operation("check",azazel_canvas::i18n::text("Check fixture catalog", "Consultar catálogo de práctica"),Action::Check,true,cx))
                .child(self.confirm_op("patch",azazel_canvas::i18n::text("Apply profile correction", "Aplicar corrección del perfil"),Action::Patch,s.update==Update::Available&&!s.interrupted,azazel_canvas::i18n::text("Update the shared fixture profile once. Keep all artwork, frames and list order.", "Actualiza el perfil compartido una vez. Conserva las obras, los encuadres y el orden.").into(),cx)))
                .child(caption(azazel_canvas::i18n::text("Interrupted application", "Aplicación interrumpida"))).child(if s.interrupted{azazel_canvas::i18n::text("Interrupted before commit. The previous composition is intact.", "Interrupción antes de confirmar. La composición anterior sigue intacta.")}else{azazel_canvas::i18n::text("Prepare a draft change before simulating a failed write.", "Prepara un cambio en el borrador antes de simular un fallo.")})
                .child(h_flex().gap_2().flex_wrap().child(self.operation("interrupt",azazel_canvas::i18n::text("Simulate interruption", "Simular interrupción"),Action::Interrupt,s.can_apply(),cx)).child(self.operation("recover",azazel_canvas::i18n::text("Recover previous composition", "Recuperar composición anterior"),Action::Recover,s.interrupted,cx)))
                .child(caption(azazel_canvas::i18n::text("Simulated session", "Sesión simulada"))).child(azazel_canvas::ui_format!("Generation {} · {}", "Generación {} · {}",s.generation,if s.seen==Some(s.generation){azazel_canvas::i18n::text("Observed in fixture", "Observado en práctica")}else{azazel_canvas::i18n::text("Not yet observed", "Todavía sin observar")}))
                .child(if s.live{azazel_canvas::i18n::text("Live publication is not verified. Editing is available; apply and undo are blocked.", "La publicación en vivo no está verificada. Puedes editar, pero no aplicar ni deshacer.")}else{azazel_canvas::i18n::text("No live session. Apply and undo require review.", "Sin sesión activa. Aplicar y deshacer requieren revisión.")})
                .child(h_flex().gap_2().flex_wrap().child(self.operation("live",if s.live{azazel_canvas::i18n::text("End fixture session", "Finalizar simulación")}else{azazel_canvas::i18n::text("Enter fixture session", "Iniciar simulación")},Action::Live,true,cx)).child(self.operation("reload",azazel_canvas::i18n::text("Simulate reload", "Simular recarga"),Action::Reload,s.live,cx)).child(self.operation("seen",azazel_canvas::i18n::text("Mark fixture observed", "Marcar ejemplo como observado"),Action::Seen,s.live&&s.reloaded==Some(s.generation),cx)));
            }
        }
        studio_ui::page()
            .id("practice-root")
            .on_drop(cx.listener(|e, paths: &ExternalPaths, _, cx| {
                if e.practice.page == Page::Packs && !e.practice.blocked && !e.busy {
                    if let [path] = paths.0.as_slice() {
                        e.accept_fixture_zip(path, cx)
                    } else {
                        e.practice.message = azazel_canvas::i18n::text("Drop one generated practice ZIP.", "Suelta un solo ZIP generado para práctica.").into();
                        cx.notify();
                    }
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|e, _, _, cx| {
                    if e.active_pad.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .on_key_down(cx.listener(|e, _, _, cx| {
                if e.active_pad.take().is_some() {
                    cx.notify();
                }
            }))
            .child(
                h_flex()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .items_center()
                            .child(self.home_button(cx))
                            .child(
                                div()
                                    .rounded_md()
                                    .px_3()
                                    .py_1()
                                    .bg(rgb(0x263e40))
                                    .text_color(rgb(0xbde2da))
                                    .child(azazel_canvas::i18n::text("Practice · simulated files", "Práctica · archivos simulados")),
                            ),
                    )
                    .child(
                        studio_ui::quiet("practice-nav")
                            .label(if wide && !p.menu || !wide && p.menu {
                                azazel_canvas::i18n::text("Hide navigation", "Ocultar navegación")
                            } else {
                                azazel_canvas::i18n::text("Practice navigation ▾", "Navegación de práctica ▾")
                            })
                            .on_click(cx.listener(|e, _, _, cx| {
                                e.practice.menu = !e.practice.menu;
                                cx.notify();
                            })),
                    ),
            )
            .when(self.active_pad.is_some(), |d| {
                d.child(self.tr("D-pad: focus · A: select · B: back","Cruceta: enfocar · A: seleccionar · B: volver"))
            })
            .when(!p.message.is_empty(), |d| {
                d.child(studio_ui::notice(&p.message))
            })
            .when(s.conflict, |d| {
                d.child(azazel_canvas::i18n::text("Practice conflict: resolve the competing pack in My screens.", "Resuelve el conflicto de paquetes en Mis pantallas."))
            })
            .when(s.interrupted, |d| {
                d.child(azazel_canvas::i18n::text("Practice writes paused. Open Updates & recovery to recover.", "Escritura en pausa. Abre Actualizaciones y recuperación para recuperar los archivos."))
            })
            .child(
                div()
                    .flex()
                    .gap_4()
                    .when(!wide, |d| d.flex_col())
                    .when((wide && !p.menu) || (!wide && p.menu), |d| d.child(nav))
                    .child(
                        v_flex()
                            .min_w_0()
                            .flex_1()
                            .gap_3()
                            .child(studio_ui::heading(
                                match p.page {
                                    Page::Files | Page::Contracts | Page::Updates => {
                                        azazel_canvas::i18n::text("Practice / Lab", "Práctica / Laboratorio")
                                    }
                                    Page::Player => azazel_canvas::i18n::text("Practice / Playback", "Práctica / Reproducción"),
                                    Page::Settings => azazel_canvas::i18n::text("Practice / Preferences", "Práctica / Preferencias"),
                                    _ => azazel_canvas::i18n::text("Practice / Composition", "Práctica / Composición"),
                                },
                                p.page.label(),
                            ))
                            .child(
                                div()
                                    .p_3()
                                    .rounded_lg()
                                    .bg(rgb(studio_ui::PANEL))
                                    .child(body),
                            ),
                    ),
            )
            .into_any_element()
    }
}
