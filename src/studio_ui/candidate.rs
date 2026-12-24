use crate::{
    frame53,
    studio_ui::{self as ui, Section},
};
use frame53::{CYAN, DISPLAY, GROUND, INK, Layout, PANEL, SOFT, button, glyph};
use gpui::component::{
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu, PopupMenuItem},
    scroll::ScrollableElement,
    slider::{Slider, SliderEvent, SliderState},
};
use gpui::{component::*, prelude::FluentBuilder, *};
use std::{io, sync::Arc, time::Duration};
#[path = "library53.rs"]
mod collections;
#[path = "input53.rs"]
mod controls;
#[cfg(feature = "desktop")]
#[path = "game_focus.rs"]
mod game_focus;
#[path = "installed53.rs"]
pub(crate) mod installed;
#[cfg(feature = "desktop")]
use azazel_canvas::library::core_settings;
#[cfg(not(feature = "desktop"))]
#[path = "..\\library\\core_settings.rs"]
mod core_settings;
#[path = "core53.rs"]
pub(crate) mod core_ui;
use installed::Connection;
#[path = "dialogs53.rs"]
mod dialogs;
#[path = "pad53.rs"]
pub mod pad;
#[path = "session53.rs"]
pub(crate) mod session;
#[path = "viewer53.rs"]
mod viewer;
use controls::Target;
use dialogs::Panel;
pub use dialogs::Preferences;
use session::SCENES;
use session::{Draft, Filter, GLOBALS, Key, Reference, Session, Source};

// GPUI buttons click on key-up. Window::dispatch_keystroke sends only key-down.
pub(crate) fn control_stroke(key: &'static str) -> [PlatformInput; 2] {
    let keystroke = Keystroke::parse(key).expect("fixed GPUI control key");
    [
        PlatformInput::KeyDown(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        }),
        PlatformInput::KeyUp(KeyUpEvent { keystroke }),
    ]
}

const RATIOS: [(&str, u32); 6] = [
    ("4:3", 1440),
    ("16:10", 1728),
    ("16:9", 1920),
    ("21:9", 2520),
    ("43:18", 2580),
    ("32:9", 3840),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layer {
    Both,
    Background,
    Character,
}

struct Preview {
    layer: Layer,
    transparency: Entity<SliderState>,
    adjusting: bool,
    checker: std::cell::OnceCell<Arc<RenderImage>>,
    ratio: Entity<SliderState>,
    divider: Entity<SliderState>,
    axes: [Entity<SliderState>; 3],
    focus_mode: bool,
    rail: ScrollHandle,
}

struct Workspace {
    visual: core_ui::Studio,
    saved_activity: Vec<dialogs::Receipt>,
    confirming_close: bool,
    controls: controls::Controls,
    preferences: Option<Preferences>,
    section: Section,
    spanish: bool,
    guide: bool,
    focus: FocusHandle,
    scroll: [ScrollHandle; 3],
    samples: Option<Samples>,
    installed: Option<installed::State>,
    preview: Preview,
    model: Session,
    finder: Entity<InputState>,
    finder_scroll: ScrollHandle,
    finding: bool,
    settings: dialogs::Settings,
    motion: bool,
    transition: usize,
    hovered: Option<Key>,
    reorder: usize,
    drag: Option<(Point<Pixels>, Draft)>,
    message: String,
}

struct Samples {
    art: [[Arc<Image>; 3]; 3],
    backgrounds: [[Arc<Image>; 3]; 3],
}

#[cfg(windows)]
fn system_reduced_motion() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut i32, flags: u32) -> i32;
    }
    let mut enabled = 0;
    // SPI_GETCLIENTAREAANIMATION writes one BOOL; no preference is modified.
    if unsafe { SystemParametersInfoW(0x1042, 0, &mut enabled, 0) } == 0 {
        eprintln!(
            "Cannot read Windows motion preference: {}. Reducing motion.",
            io::Error::last_os_error()
        );
        return true;
    }
    enabled == 0
}

#[derive(Default)]
pub struct Host {
    #[cfg(not(feature = "desktop"))]
    pub collections: Option<usize>,
    pub poll: Option<fn() -> [Option<pad::Frame>; 4]>,
    pub synthetic: bool,
    pub preferences: Option<Preferences>,
    pub connection: Option<Connection>,
}

pub fn run(width: u32, spanish: bool, title: &'static str, mut host: Host) -> io::Result<()> {
    if !session::INTERNAL && host.connection.is_none() {
        return Err(io::Error::other("Missing collection source"));
    }
    let failure = std::rc::Rc::new(std::cell::RefCell::new(None));
    let errors = failure.clone();
    let samples = (session::INTERNAL && host.connection.is_none()).then(|| Samples {
        art: std::array::from_fn(|n| std::array::from_fn(|look| landscape(n, look, true))),
        backgrounds: std::array::from_fn(|n| {
            std::array::from_fn(|look| sample(n, look, true, false))
        }),
    });
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(move |cx| {
            gpui::init(cx);
            #[cfg(windows)]
            if system_reduced_motion() {
                cx.set_reduce_motion(true);
            }
            gpui::component::set_locale(if spanish { "es" } else { "en" });
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.intercept_keystrokes(|event, w, cx| {
                if event.keystroke.key == "escape" && cx.stop_active_drag(w) {
                    cx.stop_propagation();
                }
            })
            .detach();
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some(title.into()),
                    ..TitleBar::title_bar_options()
                }),
                window_bounds: Some(WindowBounds::centered(
                    None,
                    size(px(width as f32), px(832.)),
                    cx,
                )),
                window_min_size: Some(size(px(400.), px(340.))),
                ..Default::default()
            };
            let opening = gpui::open_window(options, cx, move |w, cx| {
                Theme::change(ThemeMode::Dark, Some(w), cx);
                let travel = rems(5. / f32::from(w.rem_size()).max(1.));
                Theme::update(cx, |theme| {
                    theme.motion.duration_normal = Duration::from_millis(160);
                    theme.motion.distance_short = travel;
                });
                let view = cx.new(|cx: &mut Context<Workspace>| {
                    let finder = cx.new(|cx| InputState::new(w, cx));
                    cx.subscribe_in(&finder, w, |s, _, event: &InputEvent, w, cx| {
                        if matches!(event, InputEvent::Change) {
                            w.refresh();
                        }
                        if matches!(event, InputEvent::PressEnter { .. })
                            && w.has_active_dialog(cx)
                            && s.finder.focus_handle(cx).is_focused(w)
                            && let Some(key) = s.search(cx).first().copied()
                        {
                            s.go_to(key, w, cx);
                        }
                        cx.notify();
                    })
                    .detach();
                    let seed = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos() as u64;
                    Workspace {
                        visual: Default::default(),
                        saved_activity: Vec::new(),
                        confirming_close: false,
                        controls: controls::Controls::new(&host, cx),
                        preferences: host.preferences.take(),
                        section: if host.connection.is_some() {
                            Section::Library
                        } else {
                            Section::Immersive
                        },
                        spanish,
                        guide: false,
                        focus: cx.focus_handle(),
                        scroll: Default::default(),
                        samples,
                        preview: Preview::new(w, cx),
                        model: if !session::INTERNAL || host.connection.is_some() {
                            Session::connected(seed)
                        } else {
                            #[cfg(not(feature = "desktop"))]
                            let demo = host.collections.map(Session::synthetic);
                            #[cfg(feature = "desktop")]
                            let demo: Option<Session> = None;
                            demo.unwrap_or_else(|| Session::new(seed))
                        },
                        installed: host.connection.take().map(installed::State::new),
                        finder,
                        finder_scroll: ScrollHandle::new(),
                        finding: false,
                        settings: dialogs::Settings::new(w, cx),
                        motion: !cx.reduce_motion(),
                        transition: 0,
                        hovered: None,
                        reorder: 0,
                        drag: None,
                        message: String::new(),
                    }
                });
                view.update(cx, |s, cx| {
                    s.apply_preferences(spanish, w, cx);
                    if s.installed.is_some() {
                        cx.observe_window_activation(w, |_, w, cx| {
                            if w.is_window_active() && w.is_visible() { cx.notify(); }
                        }).detach();
                        cx.observe_window_visibility(w, |_, visibility, w, cx| {
                            if visibility.is_visible() && w.is_window_active() { cx.notify(); }
                        }).detach();
                        s.refresh_installed(cx);
                    }
                    s.start_controls(host, w, cx);
                });
                let weak = view.downgrade();
                w.on_window_should_close(cx, move |w, cx| {
                    weak.update(cx, |s, cx| s.request_close(w, cx)).unwrap_or(true)
                });
                view.focus_handle(cx).focus(w, cx);
                view
            });
            cx.spawn(async move |cx| {
                if let Err(err) = opening.await {
                    *errors.borrow_mut() = Some(io::Error::other(format!(
                        "Cannot open the preview: {err:#}"
                    )));
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
    failure.borrow_mut().take().map_or(Ok(()), Err)
}

pub fn landscape(index: usize, look: usize, panorama: bool) -> Arc<Image> {
    sample(index, look, panorama, true)
}

fn sample(index: usize, look: usize, panorama: bool, subject: bool) -> Arc<Image> {
    let sky = [[38, 76, 110], [109, 67, 85], [30, 94, 102]][index];
    let [sky, ridge, sun] = [sky, [15, 32, 53], [245, 210, 155]].map(|rgb| grade(rgb, look));
    let margin = if panorama { 320 } else { 0 };
    let pixels = image::RgbaImage::from_fn(640 + margin * 2, 360, |x, y| {
        let x = x.saturating_sub(margin).min(639);
        let edge = 195 + ((x + index as u32 * 86) % 310).abs_diff(155) / 2;
        let rgb = if y > edge {
            ridge
        } else if subject && x.abs_diff(345).pow(2) + y.abs_diff(120).pow(2) < 58 * 58 {
            sun
        } else {
            sky
        };
        image::Rgba([rgb[0], rgb[1], rgb[2], 255])
    });
    let mut png = io::Cursor::new(Vec::new());
    pixels
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("synthetic PNG");
    Arc::new(Image::from_bytes(ImageFormat::Png, png.into_inner()))
}

fn grade(rgb: [u8; 3], look: usize) -> [u8; 3] {
    if look == 0 {
        return rgb;
    }
    let [r, g, b] = rgb.map(f32::from);
    let values = if look == 1 {
        let sepia = [
            0.393 * r + 0.769 * g + 0.189 * b,
            0.349 * r + 0.686 * g + 0.168 * b,
            0.272 * r + 0.534 * g + 0.131 * b,
        ];
        std::array::from_fn(|i| rgb[i] as f32 * 0.72 + sepia[i] * 0.28)
    } else {
        [r, g, b].map(|v| (v * 0.7 - 127.5) * 1.1 + 127.5)
    };
    let luminance = values[0] * 0.213 + values[1] * 0.715 + values[2] * 0.072;
    std::array::from_fn(|i| {
        let delta = values[i] - luminance;
        let value = if look == 1 {
            (luminance + delta * 1.32) * 1.04
        } else {
            ((luminance + delta * 0.85) * 159. + [24., 61., 136.][i] * 96.) / 255.
        };
        value.round() as u8
    })
}

impl Focusable for Workspace {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

fn slider(cx: &mut Context<Workspace>, min: f32, max: f32, value: f32) -> Entity<SliderState> {
    let slider = cx.new(|_| {
        SliderState::new()
            .max(max)
            .min(min)
            .step(1.)
            .default_value(value)
    });
    cx.observe(&slider, |_, _, cx| cx.notify()).detach();
    slider
}

impl Preview {
    fn new(w: &Window, cx: &mut Context<Workspace>) -> Self {
        let axes = [
            slider(cx, -650., 650., 0.),
            slider(cx, -420., 180., 0.),
            slider(cx, 45., 160., 100.),
        ];
        for (axis, state) in axes.iter().enumerate() {
            cx.subscribe_in(state, w, move |s, _, event: &SliderEvent, w, cx| {
                if let SliderEvent::Change(value) = event
                    && s.section == Section::Studio
                    && s.model.can_move()
                    && s.model.reference.is_none()
                {
                    let d = &mut s.model.edit().draft;
                    let mut values = [d.x, d.y, d.scale];
                    values[axis] = value.start().round() as i32;
                    d.adjust(values[0], values[1], values[2]);
                    if s.model.filter == Filter::Edited && !s.model.work(s.model.current).dirty() {
                        s.reconcile(w, cx);
                    }
                    cx.notify();
                }
            })
            .detach();
        }
        let ratio = slider(cx, 1440., 3840., 1920.);
        cx.subscribe(&ratio, |s, _, event: &SliderEvent, cx| {
            if matches!(event, SliderEvent::Change(_)) {
                s.settings.auto = false;
                cx.notify();
            }
        })
        .detach();
        let transparency = slider(cx, 0., 100., 0.);
        cx.subscribe(&transparency, |s, _, event: &SliderEvent, cx| {
            match event {
                SliderEvent::Change(v) => {
                    s.change_transparency(v.start().round() as i32, cx);
                    s.preview.adjusting = true;
                }
                SliderEvent::Release(_) => s.preview.adjusting = false,
            }
        }).detach();
        Self {
            transparency,
            adjusting: false,
            checker: Default::default(),
            layer: Layer::Both,
            axes,
            ratio,
            divider: slider(cx, 0., 100., 50.),
            focus_mode: false,
            rail: ScrollHandle::new(),
        }
    }

    fn tools(&self, s: &Workspace, l: &Layout, cx: &mut Context<Workspace>) -> Div {
        let mut row = h_flex()
            .items_center()
            .gap(px(if l.stacked { 2. } else { 6. }));
        let icon_width = if l.small { 32. } else if l.width <= 950. { 34. } else { 42. };
        let search_width = if l.viewport > 1080. { 94. } else { icon_width };
        if !l.stacked && s.section == Section::Library {
            row = row.child(div().w(px(search_width)).h(px(40.)).window_control_area(WindowControlArea::Drag));
        }
        for (i, (label, path)) in [
            (s.tr("Controller guide", "Guía del mando"), "M7 6h10q3 0 4 6l1 5q0 4-4 1l-3-3H9l-3 3q-4 3-4-1l1-5q1-6 4-6ZM6 11h4M8 9v4m7-1h.1m2-2h.1"),
            (s.tr("Find a destination", "Buscar destino"), "M17 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0m-2 5 6 6"),
            (s.tr("Settings", "Ajustes"), "M10 2h4l.6 2.7 2 .9 2.4-1.3 2.7 2.8-1.4 2.4.8 1.6 1.9.5v3l-2.5.7-.8 1.7 1 2-2.8 2.4-2.2-1.3-1.6.6L14 23h-4l-.7-2.7-1.8-.8-2.2 1.2-2.7-2.8 1.3-2.2-.7-1.8L1 13.3v-3l2.5-.7.8-1.8L3 5.7 6 3.2l2.1 1.4 1.4-.5ZM16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0"),
            (s.tr("Keyboard shortcuts", "Atajos de teclado"), "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0M9 9a3 3 0 1 1 4 3q-1 .5-1 2m0 3h.01"),
        ].into_iter().enumerate() {
            let shortcut = i == 1 && l.viewport > 1080.;
            let width = if i == 1 { search_width } else { icon_width };
            let panel = [Panel::Controller, Panel::Find, Panel::Settings, if s.controls.active {Panel::Controller} else {Panel::Help}][i];
            if i == 1 && s.section == Section::Library { continue; }
            row = row.child(button(("web53-tool", i), label, cx).w(px(width)).tooltip(label)
                .pad_target(&s.controls,&s.controls.tools[i])
                .on_click(cx.listener(move |s, _, w, cx| {
                    s.controls.tools[i].focus(w,cx);
                    s.dialog(panel, w, cx);
                }))
                .child(h_flex().size_full().items_center().justify_center().gap(px(7.))
                    .when(i == 1, |d| d.rounded(px(10.)).border_1().border_color(rgb(0x2a3a49)))
                    .child(glyph(path, 19., SOFT))
                    .when(shortcut, |d| d.text_size(px(12.5)).child(if s.controls.active {s.glyph("Menu")} else {"Ctrl K"}))));
        }
        row
    }

    fn title(&self, s: &Workspace, l: &Layout, cx: &mut Context<Workspace>) -> Div {
        let key = s.model.current;
        let (code, title) = SCENES[key.scene];
        let work = s.model.work(key);
        let names = h_flex()
            .items_center()
            .flex_wrap()
            .gap(px(if l.small { 6. } else { 17. }))
            .child(
                div()
                    .font_family(DISPLAY)
                    .font_semibold()
                    .text_size(px(26.4))
                    .child(title),
            )
            .child(h_flex().items_center().gap_1()
                .when(s.can_switch(), |d| d.child(s.character_button(false, cx)))
                .child(
                    div()
                        .font_family("Sitka Text")
                        .italic()
                        .text_size(px(16.))
                        .text_color(rgb(0xc1d2de))
                        .child(if s.native_art(key) { s.tr("Game original", "Original del juego").into() } else { s.model.names[key.owner].clone() }),
                )
                .when(s.can_switch(), |d| d.child(s.character_button(true, cx))));
        let meta = h_flex()
            .items_center()
            .gap(px(12.))
            .text_size(px(14.))
            .text_color(rgb(SOFT))
            .child(div().font_family(DISPLAY).child(format!(
                "{code} · {}",
                if key.panel() {
                    s.tr("Panels", "Paneles")
                } else if !key.loading() {
                    s.tr("Menus", "Menús")
                } else {
                    s.tr("Loading", "Cargas")
                }
            )))
            .child(div().rounded_full().size(px(6.)).bg(rgb(CYAN)))
            .child(if s.native_art(key) {
                s.tr("No native image in Mods", "Sin imagen original en Mods")
            } else if code == "E3" && s.model.direct_view() {
                s.tr("Estimated position", "Posición estimada")
            } else if s.model.preview_only(key) {
                s.tr("Individual preview only", "Solo vista individual")
            } else if work.dirty() {
                s.tr("Edited", "Editada")
            } else {
                if s.model.installed {
                    s.tr("Preview", "Vista previa")
                } else {
                    s.tr("Session copy", "Copia de sesión")
                }
            });
        let favorite = work.favorite;
        let compare = if s.model.reference.is_some() {
            s.tr("Exit compare", "Salir")
        } else {
            s.tr("Compare", "Comparar")
        };
        let save = if s.core().is_some() {
            if s.section == Section::Studio { s.tr("Done", "Listo") } else { s.tr("Customize", "Personalizar") }
        } else if work.dirty() {
            s.tr("Save changes", "Guardar cambios")
        } else {
            s.tr("Collections", "Colecciones")
        };
        let actions = h_flex()
            .items_center()
            .gap(px(7.))
            .when(l.compact, |d| d.w_full())
            .child(
                button("web53-fav", s.tr("Favorite", "Favorito"), cx)
                    .pad_target(&s.controls, &s.controls.favorite)
                    .toggled(favorite)
                    .w(px(42.))
                    .rounded(px(10.))
                    .bg(rgb(PANEL))
                    .child(glyph(
                        "M12 21 4 13C-3 5 7 0 12 7c5-7 15-2 8 6Z",
                        19.,
                        if favorite { CYAN } else { INK },
                    ))
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.model.edit().favorite ^= true;
                        s.reconcile(w, cx);
                        cx.notify();
                    })),
            )
            .child(
                button("web53-compare", compare, cx)
                    .pad_target(&s.controls, &s.controls.compare)
                    .toggled(s.model.reference.is_some())
                    .on_click(cx.listener(|s, _, w, cx| s.compare(w, cx)))
                    .rounded(px(10.))
                    .bg(rgb(PANEL))
                    .px(px(10.))
                    .child(glyph("M12 2v20M9 5H3v14h6m6-14h6v14h-6", 19., INK))
                    .when(!s.spanish || !l.small, |b| b.label(compare)),
            )
            .when(l.compact, |d| d.child(div().flex_1()))
            .child(
                button("web53-save", save, cx)
                    .pad_target(&s.controls, &s.controls.save)
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.controls.save.focus(w, cx);
                        if s.core().is_some() {
                            s.navigate(if s.section == Section::Studio { Section::Immersive } else { Section::Studio }, w, cx);
                        } else if let Some(review) = s.model.review(false) {
                            s.dialog(Panel::Review(review), w, cx);
                        } else {
                            s.navigate(Section::Library, w, cx);
                        }
                    }))
                    .w(px(if s.spanish { 163. } else { 145. }))
                    .child(
                        h_flex()
                            .size_full()
                            .items_center()
                            .justify_center()
                            .rounded(px(10.))
                            .bg(rgb(CYAN))
                            .text_color(rgb(0x09211f))
                            .font_semibold()
                            .child(save),
                    ),
            );
        h_flex()
            .w_full()
            .flex_none()
            .flex_wrap()
            .justify_between()
            .items_center()
            .gap(px(12.))
            .child(
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(12.))
                    .when(l.small, |d| d.flex_col().items_start().gap(px(6.)))
                    .child(names)
                    .child(meta),
            )
            .child(actions)
    }

    fn viewer(&self, s: &Workspace, l: &Layout, cx: &mut Context<Workspace>) -> Div {
        let pixels = self.ratio.read(cx).value().start().round() as u32;
        let format = RATIOS.iter().find(|r| r.1 == pixels).map_or_else(
            || format!("{:.3}:1", pixels as f32 / 1080.),
            |r| r.0.to_owned(),
        );
        let key = s.model.current;
        let (width, height) = l.window(pixels);
        let transparency = s.transparency(cx);
        let grid = || img(self.checker.get_or_init(|| {
            let grid = image::RgbaImage::from_fn(512, 288, |x, y| {
                let v = if (x / 6 + y / 6) % 2 == 0 { 37 } else { 51 };
                image::Rgba([v + 8, v + 4, v, 255])
            });
            Arc::new(RenderImage::new([image::Frame::new(grid)]))
        }).clone()).absolute().left_0()
            .top(px((l.stage - height) / 2.)).w(px(l.width)).h(px(height)).object_fit(ObjectFit::Cover);
        // Blending the checker over the final composite avoids fading each overlapping layer.
        let available = s.installed.as_ref().is_none_or(|state| state.available(key, s.art_draft(key).look));
        let fade = transparency > 0 && !s.native_art(key) && available;
        let mut art = div().relative().size_full().when(fade, |d| d.child(grid()))
            .when(!fade || transparency < 100, |d| d.child(s.panorama(
            key,
            s.art_draft(key),
            l,
            height,
            width,
            s.visible_layer(),
        ))).when(fade && transparency < 100, |d| d.child(grid().opacity(transparency as f32 / 100.)));
        if let Some(reference) = s.model.reference {
            let (left, draft) = s.model.comparison_art(reference);
            let original = if let Some(state) = &s.installed
                && s.core().is_some() && matches!(reference, Reference::Other(_)) {
                state.draw(left, draft, l, (width, height), s.core_layer(left), s.spanish, false)
            } else {
                s.panorama(left, draft, l, height, width, s.core_layer(left))
            };
            let split =
                (l.width - width) / 2. + width * self.divider.read(cx).value().start() / 100.;
            let origin = std::rc::Rc::new(std::cell::Cell::new(None::<f32>));
            let measured = origin.clone();
            let set_split =
                move |s: &mut Workspace, x: Pixels, w: &mut Window, cx: &mut Context<Workspace>| {
                    if let Some(left) = origin.get() {
                        let value = ((f32::from(x) - left) * 100. / width)
                            .round()
                            .clamp(0., 100.);
                        s.preview
                            .divider
                            .update(cx, |state, cx| state.set_value(value, w, cx));
                    }
                };
            let press = set_split.clone();
            art = art
                .on_children_prepainted(move |bounds, _, _| {
                    measured.set(
                        bounds.first().map(|b| {
                            f32::from(b.origin.x) + (f32::from(b.size.width) - width) / 2.
                        }),
                    );
                })
                .cursor(CursorStyle::ResizeLeftRight)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |s, e: &MouseDownEvent, w, cx| press(s, e.position.x, w, cx)),
                )
                .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, w, cx| {
                    if e.pressed_button == Some(MouseButton::Left) {
                        set_split(s, e.position.x, w, cx);
                    }
                }))
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .h_full()
                        .w(px(split))
                        .bg(rgb(0x060c10))
                        .overflow_hidden()
                        .child(original),
                )
                .child(
                    div()
                        .absolute()
                        .top(px((l.stage - height) / 2.))
                        .left(px(split - 1.))
                        .w(px(2.))
                        .h(px(height))
                        .bg(rgb(INK)),
                )
                .child(
                    h_flex()
                        .absolute()
                        .left(px(split - 16.))
                        .top(px(l.stage / 2. - 16.))
                        .size(px(32.))
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(rgb(INK))
                        .child(glyph("M9 8l-4 4 4 4m6-8 4 4-4 4", 19., GROUND)),
                );
        } else if s.section == Section::Studio && s.model.can_move() && !self.focus_mode {
            art = art
                .cursor_crosshair()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, e: &MouseDownEvent, _, _| {
                        s.drag = Some((e.position, s.model.work(s.model.current).draft));
                    }),
                )
                .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, w, cx| {
                    if e.pressed_button != Some(MouseButton::Left) {
                        s.drag = None;
                        return;
                    }
                    if let Some((origin, d)) = s.drag {
                        let k = 1080. / height;
                        let x = d.x + (f32::from(e.position.x - origin.x) * k).round() as i32;
                        let y = d.y + (f32::from(e.position.y - origin.y) * k).round() as i32;
                        s.model.edit().draft.adjust(x, y, d.scale);
                        s.reconcile(w, cx);
                        cx.notify();
                    }
                }))
                .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, _| s.drag = None))
                .on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, _| s.drag = None));
        }
        let art = if s.motion && s.transition > 0 && available && !self.adjusting && s.model.reference.is_none() {
            art.with_animation(
                ("web53-art", s.transition),
                Animation::new(Duration::from_millis(120))
                    .with_easing(gpui::component::animation::cubic_bezier(0., 0., 0.58, 1.)),
                |d, t| d.opacity(0.90 + 0.10 * t),
            )
            .into_any_element()
        } else {
            art.into_any_element()
        };
        let mut stage = frame53::stage(
            l,
            pixels,
            art,
            s.guide,
            format!(
                "{} · {} · {format}",
                if s.native_art(key) { s.tr("Game original","Original del juego") } else { &s.model.names[key.owner] }, SCENES[key.scene].1
            ),
        );
        let side = if l.compact { 36. } else { 44. };
        let inset = px(if l.compact { 6. } else { 18. });
        let can_step = s.model.filtered().len() >= 2;
        for (i, (label, path)) in [
            (s.tr("Previous", "Anterior"), "m15 5-7 7 7 7"),
            (s.tr("Next", "Siguiente"), "m9 5 7 7-7 7"),
        ]
        .into_iter()
        .enumerate()
        {
            if !can_step {
                break;
            }
            stage = stage.child(
                div()
                    .absolute()
                    .top(px((l.stage - side) / 2.))
                    .when(i == 0, |d| d.left(inset))
                    .when(i == 1, |d| d.right(inset))
                    .child(
                        button(("web53-arrow", i), label, cx)
                            .pad_target(&s.controls, &s.controls.arrows[i])
                            .size(px(side))
                            .rounded(px(side / 2.))
                            .overflow_hidden()
                            .bg(rgba(0x071419d9))
                            .child(glyph(path, 19., INK))
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.step(i == 1, w, cx);
                            })),
                    ),
            );
        }
        let offset = px(if l.compact { 8. } else { 16. });
        let size = px(if l.small { 34. } else { 38. });
        stage = stage
            .child(
                h_flex()
                    .absolute()
                    .top(offset)
                    .right(offset)
                    .gap(px(6.))
                    .child(
                        button(
                            "web53-thirds",
                            s.tr("Rule of thirds", "Regla de tercios"),
                            cx,
                        )
                        .pad_target(&s.controls, &s.controls.guide)
                        .size(size)
                        .bg(rgba(0x071419d9))
                        .toggled(s.guide)
                        .child(glyph(
                            "M3 3h18v18H3ZM9 3v18m6-18v18M3 9h18M3 15h18",
                            19.,
                            if s.guide { CYAN } else { INK },
                        ))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.guide = !s.guide;
                            cx.notify();
                        })),
                    )
                    .child(
                        button("web53-focus", s.tr("Focus mode", "Modo enfoque"), cx)
                            .pad_target(&s.controls, &s.controls.full)
                            .size(size)
                            .bg(rgba(0x071419d9))
                            .toggled(self.focus_mode)
                            .child(glyph(
                                if self.focus_mode {
                                    "M9 3v6H3m18 0h-6V3M9 21v-6H3m18 0h-6v6"
                                } else {
                                    "M3 9V3h6m6 0h6v6M3 15v6h6m6 0h6v-6"
                                },
                                19.,
                                INK,
                            ))
                            .on_click(cx.listener(|s, _, w, cx| s.toggle_focus_mode(w, cx))),
                    ),
            )
            .child(
                h_flex()
                    .absolute()
                    .left(offset)
                    .bottom(offset)
                    .gap(px(8.))
                    .items_center()
                    .rounded(px(7.))
                    .bg(rgba(0x0a101cd9))
                    .px(px(9.))
                    .py(px(5.))
                    .font_family(DISPLAY)
                    .text_size(px(13.))
                    .child(glyph("M2 4h20v13H2zm6 16h8m-4-3v3", 16., INK))
                    .child(format!("{format} · {pixels} × 1080")),
            );
        let stacked = l.compact || (s.section == Section::Studio && !self.focus_mode);
        let mut presets = h_flex()
            .gap(px(4.))
            .when(stacked, |d| d.w_full().justify_center());
        for (i, (label, value)) in RATIOS.into_iter().enumerate() {
            let active = value == pixels;
            let ratio = self.ratio.clone();
            presets = presets.child(
                button(("web53-ratio", i), label, cx)
                    .pad_target(&s.controls, &s.controls.presets[i])
                    .toggled(active)
                    .h(px(36.))
                    .when(l.compact, |b| b.flex_1().min_w_0())
                    .when(!l.compact, |b| b.w(px(60.)))
                    .when(active, |b| {
                        b.bg(rgb(0x20393f)).border_1().border_color(rgb(0x427e7a))
                    })
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(if active { CYAN } else { SOFT }))
                            .child(label),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.settings.auto = false;
                        ratio.update(cx, |r, cx| r.set_value(value as f32, w, cx));
                    })),
            );
        }
        let mut ticks = h_flex()
            .w_full()
            .flex_none()
            .items_start()
            .justify_between()
            .px(px(8.))
            .h(px(8.));
        for i in 0..=40 {
            ticks = ticks.child(
                div()
                    .flex_none()
                    .w(px(if i % 5 == 0 { 2. } else { 1. }))
                    .h(px(if i % 5 == 0 { 8. } else { 4. }))
                    .bg(rgb(if i % 5 == 0 { CYAN } else { 0x839ead })),
            );
        }
        let controls = h_flex()
            .w_full()
            .flex_none()
            .items_center()
            .when(stacked, |d| d.flex_col())
            .h(px(if stacked { 114. } else { 67. }))
            .gap(px(if stacked { 11. } else { 22. }))
            .rounded_b(px(12.))
            .bg(rgb(0x14202b))
            .px(px(if l.compact { 12. } else { 19. }))
            .py(px(if l.compact { 10. } else { 13. }))
            .child(
                h_flex()
                    .when(stacked, |d| d.w_full())
                    .when(!stacked, |d| d.flex_1())
                    .h(px(41.))
                    .min_w(px(240.))
                    .items_center()
                    .gap(px(12.))
                    .when(!l.small, |d| {
                        d.child(glyph("M2 5h20v14H2ZM7 5v14M17 5v14", 26., CYAN))
                    })
                    .child(
                        v_flex()
                            .flex_none()
                            .line_height(px(19.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(SOFT))
                                    .child(s.tr("Aspect ratio", "Relación de aspecto")),
                            )
                            .child(div().font_family(DISPLAY).text_size(px(19.)).child(format)),
                    )
                    .child(
                        div()
                            .id("ratio-focus")
                            .relative()
                            .track_focus(&s.controls.ranges[0])
                            .child(s.controls.measure(&s.controls.ranges[0]))
                            .flex_1()
                            .flex()
                            .flex_col()
                            .h(px(34.))
                            .min_w_0()
                            .child(
                                div().w_full().h(px(24.)).flex_none().child(
                                    Slider::new(&self.ratio)
                                        .bg(rgb(CYAN))
                                        .text_color(rgb(CYAN))
                                        .accessibility_label(
                                            s.tr("Frame width", "Ancho del encuadre"),
                                        ),
                                ),
                            )
                            .child(ticks),
                    ),
            )
            .child(presets);
        v_flex()
            .w_full()
            .flex_none()
            .child(stage)
            .when(s.model.reference.is_some(), |d| d.child(s.comparison(cx)))
            .child(controls)
    }

    fn rail(&self, s: &Workspace, l: &Layout, cx: &mut Context<Workspace>) -> Div {
        let width = (l.width - 6. + 12.) / l.columns as f32 - 12.;
        let height = width * 9. / 16.;
        let mut rail = h_flex()
            .id("web53-rail")
            .w_full()
            .gap(px(12.))
            .px(px(3.))
            .py(px(4.))
            .flex_none()
            .overflow_x_scroll()
            .track_scroll(&self.rail);
        let rows = s.model.filtered();
        for &key in &rows {
            let (code, name) = SCENES[key.scene];
            let active = s.model.current == key;
            let work = s.model.work(key);
            let suffix = if work.favorite {
                " ★"
            } else if work.dirty() {
                " •"
            } else {
                ""
            };
            let subtitle = if s.native_art(key) {
                "Original"
            } else if matches!(s.model.source, Source::Pack(_)) {
                code
            } else {
                s.model.names[key.owner].as_str()
            };
            let hovered = s.hovered == Some(key);
            let color = if active {
                CYAN
            } else if hovered {
                INK
            } else {
                SOFT
            };
            let art = div()
                .relative()
                .w_full()
                .h(px(height))
                .rounded(px(7.))
                .overflow_hidden()
                .child(s.thumbnail(key, width, height))
                .when(active, |d| {
                    d.child(
                        div()
                            .absolute()
                            .inset_0()
                            .border_2()
                            .rounded(px(7.))
                            .border_color(rgb(CYAN)),
                    )
                    .child(
                        h_flex()
                            .absolute()
                            .top(px(6.))
                            .right(px(6.))
                            .size(px(21.))
                            .rounded_full()
                            .items_center()
                            .justify_center()
                            .bg(rgb(CYAN))
                            .child(glyph("m4 12 5 5L20 6", 15., GROUND)),
                    )
                });
            let tile = v_flex().size_full().gap(px(9.)).child(art).child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .text_color(rgb(color))
                    .text_size(px(14.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(format!("{name}{suffix}")),
                    )
                    .when(
                        l.width > 660. || !matches!(s.model.source, Source::Pack(_)),
                        |d| {
                            d.child(
                                div()
                                    .font_family(DISPLAY)
                                    .text_size(px(12.))
                                    .child(subtitle.to_owned()),
                            )
                        },
                    ),
            );
            let cell = div()
                .id(("web53-hover", key.index()))
                .relative()
                .flex_none()
                .w(px(width))
                .h(px(height + 30.))
                .on_hover(cx.listener(move |s, over: &bool, _, cx| {
                    let previous = s.hovered;
                    if *over {
                        s.hovered = Some(key);
                    } else if s.hovered == Some(key) {
                        s.hovered = None;
                    }
                    if previous != s.hovered { cx.notify(); }
                }))
                .child(
                    ui::thumbnail(
                        ("web53-tile", key.index()),
                        size(px(width), px(height + 30.)),
                        false,
                        format!("{name} · {code} · {}", if s.native_art(key) { "Original" } else { &s.model.names[key.owner] }),
                        tile,
                    )
                    .pad_target(&s.controls, &s.controls.tiles[key.index()])
                    .toggled(active)
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.choose(key, w, cx);
                        s.controls.tiles[key.index()].focus(w, cx);
                    })),
                );
            rail = if hovered && s.motion {
                rail.child(cell.with_animation(
                    ("web53-lift", key.index()),
                    Animation::new(Duration::from_millis(170)),
                    |d, t| d.top(px(-2. * t)),
                ))
            } else {
                rail.child(cell)
            };
        }
        self.rail_body(s, l, rows, rail.into_any_element(), cx)
    }

    fn lighting(&self, s: &Workspace, compact: bool, cx: &mut Context<Workspace>) -> Div {
        if s.model.panel_route && s.model.current.panel() {
            return div().text_sm().text_color(rgb(SOFT))
                .child(s.tr("Personal panel · read-only", "Panel personal · solo lectura"));
        }
        if s.model.direct_view() {
            return div().text_sm().text_color(rgb(SOFT))
                .child(s.tr("Direct DDS · read-only", "DDS directo · solo lectura"));
        }
        let mut looks = h_flex()
            .gap(px(2.))
            .p(px(3.))
            .rounded(px(10.))
            .bg(rgb(0x101a25));
        for (i, (label, color)) in [
            ("Original", 0x79cfdd),
            (s.tr("Dusk", "Ocaso"), 0xff9974),
            (s.tr("Night", "Noche"), 0x5777ba),
        ]
        .into_iter()
        .enumerate()
        {
            let active = s.model.work(s.model.current).draft.look == i;
            looks = looks.child(
                button(("web53-look", i), label, cx)
                    .pad_target(&s.controls, &s.controls.looks[i])
                    .toggled(active)
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.model.edit().draft.look = i;
                        s.reconcile(w, cx);
                        cx.notify();
                    }))
                    .h(px(34.))
                    .when(active, |b| b.bg(rgb(0x263649)))
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(8.))
                            .px(px(if compact { 6. } else { 11. }))
                            .text_size(px(13.))
                            .text_color(rgb(if active { INK } else { SOFT }))
                            .when(!compact, |d| {
                                d.child(div().size(px(14.)).rounded_full().bg(rgb(color)))
                            })
                            .child(label),
                    ),
            );
        }
        looks
    }

    fn rail_body(
        &self,
        s: &Workspace,
        l: &Layout,
        rows: Vec<Key>,
        rail: AnyElement,
        cx: &mut Context<Workspace>,
    ) -> Div {
        let head = h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .flex_wrap()
            .child(
                h_flex()
                    .gap(px(12.))
                    .flex_wrap()
                    .items_center()
                    .child(s.sources(cx))
                    .child(
                        div()
                            .font_family(DISPLAY)
                            .font_semibold()
                            .text_size(px(16.))
                            .child(s.tr("Destinations", "Destinos")),
                    )
                    .child(div().text_color(rgb(SOFT)).child(format!(
                        "{} / {}",
                        rows.len(),
                        s.model.rows(s.model.source).len()
                    )))
                    .when(!s.model.interactive || s.model.source != Source::Rotation, |d| d.child(s.filters(cx))),
            )
            .when(!rows.is_empty() && s.section == Section::Immersive && s.core().is_none(), |d| {
                d.child(
                    h_flex()
                        .items_center()
                        .gap(px(8.))
                        .flex_wrap()
                        .when(l.compact, |d| d.w_full().justify_between())
                        .child(self.lighting(s, l.small, cx))
                        .when(s.section == Section::Immersive, |d| {
                            d.child(
                                button("web53-studio", s.tr("Open Studio", "Abrir Estudio"), cx)
                                    .pad_target(&s.controls, &s.controls.edit)
                                    .bg(rgb(PANEL))
                                    .px(px(12.))
                                    .label(s.tr("Open Studio", "Abrir Estudio"))
                                    .on_click(cx.listener(|s, _, w, cx| {
                                        s.navigate(Section::Studio, w, cx)
                                    })),
                            )
                        }),
                )
            });
        v_flex()
            .w_full()
            .flex_none()
            .gap(px(10.))
            .child(head)
            .when(rows.is_empty(), |d| {
                d.child(ui::notice(s.tr(
                    "No matching artwork. Change the filter.",
                    "Sin resultados. Cambia el filtro.",
                )))
            })
            .when(!rows.is_empty(), |d| d.child(rail))
    }

    fn render(&self, s: &Workspace, w: &mut Window, cx: &mut Context<Workspace>) -> AnyElement {
        s.controls.centers.borrow_mut().clear();
        let viewport = w.viewport_size();
        let mut layout = Layout::new(viewport.width.into(), viewport.height.into());
        if self.focus_mode {
            layout.width = viewport.width.into();
            layout.stage = f32::from(viewport.height) - if layout.compact { 239. } else { 214. };
        }
        let l = &layout;
        let caption = frame53::caption(s.spanish, w.is_maximized(), cx);
        let mut root = v_flex()
            .size_full()
            .font_family("Segoe UI")
            .text_size(px(14.4))
            .bg(rgb(GROUND))
            .text_color(rgb(INK));
        if let Some(state) = &s.installed
            && (state.busy || state.catalog.is_none())
        {
            return root
                .child(frame53::header(
                    l,
                    Section::Library,
                    s.spanish,
                    false,
                    h_flex(),
                    caption,
                    Workspace::navigate,
                    Workspace::toggle_quick,
                    cx,
                ))
                .child(
                    v_flex()
                        .p_4()
                        .gap_3()
                        .child(ui::title(s.tr("Connected library", "Biblioteca conectada")))
                        .child(div().text_sm().text_color(rgb(SOFT)).child(state.connection.folder.clone()))
                        .child(if state.busy && s.core_dirty() {
                            s.tr("Saving and verifying Canvas.ini…", "Guardando y verificando Canvas.ini…").to_owned()
                        } else if state.busy {
                            s.tr(
                                "Checking installed collections…",
                                "Comprobando las colecciones instaladas…",
                            )
                            .to_owned()
                        } else {
                            state.notice.clone()
                        })
                        .when(!state.busy, |d| {
                            d.child(s.tr("Check the folder and restore any missing files, then retry. No game files were changed.",
                                "Revisa la carpeta y recupera los archivos faltantes antes de reintentar. No se modificó el juego.")).child(
                                ui::secondary("retry-library")
                                    .pad_target(&s.controls, &s.controls.actions[5])
                                    .label(s.tr("Retry", "Reintentar"))
                                    .on_click(cx.listener(|s, _, _, cx| s.refresh_installed(cx))),
                            )
                        }),
                )
                .into_any_element();
        }
        let mut page = v_flex().w(px(l.width)).flex_none().pb(px(32.));
        if !self.focus_mode {
            let tools = self.tools(s, l, cx);
            root = root.child(frame53::header(
                l,
                s.section,
                s.spanish,
                s.section != Section::Library || !s.model.rows(Source::Global(None)).is_empty(),
                tools,
                caption,
                Workspace::navigate,
                Workspace::toggle_quick,
                cx,
            ));
            page = page.pt(px(if l.compact {
                14.
            } else if s.section == Section::Library {
                32.
            } else {
                15.
            }));
        } else {
            root = root.child(h_flex().w_full().h(px(44.)).flex_none()
                .child(frame53::drag_space()).child(caption));
        }
        if !s.controls.focus_notice.is_empty() {
            root = root.child(ui::notice(s.controls.focus_notice));
        }
        if s.controls.guarded && !(s.controls.quick && w.has_active_dialog(cx)) {
            root = root.child(s.pad_guard(cx));
        }
        if !self.focus_mode && let Some(core) = s.core() {
            page = page.child(s.core_actions(core, l.width, cx).mb_2());
        }
        if s.section == Section::Library {
            page = page.child(s.library(l, cx));
        } else {
            let visible = !s.model.filtered().is_empty();
            if !self.focus_mode && visible {
                page = page.child(self.title(s, l, cx).mb(px(if l.small { 12. } else { 16. })));
                if matches!(s.model.source, Source::Global(Some(_))) {
                    page = page.child(
                        ui::toolbar()
                            .mb_2()
                            .child(s.tr("Assigned screen", "Pantalla asignada"))
                            .child(
                                ui::quiet("demo-all-global")
                                    .pad_target(&s.controls, &s.controls.all)
                                    .label(s.tr("All global screens", "Todas las globales"))
                                    .on_click(cx.listener(|s, _, w, cx| {
                                        s.open(Source::Global(None), s.section, w, cx)
                                    })),
                            ),
                    );
                }
            }
            let studio = s.section == Section::Studio && !self.focus_mode && (visible || s.core().is_some());
            let wide = studio && f32::from(viewport.width) > 1020.;
            let mut inner = Layout::new(viewport.width.into(), viewport.height.into());
            if wide {
                inner.width = l.width - if s.core().is_some() { 360. } else { (l.viewport * 0.23).clamp(282., 350.) } - 20.;
                inner.columns = Layout::columns(inner.width);
                inner.stage = inner.width / 2.;
            } else if studio && !l.compact {
                inner.stage = l.width / 2.;
            }
            let view = if studio { &inner } else { l };
            let mut center = v_flex()
                .w(px(view.width))
                .min_w_0()
                .flex_none()
                .gap(px(20.));
            if visible {
                center = center.child(self.viewer(s, view, cx));
            }
            if studio && !wide {
                center = center.child(s.studio(l.width, cx));
            }
            if !self.focus_mode {
                center = center.child(self.rail(s, view, cx));
            }
            page = if wide {
                page.child(
                    h_flex()
                        .items_start()
                        .gap(px(20.))
                        .child(center)
                        .child(s.studio(l.width - inner.width - 20., cx).w(px(l.width - inner.width - 20.))),
                )
            } else {
                page.child(center)
            };
            if !self.focus_mode && !s.controls.active && !s.model.interactive {
                page = page.child(
                    h_flex()
                        .w_full()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .text_color(rgb(SOFT))
                        .mt_4()
                        .justify_between()
                        .child(s.tr(
                            "← → Browse    F Focus    Y Compare",
                            "← → Recorrer    F Enfoque    Y Comparar",
                        ))
                        .child(
                            ui::quiet("demo-back")
                                .label(s.tr("Collections", "Colecciones"))
                                .on_click(
                                    cx.listener(|s, _, w, cx| s.navigate(Section::Library, w, cx)),
                                ),
                        ),
                );
            }
        }
        if !s.message.is_empty() {
            page = page.child(ui::notice(&s.message));
        }
        let scroll = &s.scroll[s.section as usize];
        root.child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(
                    v_flex()
                        .id(("web53-page", s.section as usize))
                        .size_full()
                        .items_center()
                        .overflow_y_scroll()
                        .track_scroll(scroll)
                        .child(page),
                )
                .vertical_scrollbar(scroll),
        )
        .when(s.section == Section::Library, |d| {
            d.child(s.library_actions(l, cx))
        })
        .when(s.controls.active && !w.has_active_dialog(cx), |d| {
            d.child(s.hints())
        })
        .id("web53-root")
        .track_focus(&s.focus)
        .on_any_mouse_down(cx.listener(|s, _, _, cx| s.pointer_input(cx)))
        .on_scroll(cx.listener(|s, _, _, cx| s.pointer_input(cx)))
        .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
            if s.installed.is_none() && e.keystroke.modifiers.alt && !e.keystroke.modifiers.control
                && !e.keystroke.modifiers.shift && !e.keystroke.modifiers.platform && !e.is_held
                && ["a", "m", "k"].get(s.settings.menu_key).is_some_and(|k| e.keystroke.key.eq_ignore_ascii_case(k)) {
                s.toggle_quick(w, cx);
                cx.stop_propagation();
                return;
            }
            if w.has_active_dialog(cx) || s.controls.menu {
                return;
            }
            let key = e.keystroke.key.as_str();
            let modifiers = &e.keystroke.modifiers;
            if s.controls.ranges[8].contains_focused(w, cx)
                && matches!(key, "left" | "right" | "home" | "end") {
                return;
            }
            if (s.section == Section::Library || s.core().is_some())
                && !modifiers.alt
                && !modifiers.control
                && !modifiers.platform
                && scroll_keys_for(&s.scroll[s.section as usize], key)
            {
                cx.stop_propagation();
                cx.notify();
                return;
            }
            if modifiers.control || modifiers.platform {
                match key {
                    "k" if s.section != Section::Library => s.dialog(Panel::Find, w, cx),
                    "," => s.dialog(Panel::Settings, w, cx),
                    "s" if s.core_dirty() => s.review_core(w, cx),
                    "s" if s.core().is_some() => return,
                    "s" => {
                        if let Some(review) = s.model.review(false)
                            && s.section != Section::Library
                        {
                            s.dialog(Panel::Review(review), w, cx);
                        }
                    }
                    _ => return,
                }
                cx.stop_propagation();
                return;
            }
            if modifiers.alt || s.section == Section::Library {
                return;
            }
            match key {
                key @ ("left" | "right") if e.keystroke.modifiers.shift && session::INTERNAL => {
                    s.settings.auto = false;
                    let p = &s.preview;
                    let current = p.ratio.read(cx).value().start() as u32;
                    let next = if key == "right" {
                        RATIOS.iter().find(|r| r.1 > current).unwrap_or(&RATIOS[0])
                    } else {
                        RATIOS
                            .iter()
                            .rev()
                            .find(|r| r.1 < current)
                            .unwrap_or(&RATIOS[RATIOS.len() - 1])
                    };
                    p.ratio
                        .update(cx, |r, cx| r.set_value(next.1 as f32, w, cx));
                }
                "left" | "right" => {
                    let tile = s.controls.tiles.iter().any(|h| h.is_focused(w));
                    if s.model.interactive && modifiers.shift { return; }
                    if !tile && s.can_switch() {
                        if !e.is_held { s.switch_character(key == "right", w, cx); }
                    } else { s.step(key == "right", w, cx); }
                    if tile {
                        s.initial_focus(w, cx);
                    }
                }
                "f" if !s.model.filtered().is_empty() => s.toggle_focus_mode(w, cx),
                "escape" if s.preview.focus_mode => s.toggle_focus_mode(w, cx),
                "escape" if s.model.reference.is_some() => s.compare(w, cx),
                "y" if !s.preview.focus_mode => s.compare(w, cx),
                "g" if !s.preview.focus_mode => s.navigate(Section::Library, w, cx),
                "c" | "escape" if !s.preview.focus_mode => s.navigate(Section::Immersive, w, cx),
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
        }))
        .into_any_element()
    }
}

impl Render for Workspace {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(c) = self.core() {
            let n = c.draft.transparency as f32;
            if self.preview.transparency.read(cx).value().start() != n {
                self.preview.transparency.update(cx, |state, cx| state.set_value(n, w, cx));
            }
        }
        self.sync_controls(w, cx);
        self.request_art(w, cx);
        self.preview.render(self, w, cx)
    }
}

impl Workspace {
    fn transparency(&self, cx: &App) -> i32 {
        self.core().map_or_else(|| self.preview.transparency.read(cx).value().start().round() as i32, |c| c.draft.transparency)
    }

    fn transparency_control(&self, cx: &App) -> Div {
        if self.core().is_some_and(|c| c.draft.version < 3) {
            return ui::notice(self.tr("Image transparency requires Core v3.", "La transparencia de imagen requiere Core v3."));
        }
        let label = self.tr("Image transparency", "Transparencia de imagen");
        let h = &self.controls.ranges[8];
        v_flex().gap_1().w_full()
            .child(h_flex().justify_between().child(label).child(format!("{}%", self.transparency(cx))))
            .child(div().id("art-transparency").track_focus(h).child(self.controls.measure(h))
                .child(Slider::new(&self.preview.transparency).accessibility_label(label)))
            .child(div().text_sm().text_color(rgb(SOFT)).child(if self.core().is_some() {
                self.tr("All artwork · Save, then press F10 in WuWa.", "Todas las imágenes · Guarda y pulsa F10 en WuWa.")
            } else {
                self.tr("All artwork · Preview only", "Todas las imágenes · Solo vista previa")
            }))
    }

    fn visible_layer(&self) -> Layer {
        if self.core().is_none() && self.section == Section::Studio && self.model.reference.is_none() {
            self.preview.layer
        } else {
            self.core_layer(self.model.current)
        }
    }

    fn close_blocked(&self, w: &mut Window, cx: &mut App) -> bool {
        self.confirming_close || w.has_active_dialog(cx)
            || self.preferences.as_ref().is_some_and(|store| store.pending)
            || self.installed.as_ref().is_some_and(|state| state.busy)
    }

    fn request_close(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.close_blocked(w, cx) {
            return false;
        }
        let changed = self.installed.as_ref().and_then(|state| state.saved_selection.as_ref())
            .is_some_and(|saved| &self.model.selection() != saved);
        if !changed && !self.model.has_drafts() && !self.core_dirty() {
            return true;
        }
        self.confirming_close = true;
        let answer = w.prompt(
            PromptLevel::Warning,
            self.tr("Discard unsaved changes?", "¿Descartar los cambios sin guardar?"),
            None,
            &[
                PromptButton::cancel(self.tr("Cancel", "Cancelar")),
                PromptButton::new(self.tr("Discard and close", "Descartar y cerrar")),
            ],
            cx,
        );
        cx.spawn_in(w, async move |weak, w| {
            let discard = matches!(answer.await, Ok(1));
            let _ = weak.update_in(w, |s, w, cx| {
                s.confirming_close = false;
                if discard && !s.close_blocked(w, cx) {
                    w.remove_window();
                }
            });
        }).detach();
        false
    }

    fn tr(&self, en: &'static str, es: &'static str) -> &'static str {
        if self.spanish { es } else { en }
    }

    fn image(&self, key: Key) -> Option<ImageSource> {
        let look = self.art_draft(key).look;
        if let Some(state) = &self.installed {
            return state.image(key, look);
        }
        Some(self.samples.as_ref()?.art[key.sample()][look].clone().into())
    }

    fn thumbnail(&self, key: Key, width: f32, height: f32) -> Div {
        let mut layout = Layout::new(width, height);
        layout.width = width;
        layout.stage = height;
        if let Some(installed) = &self.installed && !self.native_art(key) {
            return installed.draw(key, self.art_draft(key), &layout, (width, height), self.core_layer(key), self.spanish, true);
        }
        self.panorama(key, self.art_draft(key), &layout, height, width, self.core_layer(key))
    }

    fn panorama(&self, key: Key, d: Draft, l: &Layout, height: f32, width: f32, layer: Layer) -> Div {
        if let Some(installed) = &self.installed {
            if self.native_art(key) {
                return h_flex().size_full().justify_center().items_center().text_sm()
                    .child(self.tr("Game original", "Original del juego"));
            }
            return installed.draw(key, d, l, (width, height), layer, self.spanish, false);
        }
        let samples = self.samples.as_ref().expect("isolated synthetic workspace");
        let scale = height / 1080.;
        let moved = key.scene != 1 && (d.x, d.y, d.scale) != (0, 0, 100);
        let source = if moved {
            &samples.backgrounds
        } else {
            &samples.art
        };
        let mut layer = div()
            .absolute()
            .top(px((l.stage - height) / 2.))
            .left(px((l.width - 3840. * scale) / 2.))
            .w(px(3840. * scale))
            .h(px(height))
            .child(
                img(source[key.sample()][d.look].clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            );
        if moved {
            let z = d.scale as f32 / 100.;
            let radius = 174. * z;
            let [r, g, b] = grade([245, 210, 155], d.look);
            let color = u32::from_be_bytes([0, r, g, b]);
            layer = layer.child(
                div()
                    .absolute()
                    .left(px(960. * scale))
                    .top_0()
                    .w(px(1920. * scale))
                    .h_full()
                    .overflow_hidden()
                    .child(
                        div()
                            .absolute()
                            .rounded_full()
                            .size(px(2. * radius * scale))
                            .left(px((960. + d.x as f32 + 75. * z - radius) * scale))
                            .top(px((540. + d.y as f32 - 180. * z - radius) * scale))
                            .bg(rgb(color)),
                    ),
            );
        }
        layer
    }

    fn navigate(&mut self, section: Section, w: &mut Window, cx: &mut Context<Self>) {
        if section == self.section {
            return;
        }
        if self.section == Section::Library && section != Section::Library {
            if self.core().is_some() && !self.model.rows(self.model.source).is_empty() {
                self.open(self.model.source, section, w, cx);
                return;
            }
            let route = self
                .model
                .route
                .filter(|&i| self.model.effective(i).is_some());
            self.open(Source::Global(route), section, w, cx);
            return;
        }
        self.section = section;
        self.sync_adjustment();
        self.drag = None;
        self.hovered = None;
        self.preview.focus_mode = false;
        self.model.reference = None;
        self.model.route = None;
        self.message.clear();
        self.focus.focus(w, cx);
        if self.controls.active {
            self.initial_focus(w, cx);
        }
        cx.notify();
    }

    fn open(&mut self, source: Source, section: Section, w: &mut Window, cx: &mut Context<Self>) {
        let prior = (self.model.source, self.model.current, self.model.filter);
        if !self.model.open(source) {
            self.message = self
                .tr(
                    "Unhide a collection first.",
                    "Muestra una colección primero.",
                )
                .into();
            cx.notify();
            return;
        }
        if self.model.interactive && source == Source::Rotation && prior.0 != Source::Rotation {
            self.visual.enter_rotation(prior);
            if let Some(&key) = self.model.rows(Source::Rotation).first() { self.model.current = key; }
        }
        self.section = section;
        self.sync_adjustment();
        self.preview.focus_mode = false;
        self.scroll[section as usize].set_offset(Default::default());
        self.choose(self.model.current, w, cx);
        self.focus.focus(w, cx);
        if self.controls.active {
            self.initial_focus(w, cx);
        }
    }

    fn choose(&mut self, key: Key, w: &mut Window, cx: &mut Context<Self>) {
        let changed = self.model.current != key;
        let Some(index) = self.model.select_tile(key) else {
            return;
        };
        self.drag = None;
        if changed { self.transition += 1; }
        self.message.clear();
        self.preview.rail.scroll_to_item(index);
        self.sync_axes(w, cx);
        cx.notify();
    }

    fn step(&mut self, forward: bool, w: &mut Window, cx: &mut Context<Self>) {
        if forward && self.model.source == Source::Rotation && self.core().is_some() {
            self.next_load(w, cx);
            return;
        }
        let rows = self.model.filtered();
        if let Some(index) = rows.iter().position(|&k| k == self.model.current) {
            let next = if forward {
                index + 1
            } else {
                index + rows.len() - 1
            };
            self.choose(rows[next % rows.len()], w, cx);
        }
    }

    fn reconcile(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let rows = self.model.filtered();
        if !rows.contains(&self.model.current) {
            self.drag = None;
            self.model.reference = None;
            if let Some(&key) = rows.first() {
                self.choose(key, w, cx);
            } else {
                self.preview.focus_mode = false;
            }
            if !w.has_active_dialog(cx) {
                self.initial_focus(w, cx);
            }
        } else {
            self.sync_axes(w, cx);
        }
    }

    fn toggle_focus_mode(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.preview.focus_mode ^= true;
        self.model.reference = None;
        self.drag = None;
        self.scroll[self.section as usize].set_offset(Default::default());
        self.controls.full.focus(w, cx);
        cx.notify();
    }
}

fn scroll_keys_for(scroll: &ScrollHandle, key: &str) -> bool {
    let mut offset = scroll.offset();
    let page = scroll.bounds().size.height * 0.85;
    let limit = -scroll.max_offset().y;
    offset.y = match key {
        "pageup" => offset.y + page,
        "pagedown" => offset.y - page,
        "home" => px(0.),
        "end" => limit,
        _ => return false,
    }
    .clamp(limit, px(0.));
    scroll.set_offset(offset);
    true
}

fn choice(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    cx: &App,
) -> gpui::component::button::Button {
    let label = label.into();
    button(id, label.clone(), cx)
        .label(label)
        .px(px(10.))
        .toggled(active)
        .when(active, |b| {
            b.bg(rgb(0x20393f))
                .text_color(rgb(CYAN))
                .border_1()
                .border_color(rgb(0x427e7a))
        })
}
