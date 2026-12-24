use super::*;

#[derive(Clone)]
struct Drag {
    name: String,
    owner: usize,
    order: Vec<usize>,
}

impl Render for Drag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(rgb(PANEL))
            .text_color(rgb(INK))
            .rounded(px(10.))
            .p_3()
            .child(self.name.clone())
    }
}

fn panel() -> Div {
    v_flex()
        .flex_none()
        .min_w_0()
        .p(px(18.))
        .gap(px(12.))
        .bg(rgb(PANEL))
        .rounded(px(16.))
}

impl Workspace {
    fn reorder_cards(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        self.model.reorder(from, to);
        self.reorder += 1;
        cx.notify();
    }

    fn card(&self, pos: usize, count: usize, visible: usize, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let m = &self.model;
        let owner = m.order[pos];
        let name = &m.names[owner];
        let count_art = m.available[owner].iter().filter(|&&v| v).count();
        let version = self
            .installed
            .as_ref()
            .and_then(|s| s.catalog.as_ref())
            .map_or("1.0", |c| &c.versions[owner]);
        let version = if version.is_empty() {
            self.tr("Unavailable", "No disponible").into()
        } else {
            format!("v{version}")
        };
        let cover = if let Some(state) = &self.installed {
            state.covers[owner].clone()
        } else {
            self.samples.as_ref().map(|s| s.art[owner % s.art.len()][0].clone())
        };
        let hidden = m.hidden[owner];
        let lead = m.disk_routes.is_none()
            && m.priority
            && m.order.iter().copied().find(|&p| !m.hidden[p]) == Some(owner);
        let status = if hidden {
            self.tr("Hidden", "Oculta").into()
        } else {
            format!(
                "{} · {count} {}",
                if lead {
                    self.tr("Primary", "Principal").to_owned()
                } else {
                    format!("{count_art} {}", self.tr("artworks", "obras"))
                },
                if count == 1 {
                    "global"
                } else {
                    self.tr("global", "globales")
                }
            )
        };
        let side: f32 = if narrow { 38. } else { 80. };
        let target = cx.weak_entity();
        let toggle = if hidden {
            self.tr("Unhide", "Mostrar")
        } else {
            self.tr("Hide", "Ocultar")
        };
        let solo = self.tr("Hide all except this", "Ocultar todas excepto esta");
        let remove = self.tr("Remove · protected", "Eliminar · protegida");
        let only = !hidden && visible == 1;
        let more = button(
            ("demo-more", owner),
            format!("{}: {name}", self.tr("Options", "Opciones")),
            cx,
        )
        .w(px(30.))
        .pad_target(&self.controls, &self.controls.card_actions[owner][0])
        .label("•••")
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
            let action = |single| {
                let target = target.clone();
                PopupMenuItem::new(if single { solo } else { toggle })
                    .disabled(single && only)
                    .on_click(move |_, _, cx| {
                        let _ = target.update(cx, |s, cx| {
                            let mut next = s.model.hidden.clone();
                            if single {
                                next.fill(true);
                                next[owner] = false;
                            } else {
                                next[owner] ^= true;
                            }
                            s.model.visibility(next);
                            s.visibility_changed();
                            cx.notify();
                        });
                    })
            };
            menu.min_w(px(226.))
                .item(action(false))
                .item(action(true))
                .separator()
                .item(PopupMenuItem::new(remove).disabled(true))
        })
        .on_open_change(cx.listener(Self::menu_changed));
        let drag = Drag {
            name: name.clone(),
            owner,
            order: m.order.clone(),
        };
        let mut row = h_flex()
            .id(("demo-row", owner))
            .w_full()
            .flex_none()
            .items_center()
            .gap(px(if narrow { 3. } else { 8. }))
            .p(px(if narrow { 8. } else { 16. }))
            .rounded(px(13.))
            .bg(rgb(if hidden { 0x111a21 } else { PANEL }))
            .border_1()
            .border_color(rgb(0x2a3a49))
            .drag_over::<Drag>(move |d, source, _, _| {
                if source.owner == owner {
                    return d;
                }
                if source.order.iter().position(|&i| i == source.owner).is_some_and(|from| from > pos) {
                    d.border_t_2().border_color(rgb(CYAN))
                } else {
                    d.border_b_2().border_color(rgb(CYAN))
                }
            })
            .on_drop(cx.listener(move |s, source: &Drag, _, cx| {
                if s.model.order == source.order && source.owner != owner
                    && let Some(from) = source.order.iter().position(|&i| i == source.owner) {
                    s.reorder_cards(from, pos, cx);
                }
            }))
            .child(
                h_flex()
                    .id(("demo-grip", owner))
                    .w(px(22.))
                    .h(px(44.))
                    .items_center()
                    .cursor(CursorStyle::OpenHand)
                    .child(glyph("M8 5h1m6 0h1M8 12h1m6 0h1M8 19h1m6 0h1", 20., SOFT))
                    .on_drag(drag, |d, _, _, cx| cx.new(|_| d.clone())),
            )
            .child(
                button(
                    ("demo-open", owner),
                    format!("{name} {version} · {status}"),
                    cx,
                )
                .when(!hidden && count_art != 0, |b| {
                    b.pad_target(&self.controls, &self.controls.cards[owner])
                })
                .flex_1()
                .min_w_0()
                .h(px((side * 0.9).max(52.)))
                .disabled(hidden || count_art == 0)
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(7.))
                        .when(hidden, |d| d.opacity(0.72))
                        .child(
                            div()
                                .w(px(side))
                                .h(px(side * 0.9))
                                .rounded(px(7.))
                                .overflow_hidden()
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(rgb(0x203b44))
                                .when(cover.is_none(), |d| {
                                    d.child(name.chars().next().unwrap().to_string())
                                })
                                .when_some(cover, |d, im| {
                                    d.child(img(im).size_full().object_fit(ObjectFit::Cover))
                                }),
                        )
                        .child(
                            v_flex()
                                .min_w_0()
                                .gap(px(4.))
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap(px(5.))
                                        .font_semibold()
                                        .text_color(rgb(INK))
                                        .child(name.clone())
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .rounded(px(6.))
                                                .px(px(6.))
                                                .py(px(2.))
                                                .bg(rgb(0x203b44))
                                                .text_color(rgb(CYAN))
                                                .child(version),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(rgb(if lead { CYAN } else { SOFT }))
                                        .child(status),
                                ),
                        ),
                )
                .on_click(cx.listener(move |s, _, w, cx| {
                    s.open(Source::Pack(owner), Section::Immersive, w, cx)
                })),
            );
        for (i, label) in [self.tr("Move up", "Subir"), self.tr("Move down", "Bajar")]
            .into_iter()
            .enumerate()
        {
            let to = if i == 0 { pos.saturating_sub(1) } else { (pos + 1).min(m.order.len() - 1) };
            row = row.child(
                button(("demo-step", owner * 2 + i), format!("{label}: {name}"), cx)
                    .when(to != pos, |b| {
                        b.pad_target(
                            &self.controls,
                            &self.controls.card_actions[owner][i + 1],
                        )
                    })
                    .w(px(if narrow { 26. } else { 34. }))
                    .label(if i == 0 { "↑" } else { "↓" })
                    .disabled(to == pos)
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.reorder_cards(pos, to, cx);
                        s.controls.card_actions[owner][0].focus(w, cx);
                    })),
            );
        }
        let row = row.child(more);
        let before = m.undo_order.as_ref().and_then(|(order, _)| order.iter().position(|&i| i == owner));
        if self.reorder == 0 || !self.motion || before.is_none_or(|i| i == pos) {
            return row.into_any_element();
        }
        let distance = (before.unwrap() as f32 - pos as f32) * if narrow { 80. } else { 116. };
        div()
            .relative()
            .w_full()
            .flex_none()
            .child(row)
            .with_animation(
                ("demo-reorder", self.reorder * m.order.len() + owner),
                Animation::new(Duration::from_millis(215))
                    .with_easing(gpui::component::animation::cubic_bezier(0.2, 0.8, 0.2, 1.)),
                move |d, t| d.top(px((1. - t) * distance)),
            )
            .into_any_element()
    }

    pub(super) fn library(&self, l: &Layout, cx: &mut Context<Self>) -> Div {
        let m = &self.model;
        let hidden = m.hidden.iter().filter(|&&v| v).count();
        let count = m.available.iter().filter(|a| a.iter().any(|v| *v)).count();
        let owners: [Option<usize>; GLOBALS] = std::array::from_fn(|scene| m.effective(scene));
        let mut totals = vec![0; m.names.len()];
        for owner in owners.into_iter().flatten() { totals[owner] += 1; }
        let mut actions = ui::toolbar().bg(rgb(PANEL));
        for (i, label) in [
            self.tr("Session mix", "Mezcla de sesión"),
            self.tr("List order", "Orden de lista"),
        ]
        .into_iter()
        .enumerate()
        {
            if m.disk_routes.is_some() {
                break;
            }
            let active = m.priority == (i == 1);
            actions = actions.child(
                choice(("demo-mode", i), label, active, cx)
                    .pad_target(
                        &self.controls,
                        if i == 0 {
                            &self.controls.mix
                        } else {
                            &self.controls.priority
                        },
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.model.priority = i == 1;
                        cx.notify();
                    })),
            );
        }
        let undo = h_flex().flex_wrap().items_center().child(
            ui::quiet("demo-undo-order")
                .when(m.undo_order.is_some(), |b| {
                    b.pad_target(&self.controls, &self.controls.library_controls[0])
                })
                .label(self.tr("Undo reorder", "Deshacer reordenación"))
                .disabled(m.undo_order.is_none())
                .on_click(cx.listener(|s, _, _, cx| {
                    s.model.restore_order();
                    s.reorder += 1;
                    cx.notify();
                })),
        );
        if hidden > 0 {
            actions = actions.child(
                ui::quiet("demo-show-all")
                    .pad_target(&self.controls, &self.controls.library_controls[1])
                    .label(self.tr("Unhide all", "Mostrar todas"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.model.visibility(vec![false; s.model.names.len()]);
                        s.visibility_changed();
                        cx.notify();
                    })),
            );
        }
        if m.undo_visibility.is_some() {
            actions = actions.child(
                ui::quiet("demo-undo-hide")
                    .pad_target(&self.controls, &self.controls.library_controls[2])
                    .label(self.tr("Undo visibility", "Deshacer visibilidad"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.model.restore_visibility();
                        s.visibility_changed();
                        cx.notify();
                    })),
            );
        }
        let summary = if hidden == m.names.len() {
            self.tr("No visible collections.", "No hay colecciones visibles.")
        } else if self.core().is_some() {
            self.tr("Order and visibility affect Canvas only. Review Core changes separately.",
                "El orden y la visibilidad solo afectan a Canvas. Revisa los cambios de Core por separado.")
        } else if m.disk_routes.is_some() {
            self.tr("Previews follow Azazel Core on disk. Order and visibility affect Canvas only.",
                "Las vistas previas siguen a Azazel Core en disco. El orden y la visibilidad solo afectan a Canvas.")
        } else if m.priority {
            self.tr(
                "The first visible collection supplies each unpinned screen.",
                "La primera colección visible aporta cada pantalla sin fijar.",
            )
        } else {
            self.tr(
                "The mix stays fixed for this session. Pins take precedence.",
                "La mezcla se mantiene en esta sesión. Las elecciones fijas tienen prioridad.",
            )
        };
        let left = v_flex()
            .gap(px(10.))
            .min_w_0()
            .when(m.disk_routes.is_none() || hidden > 0 || m.undo_visibility.is_some(), |d| d.child(actions))
            .child(div().text_color(rgb(SOFT)).child(summary))
            .children(m.order.iter().enumerate().map(|(pos, &owner)| self.card(pos, totals[owner], m.names.len() - hidden, l.viewport <= 550., cx)))
            .when(m.undo_order.is_some(), |d| d.child(undo))
            .when(m.installed, |d| d.child(self.installed_panel(cx)));
        let width = l.width.min(if l.viewport <= 980. { 700. } else { 1270. });
        let gap = (l.viewport * 0.04).clamp(22., 64.);
        let mut right = panel().child(
            ui::toolbar()
                .child(ui::title(self.tr("Global screens", "Pantallas globales")))
                .when(self.core().is_none(), |bar| bar.child(
                    ui::quiet("demo-clear")
                        .when(
                            m.disk_routes.is_none() && m.pins.iter().any(Option::is_some),
                            |b| b.pad_target(&self.controls, &self.controls.library_controls[3]),
                        )
                        .label(self.tr("Clear overrides", "Quitar elecciones"))
                        .disabled(m.disk_routes.is_some() || m.pins.iter().all(Option::is_none))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.model.pins.fill(None);
                            cx.notify();
                        })),
                )),
        );
        if let Some(core) = self.core() {
            let available = if l.viewport > 980. { (width - gap) / 2.08 } else { width };
            right = right.child(self.mosaic(core, available - 36., cx));
        } else {
        for (scene, (_, name)) in SCENES.iter().copied().take(GLOBALS).enumerate() {
            let provider = owners[scene];
            let owner = provider.map_or(self.tr("Unavailable", "No disponible"), |p| m.names[p].as_str());
            let paused = m.pins[scene].is_some_and(|p| m.hidden[p]);
            let pin = m.pins[scene];
            let fixed = m.disk_routes.is_some() || (m.installed && scene >= 7);
            let reason = if m.disk_routes.is_some() {
                self.tr("Read-only preview", "Vista de solo lectura")
            } else if m.installed && scene >= 7 {
                self.tr("Reserved for Shorekeeper", "Reservado a Shorekeeper")
            } else if paused {
                self.tr("Pin paused", "En pausa")
            } else if provider.is_none() {
                self.tr("No active artwork", "Sin obra activa")
            } else if pin.is_some() {
                self.tr("Fixed choice", "Elección fija")
            } else if m.priority {
                self.tr("First available", "Primera disponible")
            } else {
                self.tr("This session", "Esta sesión")
            };
            let target = cx.weak_entity();
            let always = self.tr("Always use", "Usar siempre");
            let follow = self.tr("Follow collection rule", "Seguir regla de colección");
            let options: Vec<_> = m.order.iter().copied().filter(|&i| !fixed && m.eligible(i, scene))
                .map(|i| (Some(i), format!("{always} {}", m.names[i]))).collect();
            let routes = button(
                ("demo-provider", scene),
                format!("{name}: {owner} · {reason}"),
                cx,
            )
            .w(px(if l.small { 108. } else { 142. }))
            .when(provider.is_some() && !fixed, |b| {
                b.pad_target(&self.controls, &self.controls.providers[scene])
            })
            .label(format!("{owner}  ▾"))
            .disabled(provider.is_none() || fixed)
            .bg(rgb(if !fixed && pin.is_some() && !paused {
                0x183841
            } else {
                0x1e2c3a
            }))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                for (value, label) in std::iter::once((None, follow.to_owned()))
                    .chain(options.iter().cloned())
                {
                    let weak = target.clone();
                    menu = menu.item(PopupMenuItem::new(label).checked(pin == value).on_click(
                        move |_, _, cx| {
                            let _ = weak.update(cx, |s, cx| {
                                s.model.pins[scene] = value;
                                s.model.route = Some(scene);
                                cx.notify();
                            });
                        },
                    ));
                }
                menu
            })
            .on_open_change(cx.listener(Self::menu_changed));
            right = right.child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        button(("demo-route", scene), format!("{name} · {owner}"), cx)
                            .when(provider.is_some(), |b| {
                                b.pad_target(&self.controls, &self.controls.routes[scene])
                            })
                            .flex_1()
                            .min_w_0()
                            .h(px(48.))
                            .disabled(provider.is_none())
                            .toggled(m.route == Some(scene))
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .gap(px(10.))
                                    .when_some(provider, |d, p| {
                                        d.child(
                                            div()
                                                .relative()
                                                .overflow_hidden()
                                                .rounded(px(5.))
                                                .flex_none()
                                                .w(px(72.))
                                                .h(px(40.5))
                                                .child(self.thumbnail(
                                                    Key { owner: p, scene },
                                                    72.,
                                                    40.5,
                                                )),
                                        )
                                    })
                                    .child(
                                        v_flex()
                                            .min_w_0()
                                            .items_start()
                                            .child(
                                                div()
                                                    .font_semibold()
                                                    .text_color(rgb(if m.route == Some(scene) {
                                                        CYAN
                                                    } else {
                                                        INK
                                                    }))
                                                    .child(name),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.))
                                                    .text_color(rgb(SOFT))
                                                    .child(reason.to_owned()),
                                            ),
                                    ),
                            )
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.model.route = Some(scene);
                                s.open(Source::Global(Some(scene)), Section::Immersive, w, cx);
                            })),
                    )
                    .child(routes),
            );
        }
        right = right.child(
            ui::toolbar().child(
                ui::quiet("demo-globals")
                    .when(!m.rows(Source::Global(None)).is_empty(), |b| {
                        b.pad_target(&self.controls, &self.controls.library_controls[4])
                    })
                    .label(self.tr("All global screens", "Todas las globales"))
                    .disabled(m.rows(Source::Global(None)).is_empty())
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.open(Source::Global(None), Section::Immersive, w, cx)
                    })),
            ),
        );
        }
        let body = if l.viewport > 980. {
            h_flex()
                .w_full()
                .flex_none()
                .items_start()
                .gap(px(gap))
                .child(left.w(px((width - gap) * 1.08 / 2.08)))
                .child(right.flex_1())
        } else {
            v_flex()
                .w_full()
                .flex_none()
                .gap(px(16.))
                .child(left.w_full())
                .child(right.w_full())
        };
        v_flex()
            .w(px(width))
            .self_center()
            .flex_none()
            .gap(px(16.))
            .child(
                div()
                    .font_family(DISPLAY)
                    .font_semibold()
                    .text_size(px(28.))
                    .child(self.tr("Global artwork", "Ilustraciones globales")),
            )
            .child(format!(
                "{} · {count} {} · {hidden} {}",
                if m.installed {
                    "Wuthering Waves"
                } else {
                    self.tr("Synthetic preview", "Vista sintética")
                },
                if count == 1 {
                    self.tr("collection", "colección")
                } else {
                    self.tr("collections", "colecciones")
                },
                if hidden == 1 {
                    self.tr("hidden", "oculta")
                } else {
                    self.tr("hidden", "ocultas")
                }
            ))
            .child(body)
    }
}
