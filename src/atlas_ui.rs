use super::*;
use azazel_canvas::atlas::{self, ALL, Selection, Settings, Surface};
mod area_ui;
mod echo;

struct Page {
    variants: Vec<Selection>,
    source: Arc<atlas::PreviewSource>,
    saved: Selection,
    draft: Selection,
    image: Arc<Image>,
    saved_image: Arc<Image>,
    saved_dims: (u32, u32),
}
pub(super) struct AtlasView {
    pub(super) layout: atlas::PanelLayout,
    pub(super) saved_layout: atlas::PanelLayout,
    area: Option<area_ui::Edit>,
    library_open: bool,
    pub(super) legacy_strip: bool,
    cover: Arc<Image>,
    active: Option<Surface>,
    pages: Vec<Option<Page>>,
    adjust: bool,
    message: String,
    output: Option<PathBuf>,
    echo: echo::EchoView,
}
impl Default for AtlasView {
    fn default() -> Self {
        Self {
            layout: Default::default(),
            saved_layout: Default::default(),
            area: None,
            library_open: false,
            legacy_strip: false,
            cover: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("..\\fixtures\\echo\\The quiet observatory.png").to_vec(),
            )),
            active: None,
            pages: (0..10).map(|_| None).collect(),
            adjust: false,
            message: String::new(),
            output: None,
            echo: Default::default(),
        }
    }
}
fn slot(s: Surface) -> usize {
    match s {
        Surface::Forte => 4,
        Surface::Overview => 5,
        Surface::WeaponPanel => 6,
        Surface::Chain => 7,
        Surface::Store => 8,
        Surface::Podcast => 9,
        _ => ALL.iter().position(|v| *v == s).unwrap(),
    }
}
fn destination_parent(s: Surface) -> &'static str {
    match s {
        Surface::Supplies => "Backpack",
        Surface::Store => "Interface",
        Surface::Podcast => "Pioneer Podcast",
        _ => "Shorekeeper",
    }
}
fn preview(source: &atlas::PreviewSource) -> io::Result<Arc<Image>> {
    Ok(Arc::new(Image::from_bytes(
        ImageFormat::Png,
        source.raw_preview()?,
    )))
}
impl Editor {
    pub(super) fn may_initialize_collection(&self, s: Surface) -> bool {
        self.atlas.layout == self.atlas.saved_layout
            && self.atlas.pages[slot(s)]
                .as_ref()
                .is_none_or(|p| p.saved == p.draft && p.draft.source.is_none())
    }
    pub(super) fn refresh_collection(
        &mut self,
        s: Surface,
        variants: Vec<Selection>,
        initialize: bool,
    ) {
        if self.atlas.active == Some(s) {
            self.atlas.library_open = false;
        }
        if initialize {
            self.atlas.pages[slot(s)] = None;
            if self.atlas.active == Some(s) {
                self.atlas.active = None;
                self.atlas.area = None;
            }
        } else if let Some(p) = self.atlas.pages[slot(s)].as_mut() {
            p.variants = variants
        }
    }
    fn atlas_draft(&self, s: Surface) -> Selection {
        let mut p = self.atlas.pages[slot(s)].as_ref().unwrap().draft.clone();
        if s.shared() {
            p.settings.area = Some(self.atlas.layout.effective(s))
        }
        p
    }
    fn shared_saved(&mut self, s: Surface) {
        if s.shared() {
            for dest in [
                Surface::EchoPanel,
                Surface::Overview,
                Surface::WeaponPanel,
                Surface::Chain,
            ] {
                if let Some(pg) = self.atlas.pages[slot(dest)].as_mut() {
                    pg.saved.settings.area = Some(self.atlas.layout.effective(dest));
                    pg.draft.settings.area = pg.saved.settings.area
                }
            }
            self.atlas.saved_layout = self.atlas.layout.clone();
        }
    }
    pub(super) fn studio_home(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.adaptive.visible = false;
        self.frame_drag = None;
        self.switcher = false;
        self.show_atlas = true;
        self.in_practice = false;
        self.show_packs = false;
        self.atlas.active = None;
        self.atlas.echo.compare = false;
        self.atlas.library_open = false;
        self.atlas.echo.drag = None;
        self.atlas.echo.selector = false;
        cx.notify();
    }
    pub(super) fn atlas_select(&mut self, s: Surface, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.atlas.echo.compare = false;
        self.atlas.library_open = false;
        self.atlas.echo.drag = None;
        if self.atlas.pages[slot(s)].is_some() {
            self.atlas.active = Some(s);
            self.atlas.adjust = false;
            self.atlas.message.clear();
            cx.notify();
            return;
        }
        self.busy = true;
        let root = self.project_root.clone();
        let task = cx.background_executor().spawn(async move {
            let p = atlas::load(&root, s)?;
            let source = Arc::new(atlas::PreviewSource::load(&root, s, &p)?);
            let im = preview(&source)?;
            let thumbs = { Some(echo::thumbnails(&root)?) };
            Ok::<_, io::Error>((p, im, source, thumbs, atlas::variants(&root, s)?))
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |e, cx| {
                e.busy = false;
                match result {
                    Ok((p, im, source, thumbs, variants)) => {
                        let draft = p.clone();
                        if let Some(thumbs) = thumbs {
                            e.atlas.echo.thumbs = thumbs;
                        }
                        e.atlas.pages[slot(s)] = Some(Page {
                            variants,
                            saved: p.clone(),
                            draft,
                            saved_image: im.clone(),
                            saved_dims: source.dimensions(),
                            image: im,
                            source,
                        });
                        e.atlas.active = Some(s);
                        e.atlas.adjust = false;
                        e.atlas.message.clear()
                    }
                    Err(err) => {
                        e.atlas.message = azazel_canvas::ui_format!(
                            "Cannot open {}: {err}",
                            "No se puede abrir {}: {err}",
                            e.local_label(s.name())
                        )
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn atlas_preview_edit(
        &mut self,
        s: Surface,
        p: Selection,
        file: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        let root = self.project_root.clone();
        let cached = self.atlas.pages[slot(s)]
            .as_ref()
            .filter(|page| {
                file.is_none()
                    && page.draft.source == p.source
                    && page.draft.legacy_painted_forte() == p.legacy_painted_forte()
            })
            .map(|page| page.source.clone());
        let task = cx.background_executor().spawn(async move {
            let p = if let Some(path) = file {
                atlas::import(&root, s, &p, &path)?
            } else {
                p
            };
            let source = match cached {
                Some(im) => im,
                None => Arc::new(atlas::PreviewSource::load(&root, s, &p)?),
            };
            let im = preview(&source)?;
            Ok::<_, io::Error>((p, im, source, atlas::variants(&root, s)?))
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |e, cx| {
                e.busy = false;
                match result {
                    Ok((p, im, source, variants)) => {
                        let page = e.atlas.pages[slot(s)].as_mut().unwrap();
                        page.draft = p;
                        page.variants = variants;
                        e.atlas.library_open = false;
                        page.image = im;
                        page.source = source;
                        e.atlas.echo.compare = false;
                        e.atlas.echo.drag = None;
                        e.atlas.message.clear()
                    }
                    Err(err) => {
                        e.atlas.message = azazel_canvas::ui_format!(
                            "Art unchanged: {err}",
                            "La obra no cambió: {err}"
                        )
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn atlas_pick(&mut self, s: Surface, window: &mut Window, cx: &mut Context<Self>) {
        self.busy = true;
        self.open_focus.focus(window, cx);
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                azazel_canvas::i18n::text("Choose atlas PNG", "Elegir PNG para Atlas").into(),
            ),
        });
        cx.notify();
        cx.spawn_in(window, async move |this, win| {
            let result = picker
                .await
                .map_err(io::Error::other)
                .and_then(|v| v.map_err(io::Error::other));
            let _ = this.update_in(win, |e, w, cx| {
                e.busy = false;
                e.open_focus.focus(w, cx);
                match result {
                    Ok(Some(files)) => {
                        if let Some(path) = files.into_iter().next() {
                            e.atlas_preview_edit(
                                s,
                                e.atlas.pages[slot(s)].as_ref().unwrap().draft.clone(),
                                Some(path),
                                cx,
                            )
                        }
                    }
                    Ok(None) => {}
                    Err(err) => {
                        e.atlas.message = azazel_canvas::ui_format!(
                            "Picker failed: {err}",
                            "Error del selector: {err}"
                        )
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn personal_review(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let result = ALL
            .into_iter()
            .chain([Surface::Overview, Surface::WeaponPanel, Surface::Chain])
            .map(|s| {
                let mut p = self.atlas.pages[slot(s)]
                    .as_ref()
                    .map(|p| Ok(p.draft.clone()))
                    .unwrap_or_else(|| atlas::load(&self.project_root, s))?;
                if s.shared() {
                    p.settings.area = Some(self.atlas.layout.effective(s))
                }
                Ok((s, p))
            })
            .collect::<io::Result<Vec<_>>>();
        let mut choices = match result {
            Ok(v) => v,
            Err(e) => {
                self.atlas.message = azazel_canvas::ui_format!(
                    "Cannot read choices: {e}",
                    "No se pueden leer las selecciones: {e}"
                );
                cx.notify();
                return;
            }
        };
        if choices
            .iter()
            .any(|(s, p)| *s == Surface::WeaponPanel && p.source.is_some())
        {
            choices.retain(|(s, _)| *s != Surface::Weapon)
        }
        let text = choices
            .iter()
            .map(|(s, p)| {
                format!(
                    "{}: {}",
                    self.local_label(s.name()),
                    if p.source.is_some() {
                        p.title.as_str()
                    } else {
                        azazel_canvas::i18n::text(
                            "Not included · no artwork selected",
                            "Sin incluir · falta elegir una obra",
                        )
                    }
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        choices.retain(|(_, p)| p.source.is_some());
        let ready = !choices.is_empty();
        let entity = cx.entity();
        w.open_dialog(cx,move|d,w,cx|{
                let entity=entity.clone();let choices=choices.clone();
                d.title(azazel_canvas::i18n::text("Personal Shorekeeper pack · 1.0", "Paquete personal de Shorekeeper · 1.0")).width(studio_ui::dialog_width(w))
                    .child(studio_ui::dialog_body(w).child(studio_ui::notice(&text)).child(azazel_canvas::i18n::text("Exports chosen artwork and any explicitly curated collection PNGs. Never exports the whole local library. Screen-space panels require Terminal T01; Chain also needs the compatible texture-filter loader. Drafts remain unsaved.", "Exporta las obras elegidas y los PNG seleccionados para la colección, no la biblioteca completa. Los paneles requieren Terminal T01 y la cadena necesita un cargador compatible con filtros de textura. Los borradores no se guardan.")))
                    .footer(studio_ui::dialog_actions().child(studio_ui::secondary("personal-cancel").label(azazel_canvas::i18n::text("Cancel", "Cancelar")).on_click(|_,w,cx|w.close_dialog(cx)))
                        .child(studio_ui::accent("personal-export",azazel_canvas::i18n::text("Export personal ZIP", "Exportar ZIP personal"),cx).disabled(!ready).on_click(move|_,w,cx|{
                            w.close_dialog(cx);
                            entity.update(cx,|e,cx|{if e.busy{return} e.busy=true;let root=e.project_root.clone();let data=e.app_data.clone();let choices=choices.clone();
                            let task=cx.background_executor().spawn(async move{atlas::export_collection(&root,&data,&choices)});cx.notify();
                            cx.spawn(async move|this,cx|{let result=task.await;let _=this.update(cx,|e,cx|{e.busy=false;match result{Ok(path)=>{e.atlas.message=azazel_canvas::ui_format!("Personal pack exported to {}", "Paquete personal exportado a {}",path.display());e.atlas.output=Some(path)},Err(err)=>e.atlas.message=azazel_canvas::ui_format!("Export failed: {err}", "No se pudo exportar: {err}")};cx.notify();});}).detach();});
                        })))
            });
    }
    fn atlas_review(&mut self, custom: Option<Surface>, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let snap = custom.map(|s| {
            let page = self.atlas.pages[slot(s)].as_ref().unwrap();
            (s, page.saved.clone(), self.atlas_draft(s))
        });
        let title = if custom.is_some() {
            azazel_canvas::i18n::text("Export this destination", "Exportar este destino")
        } else {
            azazel_canvas::i18n::text("Export recommended pack", "Exportar paquete recomendado")
        };
        let standalone = custom.is_some_and(Surface::standalone);
        let summary = if let Some((s, _, p)) = &snap
            && standalone
        {
            azazel_canvas::ui_format!(
                "{} · {} · opacity {}%. Save only this draft and export {}.dds without guides or loader rules.",
                "{} · {} · opacidad {} %. Guarda solo este borrador y exporta {}.dds sin guías ni reglas del cargador.",
                self.local_label(s.name()),
                p.title,
                p.settings.opacity,
                s.id()
            )
        } else if let Some((s, _, p)) = &snap {
            azazel_canvas::ui_format!(
                "{} · {} · artwork opacity {}%{}. {} Export this destination’s DDS and scoped rules.",
                "{} · {} · opacidad {} %{}. {} Exporta el DDS y las reglas específicas de este destino.",
                self.local_label(s.name()),
                p.title,
                p.settings.opacity,
                if *s != Surface::Forte {
                    String::new()
                } else if p.legacy_painted_forte() {
                    azazel_canvas::i18n::text(" · original painted fade", " · degradado original")
                        .into()
                } else {
                    azazel_canvas::ui_format!(
                        " · top fade {}%",
                        " · degradado superior {} %",
                        p.settings.top_fade
                    )
                },
                if s.shared() {
                    azazel_canvas::i18n::text(
                        "Save this artwork and the shared panel area.",
                        "Guarda esta obra y el área compartida del panel.",
                    )
                } else {
                    azazel_canvas::i18n::text(
                        "Save this destination only.",
                        "Guarda solo este destino.",
                    )
                }
            )
        } else {
            let presets = ALL
                .map(|s| {
                    format!(
                        "{} {}%",
                        self.local_label(s.name()),
                        Settings::recommended(s).opacity
                    )
                })
                .join(", ");
            azazel_canvas::ui_format!(
                "{presets}. Full-screen Forte uses the external Terminal provider. Uses original studies and leaves personal selections unchanged.",
                "{presets}. Forte a pantalla completa requiere el proveedor externo de Terminal. Usa las muestras originales sin modificar tu selección."
            )
        };
        self.action_focus.focus(w, cx);
        let entity = cx.entity();
        w.open_dialog(cx,move|d,w,cx|{let entity=entity.clone();let snap=snap.clone();d.title(title).close_button(false).overlay_closable(false).width(studio_ui::dialog_width(w))
            .child(studio_ui::dialog_body(w).child(studio_ui::notice(&summary)).child(if standalone {azazel_canvas::i18n::text("New private folder outside Mods. The texture is not installed.", "Nueva carpeta privada fuera de Mods. La textura no se instala.")} else {azazel_canvas::i18n::text("New private folder outside Mods. Requires Wuthering Waves and compatible WWMI-DX12; the editor is not needed to use the pack.", "Nueva carpeta privada fuera de Mods. Requiere Wuthering Waves y WWMI-DX12 compatible. Puedes usar el paquete sin el editor.")}))
            .footer(studio_ui::dialog_actions().child(studio_ui::secondary("atlas-cancel").label(azazel_canvas::i18n::text("Cancel", "Cancelar")).on_click(|_,w,c|w.close_dialog(c)))
            .child(studio_ui::accent("atlas-confirm",if standalone {azazel_canvas::i18n::text("Export DDS", "Exportar DDS")} else {azazel_canvas::i18n::text("Export pack", "Exportar paquete")},cx).on_click(move|_,w,c|{w.close_dialog(c);entity.update(c,|e,cx|{
                if e.busy{return} e.busy=true;let root=e.project_root.clone();let data=e.app_data.clone();let snapshot=snap.clone();let layouts=(e.atlas.saved_layout.clone(),e.atlas.layout.clone());
                let task=cx.background_executor().spawn(async move{
                    if let Some((s,old,new))=&snapshot{atlas::save_with_layout(&root,*s,old,new,&layouts.0,&layouts.1)?;}
                    let result=atlas::export(&root,&data,snapshot.as_ref().map(|(s,_,p)|(*s,p)));
                    Ok::<_,io::Error>((snapshot,result))
                });cx.notify();cx.spawn(async move|this,cx|{let r=task.await;let _=this.update(cx,|e,cx|{e.busy=false;match r{Ok((snapshot,result))=>{if let Some((s,_,p))=snapshot{let page=e.atlas.pages[slot(s)].as_mut().unwrap();page.saved=p;page.saved_image=page.image.clone();page.saved_dims=page.source.dimensions();e.shared_saved(s);}match result{Ok(dest)=>{e.atlas.message=azazel_canvas::ui_format!("Exported to {}", "Exportado a {}",dest.display());e.atlas.output=Some(dest)},Err(err)=>e.atlas.message=azazel_canvas::ui_format!("Export failed: {err}", "No se pudo exportar: {err}")}},Err(err)=>e.atlas.message=azazel_canvas::ui_format!("Settings not saved: {err}", "No se guardaron los ajustes: {err}")}cx.notify();});}).detach();
            });})))
        });
    }
    pub(super) fn atlas_dirty(&self) -> bool {
        self.atlas.layout != self.atlas.saved_layout
            || self
                .atlas
                .pages
                .iter()
                .flatten()
                .any(|p| p.draft != p.saved)
    }
    pub(super) fn area_open(&self) -> bool {
        self.atlas.area.is_some()
    }
    pub(super) fn atlas_route(&self) -> &'static str {
        if self.area_open() {
            "edit-area"
        } else if self.atlas.active.is_some() {
            "atlas-editor"
        } else {
            "atlas-home"
        }
    }
    pub(super) fn atlas_screen(&self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if let Some(surface) = self.atlas.active {
            if self.atlas.area.is_some() {
                return self.edit_area_screen(surface, w, cx);
            }
            return self.artwork_screen(surface, w, cx);
        }
        let mut layout = studio_ui::page().id("atlas");
        let wide = w.viewport_size().width >= px(820.);
        let pending =
            self.dirty() || self.others.values().any(|s| s.pending()) || self.atlas_dirty();
        let tools = studio_ui::toolbar()
            .child(
                studio_ui::secondary("home-packs")
                    .label(self.tr("My packs", "Mis paquetes"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|e, _, _, cx| {
                        e.switch_target(TARGET, cx);
                        if e.target() == TARGET {
                            e.show_atlas = false;
                            e.packs_from_loading = false;
                            e.show_packs = true;
                        }
                        cx.notify();
                    })),
            )
            .child(
                studio_ui::quiet("home-practice")
                    .label(self.tr("Practice workspace", "Espacio de práctica"))
                    .disabled(self.busy)
                    .on_click(cx.listener(|e, _, _, cx| {
                        e.in_practice = true;
                        e.show_atlas = false;
                        cx.notify();
                    })),
            );
        let intro = v_flex()
            .flex_1()
            .min_w_0()
            .p_3()
            .gap_2()
            .justify_center()
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(studio_ui::SKY))
                    .child("Shorekeeper"),
            )
            .child(studio_ui::title("Echo"))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(studio_ui::MUTED))
                    .child(self.tr(
                        "Frame your artwork over the original character layer.",
                        "Encuadra la ilustración sobre el personaje original.",
                    )),
            )
            .child(
                studio_ui::accent("home-echo", self.tr("Edit Echo", "Editar Echo"), cx)
                    .disabled(self.busy)
                    .on_click(cx.listener(|e, _, _, cx| e.atlas_select(Surface::EchoPanel, cx))),
            );
        layout = layout
            .when(pending, |d| {
                d.child(studio_ui::notice(
                    self.tr("Unsaved work", "Cambios sin guardar"),
                ))
            })
            .child(
                div()
                    .flex()
                    .when(!wide, |d| d.flex_col())
                    .bg(rgb(studio_ui::PANEL))
                    .rounded_md()
                    .overflow_hidden()
                    .child(
                        img(self.atlas.cover.clone())
                            .w(relative(if wide { 0.65 } else { 1. }))
                            .h(px(if wide { 250. } else { 158. }))
                            .object_fit(ObjectFit::Cover),
                    )
                    .child(intro),
            );
        {
            layout = layout.child(studio_ui::title(
                self.tr("Interface artwork", "Ilustraciones de interfaz"),
            ));
            let mut cards = studio_ui::toolbar();
            for s in [
                Surface::Overview,
                Surface::WeaponPanel,
                Surface::Chain,
                Surface::ForteScreen,
                Surface::Weapon,
                Surface::Supplies,
                Surface::Store,
                Surface::Podcast,
            ]
            .into_iter()
            .chain(self.atlas.legacy_strip.then_some(Surface::Forte))
            {
                cards = cards.child(
                    Button::new(s.id())
                        .outline()
                        .label(format!(
                            "{} / {}",
                            self.local_label(destination_parent(s)),
                            self.local_label(s.name())
                        ))
                        .h(px(studio_ui::ACTION_HEIGHT))
                        .disabled(self.busy)
                        .on_click(cx.listener(move |e, _, _, cx| e.atlas_select(s, cx))),
                );
            }
            layout = layout.child(cards).child(studio_ui::title(
                self.tr("Backgrounds & portraits", "Fondos y retratos"),
            ));
            let mut screens = studio_ui::toolbar();
            for (id, label) in [
                (TARGET, self.tr("Loading backgrounds", "Fondos de carga")),
                (azazel_canvas::terminal::TARGET, "Terminal"),
                (
                    azazel_canvas::TEAM_BACKGROUND,
                    self.tr("Team 2D · Background", "Equipo 2D · Fondo"),
                ),
                (
                    azazel_canvas::PORTRAIT,
                    self.tr("Team 2D · Shorekeeper", "Equipo 2D · Shorekeeper"),
                ),
            ] {
                let dirty = if id == self.target() {
                    self.dirty()
                } else {
                    self.others.get(id).is_some_and(|s| s.pending())
                };
                screens = screens.child(
                    studio_ui::secondary(id)
                        .disabled(self.busy)
                        .label(if dirty {
                            format!("{label} · {}", self.tr("unsaved", "sin guardar"))
                        } else {
                            label.to_owned()
                        })
                        .on_click(cx.listener(move |e, _, _, cx| {
                            e.switch_target(id, cx);
                            if e.target() == id {
                                e.show_atlas = false;
                            } else {
                                e.atlas.message = e.status.clone();
                            }
                            cx.notify();
                        })),
                );
            }
            layout = layout
                .child(screens)
                .child(studio_ui::title(
                    self.tr("Library and tools", "Biblioteca y herramientas"),
                ))
                .child(tools)
                .child(
                    studio_ui::secondary("atlas-personal")
                        .label(self.tr(
                            "Review personal Shorekeeper pack…",
                            "Revisar paquete personal de Shorekeeper…",
                        ))
                        .disabled(self.busy)
                        .on_click(cx.listener(|e, _, w, cx| e.personal_review(w, cx))),
                )
                .child(
                    studio_ui::quiet("atlas-factory")
                        .track_focus(&self.action_focus)
                        .label(self.tr("Review recommended pack…", "Revisar paquete recomendado…"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|e, _, w, cx| e.atlas_review(None, w, cx))),
                );
        }
        if self.busy {
            layout = layout.child(studio_ui::notice(
                self.tr("Preparing artwork…", "Preparando ilustración…"),
            ));
        }
        if !self.atlas.message.is_empty() {
            layout = layout.child(studio_ui::notice(&self.atlas.message));
        }
        if let Some(path) = self.atlas.output.clone() {
            layout = layout.child(
                studio_ui::secondary("atlas-folder")
                    .label(azazel_canvas::i18n::text(
                        "Open last export folder",
                        "Abrir última exportación",
                    ))
                    .disabled(self.busy)
                    .on_click(cx.listener(move |e, _, _, cx| {
                        let win = std::env::var_os("SystemRoot").map(PathBuf::from);
                        let result = win
                            .ok_or_else(|| {
                                io::Error::other(azazel_canvas::i18n::text(
                                    "Windows directory missing",
                                    "No se encontró la carpeta de Windows",
                                ))
                            })
                            .and_then(|win| {
                                if !path.is_dir() {
                                    return Err(io::Error::other(azazel_canvas::i18n::text(
                                        "Export folder moved",
                                        "La carpeta de exportación se movió",
                                    )));
                                }
                                std::process::Command::new(win.join("explorer.exe"))
                                    .arg(&path)
                                    .spawn()
                                    .map(|_| ())
                            });
                        if let Err(err) = result {
                            e.atlas.message = err.to_string();
                            cx.notify();
                        }
                    })),
            );
        }
        layout.into_any_element()
    }
}
