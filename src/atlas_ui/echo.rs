use super::*;
use std::io::Cursor;
use studio_ui::{GOLD, MUTED, SKY};
#[derive(Default)]
pub(super) struct EchoView {
    timing: std::rc::Rc<std::cell::Cell<Option<std::time::Instant>>>,
    last_prepaint_ms: std::rc::Rc<std::cell::Cell<Option<f64>>>,
    pub(super) thumbs: Vec<Arc<Image>>,
    variant_images: Vec<Result<Arc<Image>, String>>,
    variant_start: usize,
    pub(super) compare: bool,
    pub(super) drag: Option<(Point<Pixels>, u8, u8)>,
    guides: [bool; 10],
    pub(super) selector: bool,
}
pub(super) fn thumbnails(root: &Path) -> io::Result<Vec<Arc<Image>>> {
    ALL.into_iter()
        .map(|s| {
            // Navigation uses bundled destination covers, never another screen's private import.
            let p = Selection::factory(s);
            thumbnail(root, s, &p, 96, 68)
        })
        .collect()
}
fn thumbnail(root: &Path, s: Surface, p: &Selection, w: u32, h: u32) -> io::Result<Arc<Image>> {
    let pixels = atlas::source(root, s, p)?;
    let thumb = image::DynamicImage::ImageRgba8(pixels).thumbnail(w, h);
    let mut b = Cursor::new(Vec::new());
    thumb
        .write_to(&mut b, image::ImageFormat::Png)
        .map_err(io::Error::other)?;
    Ok(Arc::new(Image::from_bytes(
        ImageFormat::Png,
        b.into_inner(),
    )))
}
const PAGE_SIZE: usize = 6;
fn offset(start: u8, delta: f32, range: f32) -> u8 {
    if range.abs() < 1. {
        return start;
    }
    (start as f32 + delta * 100. / range)
        .round()
        .clamp(0., 100.) as u8
}
impl Editor {
    fn show_variants(&mut self, surface: Surface, start: usize, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let page = self.atlas.pages[slot(surface)].as_ref().unwrap();
        let choices: Vec<_> = page
            .variants
            .iter()
            .skip(start)
            .take(PAGE_SIZE)
            .cloned()
            .collect();
        let root = self.project_root.clone();
        self.busy = true;
        self.atlas.message =
            azazel_canvas::i18n::text("Loading previews…", "Cargando vistas previas…").into();
        let task = cx.background_executor().spawn(async move {
            choices
                .iter()
                .map(|v| {
                    thumbnail(&root, surface, v, 300, 168)
                        .map_err(|err| format!("{}: {err}", v.title))
                })
                .collect::<Vec<_>>()
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let images = task.await;
            let _ = this.update(cx, |e, cx| {
                e.busy = false;
                e.atlas.message = images
                    .iter()
                    .filter_map(|r| r.as_ref().err().cloned())
                    .collect::<Vec<_>>()
                    .join(" ");
                e.atlas.echo.variant_images = images;
                e.atlas.echo.variant_start = start;
                e.atlas.library_open = true;
                cx.notify();
            });
        })
        .detach();
    }
    fn atlas_effect_change(
        &mut self,
        surface: Surface,
        change: impl FnOnce(&mut Selection),
        cx: &mut Context<Self>,
    ) {
        if self.busy || self.atlas.echo.compare {
            return;
        }
        let page = self.atlas.pages[slot(surface)].as_mut().unwrap();
        let mut next = page.draft.clone();
        change(&mut next);
        if next.legacy_painted_forte() != page.draft.legacy_painted_forte() {
            self.atlas_preview_edit(surface, next, None, cx);
        } else {
            page.draft = next;
            self.atlas.message.clear();
            cx.notify();
        }
    }
    fn echo_change(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        if self.busy || self.atlas.echo.compare {
            return;
        }
        let Some(s) = self.atlas.active else {
            return;
        };
        let p = self.atlas.pages[slot(s)].as_mut().unwrap();
        let old = p.draft.settings.clone();
        change(&mut p.draft.settings);
        if old != p.draft.settings {
            self.atlas.echo.timing.set(Some(std::time::Instant::now()));
            self.atlas.message.clear();
            cx.notify();
        }
    }
    fn echo_rail(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let mut list = div()
            .flex()
            .when(compact, |d| d.flex_wrap())
            .when(!compact, |d| d.flex_col())
            .gap_1();
        for s in ALL.into_iter().chain([
            Surface::Overview,
            Surface::WeaponPanel,
            Surface::Chain,
            Surface::Store,
            Surface::Podcast,
        ]) {
            let active = self.atlas.active == Some(s);
            let thumb = if active {
                self.atlas.pages[slot(s)].as_ref().map(|p| p.image.clone())
            } else {
                self.atlas.echo.thumbs.get(slot(s)).cloned()
            };
            let button = Button::new(s.id())
                .ghost()
                .selected(active)
                .h(px(56.))
                .w(px(if compact { 166. } else { 208. }))
                .accessibility_label(azazel_canvas::ui_format!(
                    "Destination: {}",
                    "Destino: {}",
                    self.local_label(s.name())
                ))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap_2()
                        .when_some(thumb, |d, im| {
                            d.child(
                                img(im)
                                    .w(px(if compact { 32. } else { 54. }))
                                    .h(px(38.))
                                    .object_fit(ObjectFit::Cover)
                                    .rounded_sm(),
                            )
                        })
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(if active { SKY } else { studio_ui::INK }))
                                .child(self.local_label(s.name())),
                        ),
                )
                .disabled(self.busy)
                .on_click(cx.listener(move |e, _, _, cx| {
                    e.atlas.echo.selector = false;
                    e.atlas.echo.drag = None;
                    e.atlas.echo.compare = false;
                    e.atlas_select(s, cx);
                }));
            list = list.child(
                div()
                    .rounded_md()
                    .bg(rgb(if active {
                        studio_ui::SELECTED
                    } else {
                        studio_ui::PANEL
                    }))
                    .when(active, |d| d.border_l_2().border_color(rgb(SKY)))
                    .child(button),
            );
        }
        list.into_any_element()
    }
    pub(super) fn artwork_screen(
        &self,
        surface: Surface,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.atlas.pages[slot(surface)].as_ref().unwrap();
        let forte = surface == Surface::Forte;
        let guide = self.atlas.echo.guides[slot(surface)];
        let parent = destination_parent(surface);
        let (sw, sh) = surface.size();
        let (sw, sh) = (sw as f32, sh as f32);
        let wide = w.viewport_size().width >= px(900.);
        let vw = f32::from(w.viewport_size().width);
        let vh = studio_ui::content_height(w);
        let pad = studio_ui::GUTTER;
        let stage_w = (vw - 2. * pad - if wide { 262. } else { 24. }).max(160.);
        let h = (stage_w * sh / sw).min(
            (vh - if self.atlas.adjust {
                380.
            } else if wide {
                302.
            } else {
                285.
            })
            .clamp(170., 740.),
        );
        let cw = h * sw / sh;
        let saved = self.atlas.echo.compare;
        let draft = self.atlas_draft(surface);
        let dirty =
            p.saved != draft || (surface.shared() && self.atlas.layout != self.atlas.saved_layout);
        let (choice, im, dims) = if saved {
            (&p.saved, p.saved_image.clone(), p.saved_dims)
        } else {
            (&draft, p.image.clone(), p.source.dimensions())
        };
        let (_, _, rw, rh) = atlas::placement(surface, &choice.settings, dims);
        let scale = cw / sw;
        let xrange = (choice.settings.area.map_or(sw, |a| a.w as f32) - rw as f32) * scale;
        let yrange = (choice.settings.area.map_or(sh, |a| a.h as f32) - rh as f32) * scale;
        let timing = self.atlas.echo.timing.clone();
        let last = self.atlas.echo.last_prepaint_ms.clone();
        let mut art = div()
            .id("echo-framing-canvas")
            .role(gpui::accesskit::Role::Group)
            .aria_label(azazel_canvas::i18n::text(
                "Artwork framing canvas",
                "Lienzo de encuadre",
            ))
            .on_prepaint(move |_, _, _| {
                if let Some(start) = timing.take() {
                    last.set(Some(start.elapsed().as_secs_f64() * 1000.));
                }
            })
            .relative()
            .flex_none()
            .w(px(cw))
            .h(px(h))
            .overflow_hidden()
            .bg(rgb(studio_ui::ARTBOARD))
            .track_focus(&self.echo_focus)
            .tab_stop(true)
            .focus_visible(|s| s.border_2().border_color(rgb(SKY)))
            .when(!saved, |d| d.cursor_crosshair())
            .child(area_ui::layer(surface, &choice.settings, im, dims, scale))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |e, event: &MouseDownEvent, w, cx| {
                    e.echo_focus.focus(w, cx);
                    if !e.busy && !e.atlas.echo.compare {
                        let s = &e.atlas.pages[slot(surface)]
                            .as_ref()
                            .unwrap()
                            .draft
                            .settings;
                        e.atlas.echo.drag = Some((event.position, s.x, s.y));
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |e, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    e.atlas.echo.drag = None;
                    return;
                }
                if let Some((origin, x, y)) = e.atlas.echo.drag {
                    e.echo_change(
                        |s| {
                            s.x = offset(x, f32::from(event.position.x - origin.x), xrange);
                            s.y = offset(y, f32::from(event.position.y - origin.y), yrange)
                        },
                        cx,
                    );
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|e, _, _, _| e.atlas.echo.drag = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|e, _, _, _| e.atlas.echo.drag = None),
            )
            .on_key_down(cx.listener(move |e, event: &KeyDownEvent, _, cx| {
                let delta = if event.keystroke.modifiers.shift {
                    5
                } else {
                    1
                };
                let key = event.keystroke.key.as_str();
                if !matches!(key, "left" | "right" | "up" | "down") {
                    return;
                }
                e.echo_change(
                    |s| match key {
                        "left" | "right" if xrange.abs() >= 1. => {
                            let d = if (key == "right") == (xrange > 0.) {
                                delta
                            } else {
                                -delta
                            };
                            s.x = (s.x as i16 + d).clamp(0, 100) as u8;
                        }
                        "up" | "down" if yrange.abs() >= 1. => {
                            let d = if (key == "down") == (yrange > 0.) {
                                delta
                            } else {
                                -delta
                            };
                            s.y = (s.y as i16 + d).clamp(0, 100) as u8;
                        }
                        _ => {}
                    },
                    cx,
                );
                cx.stop_propagation();
            }));
        if forte && choice.settings.top_fade > 0 {
            // Over the solid preview matte, this is equivalent to multiplying source alpha.
            art = art.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(h * f32::from(choice.settings.top_fade) / 100.))
                    .bg(gpui::linear_gradient(
                        180.,
                        gpui::linear_color_stop(rgb(studio_ui::ARTBOARD), 0.),
                        gpui::linear_color_stop(rgba(0x30313800), 1.),
                    )),
            );
        }
        if guide && surface == Surface::Weapon {
            for (label, y) in [
                (azazel_canvas::i18n::text("Name", "Nombre"), 200.),
                (azazel_canvas::i18n::text("Level", "Nivel"), 246.),
                (azazel_canvas::i18n::text("Stars", "Estrellas"), 276.),
            ] {
                // Calibration is in the displayed card's coordinate space, not screen pixels.
                let center = h * (y - 121.) / (309. - 121.);
                art = art.child(
                    div()
                        .absolute()
                        .left(px(cw * 0.035))
                        .top(px(center - 11.))
                        .h(px(22.))
                        .w(px((cw * 0.27).clamp(72., 160.)))
                        .pl_2()
                        .bg(rgba(0x19191bd6))
                        .border_l_2()
                        .border_color(rgb(GOLD))
                        .text_color(rgb(studio_ui::GUIDE_INK))
                        .text_sm()
                        .child(label),
                );
            }
        } else if guide && surface == Surface::Supplies {
            art = art.child(
                div()
                    .absolute()
                    .right_0()
                    .top_0()
                    .bottom_0()
                    .w(px(cw / 3.))
                    .bg(rgba(0x19191b9c))
                    .border_l_2()
                    .border_color(rgb(GOLD))
                    .p_2()
                    .text_sm()
                    .text_color(rgb(studio_ui::GUIDE_INK))
                    .child(azazel_canvas::i18n::text(
                        "Description area ≈",
                        "Área de descripción ≈",
                    )),
            );
        } else if guide && forte {
            for left in [true, false] {
                art = art.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .w(px(cw * 0.1))
                        .bg(rgba(0x151515ad))
                        .when(left, |d| d.left_0().border_r_2())
                        .when(!left, |d| d.right_0().border_l_2())
                        .border_color(rgb(GOLD)),
                );
            }
            art = art.child(
                div()
                    .absolute()
                    .top(px(8.))
                    .left(px(cw * 0.1 + 8.))
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .bg(rgba(0x171719e8))
                    .text_color(rgb(studio_ui::GUIDE_INK))
                    .text_sm()
                    .child(azazel_canvas::i18n::text(
                        "Visible center ≈ 80%",
                        "Centro visible ≈ 80 %",
                    )),
            );
        } else if guide && let Some(a) = choice.settings.area {
            art = art.child(
                div()
                    .absolute()
                    .left(px(a.x as f32 * scale))
                    .top(px(a.y as f32 * scale))
                    .w(px(a.w as f32 * scale))
                    .h(px(a.h as f32 * scale))
                    .border_1()
                    .border_color(rgb(GOLD)),
            );
        } else if guide && (surface == Surface::ForteScreen || surface.standalone()) {
            art = art.child(
                div()
                    .absolute()
                    .inset_0()
                    .border_1()
                    .border_color(rgb(GOLD)),
            );
        } else if guide {
            for f in [1. / 3., 2. / 3.] {
                art = art
                    .child(
                        div()
                            .absolute()
                            .left(px(cw * f))
                            .top_0()
                            .bottom_0()
                            .w(px(1.))
                            .bg(rgba(0xffffff85)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(h * f))
                            .left_0()
                            .right_0()
                            .h(px(1.))
                            .bg(rgba(0xffffff85)),
                    );
            }
            art = art.child(
                div()
                    .absolute()
                    .inset_0()
                    .border_1()
                    .border_color(rgb(GOLD)),
            );
            art = art
                .child(
                    div()
                        .absolute()
                        .left(px(cw * 0.45 - 7.))
                        .top(px(h * 0.30 - 7.))
                        .w(px(14.))
                        .h(px(14.))
                        .rounded_full()
                        .border_2()
                        .border_color(rgb(0xffdf98))
                        .bg(rgba(0x30271dc0)),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(cw * 0.45 + 12.))
                        .top(px(h * 0.30 - 12.))
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(rgba(0x171719e8))
                        .text_color(rgb(studio_ui::GUIDE_INK))
                        .text_sm()
                        .child(azazel_canvas::i18n::text(
                            "Face reference ≈",
                            "Referencia del rostro ≈",
                        )),
                );
        }
        let missing = matches!(
            surface,
            Surface::Overview
                | Surface::WeaponPanel
                | Surface::Chain
                | Surface::Store
                | Surface::Podcast
        ) && choice.source.is_none();
        let primary = studio_ui::accent(
            "echo-export",
            if missing {
                self.tr("Choose artwork first", "Primero elige una obra")
            } else if saved {
                self.tr("Viewing saved", "Versión guardada")
            } else if self.busy {
                self.tr("Preparing…", "Preparando…")
            } else if surface == Surface::Store {
                self.tr("Export ST01.dds…", "Exportar ST01.dds…")
            } else if surface == Surface::Podcast {
                self.tr("Export P31.dds…", "Exportar P31.dds…")
            } else {
                self.tr("Export pack…", "Exportar paquete…")
            },
            cx,
        )
        .track_focus(&self.action_focus)
        .disabled(self.busy || saved || missing)
        .on_click(cx.listener(move |e, _, w, cx| e.atlas_review(Some(surface), w, cx)));
        let header = h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .flex_wrap()
            .gap_2()
            .child(
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(self.home_button(cx))
                    .child(if wide {
                        div()
                            .text_sm()
                            .text_color(rgb(SKY))
                            .child(format!(
                                "{} / {}",
                                self.local_label(parent),
                                self.local_label(surface.name())
                            ))
                            .into_any_element()
                    } else {
                        studio_ui::segment(
                            "echo-destinations",
                            format!(
                                "{} / {} ▾",
                                self.local_label(parent),
                                self.local_label(surface.name())
                            ),
                            self.atlas.echo.selector,
                            cx,
                        )
                        .disabled(self.busy)
                        .on_click(cx.listener(|e, _, _, cx| {
                            e.atlas.echo.selector = !e.atlas.echo.selector;
                            cx.notify();
                        }))
                        .into_any_element()
                    }),
            )
            .child(studio_ui::action_surface(
                primary,
                !saved && !self.busy && !missing,
            ));
        let mut main = v_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(
                h_flex()
                    .items_end()
                    .justify_between()
                    .flex_wrap()
                    .gap_2()
                    .child(studio_ui::heading(
                        if saved {
                            self.tr("Saved version", "Versión guardada")
                        } else if dirty {
                            self.tr("Unsaved draft", "Borrador sin guardar")
                        } else if missing {
                            self.tr("No artwork selected", "Sin obra seleccionada")
                        } else {
                            self.tr("Saved", "Guardado")
                        },
                        if choice.source.is_none() && choice.title == "Choose artwork" {
                            self.tr("Choose artwork", "Elegir una obra").to_owned()
                        } else if choice.source.is_none()
                            && choice.title.ends_with(" study")
                            && self.preferences.spanish
                        {
                            format!("Muestra de {}", self.local_label(surface.name()))
                        } else {
                            choice.title.clone()
                        },
                    ))
                    .child(
                        studio_ui::secondary("echo-change")
                            .label(self.tr("Change image…", "Cambiar imagen…"))
                            .track_focus(&self.open_focus)
                            .disabled(self.busy || saved)
                            .on_click(cx.listener(move |e, _, w, cx| e.atlas_pick(surface, w, cx))),
                    ),
            )
            .child(studio_ui::canvas().child(art))
            .child(
                studio_ui::toolbar()
                    .justify_between()
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_1()
                            .when(surface.shared(), |d| {
                                d.child(
                                    Button::new("open-area")
                                        .outline()
                                        .label(if self.atlas.layout.individual {
                                            azazel_canvas::i18n::text(
                                                "Edit tab area",
                                                "Editar área de pestaña",
                                            )
                                        } else {
                                            azazel_canvas::i18n::text(
                                                "Edit shared area",
                                                "Editar área compartida",
                                            )
                                        })
                                        .h(px(studio_ui::ACTION_HEIGHT))
                                        .disabled(saved || self.busy)
                                        .on_click(cx.listener(move |e, _, w, cx| {
                                            let a = e.atlas_draft(surface).settings.area.unwrap();
                                            e.atlas.area =
                                                Some(area_ui::Edit::new(a, e.atlas.layout.clone()));
                                            e.echo_focus.focus(w, cx);
                                            cx.notify()
                                        })),
                                )
                            })
                            .when(dirty, |d| {
                                d.child(
                                    Button::new("echo-compare")
                                        .outline()
                                        .label(if saved {
                                            azazel_canvas::i18n::text(
                                                "Return to draft",
                                                "Volver al borrador",
                                            )
                                        } else {
                                            azazel_canvas::i18n::text(
                                                "View saved version",
                                                "Ver versión guardada",
                                            )
                                        })
                                        .h(px(studio_ui::ACTION_HEIGHT))
                                        .disabled(self.busy || !dirty)
                                        .on_click(cx.listener(|e, _, _, cx| {
                                            e.atlas.echo.drag = None;
                                            e.atlas.echo.compare = !e.atlas.echo.compare;
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                Button::new("echo-guide")
                                    .ghost()
                                    .selected(guide)
                                    .label(format!(
                                        "{} {}",
                                        if guide {
                                            azazel_canvas::i18n::text("Hide", "Ocultar")
                                        } else {
                                            azazel_canvas::i18n::text("Show", "Mostrar")
                                        },
                                        match surface {
                                            Surface::Forte => azazel_canvas::i18n::text(
                                                "crop guide",
                                                "guía de recorte"
                                            ),
                                            Surface::ForteScreen
                                            | Surface::Store
                                            | Surface::Podcast => azazel_canvas::i18n::text(
                                                "frame guide",
                                                "guía de encuadre"
                                            ),
                                            Surface::Weapon => azazel_canvas::i18n::text(
                                                "label guide",
                                                "guía de etiquetas"
                                            ),
                                            Surface::Supplies => azazel_canvas::i18n::text(
                                                "description guide",
                                                "guía de descripción"
                                            ),
                                            Surface::Echo =>
                                                azazel_canvas::i18n::text("guide", "guía"),
                                            Surface::EchoPanel
                                            | Surface::Overview
                                            | Surface::WeaponPanel
                                            | Surface::Chain => azazel_canvas::i18n::text(
                                                "area guide",
                                                "guía del área"
                                            ),
                                        }
                                    ))
                                    .h(px(studio_ui::ACTION_HEIGHT))
                                    .on_click(cx.listener(move |e, _, _, cx| {
                                        e.atlas.echo.guides[slot(surface)] = !guide;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                studio_ui::segment(
                                    "echo-settings",
                                    if self.atlas.adjust {
                                        azazel_canvas::i18n::text(
                                            "Hide settings",
                                            "Ocultar ajustes",
                                        )
                                    } else {
                                        azazel_canvas::i18n::text("Settings", "Ajustes")
                                    },
                                    self.atlas.adjust,
                                    cx,
                                )
                                .disabled(self.busy || saved)
                                .on_click(cx.listener(
                                    |e, _, _, cx| {
                                        e.atlas.adjust = !e.atlas.adjust;
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(
                                studio_ui::quiet("echo-minus")
                                    .label("−")
                                    .accessibility_label(azazel_canvas::i18n::text(
                                        "Zoom out", "Alejar",
                                    ))
                                    .w(px(studio_ui::ACTION_HEIGHT))
                                    .disabled(saved || self.busy || choice.settings.zoom == 100)
                                    .on_click(cx.listener(|e, _, _, cx| {
                                        e.echo_change(
                                            |s| s.zoom = s.zoom.saturating_sub(5).max(100),
                                            cx,
                                        )
                                    })),
                            )
                            .child(div().text_sm().child(format!("{}%", choice.settings.zoom)))
                            .child(
                                studio_ui::quiet("echo-plus")
                                    .label("+")
                                    .accessibility_label(azazel_canvas::i18n::text(
                                        "Zoom in", "Acercar",
                                    ))
                                    .w(px(studio_ui::ACTION_HEIGHT))
                                    .disabled(saved || self.busy || choice.settings.zoom == 200)
                                    .on_click(cx.listener(|e, _, _, cx| {
                                        e.echo_change(|s| s.zoom = (s.zoom + 5).min(200), cx)
                                    })),
                            ),
                    ),
            )
            .when(dirty, |d| {
                d.child(
                    h_flex().flex_wrap().gap_2().child(
                        studio_ui::secondary("echo-save")
                            .label(self.tr("Save draft", "Guardar borrador"))
                            .disabled(self.busy || saved || !dirty)
                            .on_click(cx.listener(move |e, _, _, cx| {
                                let effective = e.atlas_draft(surface);
                                let p = e.atlas.pages[slot(surface)].as_mut().unwrap();
                                match atlas::save_with_layout(
                                    &e.project_root,
                                    surface,
                                    &p.saved,
                                    &effective,
                                    &e.atlas.saved_layout,
                                    &e.atlas.layout,
                                ) {
                                    Ok(()) => {
                                        p.saved = effective;
                                        p.saved_image = p.image.clone();
                                        p.saved_dims = p.source.dimensions();
                                        e.shared_saved(surface);
                                        e.atlas.message = azazel_canvas::ui_format!(
                                            "{} saved.",
                                            "{} guardado.",
                                            e.local_label(surface.name())
                                        );
                                    }
                                    Err(err) => {
                                        e.atlas.message = azazel_canvas::ui_format!(
                                            "Cannot save: {err}",
                                            "No se pudo guardar: {err}"
                                        )
                                    }
                                };
                                cx.notify();
                            })),
                    ),
                )
            });
        if self.available_collection(surface) {
            main = main.child(
                h_flex().child(
                    studio_ui::quiet("installed-variants")
                        .label(self.tr("Variants in installed packs…", "Variantes instaladas…"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|e, _, _, cx| e.show_collections(cx))),
                ),
            );
        }
        if !saved && !p.variants.is_empty() {
            main = main.child(
                h_flex().child(
                    studio_ui::segment(
                        "art-variants",
                        if self.atlas.library_open {
                            self.tr("Hide variants", "Ocultar variantes").to_owned()
                        } else {
                            format!(
                                "{} ({})",
                                self.tr("Choose variant", "Elegir variante"),
                                p.variants.len()
                            )
                        },
                        self.atlas.library_open,
                        cx,
                    )
                    .disabled(self.busy)
                    .on_click(cx.listener(move |e, _, _, cx| {
                        if e.atlas.library_open {
                            e.atlas.library_open = false;
                            cx.notify();
                        } else {
                            let page = e.atlas.pages[slot(surface)].as_ref().unwrap();
                            let index = page
                                .variants
                                .iter()
                                .position(|v| v.source == page.draft.source)
                                .unwrap_or(0);
                            e.show_variants(surface, index / PAGE_SIZE * PAGE_SIZE, cx);
                        }
                    })),
                ),
            );
            if self.atlas.library_open {
                let mut list = h_flex().flex_wrap().gap_2();
                let start = self.atlas.echo.variant_start;
                let cols = ((stage_w + 8.) / 168.).floor().clamp(2., 6.);
                let width = ((stage_w - (cols - 1.) * 8.) / cols).floor().min(240.);
                for (i, image) in self.atlas.echo.variant_images.iter().enumerate() {
                    let Some(v) = p.variants.get(start + i) else {
                        continue;
                    };
                    let active = choice.source == v.source;
                    let mut next = v.clone();
                    next.settings.area = p.saved.settings.area;
                    next.settings.zoom = choice.settings.zoom;
                    next.settings.x = choice.settings.x;
                    next.settings.y = choice.settings.y;
                    let picture = match image {
                        Ok(im) => img(im.clone())
                            .w_full()
                            .h(px(92.))
                            .object_fit(ObjectFit::Contain)
                            .into_any_element(),
                        Err(_) => div()
                            .h(px(92.))
                            .child(self.tr("Preview unavailable", "Vista no disponible"))
                            .into_any_element(),
                    };
                    list = list.child(
                        studio_ui::thumbnail(
                            ("variant", start + i),
                            size(px(width), px(132.)),
                            active,
                            azazel_canvas::ui_format!(
                                "Variant {}: {}",
                                "Variante {}: {}",
                                start + i + 1,
                                v.title
                            ),
                            studio_ui::selection(active, studio_ui::MAT)
                                .w_full()
                                .h_full()
                                .child(picture)
                                .child(div().px_2().text_sm().truncate().child(format!(
                                    "{}{}",
                                    if active { "✓ " } else { "" },
                                    v.title
                                ))),
                        )
                        .disabled(self.busy || image.is_err())
                        .on_click(cx.listener(move |e, _, _, cx| {
                            if !active {
                                e.atlas_preview_edit(surface, next.clone(), None, cx);
                            }
                        })),
                    );
                }
                main = main.child(list);
                if p.variants.len() > PAGE_SIZE {
                    main = main.child(
                        studio_ui::toolbar()
                            .child(
                                studio_ui::quiet("variants-prev")
                                    .label(self.tr("Previous", "Anterior"))
                                    .disabled(self.busy || start == 0)
                                    .on_click(cx.listener(move |e, _, _, cx| {
                                        e.show_variants(
                                            surface,
                                            start.saturating_sub(PAGE_SIZE),
                                            cx,
                                        )
                                    })),
                            )
                            .child(format!(
                                "{}–{} of {}",
                                start + 1,
                                (start + PAGE_SIZE).min(p.variants.len()),
                                p.variants.len()
                            ))
                            .child(
                                studio_ui::quiet("variants-next")
                                    .label(self.tr("Next", "Siguiente"))
                                    .disabled(self.busy || start + PAGE_SIZE >= p.variants.len())
                                    .on_click(cx.listener(move |e, _, _, cx| {
                                        e.show_variants(surface, start + PAGE_SIZE, cx)
                                    })),
                            ),
                    );
                }
            }
        }
        if self.atlas.adjust && !saved {
            main = main.child(
                studio_ui::toolbar()
                    .child(div().child(azazel_canvas::ui_format!(
                        "Opacity  {}%",
                        "Opacidad  {} %",
                        choice.settings.opacity
                    )))
                    .child(
                        studio_ui::secondary("echo-opacity-minus")
                            .label("−")
                            .accessibility_label(azazel_canvas::i18n::text(
                                "Decrease opacity",
                                "Reducir opacidad",
                            ))
                            .w(px(studio_ui::ACTION_HEIGHT))
                            .disabled(self.busy || choice.settings.opacity == 0)
                            .on_click(cx.listener(|e, _, _, cx| {
                                e.echo_change(|s| s.opacity = s.opacity.saturating_sub(5), cx)
                            })),
                    )
                    .child(
                        studio_ui::secondary("echo-opacity-plus")
                            .label("+")
                            .accessibility_label(azazel_canvas::i18n::text(
                                "Increase opacity",
                                "Aumentar opacidad",
                            ))
                            .w(px(studio_ui::ACTION_HEIGHT))
                            .disabled(self.busy || choice.settings.opacity == 100)
                            .on_click(cx.listener(|e, _, _, cx| {
                                e.echo_change(|s| s.opacity = (s.opacity + 5).min(100), cx)
                            })),
                    )
                    .when(forte, |d| {
                        let height = if choice.legacy_painted_forte() {
                            18
                        } else {
                            choice.settings.top_fade
                        };
                        let mut row =
                            h_flex()
                                .flex_wrap()
                                .gap_1()
                                .items_center()
                                .child(div().child(if choice.legacy_painted_forte() {
                                    azazel_canvas::i18n::text(
                                        "Top fade · original study",
                                        "Degradado superior · muestra original",
                                    )
                                    .into()
                                } else if height == 0 {
                                    azazel_canvas::i18n::text(
                                        "Top fade · off",
                                        "Degradado superior · desactivado",
                                    )
                                    .into()
                                } else {
                                    azazel_canvas::ui_format!(
                                        "Top fade  {height}%",
                                        "Degradado superior  {height} %"
                                    )
                                }));
                        for (id, label, name, value) in [
                            (
                                "fade-less",
                                "−",
                                azazel_canvas::i18n::text(
                                    "Decrease top fade height",
                                    "Reducir altura del degradado",
                                ),
                                height.saturating_sub(2),
                            ),
                            (
                                "fade-more",
                                "+",
                                azazel_canvas::i18n::text(
                                    "Increase top fade height",
                                    "Aumentar altura del degradado",
                                ),
                                (height + 2).min(100),
                            ),
                            (
                                "fade-toggle",
                                if height > 0 {
                                    azazel_canvas::i18n::text("Off", "Desactivar")
                                } else {
                                    azazel_canvas::i18n::text("On", "Activar")
                                },
                                if height > 0 {
                                    azazel_canvas::i18n::text(
                                        "Turn top fade off",
                                        "Desactivar degradado superior",
                                    )
                                } else {
                                    azazel_canvas::i18n::text(
                                        "Turn top fade on",
                                        "Activar degradado superior",
                                    )
                                },
                                if height > 0 {
                                    0
                                } else {
                                    Settings::recommended(surface).top_fade
                                },
                            ),
                        ] {
                            row = row.child(
                                studio_ui::secondary(id)
                                    .label(label)
                                    .accessibility_label(name)
                                    .min_w(px(44.))
                                    .disabled(self.busy || height == value)
                                    .on_click(cx.listener(move |e, _, _, cx| {
                                        e.atlas_effect_change(
                                            surface,
                                            |p| p.set_top_fade(value),
                                            cx,
                                        )
                                    })),
                            );
                        }
                        d.child(row)
                    })
                    .child(
                        studio_ui::quiet("echo-reset")
                            .label(azazel_canvas::i18n::text(
                                "Restore recommended settings",
                                "Restablecer ajustes recomendados",
                            ))
                            .disabled(
                                self.busy
                                    || choice.settings
                                        == Settings {
                                            area: choice.settings.area,
                                            ..Settings::recommended(surface)
                                        },
                            )
                            .on_click(cx.listener(move |e, _, _, cx| {
                                e.atlas_effect_change(surface, |p| p.restore(surface), cx)
                            })),
                    )
                    .when(
                        matches!(surface, Surface::Weapon | Surface::Supplies)
                            && p.draft.source.is_some(),
                        |d| {
                            d.child(
                                studio_ui::quiet("factory-study")
                                    .label(azazel_canvas::i18n::text(
                                        "Use original study",
                                        "Usar muestra original",
                                    ))
                                    .disabled(self.busy)
                                    .on_click(cx.listener(move |e, _, _, cx| {
                                        e.atlas_preview_edit(
                                            surface,
                                            Selection::factory(surface),
                                            None,
                                            cx,
                                        )
                                    })),
                            )
                        },
                    ),
            );
        }
        main = main.child(
            div()
                .text_sm()
                .text_color(rgb(MUTED))
                .child(if surface==Surface::Podcast{azazel_canvas::i18n::text("Pioneer Podcast and Podcast Tasks share this full 16:9 frame. P31.dds excludes the guide and does not affect Battle Supplies.", "Pioneer Podcast y sus tareas comparten este encuadre 16:9. P31.dds no incluye la guía ni afecta a Battle Supplies.")}
                else if surface==Surface::Store{azazel_canvas::i18n::text("Choose a 16:9 PNG. Only the DDS export compresses the artwork between two 192 px margins. The frame guide stays in the editor.", "Elige un PNG 16:9. Solo el DDS comprime la obra entre márgenes de 192 px. La guía queda en el editor.")}
                else if guide && surface==Surface::Weapon{azazel_canvas::i18n::text("Approximate left-aligned text positions on the 644 × 392 card. Guide not exported.", "Posiciones aproximadas del texto en la tarjeta de 644 × 392. La guía no se exporta.")}
                else if guide && surface==Surface::Supplies{azazel_canvas::i18n::text("Approximate description area in the 16:9 view. The export applies its horizontal compensation once; the guide is not exported.", "Área aproximada de descripción en 16:9. La exportación aplica una sola compensación horizontal y omite la guía.")}
                else if guide && forte {
                    azazel_canvas::i18n::text("At 16:9 the game crops roughly 10% from each side. The full 3024 × 912 texture is exported without the guide.", "En 16:9 el juego recorta cerca del 10 % de cada lado. Se exporta la textura completa de 3024 × 912 sin la guía.")
                }else if surface.shared() {azazel_canvas::i18n::text("Drag the image or use arrows to adjust its crop without moving the panel.", "Arrastra la imagen o usa las flechas para encuadrarla sin mover el panel.")}else if guide && surface==Surface::ForteScreen {azazel_canvas::i18n::text("Full 1920 × 1080 frame. The guide is not exported.", "Encuadre completo de 1920 × 1080. La guía no se exporta.")}else if guide {
                    azazel_canvas::i18n::text("Approximate original face: 45% across, 30% down. Transparency reveals Shorekeeper. Guide not exported.", "Rostro original: 45 % del ancho y 30 % de la altura. La transparencia deja ver a Shorekeeper. La guía no se exporta.")
                } else if choice.settings.zoom == 100 {
                    azazel_canvas::i18n::text("Zoom in to reframe. Drag the artwork or focus it and use the arrow keys.", "Amplía para encuadrar. Arrastra la obra o selecciónala y usa las flechas.")
                } else {
                    azazel_canvas::i18n::text("Drag to reframe · Arrow keys for fine movement · Shift for larger steps.", "Arrastra para encuadrar · Flechas para ajustes finos · Mayús para pasos mayores.")
                }),
        );
        if self.atlas.adjust
            && self.echo_timing
            && let Some(ms) = self.atlas.echo.last_prepaint_ms.get()
        {
            main = main.child(div().text_sm().child(azazel_canvas::ui_format!(
                "Last edit to canvas prepaint: {ms:.2} ms",
                "Último ajuste del lienzo: {ms:.2} ms"
            )));
        }
        if !self.atlas.message.is_empty() {
            main = main.child(studio_ui::notice(&self.atlas.message));
        }
        if let Some(path) = self.atlas.output.clone() {
            main = main.child(
                studio_ui::quiet("echo-last")
                    .label(azazel_canvas::i18n::text(
                        "Open last export folder",
                        "Abrir última exportación",
                    ))
                    .on_click(cx.listener(move |e, _, _, cx| {
                        let res = std::env::var_os("SystemRoot")
                            .map(PathBuf::from)
                            .filter(|_| path.is_dir())
                            .ok_or_else(|| {
                                io::Error::other(azazel_canvas::i18n::text(
                                    "Export folder is unavailable",
                                    "Carpeta de exportación no disponible",
                                ))
                            })
                            .and_then(|win| {
                                std::process::Command::new(win.join("explorer.exe"))
                                    .arg(&path)
                                    .spawn()
                                    .map(|_| ())
                            });
                        if let Err(err) = res {
                            e.atlas.message = err.to_string();
                            cx.notify();
                        }
                    })),
            );
        }
        let mut layout = studio_ui::page().id("echo-editor").child(header);
        if !wide && self.atlas.echo.selector {
            layout = layout.child(self.echo_rail(true, cx));
        }
        let mut content = div().flex().flex_none().gap_4().child(main);
        if wide {
            content = content.child(
                v_flex()
                    .w(px(218.))
                    .flex_none()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(MUTED))
                            .child(self.tr("Destinations", "Destinos")),
                    )
                    .child(self.echo_rail(false, cx)),
            );
        }
        layout.child(content).into_any_element()
    }
}
