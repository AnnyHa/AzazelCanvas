use super::*;
use atlas::Area;
use azazel_canvas::plate;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
type PlateCache = Option<((i32, i32, u32, u32), Arc<RenderImage>)>;

#[derive(Clone, Copy)]
struct Gesture {
    start: (i32, i32),
    original: Area,
    side: Option<(i8, i8)>,
}
pub(super) struct Edit {
    layout: atlas::PanelLayout,
    plate: bool,
    plate_cache: RefCell<PlateCache>,
    plate_status: String,
    area: Area,
    draw: bool,
    guide: bool,
    details: bool,
    gesture: Option<Gesture>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}
impl Edit {
    pub(super) fn new(area: Area, layout: atlas::PanelLayout) -> Self {
        Self {
            layout,
            plate: false,
            plate_cache: Default::default(),
            plate_status: String::new(),
            area,
            draw: false,
            guide: true,
            details: false,
            gesture: None,
            bounds: Default::default(),
        }
    }
    fn point(&self, pos: Point<Pixels>) -> (i32, i32) {
        let b = self.bounds.get();
        let delta = pos - b.origin;
        (
            (f32::from(delta.x) * 1920. / f32::from(b.size.width).max(1.)).round() as i32,
            (f32::from(delta.y) * 1080. / f32::from(b.size.height).max(1.)).round() as i32,
        )
    }
    fn update(&mut self, pos: Point<Pixels>) {
        let Some(g) = self.gesture else { return };
        let p = self.point(pos);
        let (dx, dy) = (p.0 - g.start.0, p.1 - g.start.1);
        self.area = match g.side {
            Some((0, 0)) => g.original.translate(dx, dy),
            Some(side) => g.original.edges(side, dx, dy),
            None => Area::between(g.start, p),
        };
    }
}
pub(super) fn layer(
    surface: Surface,
    settings: &Settings,
    im: Arc<Image>,
    dims: (u32, u32),
    scale: f32,
) -> Div {
    let (w, h) = surface.size();
    let a = settings.area.unwrap_or(Area {
        x: 0,
        y: 0,
        w: w as i32,
        h: h as i32,
    });
    let (x, y, rw, rh) = atlas::placement(surface, settings, dims);
    div()
        .absolute()
        .left(px(a.x as f32 * scale))
        .top(px(a.y as f32 * scale))
        .w(px(a.w as f32 * scale))
        .h(px(a.h as f32 * scale))
        .overflow_hidden()
        .child(
            img(im)
                .absolute()
                .left(px((x as f32 - a.x as f32) * scale))
                .top(px((y as f32 - a.y as f32) * scale))
                .w(px(rw as f32 * scale))
                .h(px(rh as f32 * scale))
                .object_fit(ObjectFit::Fill)
                .opacity(settings.opacity as f32 / 100.),
        )
}
impl Editor {
    pub(super) fn edit_area_screen(
        &self,
        s: Surface,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let edit = self.atlas.area.as_ref().unwrap();
        let a = edit.area;
        let page = self.atlas.pages[slot(s)].as_ref().unwrap();
        let mut settings = page.draft.settings.clone();
        settings.area = Some(a);
        let scale = ((f32::from(w.viewport_size().width) - 60.) / 1920.)
            .min(((studio_ui::content_height(w) - 310.) / 1080.).clamp(0.12, 1.));
        let bounds = edit.bounds.clone();
        let reference = match s {
            Surface::Overview => plate::Reference::Overview,
            Surface::WeaponPanel => plate::Reference::Weapon,
            Surface::Chain => plate::Reference::Chain,
            _ => plate::Reference::Echo,
        };
        let handle_color = reference.accent();
        let mut art = div()
            .id("area-canvas")
            .relative()
            .flex_none()
            .overflow_hidden()
            .w(px(1920. * scale))
            .h(px(1080. * scale))
            .bg(rgb(studio_ui::ARTBOARD))
            .track_focus(&self.echo_focus)
            .tab_stop(true)
            .role(gpui::accesskit::Role::Group)
            .aria_label(azazel_canvas::i18n::text(
                "Edit artwork area",
                "Editar área de la obra",
            ))
            .cursor_crosshair()
            .focus_visible(|d| d.border_2().border_color(rgb(studio_ui::SKY)))
            .on_prepaint(move |b, _, _| bounds.set(b))
            .when(!edit.plate, |d| {
                d.child(layer(
                    s,
                    &settings,
                    page.image.clone(),
                    page.source.dimensions(),
                    scale,
                ))
            })
            .when(edit.plate, |d| {
                let out = (
                    (a.w as f32 * scale * 2.).ceil().clamp(1., a.w as f32) as u32,
                    (a.h as f32 * scale * 2.).ceil().clamp(1., a.h as f32) as u32,
                );
                let key = (a.w, a.h, out.0, out.1);
                let mut cache = edit.plate_cache.borrow_mut();
                if cache.as_ref().is_none_or(|(k, _)| *k != key) {
                    let mut pixels = reference.panel(a, out).expect("validated edit area");
                    for p in pixels.pixels_mut() {
                        p.0.swap(0, 2);
                    }
                    *cache = Some((key, Arc::new(RenderImage::new([image::Frame::new(pixels)]))));
                }
                d.child(
                    img(cache.as_ref().unwrap().1.clone())
                        .absolute()
                        .left(px(a.x as f32 * scale))
                        .top(px(a.y as f32 * scale))
                        .w(px(a.w as f32 * scale))
                        .h(px(a.h as f32 * scale))
                        .object_fit(ObjectFit::Fill),
                )
            })
            .when(
                s == Surface::EchoPanel && edit.guide && !edit.plate,
                |mut d| {
                    // Schematic landmarks in screen space, independent of the selected artwork.
                    for (x, y, label) in [
                        (
                            180.,
                            145.,
                            azazel_canvas::i18n::text("Stats", "Estadísticas"),
                        ),
                        (
                            180.,
                            420.,
                            azazel_canvas::i18n::text("Echo Skill", "Habilidad de Echo"),
                        ),
                        (
                            180.,
                            700.,
                            azazel_canvas::i18n::text("Sonata Effect", "Efecto de sonata"),
                        ),
                        (1670., 330., "◇"),
                        (1670., 495., "◇"),
                        (1670., 660., "◇"),
                    ] {
                        d = d.child(
                            div()
                                .absolute()
                                .left(px(x * scale))
                                .top(px(y * scale))
                                .px_1()
                                .rounded_sm()
                                .bg(rgba(0x202830ad))
                                .text_color(rgb(0xc5d4db))
                                .text_size(px((27. * scale).clamp(10., 14.)))
                                .child(label),
                        );
                    }
                    for (center, width, label) in [
                        (279., 164., azazel_canvas::i18n::text("Switch", "Cambiar")),
                        (475., 164., azazel_canvas::i18n::text("Suggest", "Sugerir")),
                        (610., 54., "↓"),
                    ] {
                        d = d.child(
                            div()
                                .absolute()
                                .left(px((center - width / 2.) * scale))
                                .top(px((999. - 32.) * scale))
                                .w(px(width * scale))
                                .h(px(64. * scale))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_sm()
                                .border_1()
                                .border_color(rgba(0xbbd2dc68))
                                .bg(rgba(0x202830bb))
                                .text_color(rgb(0xdce9ee))
                                .text_size(px((27. * scale).clamp(9., 14.)))
                                .child(label),
                        );
                    }
                    for (x, y, ww, hh) in [(950., 220., 145., 155.), (855., 385., 330., 475.)] {
                        d = d.child(
                            div()
                                .absolute()
                                .left(px(x * scale))
                                .top(px(y * scale))
                                .w(px(ww * scale))
                                .h(px(hh * scale))
                                .rounded_full()
                                .border_1()
                                .border_color(rgba(0xa6c0cd65))
                                .bg(rgba(0x9caeb513)),
                        );
                    }
                    d
                },
            )
            .child(
                div()
                    .absolute()
                    .left(px(a.x as f32 * scale))
                    .top(px(a.y as f32 * scale))
                    .w(px(a.w as f32 * scale))
                    .h(px(a.h as f32 * scale))
                    .when(!edit.draw, |d| d.cursor(CursorStyle::OpenHand))
                    .border_1()
                    .border_color(rgb(handle_color)),
            );
        for (u, v) in [
            (0., 0.),
            (0.5, 0.),
            (1., 0.),
            (0., 0.5),
            (1., 0.5),
            (0., 1.),
            (0.5, 1.),
            (1., 1.),
        ] {
            art = art.child(
                div()
                    .absolute()
                    .left(px((a.x as f32 + u * a.w as f32) * scale - 10.))
                    .top(px((a.y as f32 + v * a.h as f32) * scale - 10.))
                    .size(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!edit.draw, |d| {
                        d.cursor(if u == 0.5 {
                            CursorStyle::ResizeUpDown
                        } else if v == 0.5 {
                            CursorStyle::ResizeLeftRight
                        } else if u == v {
                            CursorStyle::ResizeUpLeftDownRight
                        } else {
                            CursorStyle::ResizeUpRightDownLeft
                        })
                    })
                    .child(div().size(px(6.)).bg(rgb(handle_color))),
            );
        }
        let art = art
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|e, event: &MouseDownEvent, w, cx| {
                    let ed = e.atlas.area.as_mut().unwrap();
                    let start = ed.point(event.position);
                    let side = if ed.draw {
                        None
                    } else {
                        ed.area.hit(
                            start,
                            (10. * 1920. / f32::from(ed.bounds.get().size.width).max(1.)).ceil()
                                as i32,
                        )
                    };
                    if ed.draw || side.is_some() {
                        ed.gesture = Some(Gesture {
                            start,
                            original: ed.area,
                            side,
                        });
                    }
                    e.echo_focus.focus(w, cx);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|e, event: &MouseMoveEvent, _, cx| {
                let ed = e.atlas.area.as_mut().unwrap();
                if event.pressed_button == Some(MouseButton::Left) && ed.gesture.is_some() {
                    ed.update(event.position);
                    cx.notify()
                } else {
                    ed.gesture = None
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|e, event: &MouseUpEvent, _, cx| {
                    let ed = e.atlas.area.as_mut().unwrap();
                    ed.update(event.position);
                    if ed.gesture.take().is_some() {
                        ed.draw = false
                    };
                    cx.notify()
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|e, event: &MouseUpEvent, _, cx| {
                    let ed = e.atlas.area.as_mut().unwrap();
                    ed.update(event.position);
                    ed.gesture = None;
                    ed.draw = false;
                    cx.notify()
                }),
            )
            .on_key_down(cx.listener(|e, event: &KeyDownEvent, _, cx| {
                let ed = e.atlas.area.as_mut().unwrap();
                let step = if event.keystroke.modifiers.shift {
                    10
                } else {
                    1
                };
                let (dx, dy) = match event.keystroke.key.as_str() {
                    "left" => (-step, 0),
                    "right" => (step, 0),
                    "up" => (0, -step),
                    "down" => (0, step),
                    "escape" => {
                        e.atlas.area = None;
                        cx.notify();
                        return;
                    }
                    _ => return,
                };
                ed.area = if event.keystroke.modifiers.control {
                    ed.area.edges((1, 1), dx, dy)
                } else {
                    ed.area.translate(dx, dy)
                };
                cx.stop_propagation();
                cx.notify()
            }));
        let mut controls = studio_ui::toolbar();
        for (id, label, mode) in [
            (
                "area-draw",
                if edit.draw {
                    azazel_canvas::i18n::text("Cancel drawing", "Cancelar dibujo")
                } else {
                    azazel_canvas::i18n::text("Draw new area", "Dibujar otra área")
                },
                0,
            ),
            (
                "area-full",
                azazel_canvas::i18n::text("Full screen", "Pantalla completa"),
                1,
            ),
            (
                "area-reset",
                if edit.layout.individual {
                    azazel_canvas::i18n::text("Use shared area", "Usar área compartida")
                } else {
                    azazel_canvas::i18n::text(
                        "Reset to recommended",
                        "Restablecer valores recomendados",
                    )
                },
                2,
            ),
            (
                "area-guide",
                if edit.guide {
                    azazel_canvas::i18n::text("Hide Echo guide", "Ocultar guía de Echo")
                } else {
                    azazel_canvas::i18n::text("Show Echo guide", "Mostrar guía de Echo")
                },
                3,
            ),
        ] {
            if mode == 3 && (edit.plate || s != Surface::EchoPanel) {
                continue;
            }
            controls = controls.child(
                studio_ui::segment(
                    id,
                    label,
                    (mode == 0 && edit.draw) || (mode == 3 && edit.guide),
                    cx,
                )
                .on_click(cx.listener(move |e, _, w, cx| {
                    let ed = e.atlas.area.as_mut().unwrap();
                    ed.gesture = None;
                    ed.draw = mode == 0 && !ed.draw;
                    if mode == 1 {
                        ed.area = Area::FULL
                    } else if mode == 2 {
                        ed.layout.reset(s);
                        ed.area = ed.layout.effective(s)
                    } else if mode == 3 {
                        ed.guide = !ed.guide
                    }
                    e.echo_focus.focus(w, cx);
                    cx.notify()
                })),
            );
        }
        controls = controls.child(
            studio_ui::secondary("plate-preview")
                .label(if edit.plate {
                    azazel_canvas::i18n::text("Back to artwork", "Volver a la obra")
                } else {
                    azazel_canvas::i18n::text("Preview test plate", "Ver patrón de prueba")
                })
                .on_click(cx.listener(|e, _, _, cx| {
                    let ed = e.atlas.area.as_mut().unwrap();
                    ed.plate = !ed.plate;
                    ed.plate_status.clear();
                    cx.notify()
                })),
        );
        if edit.plate && s == Surface::EchoPanel {
            controls = controls.child(
                studio_ui::secondary("plate-export")
                    .label(if self.busy {
                        azazel_canvas::i18n::text("Exporting…", "Exportando…")
                    } else {
                        azazel_canvas::i18n::text(
                            "Export test PNG + DDS",
                            "Exportar PNG y DDS de prueba",
                        )
                    })
                    .disabled(self.busy)
                    .on_click(cx.listener(move |e, _, _, cx| {
                        if e.busy {
                            return;
                        }
                        e.busy = true;
                        let data = e.app_data.clone();
                        let task = cx
                            .background_executor()
                            .spawn(async move { plate::export_echo(&data, a) });
                        cx.notify();
                        cx.spawn(async move |this, cx| {
                            let r = task.await;
                            let _ = this.update(cx, |e, cx| {
                                e.busy = false;
                                let msg = match r {
                                    Ok(path) => {
                                        let msg = azazel_canvas::ui_format!(
                                            "Test files exported to {}",
                                            "Archivos de prueba exportados a {}",
                                            path.display()
                                        );
                                        e.atlas.output = Some(path);
                                        msg
                                    }
                                    Err(err) => azazel_canvas::ui_format!(
                                        "Test export failed: {err}",
                                        "No se pudo exportar la prueba: {err}"
                                    ),
                                };
                                if let Some(ed) = e.atlas.area.as_mut() {
                                    ed.plate_status = msg.clone()
                                }
                                e.atlas.message = msg;
                                cx.notify();
                            });
                        })
                        .detach();
                    })),
            );
        }
        let mut fields = studio_ui::toolbar();
        for (i, key, value) in [
            (0, "X", a.x),
            (1, "Y", a.y),
            (2, azazel_canvas::i18n::text("Width", "Ancho"), a.w),
            (3, azazel_canvas::i18n::text("Height", "Alto"), a.h),
        ] {
            let mut field = h_flex()
                .gap_1()
                .items_center()
                .child(div().child(format!("{key} {value}")));
            for (j, delta) in [(0, -1), (1, 1)] {
                field = field.child(
                    Button::new(("area-step", (i * 2 + j) as usize))
                        .ghost()
                        .label(if delta < 0 { "−" } else { "+" })
                        .accessibility_label(format!(
                            "{} {key}",
                            if delta < 0 {
                                azazel_canvas::i18n::text("Decrease", "Reducir")
                            } else {
                                azazel_canvas::i18n::text("Increase", "Aumentar")
                            }
                        ))
                        .h(px(studio_ui::ACTION_HEIGHT))
                        .on_click(cx.listener(move |e, _, _, cx| {
                            let ed = e.atlas.area.as_mut().unwrap();
                            ed.area = match i {
                                0 => ed.area.translate(delta, 0),
                                1 => ed.area.translate(0, delta),
                                2 => ed.area.edges((1, 0), delta, 0),
                                _ => ed.area.edges((0, 1), 0, delta),
                            };
                            cx.notify()
                        })),
                )
            }
            fields = fields.child(field);
        }
        studio_ui::page().id("edit-area")
            .child(h_flex().flex_wrap().justify_between().items_center().child(studio_ui::heading(&format!("Shorekeeper / {} · 1920 × 1080",self.local_label(s.name())),if edit.layout.individual{azazel_canvas::i18n::text("Edit tab area", "Editar área de pestaña")}else{azazel_canvas::i18n::text("Edit shared area", "Editar área compartida")})).child(h_flex().gap_1()
                .child(studio_ui::quiet("area-cancel").label(azazel_canvas::i18n::text("Cancel", "Cancelar")).on_click(cx.listener(|e,_,w,cx|{e.atlas.area=None;e.echo_focus.focus(w,cx);cx.notify()})))
                .child(studio_ui::action_surface(studio_ui::accent("area-confirm",azazel_canvas::i18n::text("Done", "Listo"),cx).on_click(cx.listener(move|e,_,w,cx|{let mut edit=e.atlas.area.take().unwrap();edit.layout.set(s,edit.area);e.atlas.layout=edit.layout;e.echo_focus.focus(w,cx);cx.notify()})),true))))
            .child(h_flex().items_center().flex_wrap().gap_2().child(gpui::component::switch::Switch::new("tab-area-mode")
                .checked(edit.layout.individual).tab_stop(true).label(azazel_canvas::i18n::text("Customize areas per tab", "Personalizar áreas por pestaña")).accessibility_label(azazel_canvas::i18n::text("Customize areas per tab", "Personalizar áreas por pestaña"))
                .on_change(cx.listener(move|e,enabled:&bool,_,cx|{
                    let ed=e.atlas.area.as_mut().unwrap();ed.layout.set(s,ed.area);ed.layout.individual = *enabled;
                    ed.gesture=None;ed.draw=false;ed.area=ed.layout.effective(s);cx.notify();
                }))).child(div().text_sm().child(if edit.layout.individual{azazel_canvas::ui_format!("Editing {} only", "Editando solo {}",self.local_label(s.name()))}else{azazel_canvas::i18n::text("Changes apply to all 4 tabs: Overview, Weapon, Echo and Resonance Chain", "Los cambios afectan a las cuatro pestañas: Resumen, Arma, Echo y Cadena de resonancia").into()})))
            .child(studio_ui::canvas().child(art))
            .child(controls).when(edit.plate,|d|d.child(div().text_sm().child(azazel_canvas::i18n::text("Test plate only. Your artwork, opacity and personal pack are unchanged.", "Solo se muestra el patrón. La obra, la opacidad y el paquete personal no cambian.")))).when(!edit.plate_status.is_empty(),|d|d.child(studio_ui::notice(&edit.plate_status))).when(w.viewport_size().width<px(820.),|d|d.child(h_flex().flex_wrap().gap_2().items_center().child(div().child(format!("X {}   Y {}    ·    {} × {} px",a.x,a.y,a.w,a.h))).child(Button::new("area-details").ghost().label(if edit.details{azazel_canvas::i18n::text("Hide details", "Ocultar detalles")}else{azazel_canvas::i18n::text("Position details", "Detalles de posición")}).on_click(cx.listener(|e,_,_,cx|{let ed=e.atlas.area.as_mut().unwrap();ed.details = !ed.details;cx.notify()})))))
            .when(w.viewport_size().width>=px(820.)||edit.details,|d|d.child(fields))
            .child(if edit.draw{azazel_canvas::i18n::text("Drag across the canvas to draw a new area.", "Arrastra sobre el lienzo para dibujar un área.")}else{azazel_canvas::i18n::text("Drag inside to move; drag an edge or corner to resize. Arrows move · Ctrl+arrows resize · Shift for 10 px.", "Arrastra dentro para mover o desde un borde para cambiar el tamaño. Flechas: mover · Ctrl+flechas: tamaño · Mayús: 10 px.")})
            .child(div().text_sm().text_color(rgb(studio_ui::MUTED)).child(azazel_canvas::i18n::text("Done updates the draft. Save draft to keep it. Each image keeps its own crop and opacity.", "Listo actualiza el borrador. Guárdalo para conservar los cambios. Cada imagen mantiene su recorte y opacidad."))).into_any_element()
    }
}
