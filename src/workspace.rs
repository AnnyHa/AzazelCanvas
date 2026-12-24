use super::*;
use studio_ui::Section;
impl Editor {
    pub(super) fn practice_visible(&self) -> bool {
        self.in_practice && self.section() == Section::Studio
    }
    fn section(&self) -> Section {
        use mods_ui::Route;
        match self.mods.route {
            Route::Packs => Section::Installed,
            Route::Settings | Route::Connect => Section::Settings,
            Route::Studio if self.adaptive.visible && self.adaptive.collections => {
                Section::Collections
            }
            Route::Studio if self.adaptive.visible => Section::Gallery,
            Route::Studio => Section::Studio,
        }
    }
    fn navigate(&mut self, section: Section, w: &mut Window, cx: &mut Context<Self>) {
        use mods_ui::Route;
        if self.busy || self.area_open() || self.mods.route == Route::Connect {
            return;
        }
        if self.section() == section {
            return;
        }
        self.mods.return_to_editor = false;
        match section {
            Section::Installed => self.mods_go(Route::Packs, cx),
            Section::Settings => self.mods_go(Route::Settings, cx),
            Section::Studio => {
                self.mods_go(Route::Studio, cx);
                self.adaptive.visible = false;
                cx.notify();
            }
            Section::Gallery | Section::Collections => {
                self.mods_go(Route::Studio, cx);
                self.adaptive.collections = section == Section::Collections;
                self.echo_focus.focus(w, cx);
                if !self.adaptive.visible || self.adaptive.library().is_none() {
                    self.load_adaptive(None, cx);
                }
                cx.notify();
            }
        }
    }
    pub(super) fn workspace(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let active = self.section();
        let locked = self.busy || self.area_open() || self.mods.route == mods_ui::Route::Connect;
        let (key, content) = match active {
            Section::Installed if self.mods.return_to_editor => {
                ("installed-variants", self.mods_screen(cx))
            }
            Section::Installed => ("installed", self.mods_screen(cx)),
            Section::Settings => ("settings", self.mods_screen(cx)),
            Section::Collections => ("collections", self.adaptive_screen(w, cx)),
            Section::Gallery => ("gallery", self.adaptive_screen(w, cx)),
            Section::Studio if self.in_practice => ("practice", self.practice_view(w, cx)),
            Section::Studio if self.show_packs => ("packs", self.pack_view(w, cx)),
            Section::Studio if self.show_atlas => (self.atlas_route(), self.atlas_screen(w, cx)),
            Section::Studio => (self.target(), self.target_screen(w, cx)),
        };
        studio_ui::shell(
            studio_ui::header(
                w.viewport_size().width.into(),
                active,
                locked,
                self.preferences.spanish,
                cx,
                Self::navigate,
                |_, cell| cell,
            ),
            key,
            self.scrolls.entry(key).or_default(),
            content,
        )
    }
    pub fn home_button(&self, cx: &mut Context<Self>) -> Button {
        studio_ui::quiet("studio-home")
            .label(azazel_canvas::i18n::text("‹ Studio", "‹ Estudio"))
            .disabled(self.busy)
            .on_click(cx.listener(|e, _, _, cx| e.studio_home(cx)))
    }
    pub fn editor_caption(&self) -> &'static str {
        match self.target() {
            TARGET => azazel_canvas::i18n::text("Loading backgrounds", "Fondos de carga"),
            azazel_canvas::terminal::TARGET => {
                azazel_canvas::i18n::text("Terminal background", "Fondo de Terminal")
            }
            azazel_canvas::TEAM_BACKGROUND => {
                azazel_canvas::i18n::text("Team 2D / Background", "Equipo 2D / Fondo")
            }
            _ => azazel_canvas::i18n::text("Team 2D / Shorekeeper", "Equipo 2D / Shorekeeper"),
        }
    }
}
