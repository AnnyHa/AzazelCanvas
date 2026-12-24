extern crate gpui_kit as gpui;

#[path = "..\\..\\src\\library\\assignment.rs"]
mod assignment;
mod audit;
#[path = "..\\..\\src\\studio_ui\\candidate.rs"]
mod candidate;
#[path = "..\\..\\src\\studio_ui\\web53.rs"]
mod frame53;
#[path = "..\\..\\src\\studio_ui.rs"]
mod studio_ui;

use gpui::{component::*, prelude::FluentBuilder, *};
use std::{cell::Cell, process::ExitCode, rc::Rc, sync::Arc};
use studio_ui::{self as ui, Section};

struct Story {
    section: Section,
    spanish: bool,
    busy: bool,
    empty: bool,
    selected: usize,
    adjustment: ui::Adjustment,
    guide: bool,
    accepted: bool,
    art: [Arc<Image>; 3],
    focus: FocusHandle,
    scroll: ScrollHandle,
    audit: Option<audit::Run>,
}

impl Focusable for Story {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Story {
    fn tr(&self, en: &'static str, es: &'static str) -> &'static str {
        if self.spanish { es } else { en }
    }
    fn navigate(&mut self, section: Section, _: &mut Window, cx: &mut Context<Self>) {
        if self.audit.is_none() && !self.busy {
            self.section = section;
            cx.notify();
        }
    }
    fn dialog(&self, w: &mut Window, cx: &mut Context<Self>) {
        let title = self.tr("Review synthetic changes", "Revisar cambios simulados");
        let message = self.tr(
            "This only changes the example. No file is written.",
            "Solo cambia el ejemplo. No se escribe ningún archivo.",
        );
        let cancel = self.tr("Cancel", "Cancelar");
        let confirm = self.tr("Confirm example", "Confirmar ejemplo");
        let entity = cx.entity();
        w.open_dialog(cx, move |d, w, cx| {
            let entity = entity.clone();
            d.title(title)
                .width(ui::dialog_width(w))
                .overlay_closable(false)
                .child(ui::dialog_body(w).child(ui::notice(message)))
                .footer(
                    ui::dialog_actions()
                        .child(
                            ui::secondary("cancel")
                                .label(cancel)
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(
                            ui::accent("confirm", confirm, cx).on_click(move |_, w, cx| {
                                w.close_dialog(cx);
                                entity.update(cx, |s, cx| {
                                    s.accepted = true;
                                    cx.notify();
                                });
                            }),
                        ),
                )
        });
    }
    fn examples(&self, w: &Window, width: f32, cx: &mut Context<Self>) -> Div {
        let controls = ui::toolbar()
            .child(
                ui::segment(
                    "language",
                    if self.spanish { "ES" } else { "EN" },
                    self.spanish,
                    cx,
                )
                .accessibility_label(self.tr("Switch to Spanish", "Cambiar a inglés"))
                .on_click(cx.listener(|s, _, _, cx| {
                    s.spanish = !s.spanish;
                    cx.notify();
                })),
            )
            .child(
                ui::segment("busy", self.tr("Loading", "Cargando"), self.busy, cx).on_click(
                    cx.listener(|s, _, _, cx| {
                        s.busy = !s.busy;
                        cx.notify();
                    }),
                ),
            )
            .child(
                ui::segment("empty", self.tr("Empty", "Vacío"), self.empty, cx).on_click(
                    cx.listener(|s, _, _, cx| {
                        s.empty = !s.empty;
                        cx.notify();
                    }),
                ),
            )
            .child(
                ui::quiet("narrow")
                    .label(self.tr("Narrow", "Estrecha"))
                    .on_click(|_, w, _| w.resize(size(px(400.), px(720.)))),
            )
            .child(
                ui::quiet("wide")
                    .label(self.tr("Wide", "Ancha"))
                    .on_click(|_, w, _| w.resize(size(px(1122.), px(832.)))),
            )
            .child(
                ui::quiet("inspect")
                    .label("Ctrl+Shift+I")
                    .accessibility_label(
                        self.tr("Toggle GPUI inspector", "Alternar inspector GPUI"),
                    )
                    .on_click(|_, w, cx| w.toggle_inspector(cx)),
            );
        let title = self.section.label(self.spanish);
        let help = match self.section {
            Section::Immersive => self.tr("Select a landscape", "Selecciona un paisaje"),
            Section::Studio => self.tr("Frame guide", "Guía de encuadre"),
            Section::Library => self.tr("Three local variants", "Tres variantes locales"),
            Section::Installed => self.tr("Simulated inventory only", "Solo inventario simulado"),
            Section::Settings => self.tr("Language and controls", "Idioma y controles"),
        };
        let status = if self.busy {
            self.tr("Opening library…", "Abriendo la biblioteca…")
        } else if self.empty {
            self.tr(
                "No examples selected. Turn off Empty.",
                "Sin ejemplos. Desactiva Vacío.",
            )
        } else if self.accepted {
            self.tr("Example confirmed.", "Ejemplo confirmado.")
        } else {
            help
        };
        let mut page = ui::page()
            .child(controls)
            .child(ui::heading(
                self.tr("Synthetic examples", "Ejemplos sintéticos"),
                title,
            ))
            .child(ui::notice(status));
        let available = width - 2. * ui::GUTTER - 16.;
        if !self.empty
            && matches!(
                self.section,
                Section::Immersive | Section::Studio | Section::Library
            )
        {
            let tile_w = ((available - 16.) / 3.).floor().min(202.);
            let mut tiles = h_flex().gap_2().flex_wrap();
            for (n, png) in self.art.iter().enumerate() {
                let label = format!("{} {}", self.tr("Scene", "Escena"), n + 1);
                let selected = self.selected == n;
                let tile = ui::selection(selected, ui::PANEL)
                    .size_full()
                    .child(
                        img(png.clone())
                            .w_full()
                            .h(px(tile_w * 0.55))
                            .object_fit(ObjectFit::Cover),
                    )
                    .child(div().px_2().text_sm().child(label.clone()));
                tiles = tiles.child(
                    ui::thumbnail(
                        ("scene", n),
                        size(px(tile_w), px(tile_w * 0.55 + 32.)),
                        selected,
                        label,
                        tile,
                    )
                    .disabled(self.busy)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.selected = n;
                        s.accepted = false;
                        cx.notify();
                    })),
                );
            }
            let h = (available * 9. / 16.).min((ui::content_height(w) - 342.).clamp(120., 380.));
            let mut art = div().relative().w(px(h * 16. / 9.)).h(px(h)).child(
                img(self.art[self.selected].clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            );
            if self.guide {
                art = art.child(
                    div()
                        .absolute()
                        .inset_0()
                        .border_2()
                        .border_color(rgb(ui::GOLD)),
                );
            }
            let frame = ui::canvas().child(art);
            page = match self.section {
                Section::Studio => {
                    let mut tabs = ui::toolbar();
                    for (i, (tab, label)) in ui::Adjustment::tabs(self.spanish).into_iter().enumerate() {
                        tabs = tabs.child(tab.tab(i, label, self.adjustment, cx)
                            .disabled(self.busy).on_click(cx.listener(move |story, _, _, cx| {
                                story.adjustment = tab;
                                cx.notify();
                            })));
                    }
                    page.child(frame).child(tabs).child(tiles)
                }
                Section::Library => page
                    .child(tiles)
                    .child(
                        ui::toolbar()
                            .child(self.tr("Selected variant", "Variante seleccionada"))
                            .child(format!("{} / 3", self.selected + 1)),
                    )
                    .child(frame),
                _ => page.child(tiles).child(frame),
            };
        } else if !self.empty && self.section == Section::Settings {
            let mut prefs = ui::toolbar().child(self.tr("Language", "Idioma"));
            for (i, label) in ["English", "Español"].iter().copied().enumerate() {
                prefs = prefs.child(
                    ui::segment(("locale", i), label, self.spanish == (i == 1), cx)
                        .disabled(self.busy)
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.spanish = i == 1;
                            cx.notify();
                        })),
                );
            }
            page = page.child(prefs);
        } else if !self.empty {
            let mut inventory = ui::toolbar();
            for i in 0..3 {
                inventory = inventory.child(
                    ui::segment(
                        ("example-pack", i),
                        format!("{} {}", self.tr("Sample", "Ejemplo"), i + 1),
                        self.selected == i,
                        cx,
                    )
                    .disabled(self.busy)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.selected = i;
                        cx.notify();
                    })),
                );
            }
            page = page.child(inventory);
        }
        let enabled = !self.busy && !self.empty;
        let actions = ui::toolbar()
            .child(ui::action_surface(
                ui::accent("review", self.tr("Review…", "Revisar…"), cx)
                    .disabled(!enabled)
                    .on_click(cx.listener(|s, _, w, cx| s.dialog(w, cx))),
                enabled,
            ))
            .child(
                ui::secondary("guide")
                    .label(self.tr("Frame guide", "Guía de encuadre"))
                    .selected(self.guide)
                    .disabled(
                        !enabled || matches!(self.section, Section::Installed | Section::Settings),
                    )
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.guide = !s.guide;
                        cx.notify();
                    })),
            )
            .child(
                ui::quiet("reset")
                    .label(self.tr("Reset", "Restablecer"))
                    .h(px(ui::COMPACT_HEIGHT))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.busy = false;
                        s.empty = false;
                        s.guide = false;
                        s.accepted = false;
                        s.selected = 0;
                        cx.notify();
                    })),
            );
        page = page.child(actions);
        for n in 1..=12 {
            page = page.child(
                ui::panel()
                    .when(n == 1, |d| d.bg(rgb(ui::ARTBOARD)))
                    .child(ui::title(format!("{} {n}", self.tr("Sample", "Ejemplo"))))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(if n == 1 { ui::GUIDE_INK } else { ui::MUTED }))
                            .child(self.tr(
                                "Scroll to check that the header stays fixed.",
                                "Desplázate para comprobar que la cabecera queda fija.",
                            )),
                    ),
            );
        }
        page
    }
}

impl Render for Story {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = f32::from(w.viewport_size().width);
        let measurements = audit::Measurements::default();
        let cells = measurements.clone();
        let header = ui::header(
            width,
            self.section,
            self.busy,
            self.spanish,
            cx,
            Self::navigate,
            move |section, cell| {
                let cells = cells.clone();
                cell.on_children_prepainted(move |children, _, _| cells.record(section, &children))
            },
        );
        let content = self.examples(w, width, cx);
        if let Some(run) = self.audit.as_ref() {
            let case = run.case;
            cx.on_next_frame(w, move |s, w, cx| {
                if s.audit.as_ref().is_some_and(|r| r.case == case) {
                    s.advance(measurements, w, cx);
                }
            });
        }
        ui::shell(header, "story-scroll", &self.scroll, content)
            .id("story-root")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| {
                if s.audit.is_some() || s.busy {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "left" => s.selected = (s.selected + 2) % 3,
                    "right" => s.selected = (s.selected + 1) % 3,
                    _ => return,
                }
                cx.notify();
            }))
    }
}

fn main() -> ExitCode {
    if std::env::args().skip(1).eq(["--cache-report"]) {
        for count in [5, 10, 20] {
            println!("{}", candidate::installed::cache_report(count));
        }
        return ExitCode::SUCCESS;
    }
    let mut width = 1122u32;
    let mut spanish = false;
    let mut audit = false;
    let mut web53 = false;
    let mut collections = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--es" => spanish = true,
            "--audit" => audit = true,
            "--web53" => web53 = true,
            "--collections=5" | "--collections=10" | "--collections=20" => {
                collections = Some(arg["--collections=".len()..].parse().expect("fixed size"));
                web53 = true;
            }
            "--narrow" => width = 400,
            "--wide" => width = 1122,
            _ => match arg
                .strip_prefix("--width=")
                .and_then(|n| n.parse::<u32>().ok())
            {
                Some(n @ 400..=2400) => width = n,
                _ => {
                    eprintln!(
                        "Usage: AzazelStory [--narrow|--wide|--width=400..2400] [--es] [--audit|--web53|--collections=5|10|20] or --cache-report"
                    );
                    return ExitCode::FAILURE;
                }
            },
        }
    }
    if web53 && audit {
        eprintln!("--audit measures the standard gallery. Run --web53 separately.");
        return ExitCode::FAILURE;
    }
    if web53 {
        return match candidate::run(
            width,
            spanish,
            if collections.is_some() { "Azazel Story · Synthetic collections" } else { "Azazel Story · Demo A / B" },
            candidate::Host {
                synthetic: true,
                collections,
                ..Default::default()
            },
        ) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    let success = Rc::new(Cell::new(false));
    let finished = success.clone();
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(move |cx| {
            gpui::init(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Azazel Story · Synthetic".into()),
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::centered(
                    None,
                    size(px(width as f32), px(832.)),
                    cx,
                )),
                window_min_size: Some(size(px(400.), px(340.))),
                ..Default::default()
            };
            let result = finished.clone();
            let opening = gpui::open_window(options, cx, move |w, cx| {
                Theme::change(ThemeMode::Dark, Some(w), cx);
                let story = cx.new(|cx| Story {
                    section: Section::Immersive,
                    spanish: spanish && !audit,
                    busy: false,
                    empty: false,
                    selected: 0,
                    adjustment: ui::Adjustment::default(),
                    guide: false,
                    accepted: false,
                    art: std::array::from_fn(|i| candidate::landscape(i, 0, false)),
                    focus: cx.focus_handle(),
                    scroll: ScrollHandle::new(),
                    audit: audit.then(|| audit::Run::new(width, result)),
                });
                story.focus_handle(cx).focus(w, cx);
                story
            });
            cx.spawn(async move |cx| match opening.await {
                Ok(_) => {
                    if !audit {
                        finished.set(true);
                    }
                }
                Err(err) => {
                    eprintln!("Cannot open Story: {err:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
    if success.get() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
