use super::*;
use serde_json::{Value, json};
use std::cell::Cell;

type SavePreferences = fn(Option<&[u8]>, &[u8]) -> std::io::Result<()>;

#[derive(Clone, Copy)]
pub(super) enum Receipt {
    Viewer,
    Library,
    Core,
}

pub struct Preferences {
    previous: Option<Vec<u8>>,
    initial: Option<Value>,
    save: SavePreferences,
    pub(super) pending: bool,
    save_error: Option<String>,
    saved_here: bool,
}

impl Preferences {
    pub fn load(previous: Option<Vec<u8>>, save: SavePreferences) -> std::io::Result<Self> {
        let initial = previous
            .as_deref()
            .map(serde_json::from_slice::<Value>)
            .transpose()?;
        if let Some(v) = &initial {
            let valid = v.as_object().is_some_and(|obj| {
                (obj.len() == 11 && v["schema"] == 1) ||
                (obj.len() == 13 && v["schema"] == 2 && ["menuKey", "menuPad"].iter()
                    .all(|&key| v[key].as_u64().is_some_and(|n| n < 4)))
            })
                && ["spanish", "reduced", "guide", "library", "auto"]
                    .iter()
                    .all(|&key| v[key].is_boolean())
                && [
                    ("frame", 1440, 3840),
                    ("glass", 0, 80),
                    ("radius", 0, 36),
                    ("glyphs", 0, 2),
                    ("sensitivity", 50, 150),
                ]
                .into_iter()
                .all(|(key, min, max)| v[key].as_u64().is_some_and(|n| (min..=max).contains(&n)));
            if !valid {
                return Err(std::io::Error::other(
                    "Invalid or unsupported preview preferences. The file was not changed.",
                ));
            }
        }
        Ok(Self {
            previous,
            initial,
            save,
            pending: false,
            save_error: None,
            saved_here: false,
        })
    }
}

fn primary_width(cx: &App) -> Option<u32> {
    let size = cx.primary_display()?.bounds().size;
    let value = f32::from(size.width) * 1080. / f32::from(size.height);
    (1440.0..=3840.0)
        .contains(&value)
        .then(|| value.round() as u32)
}

#[derive(Clone, Copy)]
pub(super) enum Panel {
    Quick,
    Find,
    Keys,
    Settings,
    Help,
    CoreReview(u64, core_settings::Settings, core_settings::Settings),
    Controller,
    Review(session::Review),
    Discard(Key),
    Reset,
}

pub(super) struct Settings {
    page: usize,
    pub(super) glass: Entity<SliderState>,
    pub(super) radius: Entity<SliderState>,
    pub(super) sensitivity: Entity<SliderState>,
    pub(super) glyphs: usize,
    pub(super) menu_key: usize,
    pub(super) menu_pad: usize,
    system_reduced: bool,
    reduced: bool,
    pub(super) first_library: bool,
    pub(super) auto: bool,
}

impl Settings {
    pub(super) fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let settings = Self {
            page: 0,
            glass: slider(cx, 0., 80., 15.),
            radius: slider(cx, 0., 36., 14.),
            sensitivity: slider(cx, 50., 150., 100.),
            glyphs: 0,
            menu_key: 0,
            menu_pad: 0,
            system_reduced: cx.reduce_motion(),
            reduced: false,
            first_library: false,
            auto: false,
        };
        for control in [&settings.glass, &settings.radius, &settings.sensitivity] {
            cx.observe_in(control, w, |_, _, w, _| w.refresh()).detach();
        }
        settings
    }
}

impl Workspace {
    pub(super) fn record_save(&mut self, receipt: Receipt) {
        self.saved_activity.insert(0, receipt);
        self.saved_activity.truncate(50);
    }

    fn saved_activity_body(&self) -> Div {
        let mut body = v_flex().gap_2()
            .child(self.tr("Last 50 saves this session", "Últimos 50 guardados de la sesión"));
        if self.saved_activity.is_empty() {
            return body.child(self.tr("No saves yet.", "Aún no hay guardados."));
        }
        for receipt in &self.saved_activity {
            body = body.child(match receipt {
                Receipt::Viewer => self.tr("Viewer · Settings saved", "Visor · Ajustes guardados"),
                Receipt::Library => self.tr("Library · Preferences saved locally", "Biblioteca · Preferencias guardadas localmente"),
                Receipt::Core => self.tr("Core · Canvas.ini verified on disk, reload not confirmed",
                    "Core · Canvas.ini verificado en disco, recarga sin confirmar"),
            });
        }
        body
    }

    fn default_frame(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let width = if self.installed.is_some() && self.preferences.is_some() {
            primary_width(cx)
        } else {
            None
        };
        self.settings.auto = width.is_some();
        self.preview.ratio.update(cx, |r, cx| r.set_value(width.unwrap_or(1920) as f32, w, cx));
    }

    fn set_language(&mut self, spanish: bool) {
        self.spanish = spanish;
        gpui::component::set_locale(if spanish { "es" } else { "en" });
        if let Some(state) = &self.installed {
            (state.connection.set_language)(spanish);
        }
    }

    pub(super) fn apply_preferences(
        &mut self,
        force_spanish: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(v) = self.preferences.as_mut().and_then(|p| p.initial.take()) else {
            self.default_frame(w, cx);
            return;
        };
        self.set_language((self.installed.is_none() && force_spanish) || v["spanish"] == true);
        self.guide = v["guide"] == true;
        self.settings.reduced = v["reduced"] == true;
        self.motion = !(self.settings.system_reduced || self.settings.reduced);
        cx.set_reduce_motion(!self.motion);
        self.settings.glyphs = v["glyphs"].as_u64().expect("validated glyphs") as usize;
        if v["schema"] == 2 {
            self.settings.menu_key = v["menuKey"].as_u64().expect("validated shortcut") as usize;
            self.settings.menu_pad = v["menuPad"].as_u64().expect("validated pair") as usize;
        }
        self.settings.first_library = v["library"] == true;
        if self.settings.first_library {
            self.section = Section::Library;
        }
        let mut frame = v["frame"].as_u64().expect("validated frame") as u32;
        if v["auto"] == true {
            if let Some(width) = primary_width(cx) {
                self.settings.auto = true;
                frame = width;
            } else {
                self.message = self
                    .tr(
                        "Auto unavailable. Using the saved frame.",
                        "Auto no disponible. Se usa el formato guardado.",
                    )
                    .into();
            }
        }
        self.preview
            .ratio
            .update(cx, |r, cx| r.set_value(frame as f32, w, cx));
        for (key, state) in [
            ("glass", &self.settings.glass),
            ("radius", &self.settings.radius),
            ("sensitivity", &self.settings.sensitivity),
        ] {
            let value = v[key].as_u64().expect("validated control") as f32;
            state.update(cx, |r, cx| r.set_value(value, w, cx));
        }
    }

    fn viewer_snapshot(&self, cx: &App) -> Vec<u8> {
        let value = |s: &Entity<SliderState>| s.read(cx).value().start().round() as u32;
        let data = json!({"schema":2,"menuKey":self.settings.menu_key,"menuPad":self.settings.menu_pad,
            "spanish":self.spanish,"reduced":self.settings.reduced,"guide":self.guide,
            "library":self.settings.first_library,"auto":self.settings.auto,"frame":value(&self.preview.ratio),
            "glass":value(&self.settings.glass),"radius":value(&self.settings.radius),
            "glyphs":self.settings.glyphs,"sensitivity":value(&self.settings.sensitivity)});
        data.to_string().into_bytes()
    }

    fn save_preferences(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let bytes = self.viewer_snapshot(cx);
        let Some(store) = self.preferences.as_mut().filter(|p| !p.pending) else {
            return;
        };
        let previous = store.previous.clone();
        let save = store.save;
        store.pending = true;
        if store.save_error.take().as_ref() == Some(&self.message) {
            self.message.clear();
        }
        let task = cx
            .background_executor()
            .spawn(async move { save(previous.as_deref(), &bytes).map(|()| bytes) });
        w.refresh();
        cx.spawn_in(w, async move |weak, w| {
            let result = task.await;
            let _ = weak.update_in(w, |s, w, cx| {
                let failure = s.tr(
                    "Could not save settings",
                    "No se pudieron guardar los ajustes",
                );
                if let Some(store) = &mut s.preferences {
                    store.pending = false;
                    match result {
                        Ok(bytes) => {
                            store.previous = Some(bytes);
                            store.saved_here = true;
                            s.record_save(Receipt::Viewer);
                        }
                        Err(err) => {
                            let message = format!("{failure}: {err}");
                            store.save_error = Some(message.clone());
                            s.message = message;
                        }
                    };
                    w.refresh();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn search(&self, cx: &App) -> Vec<Key> {
        let query = self.finder.read(cx).value();
        self.model
            .rows(self.model.source)
            .into_iter()
            .filter(|k| k.matches(query.as_ref(), &self.model.names))
            .collect()
    }

    pub(super) fn go_to(&mut self, key: Key, w: &mut Window, cx: &mut Context<Self>) {
        if !self.model.rows(self.model.source).contains(&key) {
            return;
        }
        w.close_dialog(cx);
        self.model.filter = Filter::All;
        self.choose(key, w, cx);
        self.initial_focus(w, cx);
    }

    fn key_pressed(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        if index == pad::DONE {
            let value = std::mem::take(&mut self.controls.typed);
            self.finder
                .update(cx, |input, cx| input.set_value(value, w, cx));
            w.close_dialog(cx);
            if let Some(key) = self.search(cx).first() {
                self.controls.results[key.index()].focus(w, cx);
            } else {
                self.finder.focus_handle(cx).focus(w, cx);
            }
        } else {
            pad::type_key(&mut self.controls.typed, index);
            self.controls.keys[index].focus(w, cx);
        }
        w.refresh();
        cx.notify();
    }

    fn keyboard_body(&self, cx: &mut Context<Self>) -> Div {
        let mut body = v_flex().gap(px(6.)).child(
            div()
                .w_full()
                .min_h(px(38.))
                .p_2()
                .bg(rgb(GROUND))
                .text_color(rgb(INK))
                .child(self.controls.typed.clone()),
        );
        for row in 0..7 {
            let mut line = h_flex().w_full().flex_none().gap(px(6.));
            let start = row * 6;
            for index in start..(start + 6).min(pad::DONE + 1) {
                let label = match index {
                    pad::SPACE => self.tr("Space", "Espacio"),
                    pad::DELETE => self.tr("Delete", "Borrar"),
                    pad::DONE => self.tr("Done", "Listo"),
                    _ => &pad::KEYS[index..index + 1],
                };
                line = line.child(
                    button(("web53-key", index), label, cx)
                        .track_focus(&self.controls.keys[index])
                        .label(label)
                        .h(px(42.))
                        .flex_1()
                        .min_w_0()
                        .bg(rgb(if index == pad::DONE { 0x20393f } else { PANEL }))
                        .on_click(cx.listener(move |s, _, w, cx| s.key_pressed(index, w, cx))),
                );
            }
            body = body.child(line);
        }
        body.on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
            let dir = match e.keystroke.key.as_str() {
                "up" => pad::Direction::Up,
                "down" => pad::Direction::Down,
                "left" => pad::Direction::Left,
                "right" => pad::Direction::Right,
                _ => return,
            };
            if let Some(i) = s.controls.keys.iter().position(|h| h.is_focused(w)) {
                s.controls.keys[pad::key_step(i, dir)].focus(w, cx);
                cx.stop_propagation();
            }
        }))
    }

    fn finder_body(&self, cx: &mut Context<Self>) -> Div {
        let results = self.search(cx);
        let mut body = v_flex()
            .gap_2()
            .child(
                Input::new(&self.finder)
                    .aria_label(self.tr("Destination or collection", "Destino o colección"))
                    .w_full(),
            )
            .child(
                ui::quiet("web53-screen-keys")
                    .label(self.tr("On-screen keyboard", "Teclado en pantalla"))
                    .on_click(cx.listener(|s, _, w, cx| s.dialog(Panel::Keys, w, cx))),
            )
            .when(results.is_empty(), |d| {
                d.child(self.tr(
                    "No matches. Try a name or ID.",
                    "Sin resultados. Prueba con un nombre o ID.",
                ))
            });
        for key in results {
            let (id, name) = SCENES[key.scene];
            let title = format!("{name} · {} · {id}", self.model.names[key.owner]);
            body = body.child(
                button(("web53-result", key.index()), title.clone(), cx)
                    .track_focus(&self.controls.results[key.index()])
                    .w_full()
                    .h(px(48.))
                    .child(
                        h_flex()
                            .w_full()
                            .gap_3()
                            .items_center()
                            .child(
                                div()
                                    .relative()
                                    .overflow_hidden()
                                    .w(px(72.))
                                    .h(px(40.5))
                                    .child(self.thumbnail(key, 72., 40.5)),
                            )
                            .child(title),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| s.go_to(key, w, cx))),
            );
        }
        body.on_key_down(cx.listener(|_, e: &KeyDownEvent, w, cx| {
            match e.keystroke.key.as_str() {
                "down" => w.focus_next(cx),
                "up" => w.focus_prev(cx),
                _ => return,
            }
            cx.stop_propagation();
        }))
    }

    pub(super) fn toggle_quick(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.controls.menu || self.confirming_close || self.controls.returning
            || self.installed.as_ref().is_some_and(|st| st.busy || st.catalog.is_none()) {
            return;
        }
        if w.has_active_dialog(cx) {
            if self.controls.quick {
                w.close_dialog(cx);
            }
        } else {
            self.dialog(Panel::Quick, w, cx);
        }
    }

    fn bindings(&self) -> [[&'static str; 4]; 2] {
        let off = self.tr("Off", "Desactivado");
        [
            ["Alt + A", "Alt + M", "Alt + K", off],
            [self.glyph("LS + RS"), self.glyph("LB + RB"), self.glyph("View + Menu"), off],
        ]
    }

    pub(super) fn pad_guard(&self, cx: &mut Context<Self>) -> Div {
        v_flex().p_2().gap_1().bg(rgb(PANEL))
            .child(self.tr("Pause WuWa first. It may still receive controller input.",
                "Pausa WuWa antes de navegar. El juego podría seguir recibiendo el mando."))
            .child(ui::secondary("allow-pad")
                .label(self.tr("Game paused · Enable controller", "Juego en pausa · Activar mando"))
                .on_click(cx.listener(|s, _, w, cx| s.allow_pad(w, cx))))
            .when(self.settings.menu_pad != 3 && self.controls.quick, |d| d.child(format!("{}: {}",
                self.tr("Or repeat", "O repite"), self.bindings()[1][self.settings.menu_pad])))
    }

    fn quick_body(&self, cx: &mut Context<Self>) -> Div {
        let available = !self.model.rows(self.model.source).is_empty() || !self.model.rows(Source::Global(None)).is_empty();
        let mut body = v_flex().w_full().gap_2()
            .when(self.controls.guarded, |d| d.child(self.pad_guard(cx)));
        for (i, label) in [
            self.tr("Immersive", "Visor"), self.tr("Library", "Biblioteca"),
            self.tr("Studio", "Estudio"), self.tr("Loading screens", "Pantallas de carga"),
            self.tr("Settings", "Ajustes"),
        ].into_iter().enumerate() {
            let disabled = match i {
                0 | 2 => !available,
                3 => self.model.rows(Source::Rotation).is_empty(),
                _ => false,
            };
            body = body.child(button(("quick", i), label, cx).label(label).w_full()
                .when(i == usize::from(!available), |b| b.track_focus(&self.controls.quick_first))
                .disabled(disabled).on_click(cx.listener(move |s, _, w, cx| {
                    w.close_dialog(cx);
                    if i == 4 {
                        s.dialog(Panel::Settings, w, cx);
                    } else if i == 3 {
                        s.open(Source::Rotation, Section::Immersive, w, cx);
                    } else {
                        s.preview.focus_mode = false;
                        s.navigate([Section::Immersive, Section::Library, Section::Studio][i], w, cx);
                        s.initial_focus(w, cx);
                    }
                    cx.notify();
                })));
        }
        let [keys, pairs] = self.bindings();
        body.child(div().text_sm().text_color(rgb(SOFT))
            .child(format!("{}   ·   {}", keys[self.settings.menu_key], pairs[self.settings.menu_pad])))
            .when(self.controls.from_game, |d| d.child(ui::secondary("return-wuwa")
                .label(self.tr("Return to WuWa", "Volver a WuWa"))
                .on_click(cx.listener(|s, _, w, cx| {
                    w.close_dialog(cx);
                    s.controls.returning = true;
                    s.controls.focus_notice = s.tr("Release all controls to return to WuWa.", "Suelta los controles para volver a WuWa.");
                    cx.notify();
                }))))
            .when(!self.controls.focus_notice.is_empty(), |d| d.child(ui::notice(self.controls.focus_notice)))
    }

    fn shortcuts(&self, cx: &mut Context<Self>) -> Div {
        let mut body = v_flex().gap_2().child(ui::title(self.tr("Open Azazel menu", "Abrir menú de Azazel")));
        for (group, labels) in self.bindings().into_iter().enumerate() {
            let selected = [self.settings.menu_key, self.settings.menu_pad][group];
            let mut row = ui::toolbar();
            for (i, label) in labels.into_iter().enumerate() {
                row = row.child(choice(("shortcut", group * 4 + i), label, selected == i, cx)
                    .on_click(cx.listener(move |s, _, w, cx| {
                        if group == 0 { s.settings.menu_key = i; } else { s.settings.menu_pad = i; }
                        s.controls.reset_input();
                        w.refresh();
                        cx.notify();
                    })));
            }
            body = body.child(if group == 0 { self.tr("Keyboard", "Teclado") } else { self.tr("Controller", "Mando") }).child(row);
        }
        body.when(self.settings.menu_pad == 0, |d| d.child(self.tr(
                "Click both sticks, not just tilt.", "Pulsa ambas palancas, no las inclines.")))
            .child(if self.installed.is_some() {
                self.tr("Keep Canvas running and pause WuWa first. If Windows denies focus, use Alt+Tab.",
                    "Mantén Canvas abierto y pausa WuWa primero. Si Windows no permite cambiar el foco, usa Alt+Tab.")
            } else {
                self.tr("Preview only. No game access.", "Solo vista previa. Sin acceso al juego.")
            })
            .child(ui::secondary("try-menu").label(self.tr("Try menu", "Probar menú"))
                .on_click(cx.listener(|s, _, w, cx| { w.close_dialog(cx); s.dialog(Panel::Quick, w, cx); })))
    }

    fn controller_body(&self, cx: &mut Context<Self>) -> Div {
        let mut modes = ui::toolbar();
        for (i, label) in [self.tr("Auto", "Auto"), "Xbox", "PlayStation"]
            .into_iter()
            .enumerate()
        {
            modes = modes.child(
                choice(("web53-glyphs", i), label, self.settings.glyphs == i, cx).on_click(
                    cx.listener(move |s, _, w, cx| {
                        s.settings.glyphs = i;
                        w.refresh();
                        cx.notify();
                    }),
                ),
            );
        }
        let icons = [self.glyph("A"), self.glyph("B"), self.glyph("Y")];
        let value = self.settings.sensitivity.read(cx).value().start();
        let label = self.tr("Stick sensitivity", "Sensibilidad de la palanca");
        v_flex()
            .gap_3()
            .child(modes)
            .child(format!(
                "{} {}    {} {}    {} {}",
                icons[0],
                self.tr("Select", "Elegir"),
                icons[1],
                self.tr("Back", "Volver"),
                icons[2],
                self.tr("Compare", "Comparar")
            ))
            .child(format!("{label} · {value:.0}%"))
            .child(div().id("sensitivity-focus").track_focus(&self.controls.ranges[7])
                .child(Slider::new(&self.settings.sensitivity).accessibility_label(label)))
            .child(format!("{} · {}     {} · {}",self.glyph("LB RB"),self.tr("Views","Vistas"),self.glyph("LT RT"),self.tr("Frame","Formato")))
            .child(format!("{} · {}     {} · {}",self.glyph("View"),self.tr("Focus","Enfoque"),self.glyph("Menu"),self.tr("Find","Buscar")))
            .child(self.tr("D-pad / LS: navigate · L3 / R3: cycle controls · RS: browse or compare",
                "Cruceta / LS: navegar · L3 / R3: cambiar control · RS: recorrer o comparar"))
            .child(ui::notice(if session::INTERNAL && self.controls.synthetic && !self.model.installed {
                self.tr("Story: Ctrl+Shift with arrows, Enter, Backspace, X, Y, Q/E, F or K. No device access.",
                    "Story: Ctrl+Mayús con flechas, Intro, Retroceso, X, Y, Q/E, F o K. Sin acceso a dispositivos.")
            } else if self.controls.hardware {
                match self.controls.connected {
                    None => self.tr("Controller input paused. Activate this window to check the controller.",
                                    "Entrada del mando en pausa. Activa esta ventana para comprobar el mando."),
                    Some(true) => self.tr("Release all controls before switching. For a virtual pad, choose the button labels manually.",
                                          "Suelta los controles antes de cambiar. Para un mando virtual, elige los botones manualmente."),
                    Some(false) => self.tr("No compatible controller detected.", "No se detectó un mando compatible."),
                }
            } else {self.tr("Device input is off.","La entrada del mando está desactivada.")}))
    }

    fn appearance(&self, cx: &mut Context<Self>) -> Div {
        let mut language = ui::toolbar();
        for (i, label) in ["English", "Español"].into_iter().enumerate() {
            language = language.child(
                choice(("web53-lang", i), label, self.spanish == (i == 1), cx).on_click(
                    cx.listener(move |s, _, w, cx| {
                        s.set_language(i == 1);
                        w.refresh();
                        cx.notify();
                    }),
                ),
            );
        }
        let opacity = 1. - self.settings.glass.read(cx).value().start() / 100.;
        let radius = self.settings.radius.read(cx).value().start();
        let mut body =
            v_flex()
                .gap_2()
                .child(language)
                .child(self.tr("Window preview only", "Solo vista previa de la ventana"))
                .child(
                    h_flex()
                        .w_full()
                        .h(px(132.))
                        .flex_none()
                        .relative()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .child(
                            div().absolute().inset_0().bg(rgb(GROUND)).when_some(
                                self.image(self.model.current),
                                |d, image| {
                                    d.child(img(image).size_full().object_fit(ObjectFit::Cover))
                                },
                            ),
                        )
                        .child(
                            v_flex()
                                .p_3()
                                .gap_1()
                                .rounded(px(radius))
                                .bg(rgba((GROUND << 8) | (255. * opacity).round() as u32))
                                .child(div().font_semibold().child("Azazel Canvas"))
                                .child(div().text_size(px(13.)).text_color(rgb(CYAN)).child(
                                    self.tr(
                                        "Immersive    Library    Studio",
                                        "Visor    Biblioteca    Estudio",
                                    ),
                                )),
                        ),
                );
        for (i, (label, slider, unit)) in [
            (
                self.tr("Window transparency", "Transparencia de ventana"),
                &self.settings.glass,
                "%",
            ),
            (
                self.tr("Corner radius", "Radio de esquinas"),
                &self.settings.radius,
                " px",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            body = body
                .child(format!(
                    "{label} · {:.0}{unit}",
                    slider.read(cx).value().start()
                ))
                .child(
                    div()
                        .id(("appearance-focus", i))
                        .track_focus(&self.controls.ranges[5 + i])
                        .child(Slider::new(slider).accessibility_label(label)),
                );
        }
        let mut motion = ui::toolbar().child(self.tr("Motion", "Movimiento"));
        for (i, label) in [self.tr("System", "Sistema"), self.tr("Reduced", "Reducido")]
            .into_iter()
            .enumerate()
        {
            motion = motion.child(
                choice(
                    ("web53-motion", i),
                    label,
                    self.settings.reduced == (i == 1),
                    cx,
                )
                .on_click(cx.listener(move |s, _, w, cx| {
                    s.settings.reduced = i == 1;
                    s.motion = !(s.settings.reduced || s.settings.system_reduced);
                    cx.set_reduce_motion(!s.motion);
                    w.refresh();
                    cx.notify();
                })),
            );
        }
        body.child(motion)
    }

    fn viewer_settings(&self, cx: &mut Context<Self>) -> Div {
        let mut formats = ui::toolbar();
        let monitor = primary_width(cx);
        let width = self.preview.ratio.read(cx).value().start().round() as u32;
        for (i, (label, pixels)) in std::iter::once(("Auto", monitor.unwrap_or(1920)))
            .chain(RATIOS)
            .enumerate()
        {
            let active = if i == 0 {
                self.settings.auto
            } else {
                !self.settings.auto && width == pixels
            };
            formats = formats.child(
                choice(("web53-setting-aspect", i), label, active, cx)
                    .disabled(i == 0 && monitor.is_none())
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.settings.auto = i == 0;
                        s.preview
                            .ratio
                            .update(cx, |r, cx| r.set_value(pixels as f32, w, cx));
                        w.refresh();
                        cx.notify();
                    })),
            );
        }
        v_flex()
            .gap_3()
            .child(self.tr("Aspect ratio", "Relación de aspecto"))
            .child(formats)
            .when(monitor.is_none(), |d| {
                d.child(self.tr(
                    "Auto unavailable. Choose a supported frame.",
                    "Auto no disponible. Elige un formato compatible.",
                ))
            })
            .child(
                choice(
                    "web53-grid-default",
                    self.tr("Rule of thirds", "Regla de tercios"),
                    self.guide,
                    cx,
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    s.guide ^= true;
                    w.refresh();
                    cx.notify();
                })),
            )
            .child(self.tr("Open the viewer in", "Abrir el visor en"))
            .child(
                ui::toolbar()
                    .child(
                        choice(
                            "web53-first-view",
                            self.tr("Immersive", "Visor"),
                            !self.settings.first_library,
                            cx,
                        )
                        .on_click(cx.listener(|s, _, w, cx| {
                            s.settings.first_library = false;
                            w.refresh();
                            cx.notify();
                        })),
                    )
                    .child(
                        choice(
                            "web53-first-list",
                            self.tr("Library", "Biblioteca"),
                            self.settings.first_library,
                            cx,
                        )
                        .on_click(cx.listener(|s, _, w, cx| {
                            s.settings.first_library = true;
                            w.refresh();
                            cx.notify();
                        })),
                    ),
            )
            .child(
                ui::secondary("web53-reopen")
                    .label(self.tr("Reopen viewer", "Reabrir visor"))
                    .on_click(cx.listener(|s, _, w, cx| {
                        w.close_dialog(cx);
                        if s.settings.first_library || s.model.rows(Source::Global(None)).is_empty() {
                            s.navigate(Section::Library, w, cx);
                        } else {
                            s.open(Source::Global(None), Section::Immersive, w, cx);
                        }
                    })),
            )
    }

    fn settings_body(&self, wide: bool, cx: &mut Context<Self>) -> Div {
        let mut tabs = if wide {
            v_flex().w(px(185.)).flex_none().gap_2()
        } else {
            h_flex().w_full().flex_wrap().gap_1()
        };
        for (i, label) in [
            self.tr("Appearance", "Apariencia"),
            self.tr("Viewer", "Visor"),
            self.tr("Controller", "Mando"),
            self.tr("Collections", "Colecciones"),
            self.tr("Activity", "Actividad"),
            self.tr("Azazel menu", "Menú de Azazel"),
        ]
        .into_iter()
        .enumerate()
        {
            tabs = tabs.child(
                choice(("web53-prefs-tab", i), label, self.settings.page == i, cx)
                    .when(wide, |b| b.w_full())
                    .when(i == 0, |b| b.track_focus(&self.controls.settings_tab))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.settings.page = i;
                        w.refresh();
                        cx.notify();
                    })),
            );
        }
        let content = match self.settings.page {
            0 => self.appearance(cx),
            1 => self.viewer_settings(cx),
            2 => self.controller_body(cx),
            5 => self.shortcuts(cx),
            3 if self.installed.is_some() => v_flex()
                .gap_3()
                .child(self.model.names.join(" · "))
                .child(
                    self.installed
                        .as_ref()
                        .unwrap()
                        .connection
                        .folder
                        .replace('\\', "\\\u{200b}"),
                )
                .child(self.tr(
                    "Refresh Library to see changes on disk. Previews do not change the game.",
                    "Actualiza la Biblioteca para ver los cambios en disco. Las vistas previas no cambian el juego.",
                )),
            3 if session::INTERNAL => v_flex()
                .gap_2()
                .child(self.model.names.join(" · "))
                .child(self.tr(
                    "Synthetic collections. No folder is connected.",
                    "Colecciones sintéticas. No hay carpeta conectada.",
                ))
                .child(
                    ui::secondary("web53-folder")
                        .label(self.tr("Choose folder…", "Elegir carpeta…"))
                        .disabled(true),
                )
                .child(
                    ui::secondary("web53-refresh")
                        .label(self.tr("Refresh", "Actualizar"))
                        .disabled(true),
                ),
            4 if self.installed.is_some() => self.saved_activity_body(),
            _ => {
                let mut log = v_flex()
                    .gap_2()
                    .child(self.tr("Last 50 session changes", "Últimos 50 cambios de la sesión"));
                if self.model.log.is_empty() {
                    log = log.child(self.tr("No changes yet.", "Aún no hay cambios."));
                }
                for &(key, restore, d) in &self.model.log {
                    let verb = if restore {
                        self.tr("Restored", "Restaurada")
                    } else {
                        self.tr("Saved", "Guardada")
                    };
                    let mut entry = format!(
                        "{} · {} · {verb} · {}",
                        self.model.names[key.owner],
                        SCENES[key.scene].1,
                        self.look(d.look),
                    );
                    if session::INTERNAL {
                        entry.push_str(&format!(" · {}, {} · {}%", d.x, d.y, d.scale));
                    }
                    log = log.child(entry);
                }
                log
            }
        };
        let page = v_flex()
            .gap_3()
            .min_w_0()
            .when(wide, |d| d.flex_1())
            .child(content)
            .when(self.preferences.is_none(), |d| {
                d.child(ui::notice(self.tr(
                    "Settings last until this window closes.",
                    "Los ajustes duran hasta cerrar la ventana.",
                )))
            })
            .when_some(self.preferences.as_ref(), |d, p| {
                let matches_saved = p.previous.as_ref().is_some_and(|bytes| *bytes == self.viewer_snapshot(cx));
                d.child(ui::notice(self.tr(
                    "Only viewer settings are saved, separately from the editor.",
                    "Solo se guardan los ajustes del visor, aparte del editor.",
                )))
                .child(
                    ui::secondary("web53-write-settings")
                        .label(if p.pending {
                            self.tr("Saving…", "Guardando…")
                        } else {
                            self.tr("Save viewer settings", "Guardar ajustes del visor")
                        })
                        .disabled(p.pending || (matches_saved && p.save_error.is_none()))
                        .on_click(cx.listener(|s, _, w, cx| s.save_preferences(w, cx))),
                )
                .when_some(p.save_error.as_ref(), |d, err| d.child(ui::notice(err)))
                .when(p.saved_here && !p.pending && p.save_error.is_none(), |d| {
                    d.child(ui::notice(if matches_saved {
                        self.tr("Viewer settings saved.", "Ajustes del visor guardados.")
                    } else {
                        self.tr("Unsaved viewer changes.", "Cambios del visor sin guardar.")
                    }))
                })
            });
        let layout = if wide {
            h_flex().items_start().gap(px(24.))
        } else {
            v_flex().gap_3()
        };
        layout.w_full().child(tabs).child(page)
    }

    fn reset_settings_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        ui::quiet("web53-reset-settings")
            .track_focus(&self.controls.reset)
            .disabled(self.preferences.as_ref().is_some_and(|p| p.pending))
            .label(self.tr("Reset settings", "Restablecer ajustes"))
            .on_click(cx.listener(|s, _, w, cx| {
                s.controls.reset.focus(w, cx);
                s.dialog(Panel::Reset, w, cx);
            }))
    }

    fn confirm(&mut self, panel: Panel, w: &mut Window, cx: &mut Context<Self>) {
        let ok = match panel {
            Panel::CoreReview(generation, saved, draft) => {
                self.save_core(generation, saved, draft, w, cx);
                return;
            }
            Panel::Review(review) => self.model.confirm(review),
            Panel::Discard(key) if key == self.model.current => {
                let work = self.model.edit();
                work.draft = work.saved;
                self.model.reference = None;
                true
            }
            Panel::Reset => {
                self.set_language(false);
                self.guide = false;
                self.motion = !self.settings.system_reduced;
                cx.set_reduce_motion(!self.motion);
                self.settings = Settings::new(w, cx);
                self.controls.reset_input();
                self.default_frame(w, cx);
                true
            }
            _ => false,
        };
        self.reconcile(w, cx);
        if !ok {
            self.message = self
                .tr(
                    "Selection changed. Nothing was saved.",
                    "La selección cambió. No se guardó nada.",
                )
                .into();
        }
        w.refresh();
        cx.notify();
    }

    pub(super) fn dialog(&mut self, panel: Panel, w: &mut Window, cx: &mut Context<Self>) {
        self.controls.quick = matches!(panel, Panel::Quick);
        match panel {
            Panel::Settings => self.settings.page = 0,
            Panel::Keys => {
                self.controls.typed = self.finder.read(cx).value().chars().take(50).collect();
                self.finder.focus_handle(cx).focus(w, cx);
            }
            Panel::Find => {
                self.finder_scroll.set_offset(Default::default());
                self.finder.update(cx, |input, cx| input.set_value("", w, cx));
            }
            _ => {}
        }
        self.drag = None;
        let entity = cx.entity();
        let first = Cell::new(true);
        let close_focus = cx.focus_handle();
        let core_scroll = ScrollHandle::new();
        self.controls.core_scroll = matches!(panel, Panel::CoreReview(..))
            .then(|| core_scroll.clone());
        w.open_dialog(cx,move |dialog,w,cx|{
            entity.update(cx,|s,cx|{
                s.finding = matches!(panel, Panel::Find);
                if first.replace(false) {
                    match panel {
                        Panel::Quick=>s.controls.quick_first.focus(w,cx),
                        Panel::Find=>s.finder.focus_handle(cx).focus(w,cx),
                        Panel::Keys=>s.controls.keys[0].focus(w,cx),
                        Panel::Settings=>s.controls.settings_tab.focus(w,cx),
                        _=>close_focus.focus(w,cx),
                    }
                }

                let settings=matches!(panel,Panel::Settings);
                let wide=settings && f32::from(w.viewport_size().width)>700.;
                let (title,content,action)=match panel {
                    Panel::Quick=>(s.tr("Azazel menu","Menú de Azazel"),s.quick_body(cx),None),
                    Panel::CoreReview(_,saved,draft)=>(s.tr("Review Core changes","Revisar cambios de Core"),
                        s.changes(saved,draft),Some(s.tr("Save Canvas.ini","Guardar Canvas.ini"))),
                    Panel::Settings=>(s.tr("Settings","Configuración"),s.settings_body(wide,cx),None),
                    Panel::Controller=>(s.tr("Controller guide","Guía del mando"),s.controller_body(cx),None),
                    Panel::Find=>(s.tr("Go to destination","Ir a destino"),s.finder_body(cx),None),
                    Panel::Keys=>(s.tr("Enter search text","Escribe la búsqueda"),s.keyboard_body(cx),None),
                    Panel::Help=>(s.tr("Keyboard shortcuts","Atajos de teclado"),v_flex().gap_2()
                        .child(if s.core().is_some() {s.tr("← / →  Change character, or browse on the strip and during loads.","← / →  Cambiar personaje o recorrer la tira y las cargas.")}
                            else {s.tr("← / →  Browse","← / →  Recorrer")})
                        .child(s.tr("Tab  Focus    Enter  Select","Tab  Enfocar    Intro  Elegir"))
                        .child(s.tr("F  Focus    Y  Compare    Esc  Back","F  Enfoque    Y  Comparar    Esc  Volver"))
                        .child(s.tr("G  Library    C  Immersive    Ctrl K  Find","G  Biblioteca    C  Visor    Ctrl K  Buscar"))
                        .child(s.tr("Ctrl S  Review save    Ctrl ,  Settings","Ctrl S  Revisar guardado    Ctrl ,  Ajustes")),None),
                    Panel::Reset=>(s.tr("Reset settings?","¿Restablecer ajustes?"),
                        div().child(s.tr("Artwork and activity are kept.","Se conservan las obras y la actividad.")),
                        Some(s.tr("Reset","Restablecer"))),
                    Panel::Discard(key)=>(s.tr("Discard this draft?","¿Descartar este borrador?"),
                        div().child(format!("{} · {}",s.model.names[key.owner],SCENES[key.scene].1)),
                        Some(s.tr("Discard","Descartar"))),
                    Panel::Review(review)=>{
                        let work=s.model.work(review.key);
                        let target=if review.restore {work.previous.unwrap_or(work.saved)} else {work.draft};
                        let title=if review.restore {s.tr("Restore the previous version?","¿Restaurar la versión anterior?")}
                            else {s.tr("Save in this session?","¿Guardar en esta sesión?")};
                        let verb=if review.restore {s.tr("Restore","Restaurar")} else {s.tr("Save","Guardar")};
                        let content=v_flex().gap_2()
                            .child(format!("{} · {} · {}",s.model.names[review.key.owner],SCENES[review.key.scene].1,s.look(target.look)))
                            .when(s.model.can_move(), |d| d.child(format!("X {} px · Y {} px · {}%",target.x,target.y,target.scale)))
                            .when(review.restore && work.dirty(),|d|d.child(s.tr("This replaces the unsaved draft.","Se sustituirá el borrador sin guardar.")))
                            .child(s.tr("Only this session changes. The previous copy remains available. Game files are unchanged.",
                                "Solo cambia esta sesión. Se conserva la copia anterior. No se modifican archivos del juego."));
                        (title,content,Some(verb))
                    }
                };
                let close=if action.is_some() || matches!(panel,Panel::Keys){s.tr("Cancel","Cancelar")}else{s.tr("Done","Listo")};
                let mut footer=h_flex().w_full().items_center().flex_wrap().justify_end().gap_2()
                    .when(s.controls.active && matches!(panel, Panel::CoreReview(..)), |row| {
                        row.child(div().text_sm().child(format!("{} · {}", s.glyph("LB RB"), s.tr("Scroll", "Desplazar"))))
                    })
                    .when(settings,|d|d.child(div().text_sm().text_color(rgb(SOFT)).child(if session::INTERNAL {
                        "Azazel Canvas · 5.3.16"
                    } else {
                        concat!("Azazel Canvas · ", env!("CARGO_PKG_VERSION"))
                    }))
                        .child(div().flex_1()).child(s.reset_settings_button(cx)))
                    .child(ui::secondary("web53-close").label(close)
                    .track_focus(&close_focus)
                    .on_click(|_,w,cx|w.close_dialog(cx)));
                if let Some(label)=action {
                    footer=footer.child(ui::accent("web53-confirm",label,cx).on_click(cx.listener(move |s,_,w,cx|{
                        w.close_dialog(cx); s.confirm(panel,w,cx);
                        if !matches!(panel,Panel::Reset | Panel::CoreReview(..)) {s.initial_focus(w,cx);}
                    })));
                }
                let width=if settings {px((f32::from(w.viewport_size().width)-40.).min(850.))}else{ui::dialog_width(w)};
                let height=(f32::from(w.viewport_size().height)-104.).clamp(230.,728.);
                let keys = core_scroll.clone();
                let footer = footer.when(matches!(panel, Panel::CoreReview(..)), |d| d.on_key_down(move |e,w,cx| {
                        if scroll_keys_for(&keys, e.keystroke.key.as_str()) { w.refresh(); cx.stop_propagation(); }
                    }));
                dialog.title(title).width(width).overlay_closable(action.is_none())
                    .when(settings,|d|d.centered().h(px(height)))
                    .entrance(gpui::component::dialog::DialogEntrance::FadeSlide)
                    .child(ui::dialog_body(w).when(settings,|d|d.h(px(height-148.)).max_h(px(height-148.)))
                        .when(s.finding, |d| d.track_scroll(&s.finder_scroll))
                        .when(matches!(panel,Panel::CoreReview(..)), |d| d.track_scroll(&core_scroll))
                        .on_any_mouse_down(cx.listener(|s,_,_,cx|s.pointer_input(cx)))
                        .on_scroll(cx.listener(|s,_,_,cx|s.pointer_input(cx))).child(content)).footer(footer)
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{Preferences, Value, json};

    #[test]
    fn loading_settings_does_not_write_and_rejects_invalid_or_future_data() {
        fn no_write(_: Option<&[u8]>, _: &[u8]) -> std::io::Result<()> {
            panic!("loading must be read-only")
        }
        let valid = json!({"schema":1,"spanish":true,"guide":false,"auto":false,"library":false,"reduced":true,
            "frame":1920,"glass":15,"radius":14,"glyphs":0,"sensitivity":100});
        let load =
            |value: &Value| Preferences::load(Some(value.to_string().into_bytes()), no_write);
        assert!(load(&valid).is_ok());
        let mut shortcuts = valid.clone();
        shortcuts["schema"] = json!(2);
        shortcuts["menuKey"] = json!(3);
        shortcuts["menuPad"] = json!(0);
        assert!(load(&shortcuts).is_ok());
        shortcuts["menuKey"] = json!(4);
        assert!(load(&shortcuts).is_err());
        shortcuts["menuKey"] = json!(0);
        shortcuts["menuPad"] = json!("custom");
        assert!(load(&shortcuts).is_err());
        for (field, value) in [
            ("schema", json!(2)),
            ("frame", json!(3841)),
            ("guide", json!(0)),
            ("sensitivity", json!(-1)),
            ("extra", json!(true)),
        ] {
            let mut invalid = valid.clone();
            invalid[field] = value;
            assert!(load(&invalid).is_err());
        }
    }
}
