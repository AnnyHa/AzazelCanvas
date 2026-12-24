use super::*;
use gpui::component::button::Button;

impl Studio {
    pub(in crate::candidate) fn new(core: Option<&Core>) -> Self {
        let mut studio = Self::default();
        if let Some(c) = core {
            studio.sample.draw(c.draft, false);
            studio.expanded = c.draft.enabled == 0;
        }
        studio
    }

    pub(in crate::candidate) fn light(&self) -> usize {
        self.sample.light
    }

    pub(in crate::candidate) fn screen_visible(&self) -> bool {
        self.sample.tab == Adjustment::Screen
    }
}

impl Workspace {
    pub(in crate::candidate) fn visibility_changed(&mut self) {
        if self.core().is_some() {
            self.visual.history.clear();
            self.visual.sample.prior = None;
            self.update_routes(true);
        }
    }

    pub(super) fn undo_core(&mut self, cx: &mut Context<Self>) {
        if let Some((draft, sample, source, key, filter)) = self.visual.history.pop() {
            self.visual.sample = sample;
            self.model.source = source;
            self.model.current = key;
            self.model.filter = filter;
            self.apply_core(draft, true, cx);
        }
    }

    pub(in crate::candidate) fn sync_adjustment(&mut self) {
        if self.core().is_none() || self.section != Section::Studio {
            return;
        }
        self.visual.sample.tab = if self.model.source == Source::Rotation {
            Adjustment::Loading
        } else if self.model.current.panel() {
            Adjustment::Image
        } else {
            Adjustment::Screen
        };
    }

    fn change_tab(&mut self, tab: Adjustment, w: &mut Window, cx: &mut Context<Self>) {
        if tab == Adjustment::Image && self.model.filtered().is_empty() {
            return;
        }
        let m = &mut self.model;
        if tab == Adjustment::Loading && m.source != Source::Rotation {
            self.visual.sample.prior = Some((m.source, m.current, m.filter));
            m.source = Source::Rotation;
            m.filter = Filter::All;
            if let Some(&key) = self.visual.sample.deck.first() {
                m.current = key;
            }
        } else if tab == Adjustment::Screen && m.source == Source::Rotation {
            let (source, key, filter) = self.visual.sample.prior.take().unwrap_or((
                Source::Global(None),
                m.current,
                Filter::All,
            ));
            m.source = source;
            m.filter = filter;
            m.current = key;
            if !m.filtered().contains(&key) {
                m.open(Source::Global(None));
            }
        }
        self.visual.sample.tab = tab;
        self.model.reference = None;
        self.choose(self.model.current, w, cx);
        cx.notify();
    }

    pub(in crate::candidate) fn next_load(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let rows = self.model.filtered();
        let Some(index) = rows.iter().position(|&k| k == self.model.current) else {
            return;
        };
        if index + 1 == rows.len()
            && self.core().is_some_and(|c| c.draft.autoplay == 2)
            && self.model.filter == Filter::All
        {
            shuffle(&mut self.visual.sample.deck, Some(self.model.current));
            self.update_routes(false);
            self.choose(self.visual.sample.deck[0], w, cx);
        } else {
            self.choose(rows[(index + 1) % rows.len()], w, cx);
        }
    }

    fn choices(&self) -> impl Iterator<Item = Key> + '_ {
        let scene = self.model.current.scene;
        self.model
            .order
            .iter()
            .copied()
            .filter(move |&owner| !self.model.hidden[owner] && self.model.available[owner][scene])
            .map(move |owner| Key { owner, scene })
    }

    pub(in crate::candidate) fn can_switch(&self) -> bool {
        self.core().is_some() && self.model.source != Source::Rotation && self.choices().count() > 1
    }

    pub(in crate::candidate) fn switch_character(
        &mut self,
        forward: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys: Vec<_> = self.choices().collect();
        if let Some(pos) = keys.iter().position(|&k| k == self.model.current) {
            let next = (pos + if forward { 1 } else { keys.len() - 1 }) % keys.len();
            self.pick_character(
                keys[next],
                matches!(self.model.source, Source::Global(_)),
                w,
                cx,
            );
        }
    }

    fn screen_choice(&mut self, value: i32, cx: &mut Context<Self>) {
        let Some(draft) = self.core().map(|c| c.draft) else {
            return;
        };
        let field = Menu(self.model.current.scene);
        if field.get(draft) != value {
            self.remember();
        }
        self.model.source = Source::Global(None);
        self.model.filter = Filter::All;
        self.apply_core(field.set(draft, value), false, cx);
    }

    fn pick_character(&mut self, key: Key, pin: bool, w: &mut Window, cx: &mut Context<Self>) {
        if pin && key.scene < GLOBALS {
            let value = PROVIDERS
                .iter()
                .position(|&p| p == self.model.ids[key.owner])
                .expect("reviewed provider");
            self.screen_choice(value as i32 + 1, cx);
        } else {
            self.model.source = Source::Pack(key.owner);
            self.model.filter = Filter::All;
            self.choose(key, w, cx);
        }
    }

    pub(in crate::candidate) fn character_button(
        &self,
        forward: bool,
        cx: &mut Context<Self>,
    ) -> Button {
        let name = if forward {
            self.tr("Next character", "Personaje siguiente")
        } else {
            self.tr("Previous character", "Personaje anterior")
        };
        let i = usize::from(forward);
        button(("character", i), name, cx)
            .size(px(34.))
            .tooltip(name)
            .pad_target(&self.controls, &self.controls.core[19 + i])
            .child(glyph(
                if forward {
                    "m9 5 7 7-7 7"
                } else {
                    "m15 5-7 7 7 7"
                },
                16.,
                INK,
            ))
            .on_click(cx.listener(move |s, _, w, cx| s.switch_character(forward, w, cx)))
    }

    fn swatch(
        &self,
        key: Key,
        layer: Layer,
        width: f32,
        label: &str,
        on: bool,
        handle: &FocusHandle,
        cx: &App,
    ) -> Button {
        let height = width * 0.5625;
        let mut layout = Layout::new(width, height);
        layout.width = width;
        layout.stage = height;
        let image = self.installed.as_ref().expect("installed preview").draw(
            key,
            self.art_draft(key),
            &layout,
            (width, height),
            layer,
            self.spanish,
            true,
        );
        button(handle, format!("{} · {label}", SCENES[key.scene].1), cx)
            .pad_target(&self.controls, handle)
            .toggled(on)
            .w(px(width))
            .h(px(height + 28.))
            .child(
                v_flex()
                    .size_full()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .flex_none()
                            .h(px(height))
                            .rounded_md()
                            .overflow_hidden()
                            .bg(rgb(GROUND))
                            .child(image)
                            .when(on, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .rounded_md()
                                        .border_2()
                                        .border_color(rgb(CYAN)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(if on { CYAN } else { INK }))
                            .child(label.to_owned()),
                    ),
            )
    }

    pub(in crate::candidate) fn common_rules(&self, core: &Core, cx: &mut Context<Self>) -> Div {
        let draft = core.draft;
        let count = self.visual.sample.deck.len();
        let mut body = v_flex()
            .gap_3()
            .p_3()
            .rounded_lg()
            .bg(rgb(PANEL))
            .child(self.fields(draft, &[Enabled, Priority], cx));
        if draft.priority == 3
            && draft.enabled != 0
            && draft.menus.contains(&0)
            && self.model.hidden.iter().all(|&h| !h)
        {
            body = body.child(
                ui::secondary("draw-menus")
                    .label(self.tr("Shuffle menus", "Volver a sortear"))
                    .pad_target(&self.controls, &self.controls.core[21])
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.remember();
                        s.visual.sample.draw(draft, true);
                        s.update_routes(false);
                        cx.notify();
                    })),
            );
        }
        let label = format!(
            "{} · {count}",
            self.tr("Loading screens", "Pantallas de carga")
        );
        let enabled = self.model.hidden.iter().any(|&h| !h);
        body.child(
            button("core-loading", label.clone(), cx)
                .w_full()
                .h(px(70.))
                .when(enabled, |b| {
                    b.pad_target(&self.controls, &self.controls.core[22])
                })
                .disabled(!enabled)
                .child(
                    h_flex()
                        .items_center()
                        .gap_3()
                        .w_full()
                        .when_some(self.visual.sample.deck.first().copied(), |d, k| {
                            d.child(
                                div()
                                    .relative()
                                    .overflow_hidden()
                                    .rounded_md()
                                    .w(px(96.))
                                    .h(px(54.))
                                    .child(self.thumbnail(k, 96., 54.)),
                            )
                        })
                        .child(
                            v_flex().gap_1().child(label).child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(SOFT))
                                    .child(self.field_label(Autoplay, draft)),
                            ),
                        ),
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    s.section = Section::Studio;
                    s.change_tab(Adjustment::Loading, w, cx);
                    s.scroll[Section::Studio as usize].set_offset(Default::default());
                    s.controls.core[18].focus(w, cx);
                })),
        )
    }

    pub(in crate::candidate) fn mosaic(
        &self,
        core: &Core,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut grid = h_flex().w_full().items_start().flex_wrap().gap(px(12.));
        let columns = if width >= 425. { 3. } else { 2. };
        let side = ((width + 12.) / columns).floor() - 12.;
        let height = side * 0.5625;
        let rows = self.model.rows(Source::Global(None));
        if rows.is_empty() {
            return grid.child(self.tr("No visible collections.", "No hay colecciones visibles."));
        }
        for key in rows {
            let scene = key.scene;
            let title = SCENES[scene].1;
            let owner = self
                .model
                .effective(scene)
                .map(|p| self.model.names[p].clone())
                .unwrap_or_else(|| {
                    if self
                        .model
                        .disk_routes
                        .as_ref()
                        .is_some_and(|r| r.iter().any(|k| k.scene == scene))
                    {
                        self.tr("Hidden", "Oculta").into()
                    } else {
                        self.tr("Game original", "Original del juego").into()
                    }
                });
            let pinned = Menu(scene).get(core.draft) != 0;
            let caption = if pinned {
                format!("✓ {title}")
            } else {
                title.to_owned()
            };
            grid = grid.child(
                button(("menu-mosaic", scene), format!("{caption} · {owner}"), cx)
                    .pad_target(&self.controls, &self.controls.routes[scene])
                    .w(px(side))
                    .h(px(height + 52.))
                    .child(
                        v_flex()
                            .size_full()
                            .gap_1()
                            .items_start()
                            .child(
                                div()
                                    .w_full()
                                    .relative()
                                    .h(px(height))
                                    .flex_none()
                                    .rounded_md()
                                    .overflow_hidden()
                                    .bg(rgb(GROUND))
                                    .child(self.thumbnail(key, side, height)),
                            )
                            .child(
                                div()
                                    .font_semibold()
                                    .text_color(rgb(if pinned { CYAN } else { INK }))
                                    .child(caption),
                            )
                            .child(div().text_sm().text_color(rgb(SOFT)).child(owner)),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.model.current = key;
                        s.open(Source::Global(None), Section::Studio, w, cx);
                    })),
            );
        }
        grid
    }

    fn screen_adjustments(&self, core: &Core, width: f32, cx: &mut Context<Self>) -> Div {
        let current = self.model.current;
        let draft = core.draft;
        let shared = current.scene < GLOBALS;
        let pin = if shared {
            Menu(current.scene).get(draft)
        } else {
            0
        };
        let mut choices = h_flex().gap(px(12.)).flex_wrap();
        let side = ((width - 12.) / 2.).floor().min(224.);
        for key in self.choices() {
            let auto = pin == 0 && self.model.effective(key.scene) == Some(key.owner);
            let name = format!(
                "{}{}",
                self.model.names[key.owner],
                if auto { " · Auto" } else { "" }
            );
            let selected = if shared {
                provider(&self.model.ids, pin) == Some(key.owner)
            } else {
                current == key
            };
            choices = choices.child(
                self.swatch(
                    key,
                    Layer::Both,
                    side,
                    &name,
                    selected,
                    &self.controls.core[23 + key.owner],
                    cx,
                )
                .on_click(cx.listener(move |s, _, w, cx| s.pick_character(key, true, w, cx))),
            );
        }
        let mut body = v_flex()
            .gap_3()
            .child(ui::title(if shared {
                self.tr("Only this screen", "Solo esta pantalla")
            } else {
                self.tr("Personal screen", "Pantalla personal")
            }))
            .child(choices);
        if shared {
            let mut options = h_flex().flex_wrap().gap_1();
            for (i, (value, label)) in [
                (0, self.tr("Inherit", "Heredar")),
                (-1, self.tr("Game original", "Original del juego")),
            ]
            .into_iter()
            .enumerate()
            {
                options = options.child(
                    choice(("screen-rule", i), label, pin == value, cx)
                        .pad_target(&self.controls, &self.controls.core[25 + i])
                        .on_click(cx.listener(move |s, _, _, cx| s.screen_choice(value, cx))),
                );
            }
            body = body.child(options);
        }
        let expanded = self.visual.expanded;
        let label = format!(
            "{} · {}  {}",
            self.tr("All menus", "Todos los menús"),
            self.field_label(Priority, draft),
            if expanded { "▴" } else { "▾" }
        );
        body.child(
            button("expand-rules", label.clone(), cx)
                .label(label)
                .toggled(expanded)
                .px_2()
                .pad_target(&self.controls, &self.controls.core[27])
                .on_click(cx.listener(|s, _, _, cx| {
                    s.visual.expanded = !s.visual.expanded;
                    cx.notify();
                })),
        )
        .when(expanded, |d| {
            d.child(self.fields(draft, &[Enabled, Priority], cx))
        })
        .when(draft.enabled == 0, |d| {
            d.child(self.tr(
                "Backgrounds are off. Turn them on in All menus.",
                "Fondos desactivados. Actívalos en Todos los menús.",
            ))
        })
        .when(current.scene == 1 && draft.layers == 2, |d| {
            d.child(self.tr(
                "Team has no character layer.",
                "Team no tiene capa de personaje.",
            ))
        })
    }

    fn image_adjustments(&self, draft: Settings, width: f32, cx: &mut Context<Self>) -> Div {
        let key = self.model.current;
        let mut body = v_flex().gap_3().child(self.transparency_control(cx));
        if !key.panel() && key.scene != 1 {
            let mut layers = h_flex().gap(px(8.));
            let side = ((width - 16.) / 3.).floor().min(162.);
            for (i, layer) in [Layer::Both, Layer::Background, Layer::Character]
                .into_iter()
                .enumerate()
            {
                let next = Layers.set(draft, i as i32);
                layers = layers.child(
                    self.swatch(
                        key,
                        layer,
                        side,
                        &self.field_label(Layers, next),
                        draft == next,
                        &self.controls.layers[i],
                        cx,
                    )
                    .on_click(cx.listener(move |s, _, _, cx| s.preview_core(next, cx))),
                );
            }
            body = body
                .child(ui::title(self.tr("Layers", "Capas")))
                .child(layers);
        } else {
            body = body.child(if key.panel() {
                self.tr("Original framing", "Encuadre original")
            } else {
                self.tr(
                    "Team has no character layer.",
                    "Team no tiene capa de personaje.",
                )
            });
        }
        let mut light = h_flex().gap_1().flex_wrap();
        for i in 0..3 {
            let label = if i == 0 {
                self.tr("Natural", "Natural")
            } else {
                self.look(i)
            };
            light = light.child(
                choice(("light", i), label, i == self.visual.light(), cx)
                    .pad_target(&self.controls, &self.controls.looks[i])
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if s.visual.light() != i {
                            s.remember();
                            s.visual.sample.light = i;
                            cx.notify();
                        }
                    })),
            );
        }
        body.child(ui::title(
                self.tr("Light · Preview only", "Luz · Solo vista previa"),
            ))
            .child(light)
    }

    fn load_adjustments(&self, draft: Settings, cx: &mut Context<Self>) -> Div {
        let mut modes = h_flex().gap_1().flex_wrap();
        for (i, n) in [2, 1, 0].into_iter().enumerate() {
            let next = Autoplay.set(draft, n);
            modes = modes.child(
                choice(
                    ("advance", i),
                    self.field_label(Autoplay, next),
                    n == draft.autoplay,
                    cx,
                )
                .pad_target(&self.controls, &self.controls.core[28 + i])
                .on_click(cx.listener(move |s, _, _, cx| s.preview_core(next, cx))),
            );
        }
        let deck = &self.visual.sample.deck;
        let mut body = v_flex()
            .gap_3()
            .child(self.fields(draft, &[Rotation], cx))
            .child(modes);
        if draft.enabled == 0 {
            return body.child(self.fields(draft, &[Enabled], cx));
        }
        if deck.is_empty() {
            return body.child(self.tr("No visible images.", "No hay imágenes visibles."));
        }
        if draft.autoplay != 2 {
            body = body.child(self.fields(draft, &[Start], cx));
        }
        let info = match draft.autoplay {
            2 => self.tr(
                "Random preview. Each image appears once per round.",
                "Muestra aleatoria. Cada imagen aparece una vez por ronda.",
            ),
            1 => self.tr("Advance after each load.", "Avanza tras cada carga."),
            _ => self.tr(
                "Keep the image until you change it.",
                "Conserva la imagen hasta que la cambies.",
            ),
        };
        let pos = deck
            .iter()
            .position(|&k| k == self.model.current)
            .map_or(0, |i| i + 1);
        body.child(
            div()
                .text_sm()
                .text_color(rgb(SOFT))
                .child(format!("{pos} / {} · {info}", deck.len())),
        )
        .child(
            ui::secondary("simulate")
                .label(self.tr("Preview next load", "Simular siguiente carga"))
                .when(deck.len() > 1, |b| {
                    b.pad_target(&self.controls, &self.controls.core[31])
                })
                .disabled(deck.len() < 2)
                .on_click(cx.listener(|s, _, w, cx| s.next_load(w, cx))),
        )
    }

    pub(in crate::candidate) fn adjustments(
        &self,
        core: &Core,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let current = self.visual.sample.tab;
        let mut tabs = h_flex().w_full().gap_1();
        for (i, (tab, label)) in Adjustment::tabs(self.spanish).into_iter().enumerate() {
            let enabled = tab != Adjustment::Image || !self.model.filtered().is_empty();
            tabs = tabs.child(
                tab.tab(i, label, current, cx)
                    .when(enabled, |b| {
                        b.pad_target(&self.controls, &self.controls.core[16 + i])
                    })
                    .disabled(!enabled)
                    .on_click(cx.listener(move |s, _, w, cx| s.change_tab(tab, w, cx))),
            );
        }
        let mut body = v_flex()
            .w_full()
            .flex_none()
            .gap_3()
            .p(px(16.))
            .rounded(px(12.))
            .bg(rgb(PANEL))
            .child(tabs);
        let mut reset = core.draft;
        let mut light = self.visual.light();
        if current != Adjustment::Loading && self.model.filtered().is_empty() {
            return body.child(self.tr(
                "Choose a visible screen first.",
                "Elige primero una pantalla visible.",
            ));
        }
        let label = match current {
            Adjustment::Screen => {
                let scene = self.model.current.scene;
                if scene < GLOBALS {
                    reset = Menu(scene).set(reset, Menu(scene).get(core.saved));
                }
                body = body.child(self.screen_adjustments(core, width - 32., cx));
                self.tr("Reset screen", "Restablecer pantalla")
            }
            Adjustment::Image => {
                for f in [Layers, Transparency] {
                    reset = f.set(reset, f.get(core.saved));
                }
                light = 0;
                body = body.child(self.image_adjustments(core.draft, width - 32., cx));
                self.tr("Reset image", "Restablecer imagen")
            }
            Adjustment::Loading => {
                for f in [Rotation, Autoplay, Start] {
                    reset = f.set(reset, f.get(core.saved));
                }
                body = body.child(self.load_adjustments(core.draft, cx));
                self.tr("Reset rotation", "Restablecer rotación")
            }
        };
        body.when(reset != core.draft || light != self.visual.light(), |d| {
            d.child(
                ui::quiet("reset-adjustment")
                    .label(label)
                    .pad_target(&self.controls, &self.controls.reset)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.remember();
                        s.visual.sample.light = light;
                        s.apply_core(reset, false, cx);
                    })),
            )
        })
    }
}
