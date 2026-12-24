use gpui::{
    component::{button::*, *},
    *,
};
pub const GROUND: u32 = 0x1d1f24;
pub const PANEL: u32 = 0x282a30;
pub const INK: u32 = 0xf6f5f2;
pub const MUTED: u32 = 0xb6b8bf;
pub const GOLD: u32 = 0xf0cd91;
pub const SKY: u32 = 0x9ed9ff;
pub const SELECTED: u32 = 0x19394c;
pub const MAT: u32 = 0x14171e;
pub const ARTBOARD: u32 = 0x303138;
pub const GUIDE_INK: u32 = 0xffe6b7;
pub const GUTTER: f32 = 12.;
pub const ACTION_HEIGHT: f32 = 44.;
pub const COMPACT_HEIGHT: f32 = 38.;
const PRIMARY: u32 = 0x624514;
const PRIMARY_PRESSED: u32 = 0x543b11;
const PRIMARY_INK: u32 = 0xfff3d8;
const PRIMARY_HOVER: u32 = 0x72551e;
const ACTIVE_INK: u32 = 0xe5f5ff;
const ACTIVE_HOVER: u32 = 0x245074;
const ACTIVE_FILL: u32 = 0x204963;
const DISABLED: u32 = 0x36383e;
const TAB_HEIGHT: f32 = 36.;
const GAP: f32 = 4.;
const MIN_TAB: f32 = 112.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Immersive,
    Library,
    Studio,
    Installed,
    Settings,
}
impl Section {
    pub fn label(self, spanish: bool) -> &'static str {
        let (en, es) = match self {
            Self::Immersive => ("Immersive", "Inmersivo"),
            Self::Library => ("Library", "Biblioteca"),
            Self::Studio => ("Studio", "Estudio"),
            Self::Installed => ("Installed", "Instalados"),
            Self::Settings => ("Settings", "Ajustes"),
        };
        if spanish { es } else { en }
    }
}
pub const SECTIONS: [Section; 5] = [
    Section::Immersive,
    Section::Library,
    Section::Studio,
    Section::Installed,
    Section::Settings,
];
pub fn columns(width: f32) -> usize {
    let available = width - 2. * GUTTER - 2. * GAP;
    if available >= 5. * MIN_TAB + 4. * GAP {
        5
    } else if available >= 3. * MIN_TAB + 2. * GAP {
        3
    } else {
        2
    }
}
pub fn content_height(w: &Window) -> f32 {
    let rows = SECTIONS
        .len()
        .div_ceil(columns(w.viewport_size().width.into()));
    f32::from(w.viewport_size().height) - 3. * GUTTER - GAP - rows as f32 * (TAB_HEIGHT + GAP)
}
pub fn page() -> Div {
    v_flex().w_full().min_w_0().flex_none().gap_2()
}
pub fn panel() -> Div {
    v_flex().rounded_md().p_3().gap_1().bg(rgb(PANEL))
}
pub fn selection(active: bool, background: u32) -> Div {
    v_flex()
        .rounded_md()
        .overflow_hidden()
        .border_2()
        .border_color(rgb(if active { SKY } else { PANEL }))
        .bg(rgb(if active { SELECTED } else { background }))
}
pub fn secondary(id: impl Into<ElementId>) -> Button {
    Button::new(id).outline().h(px(ACTION_HEIGHT))
}
pub fn quiet(id: impl Into<ElementId>) -> Button {
    Button::new(id).ghost().h(px(ACTION_HEIGHT))
}
pub fn thumbnail(
    id: impl Into<ElementId>,
    size: gpui::Size<Pixels>,
    active: bool,
    label: impl Into<SharedString>,
    content: Div,
) -> Button {
    Button::new(id)
        .ghost()
        .selected(active)
        .w(size.width)
        .h(size.height)
        .p_0()
        .flex_none()
        .accessibility_label(label)
        .child(content)
}
pub fn title(label: impl Into<SharedString>) -> Div {
    div()
        .text_lg()
        .font_semibold()
        .text_color(rgb(INK))
        .child(label.into())
}
pub fn dialog_width(w: &Window) -> Pixels {
    px((f32::from(w.viewport_size().width) - 40.).min(520.))
}
pub fn dialog_actions() -> Div {
    h_flex().flex_wrap().gap_2().justify_end().items_center()
}
pub fn dialog_body(w: &Window) -> Stateful<Div> {
    v_flex()
        .id("workspace-dialog-body")
        .overflow_y_scroll()
        .max_h(px(
            (f32::from(w.viewport_size().height) - 210.).clamp(80., 440.)
        ))
        .gap_2()
}
pub fn canvas() -> Div {
    h_flex()
        .w_full()
        .flex_none()
        .justify_center()
        .items_center()
        .bg(rgb(MAT))
        .rounded_lg()
        .overflow_hidden()
        .py_2()
}
pub fn toolbar() -> Div {
    h_flex()
        .items_center()
        .flex_wrap()
        .gap_1()
        .p_1()
        .bg(rgb(PANEL))
        .rounded_md()
}
pub fn segment(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    cx: &App,
) -> Button {
    let button = Button::new(id)
        .label(label)
        .h(px(TAB_HEIGHT))
        .px_2()
        .selected(active);
    if active {
        button.custom(
            ButtonCustomVariant::new(cx)
                .color(rgb(SELECTED).into())
                .foreground(rgb(ACTIVE_INK).into())
                .hover(rgb(ACTIVE_HOVER).into())
                .active(rgb(ACTIVE_FILL).into()),
        )
    } else {
        button.ghost()
    }
}
pub fn heading(context: &str, title: impl Into<SharedString>) -> Div {
    v_flex()
        .min_w_0()
        .gap_1()
        .child(
            div()
                .text_sm()
                .text_color(rgb(SKY))
                .child(context.to_owned()),
        )
        .child(self::title(title))
}
pub fn accent(id: &'static str, label: impl Into<SharedString>, cx: &App) -> Button {
    Button::new(id)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(rgb(PRIMARY).into())
                .foreground(rgb(PRIMARY_INK).into())
                .hover(rgb(PRIMARY_HOVER).into())
                .active(rgb(PRIMARY_PRESSED).into()),
        )
        .h(px(ACTION_HEIGHT))
        .label(label)
}
pub fn notice(message: &str) -> Div {
    div()
        .w_full()
        .px_3()
        .py_2()
        .rounded_md()
        .border_l_2()
        .border_color(rgb(SKY))
        .bg(rgb(PANEL))
        .text_sm()
        .child(message.to_owned())
}
pub fn action_surface(button: Button, enabled: bool) -> Div {
    div()
        .rounded_md()
        .bg(rgb(if enabled { PRIMARY_PRESSED } else { DISABLED }))
        .child(button)
}

pub fn header<T: 'static>(
    width: f32,
    active: Section,
    locked: bool,
    spanish: bool,
    cx: &mut Context<T>,
    navigate: fn(&mut T, Section, &mut Window, &mut Context<T>),
    cell: impl Fn(Section, Div) -> Div,
) -> Div {
    let cols = columns(width);
    let mut header = v_flex()
        .w_full()
        .flex_none()
        .p(px(GAP))
        .gap(px(GAP))
        .bg(rgb(PANEL))
        .rounded_md();
    for chunk in SECTIONS.chunks(cols) {
        let mut row = h_flex().w_full().flex_none().gap(px(GAP)).h(px(TAB_HEIGHT));
        for &section in chunk {
            let label = section.label(spanish);
            let selected = section == active;
            let button = match section {
                Section::Installed | Section::Settings => quiet(("workspace", section as usize))
                    .label(label)
                    .selected(selected),
                _ => segment(("workspace", section as usize), label, selected, cx),
            };
            row = row.child(
                cell(section, div().flex_1().min_w_0().h_full()).child(
                    button
                        .w_full()
                        .h(px(TAB_HEIGHT))
                        .text_sm()
                        .px_1()
                        .disabled(locked && !selected)
                        .on_click(cx.listener(move |e, _, w, cx| navigate(e, section, w, cx))),
                ),
            );
        }
        for _ in chunk.len()..cols {
            row = row.child(div().flex_1().min_w_0());
        }
        header = header.child(row);
    }
    header
}
pub fn shell(
    header: Div,
    key: &'static str,
    scroll: &ScrollHandle,
    content: impl IntoElement,
) -> Div {
    v_flex()
        .size_full()
        .bg(rgb(GROUND))
        .text_color(rgb(INK))
        .text_base()
        .child(
            div()
                .flex_none()
                .w_full()
                .px(px(GUTTER))
                .pt(px(GUTTER))
                .child(header),
        )
        .child(
            v_flex()
                .id(key)
                .w_full()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(scroll)
                .p(px(GUTTER))
                .child(content),
        )
}
#[path = "studio_ui\\adjustments.rs"]
mod adjustments;
pub use adjustments::Adjustment;
