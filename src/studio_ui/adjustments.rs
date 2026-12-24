use super::*;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Adjustment {
    #[default]
    Screen,
    Image,
    Loading,
}

impl Adjustment {
    pub fn tabs(spanish: bool) -> [(Self, &'static str); 3] {
        [
            (Self::Screen, if spanish { "Pantalla" } else { "Screen" }),
            (Self::Image, if spanish { "Imagen" } else { "Image" }),
            (Self::Loading, if spanish { "Cargas" } else { "Loading" }),
        ]
    }

    pub fn tab(
        self,
        i: usize,
        label: &'static str,
        selected: Self,
        cx: &App,
    ) -> gpui::component::button::Button {
        segment(("studio-adjustment", i), label, selected == self, cx)
            .accessibility_label(label)
            .flex_1()
            .min_w_0()
    }
}
