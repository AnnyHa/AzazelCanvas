use super::*;
use azazel_canvas::packs;
pub(super) fn make_work(pack: packs::Imported) -> Work {
    Work {
        art: pack.manifest.art(),
        title: pack.manifest.label(),
        image: Arc::new(Image::from_bytes(ImageFormat::Png, pack.preview)),
        dimensions: None,
    }
}
impl Editor {
    fn open_pack(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.pack_focus.focus(window, cx);
        self.busy = true;
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                azazel_canvas::i18n::text(
                    "Import local artwork ZIP",
                    "Importar ZIP de ilustraciones",
                )
                .into(),
            ),
        });
        let folder = self.folder.clone();
        let executor = cx.background_executor().clone();
        cx.notify();
        cx.spawn_in(window, async move |editor, window| {
            let result = async {
                let selection = picker
                    .await
                    .map_err(io::Error::other)?
                    .map_err(io::Error::other)?;
                let Some(path) = selection.and_then(|v| v.into_iter().next()) else {
                    return Ok(None);
                };
                executor
                    .spawn(async move { packs::import(&path, &folder) })
                    .await
                    .map(Some)
            }
            .await;
            let _ = editor.update_in(window, |e, w, cx| {
                e.busy = false;
                match result {
                    Ok(Some(pack)) => {
                        e.status = azazel_canvas::ui_format!(
                            "{}: {}. Draft unchanged.",
                            "{}: {}. El borrador no cambió.",
                            if pack.duplicate {
                                azazel_canvas::i18n::text(
                                    "Already in library",
                                    "Ya está en la biblioteca",
                                )
                            } else {
                                azazel_canvas::i18n::text(
                                    "Added to library",
                                    "Agregado a la biblioteca",
                                )
                            },
                            pack.manifest.label()
                        );
                        if e.work(&pack.manifest.art()).is_none() {
                            e.library.push(make_work(pack));
                        }
                    }
                    Ok(None) => {}
                    Err(err) => {
                        e.status = azazel_canvas::ui_format!(
                            "Pack not imported: {err}",
                            "No se importó el paquete: {err}"
                        )
                    }
                };
                e.pack_focus.focus(w, cx);
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn pack_view(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let count = self
            .library
            .iter()
            .filter(|w| packs::is_bundle(&w.art))
            .count();
        let available = f32::from(window.viewport_size().width) - 64.;
        let columns = ((available + 16.) / 316.).floor().clamp(1., 4.);
        let width = ((available - (columns - 1.) * 16.) / columns).min(480.);
        let mut list = h_flex().flex_wrap().items_start().gap_4();
        for w in self.library.iter().filter(|w| packs::is_bundle(&w.art)) {
            let a = w.art.clone();
            let included = self.draft.order(TARGET).contains(&a);
            list = list.child(
                studio_ui::selection(included, studio_ui::PANEL)
                    .w(px(width))
                    .rounded_lg()
                    .gap_2()
                    .child(
                        img(w.image.clone())
                            .w_full()
                            .h(px((width * 9. / 16.).min(230.)))
                            .object_fit(ObjectFit::Contain)
                            .bg(rgb(studio_ui::MAT)),
                    )
                    .child(
                        v_flex()
                            .px_3()
                            .gap_1()
                            .child(div().text_lg().font_semibold().child(w.title.clone()))
                            .child(azazel_canvas::ui_format!(
                                "Shared loading screen · revision {}",
                                "Pantalla de carga compartida · revisión {}",
                                a.pack_version
                            )),
                    )
                    .child(
                        Button::new(SharedString::from(format!("include:{a:?}")))
                            .outline()
                            .label(if included {
                                azazel_canvas::i18n::text("In draft", "En el borrador")
                            } else {
                                azazel_canvas::i18n::text(
                                    "Include in draft",
                                    "Incluir en el borrador",
                                )
                            })
                            .accessibility_label(azazel_canvas::ui_format!(
                                "Include {}",
                                "Incluir {}",
                                w.title
                            ))
                            .h(px(studio_ui::ACTION_HEIGHT))
                            .disabled(included || self.busy)
                            .on_click(cx.listener(move |e, _, _, cx| {
                                e.draft.include(&a);
                                e.selected = Some(a.clone());
                                e.status.clear();
                                cx.notify();
                            })),
                    ),
            );
        }
        studio_ui::page()
            .id("packs")
            .child(
                h_flex()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(if self.packs_from_loading {
                        studio_ui::quiet("packs-to-loading")
                            .label(self.tr("‹ Loading backgrounds","‹ Fondos de carga"))
                            .disabled(self.busy)
                            .on_click(cx.listener(|e,_,_,cx|{e.show_packs=false;cx.notify();}))
                    } else { self.home_button(cx) })
                    .child(studio_ui::action_surface(
                        studio_ui::accent("import-pack", azazel_canvas::i18n::text("Open character ZIP…", "Abrir ZIP de personaje…"), cx)
                            .track_focus(&self.pack_focus)
                            .disabled(self.busy)
                            .on_click(cx.listener(Self::open_pack)),
                        !self.busy,
                    )),
            )
            .child(studio_ui::heading(azazel_canvas::i18n::text("Local artwork library", "Biblioteca local de ilustraciones"), azazel_canvas::i18n::text("My packs", "Mis paquetes")))
            .child(div().text_sm().text_color(rgb(studio_ui::MUTED)).child(
                azazel_canvas::i18n::text("Unsigned artwork bundles only. Importing keeps your loading draft unchanged.", "Solo paquetes de ilustraciones sin firma. Importar no modifica el borrador de carga."),
            ))
            .when(!self.status.is_empty(), |d| {
                d.child(studio_ui::notice(&self.status))
            })
            .when(count == 0, |d| {
                d.child(
                    v_flex()
                        .p_6()
                        .rounded_lg()
                        .bg(rgb(studio_ui::PANEL))
                        .gap_2()
                        .child(div().text_lg().child(azazel_canvas::i18n::text("No character packs yet", "Todavía no hay paquetes de personaje")))
                        .child(azazel_canvas::i18n::text("Open a local artwork ZIP to add its illustration here.", "Abre un ZIP local para agregar su ilustración.")),
                )
            })
            .child(list)
            .when(!self.packs_from_loading,|d|d.child(
                h_flex().child(
                    studio_ui::quiet("studio-back")
                        .label(azazel_canvas::i18n::text("Open loading backgrounds →", "Abrir fondos de carga →"))
                        .disabled(self.busy)
                        .on_click(cx.listener(|e, _, _, cx| {
                            e.show_packs = false;
                            cx.notify();
                        })),
                ),
            ))
            .into_any_element()
    }
}
