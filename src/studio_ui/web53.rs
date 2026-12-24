use crate::studio_ui::Section;
use gpui::{
    component::{button::*, *},
    prelude::FluentBuilder,
    *,
};

pub const GROUND: u32 = 0x0a1015;
pub const INK: u32 = 0xf5f8fa;
pub const SOFT: u32 = 0xadc0cc;
pub const CYAN: u32 = 0x91f2dd;
pub const PANEL: u32 = 0x121c24;
pub const DISPLAY: &str = "Bahnschrift";
const TABS: [(Section, &str); 3] = [
    (
        Section::Immersive,
        "M8 4H3v5m13-5h5v5M3 15v5h5m8 0h5v-5M6 8h12v8H6Z",
    ),
    (
        Section::Library,
        "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z",
    ),
    (
        Section::Studio,
        "M4 6h4m4 0h8M4 12h10m4 0h2M4 18h2m4 0h10M8 4h4v4H8zm6 6h4v4h-4zM6 16h4v4H6z",
    ),
];
const MARK: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 44 44"><path fill="none" stroke="black" stroke-width="1.5" d="M8 32A17 17 0 1 1 36 32M1 28h42M5 33h34M13 38h18"/><path d="M11 25 23 5l9 20-10-7zm11-5 5 5H16z"/></svg>"#;

pub struct Layout {
    pub viewport: f32,
    pub width: f32,
    pub stage: f32,
    pub columns: usize,
    pub compact: bool,
    pub small: bool,
    pub stacked: bool,
}

impl Layout {
    pub fn new(viewport: f32, height: f32) -> Self {
        let width = (viewport - 2. * (viewport * 0.036).clamp(16., 64.)).min(1640.);
        let compact = viewport <= 760.;
        let ratio = if compact {
            1.65
        } else if viewport <= 1020. {
            2.
        } else {
            3.2
        };
        Self {
            viewport,
            width,
            columns: Self::columns(width),
            compact,
            small: viewport <= 520.,
            stacked: viewport <= 835.,
            stage: (width / ratio).min(height * 0.65),
        }
    }

    pub fn columns(width: f32) -> usize {
        2 + [480., 660., 830., 1010., 1190.]
            .into_iter()
            .filter(|&n| width > n)
            .count()
    }

    pub fn window(&self, pixels: u32) -> (f32, f32) {
        let ratio = pixels as f32 / 1080.;
        let height = self.stage.min(self.width / ratio);
        (height * ratio, height)
    }
}

pub fn glyph(path: &str, size: f32, color: u32) -> Svg {
    let data = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}" fill="none" stroke="black" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
    );
    svg()
        .data(data.as_bytes())
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    Button::new(id)
        .custom(
            ButtonCustomVariant::new(cx)
                .foreground(rgb(SOFT).into())
                .hover(rgb(0x263b4b).into())
                .active(rgb(0x20393f).into()),
        )
        .p_0()
        .h(px(40.))
        .flex_none()
        .accessibility_label(label)
}

pub fn drag_space() -> Div {
    div().flex_1().h_full().window_control_area(WindowControlArea::Drag)
}

fn caption_action(w: &Window, area: WindowControlArea) -> std::io::Result<()> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    let handle = HasWindowHandle::window_handle(w)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    let RawWindowHandle::Win32(native) = handle.as_raw() else {
        return Err(std::io::Error::other("Expected a Windows window handle"));
    };
    let hwnd = native.hwnd.get() as *mut std::ffi::c_void;
    // Borrow only this window's HWND. Queue WM_CLOSE so GPUI runs its normal close guard.
    let (message, command) = match area {
        WindowControlArea::Min => (WM_SYSCOMMAND, SC_MINIMIZE),
        WindowControlArea::Max => {
            let restore = unsafe { IsZoomed(hwnd) } != 0;
            (WM_SYSCOMMAND, if restore { SC_RESTORE } else { SC_MAXIMIZE })
        }
        WindowControlArea::Close => (WM_CLOSE, 0),
        WindowControlArea::Drag => return Ok(()),
    };
    if unsafe { PostMessageW(hwnd, message, command as usize, 0) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

pub fn caption(spanish: bool, maximized: bool, cx: &App) -> Div {
    use WindowControlArea::{Close, Max, Min};
    let mut controls = h_flex().flex_none().ml(px(8.));
    for (index, (area, en, es, path)) in [
        (Min, "Minimize", "Minimizar", "M4 12h16"),
        if maximized {
            (Max, "Restore window", "Restaurar ventana", "M4 8h12v12H4zM8 8V4h12v12h-4")
        } else {
            (Max, "Maximize", "Maximizar", "M5 5h14v14H5z")
        },
        (Close, "Close window", "Cerrar ventana", "M5 5l14 14M19 5 5 19"),
    ].into_iter().enumerate() {
        let label = if spanish { es } else { en };
        let danger = matches!(area, Close);
        controls = controls.child(
            div().flex_none().window_control_area(area)
            // The child records the press first. Don't also arm GPUI's NC fallback.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                button(("web53-caption", index), label, cx)
                    .w(px(44.)).h(px(44.)).tooltip(label)
                    .when(danger, |b| b.custom(ButtonCustomVariant::new(cx)
                        .foreground(rgb(INK).into())
                        .hover(rgb(0xb41d38).into()).active(rgb(0x91132a).into())))
                    .child(glyph(path, 16., INK))
                    .on_click(move |_, w, cx| {
                        cx.stop_propagation();
                        if let Err(error) = caption_action(w, area) {
                            let _ = w.prompt(PromptLevel::Warning, label, Some(&error.to_string()),
                                &[PromptButton::ok(if spanish { "Aceptar" } else { "OK" })], cx);
                        }
                    }),
            ),
        );
    }
    controls
}

pub fn header<T: 'static>(
    layout: &Layout,
    section: Section,
    spanish: bool,
    available: bool,
    tools: Div,
    caption: Div,
    navigate: fn(&mut T, Section, &mut Window, &mut Context<T>),
    quick: fn(&mut T, &mut Window, &mut Context<T>),
    cx: &mut Context<T>,
) -> Div {
    let stacked = layout.stacked;
    let tight = layout.viewport <= 950.;
    let mark = if tight { 32. } else { 41. };
    let brand = h_flex()
        .items_center()
        .flex_none()
        .font_family(DISPLAY)
        .text_size(px(if layout.small {
            16.
        } else if tight {
            17.
        } else {
            20.32
        }))
        .child(
            svg()
                .data(MARK)
                .size(px(mark))
                .text_color(rgb(CYAN))
                .mr(px(if tight { 5. } else { 10. })),
        )
        .when(!layout.small, |d| d.child(div().font_semibold().child("Azazel"))
            .child(div().ml(px(4.)).child("Canvas")));
    let label = if spanish { "Menú de Azazel" } else { "Azazel menu" };
    let brand = button("azazel-menu", label, cx).tooltip(label)
        .child(brand).on_click(cx.listener(move |s, _, w, cx| quick(s, w, cx)));
    let gap = if layout.width <= 368. { 0. } else { 4. };
    let height = if stacked { 44. } else { 50. };
    let mut tabs = h_flex().flex_none().gap(px(gap));
    for (i, (destination, path)) in TABS.into_iter().enumerate() {
        let active = section == destination;
        let title = if spanish && i == 0 {
            "Visor"
        } else {
            destination.label(spanish)
        };
        let width = if stacked {
            (layout.width - gap * 2.) / 3.
        } else {
            [146., 119., 112.][i]
                - if tight {
                    28.
                } else if layout.viewport <= 1080. {
                    16.
                } else {
                    0.
                }
        };
        let content = h_flex()
            .size_full()
            .items_center()
            .justify_center()
            .relative()
            .gap(px(9.))
            .text_size(px(if layout.small { 13. } else { 14.4 }))
            .text_color(rgb(if active { INK } else { SOFT }))
            .when(!layout.small, |d| {
                d.child(glyph(path, 19., if active { CYAN } else { SOFT }))
            })
            .child(title)
            .when(active, |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left(px(15.))
                        .right(px(15.))
                        .h(px(2.))
                        .bg(rgb(CYAN)),
                )
            });
        tabs = tabs.child(
            button(("web53-tab", i), title, cx)
                .toggled(active)
                .disabled(!available && destination != Section::Library)
                .w(px(width))
                .h(px(height))
                .child(content)
                .on_click(cx.listener(move |s, _, w, cx| navigate(s, destination, w, cx))),
        );
    }
    let inset = ((layout.viewport - layout.width) / 2.).min(40.);
    let mut row = h_flex()
        .w_full()
        .h(px(if stacked { 44. } else { 76. }))
        .flex_none()
        .items_center()
        .child(h_flex().h_full().flex_none().pl(px(inset))
            .items_center().child(brand))
        .child(drag_space());
    let end = h_flex().flex_none().items_center().child(tools).child(caption);
    if stacked {
        row = row.child(end);
    } else {
        row = row.child(tabs).child(drag_space()).child(end);
        return topline(layout.viewport, row);
    }
    topline(
        layout.viewport,
        v_flex().items_center().pt(px(8.)).gap(px(2.)).child(row).child(tabs),
    )
}

fn topline(width: f32, content: Div) -> Div {
    h_flex()
        .flex_none()
        .w_full()
        .justify_center()
        .bg(rgb(0x0e1620))
        .border_b_1()
        .border_color(rgb(0x243342))
        .child(content.w(px(width)))
}

pub fn stage(
    layout: &Layout,
    pixels: u32,
    art: impl IntoElement,
    guides: bool,
    label: String,
) -> Div {
    let (width, height) = layout.window(pixels);
    let margin = ((layout.width - width) / 2.).max(0.);
    let mut frame = div()
        .relative()
        .flex_none()
        .w(px(width))
        .h(px(height))
        .border_1()
        .border_color(rgba(0xffffffbb));
    for n in 0..4 {
        frame = frame.child(
            div()
                .absolute()
                .size(px(18.))
                .border_color(rgb(0xffffff))
                .when(n < 2, |d| d.top_0().border_t_2())
                .when(n >= 2, |d| d.bottom_0().border_b_2())
                .when(n % 2 == 0, |d| d.left_0().border_l_2())
                .when(n % 2 == 1, |d| d.right_0().border_r_2()),
        );
    }
    if guides {
        for n in [1., 2.] {
            frame = frame
                .child(
                    div()
                        .absolute()
                        .left(px(width * n / 3.))
                        .h_full()
                        .w(px(1.))
                        .bg(rgba(0xffffff99)),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(height * n / 3.))
                        .w_full()
                        .h(px(1.))
                        .bg(rgba(0xffffff99)),
                );
        }
    }
    h_flex()
        .relative()
        .w_full()
        .h(px(layout.stage))
        .flex_none()
        .overflow_hidden()
        .rounded_t(px(12.))
        .bg(rgb(0x060c10))
        .justify_center()
        .items_center()
        .child(
            div()
                .id("web53-panorama")
                .absolute()
                .inset_0()
                .role(gpui::accesskit::Role::Group)
                .aria_label(label)
                .child(art),
        )
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .h_full()
                .w(px(margin))
                .bg(rgba(0x0208109e)),
        )
        .child(
            div()
                .absolute()
                .right_0()
                .top_0()
                .h_full()
                .w(px(margin))
                .bg(rgba(0x0208109e)),
        )
        .child(frame)
}

#[cfg(test)]
mod tests {
    use super::Layout;

    #[test]
    fn narrow_navigation_and_framing_follow_web_breakpoints_not_the_editor_grid() {
        for (viewport, columns) in [
            (400., 2),
            (572., 3),
            (607., 3),
            (608., 3),
            (834., 4),
            (835., 4),
            (836., 4),
            (1019., 5),
            (1020., 5),
            (1021., 5),
            (1122., 6),
        ] {
            let layout = Layout::new(viewport, 832.);
            assert_eq!(layout.columns, columns);
            assert_eq!(layout.stacked, viewport <= 835.);
            for pixels in [1440, 1728, 1920, 2520, 2580, 3840] {
                let (w, h) = layout.window(pixels);
                assert!(w <= layout.width + 0.01 && h <= layout.stage);
                assert!((w / h - pixels as f32 / 1080.).abs() < 0.001);
                assert!((w - layout.width).abs() < 0.01 || h == layout.stage);
            }
        }
        assert!(Layout::new(1021., 832.).stage < Layout::new(1020., 832.).stage);
    }
}
