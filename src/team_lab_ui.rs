use super::*;
use frame53::{CYAN, GROUND, INK, PANEL, SOFT};
use library::team_lab::{self as lab, Assets, KEYS, MAX, MIN, NAMES, STEPS, Settings};
use studio_ui::{quiet, secondary};

struct Lab {
    assets: Arc<Assets>,
    settings: Settings,
    viewport: Option<lab::Viewport>,
    images: Option<[Arc<Image>; 2]>,
    rendering: bool,
    error: Option<String>,
    copied: bool,
}

pub fn run(request: lab::Request) -> io::Result<()> {
    let root = request.root.ok_or_else(|| {
        io::Error::other(tr(
            "Team Lab requires --mods <WWMI Mods folder>.",
            "Team Lab requiere --mods <carpeta Mods de WWMI>.",
        ))
    })?;
    let assets = Arc::new(lab::load(&root)?);
    let failed = std::rc::Rc::new(std::cell::RefCell::new(None));
    let error = failed.clone();
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(move |cx| {
            gpui::init(cx);
            gpui::component::set_locale(if request.spanish { "es" } else { "en" });
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Azazel Canvas · Team Lab · P01".into()),
                    ..TitleBar::title_bar_options()
                }),
                window_bounds: Some(WindowBounds::centered(None, size(px(1080.), px(830.)), cx)),
                window_min_size: Some(size(px(400.), px(380.))),
                ..Default::default()
            };
            let opening = gpui::open_window(options, cx, move |w, cx| {
                Theme::change(ThemeMode::Dark, Some(w), cx);
                cx.new(|cx| {
                    let mut lab = Lab {
                        assets,
                        settings: request.settings,
                        viewport: request.viewport,
                        images: None,
                        rendering: false,
                        error: None,
                        copied: false,
                    };
                    lab.refresh(cx);
                    lab
                })
            });
            cx.spawn(async move |cx| {
                if let Err(e) = opening.await {
                    *error.borrow_mut() = Some(io::Error::other(format!("Team Lab: {e:#}")));
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
    failed.borrow_mut().take().map_or(Ok(()), Err)
}

impl Lab {
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.copied = false;
        cx.notify();
        if self.rendering {
            return;
        }
        self.rendering = true;
        let settings = self.settings;
        let assets = self.assets.clone();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let encode = |index| -> io::Result<Arc<Image>> {
                        let mut bytes = io::Cursor::new(Vec::new());
                        assets
                            .render_card(settings, index)
                            .write_to(&mut bytes, image::ImageFormat::Png)
                            .map_err(io::Error::other)?;
                        Ok(Arc::new(Image::from_bytes(
                            ImageFormat::Png,
                            bytes.into_inner(),
                        )))
                    };
                    Ok::<_, io::Error>([encode(0)?, encode(1)?])
                })
                .await;
            let _ = weak.update(cx, |s, cx| {
                s.rendering = false;
                if s.settings != settings {
                    s.refresh(cx);
                    return;
                }
                match result {
                    Ok(images) => {
                        s.images = Some(images);
                        s.error = None;
                    }
                    Err(e) => {
                        s.error = Some(e.to_string());
                        s.images = None;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn choices(
        &self,
        id: &'static str,
        labels: &[&'static str],
        selected: usize,
        set: fn(&mut Settings, usize),
        cx: &mut Context<Self>,
    ) -> Div {
        let mut row = h_flex().flex_wrap().gap_1();
        for (i, &label) in labels.iter().enumerate() {
            row = row.child(
                secondary((id, i))
                    .label(label)
                    .toggled(i == selected)
                    .when(i == selected, |b| b.bg(rgb(0x22444a)).text_color(rgb(CYAN)))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        set(&mut s.settings, i);
                        s.refresh(cx)
                    })),
            );
        }
        row
    }

    fn controls(&self, cx: &mut Context<Self>) -> Div {
        let state = self.settings;
        let card = state.cards[state.edit];
        let mut panel = v_flex()
            .flex_none()
            .gap_2()
            .p_3()
            .rounded_lg()
            .bg(rgb(PANEL))
            .child(studio_ui::title(tr(
                "Adjust by character",
                "Ajustar por personaje",
            )))
            .child(self.choices("lab-owner", &NAMES, state.edit, |s, i| s.edit = i, cx))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(SOFT))
                    .child(tr("Source · Ctrl+F4", "Fuente · Ctrl+F4")),
            )
            .child(self.choices(
                "lab-source",
                &["Auto", "Shorekeeper", "Lucy", tr("Grid", "Cuadrícula")],
                card.source,
                |s, i| s.cards[s.edit].source = i,
                cx,
            ));
        for (i, label) in [
            tr("Horizontal", "Horizontal"),
            "Vertical",
            tr("Scale", "Escala"),
            tr("Opacity", "Opacidad"),
        ]
        .into_iter()
        .enumerate()
        {
            let value = card.values[i];
            let unit = if i < 2 { " ref" } else { "%" };
            let mut row = h_flex().items_center().gap_2().child(
                v_flex().flex_1().child(label).child(
                    div()
                        .text_sm()
                        .text_color(rgb(SOFT))
                        .child(format!("{} · ±{}{}", KEYS[i], STEPS[i], unit)),
                ),
            );
            for (j, sign) in [-1, 1].into_iter().enumerate() {
                if j == 1 {
                    row = row.child(
                        div()
                            .w(px(66.))
                            .flex()
                            .justify_center()
                            .text_color(rgb(CYAN))
                            .child(format!("{value}{unit}")),
                    );
                }
                let next = value + sign * STEPS[i];
                let action = if sign < 0 {
                    tr("Decrease", "Reducir")
                } else {
                    tr("Increase", "Aumentar")
                };
                row = row.child(
                    secondary(("lab-step", 2 * i + j))
                        .w(px(44.))
                        .label(if sign < 0 { "−" } else { "+" })
                        .accessibility_label(format!("{action} {label} · {value}{unit}"))
                        .disabled(!(MIN[i]..=MAX[i]).contains(&next))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            let v = &mut s.settings.cards[s.settings.edit].values[i];
                            *v = (*v + sign * STEPS[i]).clamp(MIN[i], MAX[i]);
                            s.refresh(cx);
                        })),
                );
            }
            panel = panel.child(row);
        }
        panel
            .child(self.choices(
                "lab-mode",
                &["Mod", "Original", tr("Split", "Dividida")],
                state.mode,
                |s, i| s.mode = i,
                cx,
            ))
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        secondary("lab-diag")
                            .label(if state.diagnostics {
                                tr("Diagnostics: on", "Diagnóstico: sí")
                            } else {
                                tr("Diagnostics: off", "Diagnóstico: no")
                            })
                            .toggled(state.diagnostics)
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.settings.diagnostics ^= true;
                                s.copied = false;
                                cx.notify()
                            })),
                    )
                    .child(
                        quiet("lab-reset")
                            .label(tr("Reset both", "Reiniciar ambos"))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.settings = Settings::default();
                                s.refresh(cx);
                            })),
                    ),
            )
    }
}

impl Render for Lab {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let es = i18n::spanish();
        let width = f32::from(w.viewport_size().width);
        let stacked = width < 895.;
        let card_width = ((width - if stacked { 80. } else { 500. }) / 2.).clamp(138., 285.);
        let header = h_flex()
            .w_full()
            .flex_none()
            .h(px(58.))
            .bg(rgb(PANEL))
            .items_center()
            .child(
                h_flex()
                    .h_full()
                    .pl_4()
                    .items_center()
                    .window_control_area(WindowControlArea::Drag)
                    .font_semibold()
                    .child("Azazel · Team Lab"),
            )
            .child(frame53::drag_space())
            .child(
                quiet("lab-language")
                    .label(if es { "EN" } else { "ES" })
                    .accessibility_label(if es { "English" } else { "Español" })
                    .on_click(cx.listener(move |_, _, _, cx| {
                        i18n::set_spanish(!es);
                        gpui::component::set_locale(if es { "en" } else { "es" });
                        cx.notify()
                    })),
            )
            .child(frame53::caption(es, w.is_maximized(), cx));
        let mut cards = h_flex().gap_3().w_full().justify_center();
        for (i, name) in NAMES.iter().enumerate() {
            let active = i == self.settings.edit;
            let mut card = v_flex()
                .items_center()
                .gap_2()
                .w(px(card_width))
                .flex_none()
                .child(
                    div()
                        .text_color(rgb(if active { CYAN } else { SOFT }))
                        .font_semibold()
                        .child(*name),
                );
            if let Some(images) = &self.images {
                card = card.child(
                    img(images[i].clone())
                        .w(px(card_width))
                        .h(px(card_width * 660. / 354.))
                        .object_fit(ObjectFit::Contain),
                );
            }
            cards = cards.child(card);
        }
        let mut viewer=v_flex().flex_1().min_w_0().gap_2().when(stacked,|d|d.flex_none().w_full())
            .child(cards).child(div().text_sm().text_color(rgb(SOFT)).child(if self.rendering {
                tr("Updating preview…","Actualizando vista…")
            } else {tr("Checks mark unavailable game pixels. Split: original on the left, mod on the right.",
                "Los cuadros indican píxeles del juego no disponibles. Dividida: original a la izquierda, mod a la derecha.")}));
        if let Some(error) = &self.error {
            viewer = viewer.child(studio_ui::notice(error));
        }
        let body = if stacked { v_flex() } else { h_flex() };
        let sequence = self
            .settings
            .sequence()
            .into_iter()
            .map(|(key, n)| if n == 1 { key } else { format!("{key} × {n}") })
            .collect::<Vec<_>>()
            .join("  →  ");
        let status = if self.assets.module == "team-lab-v2.2" {
            tr(
                "Team Lab v2.2 on disk · English Team 2D · Game state unknown",
                "Team Lab v2.2 en disco · Team 2D en inglés · Estado del juego desconocido",
            )
        } else if self.assets.module == "team-lab-v2.1" {
            lab::hover_warning()
        } else if self.assets.module == "team-lab-v2" {
            tr(
                "Team Lab v2 on disk · English Team 2D · Game state unknown",
                "Team Lab v2 en disco · Team 2D en inglés · Estado del juego desconocido",
            )
        } else if self.assets.module == "team-lab-v1"
            && self.viewport.is_some_and(lab::Viewport::requires_v2)
        {
            tr(
                "Projection only · Team Lab v1 on disk requires 1920 × 1080",
                "Solo proyección · Team Lab v1 en disco requiere 1920 × 1080",
            )
        } else if self.assets.module == "team-lab-v1" {
            tr(
                "Team Lab v1 on disk at launch · Game state unknown",
                "Team Lab v1 en disco al abrir · Estado del juego desconocido",
            )
        } else {
            tr(
                "TeamCards v1 on disk · Preview only. Lab shortcuts unavailable.",
                "TeamCards v1 en disco · Solo vista previa. Atajos de Lab no disponibles.",
            )
        };
        let geometry = if let Some(v) = self.viewport {
            let (centers, size) = v.geometry(self.settings.cards[self.settings.edit]);
            format!(
                "{} × {} · {} · {:.1} × {:.1} px · X {:.1} / {:.1} / {:.1} · Y {:.1}",
                v.width,
                v.height,
                NAMES[self.settings.edit],
                size[0],
                size[1],
                centers[0][0],
                centers[1][0],
                centers[2][0],
                centers[0][1]
            )
        } else {
            tr(
                "No viewport supplied. Canvas cannot read the game's resolution.",
                "No se indicó resolución. Canvas no lee la resolución del juego.",
            )
            .to_owned()
        };
        let content=v_flex().w_full().flex_none().gap_3().p_4()
            .child(div().text_color(rgb(CYAN)).child(tr("Team 2D · P01 · Reference 1920 × 1080","Team 2D · P01 · Referencia 1920 × 1080")))
            .child(status)
            .child(div().text_sm().text_color(rgb(SOFT)).child(if self.viewport.is_some() {
                format!("{}: {geometry}",tr("Projected from input","Proyección según resolución indicada"))
            } else {geometry}))
            .child(body.w_full().flex_none().gap_3().items_start().child(viewer)
                .child(self.controls(cx).when(stacked,|d|d.w_full()).when(!stacked,|d|d.w(px(408.)))))
            .child(v_flex().p_3().gap_2().rounded_lg().bg(rgb(PANEL))
                .child(studio_ui::title(tr("Manual steps from reset","Pasos manuales desde el reinicio")))
                .child(div().text_color(rgb(CYAN)).child(sequence))
                .child(div().text_sm().child(lab::instructions(es)))
                .child(div().text_sm().text_color(rgb(SOFT)).child(tr(
                    "Ctrl+F1 character · Ctrl+F2 view · Ctrl+F3 diagnostics · Ctrl+F4 source. F7 X / F8 Y / F9 scale / F11 opacity: Ctrl increases, Shift decreases.",
                    "Ctrl+F1 personaje · Ctrl+F2 vista · Ctrl+F3 diagnóstico · Ctrl+F4 fuente. F7 X / F8 Y / F9 escala / F11 opacidad: Ctrl aumenta, Mayús reduce.")))
                .when(self.settings.diagnostics, |d|d.child(div().text_sm().child(lab::legend(es))))
                .child(secondary("copy-lab").label(if self.copied {tr("Copied","Copiado")}else{tr("Copy CLI preview","Copiar vista para CLI")})
                    .on_click(cx.listener(move |s,_,_,cx|{
                        cx.write_to_clipboard(ClipboardItem::new_string(format!(r".\azazel.exe dev preview {}{}",s.settings.options(s.viewport),if es {" --es"}else{""})));
                        s.copied=true;cx.notify();
                    }))));
        v_flex()
            .size_full()
            .bg(rgb(GROUND))
            .text_color(rgb(INK))
            .font_family("Segoe UI")
            .child(header)
            .child(
                div()
                    .id("lab-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(content),
            )
    }
}
