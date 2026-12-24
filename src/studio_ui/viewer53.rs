use super::*;

impl Workspace {
    fn source_label(&self, source: Source) -> &str {
        match source {
            Source::Pack(owner) => &self.model.names[owner],
            Source::Global(_) => self.tr("Global screens", "Pantallas globales"),
            Source::Rotation => self.tr("Loading screens", "Pantallas de carga"),
        }
    }

    pub(super) fn sources(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let current = self.model.source;
        let mut options = vec![Source::Global(None), Source::Rotation];
        options.extend(
            self.model
                .order
                .iter().copied()
                .filter(|&i| !self.model.hidden[i])
                .map(Source::Pack),
        );
        let options: Vec<_> = options
            .into_iter()
            .filter(|&source| match source {
                Source::Pack(i) => self.model.available[i].contains(&true),
                _ => !self.model.rows(source).is_empty(),
            })
            .map(|source| (source, self.source_label(source).to_owned()))
            .collect();
        let target = cx.weak_entity();
        button(
            "web53-source",
            self.tr("Preview collection", "Colección de vista previa"),
            cx,
        )
        .bg(rgb(PANEL))
        .pad_target(&self.controls, &self.controls.source)
        .h(px(36.))
        .w(px(160.))
        .px(px(10.))
        .label(format!("{}  ▾", self.source_label(current)))
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |mut menu, w, _| {
            menu = menu.scrollable(true).max_h(px((f32::from(w.viewport_size().height) - 116.).clamp(120., 340.)));
            for (source, label) in options.iter().cloned() {
                let weak = target.clone();
                menu = menu.item(
                    PopupMenuItem::new(label)
                        .checked(source == current)
                        .on_click(move |_, w, cx| {
                            let _ = weak.update(cx, |s, cx| s.open(source, s.section, w, cx));
                        }),
                );
            }
            menu
        })
        .on_open_change(cx.listener(Self::menu_changed))
    }

    pub(super) fn filters(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let options = [
            (Filter::All, self.tr("All", "Todos")),
            (Filter::Menus, self.tr("Menus", "Menús")),
            (Filter::Loading, self.tr("Loading", "Cargas")),
            (Filter::Panels, self.tr("Panels", "Paneles")),
            (Filter::Favorites, self.tr("Favorites", "Favoritos")),
            (Filter::Edited, self.tr("Edited", "Editadas")),
            (Filter::Active, self.tr("Active", "Activas")),
            (Filter::Disabled, self.tr("Disabled", "Desactivadas")),
        ];
        let current = self.model.filter;
        let core = self.core().is_some();
        let global = matches!(self.model.source, Source::Global(_));
        let label = options
            .iter()
            .find(|o| o.0 == current)
            .expect("all filters")
            .1;
        let target = cx.weak_entity();
        button(
            "web53-filter",
            self.tr("Filter destinations", "Filtrar destinos"),
            cx,
        )
        .bg(rgb(PANEL))
        .h(px(36.))
        .w(px(128.))
        .px(px(10.))
        .pad_target(&self.controls, &self.controls.filter)
        .label(format!("{label}  ▾"))
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |mut menu, _, _| {
            for (filter, label) in options {
                if (!session::INTERNAL && filter == Filter::Disabled)
                    || (core && (filter == Filter::Edited
                        || global && matches!(filter, Filter::Panels | Filter::Loading | Filter::Menus))) {
                    continue;
                }
                let weak = target.clone();
                menu = menu.item(
                    PopupMenuItem::new(label)
                        .checked(filter == current)
                        .on_click(move |_, w, cx| {
                            let _ = weak.update(cx, |s, cx| {
                                s.model.filter = filter;
                                s.reconcile(w, cx);
                                s.scroll[s.section as usize].set_offset(Default::default());
                                cx.notify();
                            });
                        }),
                );
            }
            menu
        })
        .on_open_change(cx.listener(Self::menu_changed))
    }

    pub(super) fn sync_axes(&self, w: &mut Window, cx: &mut Context<Self>) {
        let d = self.model.work(self.model.current).draft;
        for (axis, value) in self.preview.axes.iter().zip([d.x, d.y, d.scale]) {
            axis.update(cx, |a, cx| a.set_value(value as f32, w, cx));
        }
    }

    pub(super) fn look(&self, look: usize) -> &'static str {
        [
            "Original",
            self.tr("Dusk", "Ocaso"),
            self.tr("Night", "Noche"),
        ][look]
    }

    pub(super) fn compare(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.model.filtered().is_empty() {
            return;
        }
        self.drag = None;
        if self.model.reference.take().is_none() {
            let work = self.model.work(self.model.current);
            let modified_look = self.core().is_some() && self.visual.light() != 0;
            self.model.reference = Some(if self.transparency(cx) > 0 || modified_look {
                Reference::Look(0)
            } else if work.dirty() {
                Reference::Saved
            } else {
                Reference::Look(if work.draft.look == 2 { 1 } else { 2 })
            });
            self.preview
                .divider
                .update(cx, |d, cx| d.set_value(50_f32, w, cx));
            self.controls.ranges[1].focus(w, cx);
        } else {
            self.controls.compare.focus(w, cx);
        }
        cx.notify();
    }

    pub(super) fn comparison(&self, cx: &mut Context<Self>) -> Div {
        let mut options = Vec::new();
        if self.core().is_none() {
            options.push((Reference::Saved, self.tr("Saved", "Guardada")));
        }
        options.extend((0..3).map(|look| (Reference::Look(look), self.look(look))));
        for &other in &self.model.order {
            let scene = self.model.current.scene;
            let available = if self.core().is_some() {
                !self.model.hidden[other] && self.model.available[other][scene]
            } else {
                self.model.eligible(other, scene)
            };
            if other != self.model.current.owner && available {
                options.push((Reference::Other(other), self.model.names[other].as_str()));
            }
        }
        let mut row = ui::toolbar().child(self.tr("Left", "Izquierda"));
        for (i, (reference, label)) in options.into_iter().enumerate() {
            row = row.child(
                choice(
                    ("web53-reference", i),
                    label.to_owned(),
                    self.model.reference == Some(reference),
                    cx,
                )
                .pad_target(&self.controls, &self.controls.references[i])
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.model.reference = Some(reference);
                    cx.notify();
                })),
            );
        }
        let key = self.model.current;
        let percent = self.preview.divider.read(cx).value().start().round() as i32;
        let label = self.tr("Comparison divider", "Divisor de comparación");
        v_flex()
            .w_full()
            .flex_none()
            .bg(rgb(PANEL))
            .p_2()
            .gap_2()
            .child(row)
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(format!("{percent}%"))
                    .child(
                        div()
                            .id("divider-focus")
                            .track_focus(&self.controls.ranges[1])
                            .child(self.controls.measure(&self.controls.ranges[1]))
                            .flex_1()
                            .child(Slider::new(&self.preview.divider).accessibility_label(label)),
                    )
                    .child(
                        ui::quiet("web53-end-compare")
                            .pad_target(&self.controls, &self.controls.end_compare)
                            .label(self.tr("Done", "Listo"))
                            .on_click(cx.listener(|s, _, w, cx| s.compare(w, cx))),
                    ),
            )
            .child(format!(
                "{} · {} · {}",
                self.tr("Right", "Derecha"),
                self.model.names[key.owner],
                self.look(self.art_draft(key).look)
            ))
    }

    pub(super) fn studio(&self, width: f32, cx: &mut Context<Self>) -> Div {
        if let Some(core) = self.core() {
            return self.adjustments(core, width, cx);
        }
        if self.model.panel_route && self.model.current.panel() {
            return v_flex().w_full().p_3().gap_3().rounded(px(12.)).bg(rgb(PANEL))
                .child(ui::title(format!("{} · 512 × 944", SCENES[self.model.current.scene].1)))
                .child(self.tr("Original character panel. Position and size follow PanelRoute. Read-only.",
                    "Panel original del personaje. PanelRoute define la posición y el tamaño. Solo lectura."));
        }
        if let Some((width, height)) = self.model.direct_sizes[self.model.current.scene] {
            let (code, name) = SCENES[self.model.current.scene];
            return v_flex().w_full().p_3().gap_3().rounded(px(12.)).bg(rgb(PANEL))
                .child(ui::title(format!("{name} · {width} × {height}")))
                .child(if code == "E3" { self.tr(
                    "Echo follows the character. ECO0 placement is approximate. ECO1 keeps the original panel. Read-only.",
                    "Echo depende del personaje. La posición de ECO0 es aproximada. ECO1 conserva el panel original. Solo lectura.",
                ) } else if code == "FOR" { self.tr(
                    "Forte follows the character. This DDS is read-only and has no shared provider.",
                    "Forte depende del personaje. Este DDS es de solo lectura y no tiene proveedor global.",
                ) } else if code == "A99" { self.tr(
                    "Read-only DDS. Quests uses Shorekeeper. Lucy is available for individual preview only.",
                    "DDS de solo lectura. Quests usa Shorekeeper. Lucy solo está disponible en la vista individual.",
                ) } else { self.tr(
                    "This screen uses a single read-only DDS. Choose its provider in Library. Layer edits do not apply.",
                    "Esta pantalla usa un DDS de una sola capa y solo lectura. Elige el proveedor en Biblioteca. Los ajustes por capas no se aplican.",
                ) });
        }
        let key = self.model.current;
        let work = self.model.work(key);
        let d = work.draft;
        let mut panel = v_flex()
            .w_full()
            .flex_none()
            .rounded(px(12.))
            .bg(rgb(PANEL))
            .p_3()
            .gap_3()
            .child(ui::title(self.tr("Composition", "Composición")))
            .child(self.transparency_control(cx))
            .child(self.tr("Lighting", "Iluminación"))
            .child(self.preview.lighting(self, true, cx));
        if key.scene == 1 {
            panel = panel.child(self.tr("Team uses only a background.", "Team solo usa un fondo."));
        } else if key.panel() {
            panel =
                panel.child(self.tr("Anchored to the lower left.", "Anclaje inferior izquierdo."));
        } else if !self.model.can_move() {
            let mut layers = ui::toolbar();
            for (i, (layer, label)) in [
                (Layer::Both, self.tr("Both", "Ambas")),
                (Layer::Background, self.tr("Background", "Fondo")),
                (Layer::Character, self.tr("Character", "Personaje")),
            ].into_iter().enumerate() {
                layers = layers.child(
                    choice(("preview-layer", i), label, self.visible_layer() == layer, cx)
                        .when(self.model.reference.is_none(), |b| b.pad_target(&self.controls, &self.controls.layers[i]))
                        .disabled(self.model.reference.is_some())
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.preview.layer = layer;
                            cx.notify();
                        })),
                );
            }
            panel = panel.child(self.tr("Layers", "Capas")).child(layers).child(self.tr(
                "Background and character layers follow the installed framing.",
                "Las capas de fondo y personaje conservan el encuadre instalado.",
            ));
        } else {
            panel = panel.child(self.tr(
                "Drag the subject or adjust its position.",
                "Arrastra la figura o ajusta su posición.",
            ));
            for (i, (name, value, unit)) in [
                ("Horizontal", d.x, " px"),
                ("Vertical", d.y, " px"),
                (self.tr("Scale", "Escala"), d.scale, "%"),
            ]
            .into_iter()
            .enumerate()
            {
                panel = panel.child(
                    v_flex()
                        .id(("axis-focus", i))
                        .track_focus(&self.controls.ranges[i + 2])
                        .when(self.model.reference.is_none(), |d| {
                            d.child(self.controls.measure(&self.controls.ranges[i + 2]))
                        })
                        .gap_1()
                        .child(
                            h_flex()
                                .justify_between()
                                .child(name)
                                .child(format!("{value}{unit}")),
                        )
                        .child(
                            Slider::new(&self.preview.axes[i])
                                .bg(rgb(CYAN))
                                .text_color(rgb(CYAN))
                                .accessibility_label(name)
                                .disabled(self.model.reference.is_some()),
                        ),
                );
            }
            panel = panel.child(
                ui::secondary("web53-reset")
                    .label(self.tr("Reset framing", "Restablecer encuadre"))
                    .disabled((d.x, d.y, d.scale) == (0, 0, 100) || self.model.reference.is_some())
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.model.edit().draft.adjust(0, 0, 100);
                        s.reconcile(w, cx);
                        cx.notify();
                    })),
            );
        }
        panel
            .child(ui::title(
                self.tr("Artwork settings", "Ajustes de ilustración"),
            ))
            .child(self.tr(
                "Edits last until you close the window. They do not change the game.",
                "Los ajustes duran hasta cerrar la ventana. No cambian el juego.",
            ))
            .child(
                ui::secondary("web53-restore")
                    .when(work.previous.is_some(), |b| {
                        b.pad_target(&self.controls, &self.controls.restore)
                    })
                    .label(self.tr("Restore previous", "Restaurar anterior"))
                    .disabled(work.previous.is_none())
                    .on_click(cx.listener(|s, _, w, cx| {
                        if let Some(review) = s.model.review(true) {
                            s.controls.restore.focus(w, cx);
                            s.dialog(Panel::Review(review), w, cx);
                        }
                    })),
            )
            .child(
                ui::quiet("web53-discard")
                    .when(work.dirty(), |b| {
                        b.pad_target(&self.controls, &self.controls.discard)
                    })
                    .label(self.tr("Discard draft", "Descartar borrador"))
                    .disabled(!work.dirty())
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.controls.discard.focus(w, cx);
                        s.dialog(Panel::Discard(s.model.current), w, cx);
                    })),
            )
    }
}
